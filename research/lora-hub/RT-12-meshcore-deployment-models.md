# RT-12: MeshCore deployment models and node roles

Status: research done 2026-12-13. No decision is made. Decisions MC-1 to MC-5 wait for the owner.

## Question

Does an existing MeshCore node role or deployment model fit the hub design? What does it take to interoperate with one, to run one beside the hub's own code, or to switch to one?

Upstream is `meshcore-dev/MeshCore` at commit `0ec9083` (2026-12-10), read from a shallow clone. This is the same commit as RT-4 and CF-3. Source IDs (S-n) are in the table at the end. Example names (`TrailHub`, `Robin`) are invented.

## Summary

| Point | Finding |
|---|---|
| Best-fit role | The companion radio. It receives public channel messages and posts with its node name in front, which is the decided CF-3 format. The hub's pages take the place of the phone app. The terminal chat uses the same channel code, but it is a serial console for developers. |
| Room server | It does not fit as the hub's role. It does not read channels (fails CF-1), and each user needs the MeshCore app and a node key. It can be a later add-on for app users. |
| What no role or fork has | A hotspot with a captive landing page (CF-2), survival pages (CF-4), and a wake for a second board (CF-7). No project found has all three with MeshCore. |
| What the hub lacks | A node identity, a transmit path, direct messages, acknowledgements, room login, and repeating. The scope CF-1 to CF-7 needs only the transmit path (PH-4). |
| Stock firmware for the M2 | Upstream has M2 builds for each role but the sensor. A stock build can check the POC-1b pins and give a current baseline under any path. |
| Recommendation | PATH-A: keep the Rust client. See "Recommendation". |

## 1. Roles and firmware builds

### Upstream roles

Upstream ships each role as a separate firmware image (S-1). The M2 has a build target for each one but the sensor (S-2).

| Role | What it does | What it sends | What it stores | Who uses it | M2 build targets |
|---|---|---|---|---|---|
| Companion radio | A client for one user. An app connects over BLE, USB, a serial port, or Wi-Fi. It does not repeat. | Its user's channel and direct messages, acknowledgements, logins, and its advert. | Contacts and channels in flash. A queue of messages for the app in memory: 16 by default, 256 in the M2 BLE, USB and Wi-Fi builds. The M2 serial build keeps the default 16. | One person with the MeshCore app, the web app, or a library. | `companion_radio_ble`, `_usb`, `_wifi`, `_serial` |
| Repeater | Forwards packets for other nodes. It does not read channel text. | Each packet it forwards, its advert, and answers to admin requests. | Neighbors (8 in the M2 build), regions, statistics. No messages. | Fixed sites. Admin over LoRa from the app, or over USB. | `Repeater`, `Repeater_bridge_espnow` |
| Room server | A message board ("a simple BBS server for shared Posts"). Users log in with a password. | One push of each post to each client, acknowledgements, and its advert. | The last 32 posts in memory, up to 32 clients, the admin list in flash. | App users in LoRa range. | `room_server` |
| Sensor | Sends telemetry and alerts to permitted clients. | Telemetry answers and alert messages. | Time series data, an access list. | Remote monitoring. | None for the M2 |
| Terminal chat | A client with a text console on the serial port. | As the companion, typed by hand. | Contacts, channels. | Developers and tests. | `terminal_chat` |
| KISS modem | A raw packet modem on the serial port. The host computer does all protocol work. | Only what the host gives it. | Nothing. | Host software. | `kiss_modem` |

Facts that matter for the hub:

| Fact | Source |
|---|---|
| The Wi-Fi companion joins an existing Wi-Fi network (it calls `WiFi.begin` with a name and password set at build time) and serves the app protocol on TCP port 5000. It is not a hotspot and it serves no web pages. | S-3, S-4 |
| The only hotspot in upstream is the firmware update mode. `start ota` opens an open network named `MeshCore-OTA` with an upload page. Upstream has no DNS server and no captive portal code (a search for `DNSServer` and `captive` found nothing; the same search finds `softAP`). | S-5, S-4 |
| The room server and the repeater derive from `mesh::Mesh`. Only the companion and the terminal chat derive from `BaseChatMesh`, which holds the channel code. The room server has no channel handler. | S-6 |
| The room server keeps posts in a memory array of 32 entries. The code writes the admin list, the identity and a packet log to flash, but not the posts. A restart clears the posts. | S-6 |
| A room server pushes each post to each logged-in client as its own encrypted message, waits for an acknowledgement, and tries again (3 failures stop the pushes to that client). A post carries the first 4 bytes of the author's public key, not a name. | S-6, S-7 |
| Room login is an anonymous request: the client's public key, a timestamp, a "sync since" timestamp and the password. Default passwords are `password` (admin) and `hello` (guest). | S-7, S-4 |
| A room server stamps posts from its clock and compares them with each client's "sync since" time. It needs a correct clock. | S-6 |
| Clients do not repeat. A room server can repeat with `set repeat on`, but upstream advises against it and recommends separate devices. | S-4 |
| The companion has a client repeat setting. The code accepts it only on 433.000, 869.495 and 918.000 MHz. The US preset (910.525 MHz, RT-4) is not in that list. | S-3 |
| The repeater has a power saving mode (off by default): the chip sleeps between packets and the radio wakes it. The room server main loop has no sleep call. The companion blocks sleep while Wi-Fi is on. | S-8, S-3 |
| Upstream's roadmap lists "hosting multiple virtual nodes on one physical device" and an "off-grid client repeat mode" as not done. The repeat setting in the row above exists in the code; the roadmap item covers sub-meshes and app support. | S-1 |
| License: MIT, copyright Scott Powell / rippleradios.com. | S-9 |

### Community builds with Wi-Fi or web access

Found through the `awesome-meshcore` list (S-10), GitHub repository search, and one web search pass. The search covered repository names, descriptions and the list, so a project that does not use these words can be missing.

| Project | What it adds | Differs from the hub | Source |
|---|---|---|---|
| EastMesh | Repeater and room server builds with Wi-Fi (as a client of a network), MQTT, a local HTTPS admin panel, and post sync between room servers through a broker. | The panel is for the admin, with a password. Needs a Wi-Fi network. | S-11 |
| MeshCoreTel | A fork of EastMesh: the same repeater panel plus an HTTPS API. Network work runs on the second core. | Same as EastMesh. | S-12 |
| MeshCore Low-Power | Builds with deep power work and a web portal for settings, statistics and updates, on the `MeshCore-OTA` hotspot or on a Wi-Fi network. The hotspot closes after 10 minutes. | The portal has a login and no messages. The repository holds binaries and guides only, no source. | S-13 |
| meshcomod | A companion that serves USB, BLE and TCP clients at one time. | Still needs an app on each client. | S-14 |
| meshcore-rs | A Rust rewrite on esp-hal `~1.2.2` and Embassy: repeater, room server beside the repeater on one radio, companion, Wi-Fi, MQTT, light sleep. | No ThinkNode M2 board. No user pages. | S-15 |

No project was found that serves a captive landing page or a no-login message page from a MeshCore node.

### The closest existing projects

| ID | Project | What it is | How it differs from the hub |
|---|---|---|---|
| PRJ-1 | nitrus21/meshcore-hub (MIT, 1 star, last push 2026-11-06) | Firmware for a second ESP32 that takes the phone's place next to a stock companion radio. It connects over BLE or TCP, serves a web app (chats, contacts, channels, map, settings) and bridges to Telegram. It has its own hotspot for setup, a status screen, and message history. | Two boards. One owner with a password, not open access for many phones. A full chat client, not a read-and-post page. No survival pages. Its README marks the TCP link as not yet tested. |
| PRJ-2 | cm4ker/meshcore-rs (MIT, 3 stars, 321 commits, last push 2026-12-05) | See the table above. Its device table lists a room server for most boards, and the feature list describes `set room on` as a room beside the repeater, but tags that entry "(roadmap)", as RT-4 notes. The state of the room code is not known: no code was read. Its protocol crate is `no_std` with `alloc` and has no I/O, the same shape as `hub-logic`. Its README states that a v1.18 companion logs in to it on a live network. | It is whole firmware for other boards. README in Russian. One main author. |
| PRJ-3 | EastMesh room server with web panel (MIT, 39 stars) | A room server with Wi-Fi and a web panel. | Admin panel, not a page for visitors. C++. |
| PRJ-4 | carsten-walther/MeshCore-BBS (MIT, 13 stars) | A board that runs on a computer next to a companion radio. Users send `!commands` as direct messages. It stores posts in SQLite and sends them only on request. | Users need the app and LoRa range. Needs a host computer. |
| PRJ-5 | sudomesh/disaster-radio (no license file found by the GitHub API, 1,135 stars, paused) | ESP32 LoRa nodes that serve a chat web app over their own Wi-Fi. The nearest match to the hub's idea. | Its own mesh protocol, not MeshCore. Not maintained. |

Also seen: TheNico14/LoRaMessenger (ESP32 hotspot chat over LoRa, own protocol, last push 2020). On the Meshtastic side, the firmware has a web client but its documentation says "SoftAP mode is not supported", and its store-and-forward server needs PSRAM and resends history over LoRa on request (S-16).

## 2. Deployment patterns

| Pattern | Nodes | What it costs in power and airtime | Source |
|---|---|---|---|
| Personal companion and phone app | One companion per person, paired over BLE. | Airtime only when the person sends. A third-party measurement of a stock BLE companion on a Heltec V3: about 113 mA idle. | S-1, S-4, S-13 |
| Fixed repeaters | Repeater firmware on high sites, often solar. | Each forwarded flood packet is sent again. The same measurement set: about 10.5 mA idle with power saving on, about 61 mA mean with 6 messages in 30 seconds (Heltec V3, firmware 1.13.dev). | S-4, S-8, S-13 |
| Room server as a board | One room server per community. Users log in from the app and get the posts they missed. | One encrypted push and one acknowledgement for each post and each client. A post to 10 clients is 10 sends, where a channel message is 1 send plus repeats. No sleep in the stock code. | S-4, S-6 |
| Observer or gateway to IP | A repeater or companion with Wi-Fi that sends heard packets to an MQTT broker for maps and statistics. | Not measured. Wi-Fi stays on (inference from the design). | S-11, S-12 |
| Bridge | ESP-NOW, RS232, UDP or MQTT links that join two radio areas, or a bot that joins MeshCore to Meshtastic, Discord or Telegram (CF-3 lists these). | Not measured. | S-2, S-13, CF-3 |
| Standalone device | A handheld with its own screen and keys (T-Deck class). | Not researched. | S-4, S-10 |

The power figures are from one third party, on Heltec boards. No figure for the M2 exists. POC-1b must measure it.

The hub is a new mix: a companion-like client whose "app" is a hotspot page shared by many phones. The nearest pattern in use is a bridge on a companion radio (CF-3, option D1).

## 3. Fit against CF-1 to CF-7

| Feature | Companion | Room server | Repeater | The hub today (Rust) |
|---|---|---|---|---|
| CF-1 receive and store public channel messages | Yes. Holds them in a memory queue for the app. | No. It has no channel code. | No. It forwards and does not read. | Yes: last 50 in memory. |
| CF-2 hotspot and landing page, no app | No. Wi-Fi joins a network; TCP for the app. | No. Update hotspot only. | No. Update hotspot only. | Designed; the web server is a stub until POC-1b. |
| CF-3 shared page, read and post | One user through the app. Posts go out with the node name in front. | Shared board with history, but app and login only. | No. | Read-only page built. Posting is PH-4. |
| CF-4 survival pages | No. | No. | No. | Built with placeholder text. |
| CF-5 status page | In the app and on the OLED. | Statistics for an admin over LoRa. | Statistics for an admin over LoRa. | Built. |
| CF-6 small-screen status | Yes on the M2: OLED pages on the FUNCTION button (RT-10). | No. The M2 build has no button handler (RT-10). | No. The M2 build has no button handler (RT-10). | Text built; the screen driver is a stub. |
| CF-7 wake the display board | No. | No. | No. | Planned (POC-2). |

Result: the companion role is the closest. It matches CF-1, CF-6 and the on-air form of CF-3. The room server matches only the idea of a shared board, for a different audience (app users in LoRa range, not phones on the hotspot).

### What the hub has that no role has

- Phones with no app, on a captive portal.
- A page that many people share with no login.
- Survival pages and a status page in the browser.
- The OLED menu for the four settings (RT-10), and the display board wake.
- A Mac simulator, a fuzz target and CI for the logic.

### What the roles have that the hub lacks

| Item | In upstream | Needed for CF-1 to CF-7? |
|---|---|---|
| Transmit path for channel text | Companion | Yes, for posting (PH-4). The hub has an encoder for the simulator only. |
| Node identity: a key pair and a signed advert | All roles | No. Without it the hub is not in any contact list or on any map. Other users see only its posts. |
| Signature check on adverts heard | All roles | No. The hub shows node names as claims (noted in `meshcore.rs`). |
| Direct messages, shared secrets, acknowledgements, path learning | Companion | No. Channel messages have no acknowledgement in the protocol. |
| Room login as a client, and receipt of pushed posts | Companion and app | No. |
| Room server: logins, access list, pushes with retries | Room server | No. |
| Repeating | Repeater; room server with a setting | No. PD-12 is open. |
| Remote admin over LoRa, update over Wi-Fi | Repeater, room server | No. |

## 4. Three paths

### PATH-A: keep the Rust client and interoperate

The hub stays as designed. It acts as a companion-class client on the air. Three levels, each optional:

- A-1: send channel text (PH-4). This is already planned.
- A-2: add an identity and send a signed advert, so that the hub shows in contact lists as a chat node.
- A-3: add room support, as a client of a room server or as a room server for app users.

| Topic | Detail |
|---|---|
| Hardware | No change. |
| Language and stack | Rust, `no_std`, esp-hal, Embassy. No change. |
| Keep | All of `hub-logic` (2,346 lines in `src`), the simulator, the fuzz target, CI, the pages, the OLED menu design. |
| Drop | Nothing. |
| Effort | A-1 is small: the encoder exists behind the `sim` feature, and the work is the radio transmit, the rate limit and the form. A-2 is medium: Ed25519 signing and the advert timing rules. A-3 is large: anonymous login, shared-secret messages, acknowledgements and retries. Upstream's room server is 1,092 lines of C++ and its companion is 2,618. The Rust port PRJ-2 has this code (`repeater/room.rs`, `companion.rs`, `mesh.rs`) under MIT, on the hub's esp-hal version. |
| Risk | The hub's own protocol code can drift from upstream as the protocol changes (a V2 packet protocol is on upstream's roadmap). A dependency on PRJ-2 moves that risk to a small project with one main author. |
| License | Hub code stays MIT. Reuse of PRJ-2 or mcrs code keeps their MIT notices (RT-4). |
| How phones see the hub | As designed: a hotspot, a captive landing page and plain pages in the browser. No change. |
| How MeshCore users see the hub | Today: not at all (receive only). After A-1: channel posts from sender `TrailHub`, text `Robin: ...`. After A-2: also a contact named `TrailHub`. After A-3 as a server: a room that app users can log in to. |
| Power | Set by the hotspot and the chip, not by the role. The sleep between packets is the hub's own work (RT-4 lists references). |
| Decisions | Settles nothing early. A-2 and A-3 reopen RT-4 ("POC-1 does not copy code from either port"). A-3 as a server needs a clock (PD-9) and makes PD-5 (store survives a restart) more important. PD-11 and PD-12 stay as they are. CF-3 and RT-10 stand. |

### PATH-B: stock MeshCore firmware for the radio, the hub's pages beside it

One chip runs one firmware image, and a stock image has no hotspot pages. MeshCore is an Arduino and PlatformIO library with RadioLib (S-17), so the `no_std` esp-hal firmware cannot link it. "Same chip" therefore means a fork of the C++ firmware, which is PATH-C. PATH-B in practice needs a second processor:

| Variant | Layout | Note |
|---|---|---|
| B-1 | The M2 runs the stock serial companion (`ThinkNode_M2_companion_radio_serial`, UART on GPIO43 and GPIO44). A second small ESP32 runs the hub's Rust code, hosts the hotspot and talks the companion protocol over the serial link. | PRJ-1 uses this layout over BLE. Open check: GPIO43 and GPIO44 go to the USB-to-UART chip (POC-1b PROB-4), and no source shows them on the header (RT-10 CHK-5). |
| B-2 | As B-1, but the display board hosts the hotspot. | The display board is off in core mode, so this conflicts with RT-1. |
| B-3 | The M2 runs the stock KISS modem, and the second processor does all MeshCore work in Rust. | Gives only the radio driver. The protocol work is the same as PATH-A. |

For B-1:

| Topic | Detail |
|---|---|
| Hardware | One more board, and a serial link. The M2's own Wi-Fi goes unused. |
| Language and stack | Stock C++ on the M2, not changed. Rust on the second board. A new part: a companion protocol client in Rust (the protocol is documented, S-18). |
| Keep | `hub-logic` pages, store, simulator, CI. |
| Drop | The hub's packet parser on the device (the companion decodes). The OLED menu as decided: the M2's OLED and FUNCTION button belong to the stock companion pages, and the second board has no screen. |
| Effort | Medium to large: the protocol client, a third firmware target, and new wiring in the power design. |
| Risk | Two processors awake for one job. The stock companion's message queue is in memory, 16 entries in the serial build. The serial link pins are not proven reachable. Upstream changes to the companion protocol reach the hub through a firmware update. |
| License | No change. Stock firmware is used as a binary under MIT. |
| How phones see the hub | The same pages, served by the second board. The hotspot name and pages do not change. |
| How MeshCore users see the hub | As a normal companion: a contact named `TrailHub`, posts in the D1 format with no extra work (the companion puts its node name in front), direct messages, acknowledgements, and room login as a client. |
| Power | Higher. The second chip and the M2 both run. No measured figure. |
| Decisions | Reopens RT-1 (which board hosts the hotspot), RT-10 (the OLED menu), RT-2 (a second serial link) and RT-9 (the power budget). Settles RT-4 (no MeshCore code in Rust). PD-12: the stock companion cannot repeat on the US preset frequency. |

### PATH-C: switch to an existing role or fork and extend it

| Variant | Base | Note |
|---|---|---|
| C-1 | Fork upstream's companion for the M2 (C++, Arduino, PlatformIO). Add a hotspot, a DNS server for the captive portal, and the pages. | The update mode already uses `WiFi.softAP` and ESPAsyncWebServer, and EastMesh shows Wi-Fi and a web panel next to LoRa on one ESP32. |
| C-2 | Fork PRJ-2 (Rust). Add an M2 board, the hotspot and the pages. | Keeps the language. The base is a young project. |

| Topic | C-1 | C-2 |
|---|---|---|
| Hardware | No change. The M2 has stock pin definitions. | No change. An M2 board file is new work. |
| Language and stack | C++, Arduino, PlatformIO. | Rust, esp-hal `~1.2.2`, Embassy. |
| Keep | The page designs and text, the research, the OLED menu design. | The same, and `hub-logic` can stay as a crate. |
| Drop | The Rust firmware, `hub-logic` as running code, the Mac simulator, the fuzz target, and the Rust CI. The 878 lines of `pages.rs` become C++. | The hub's own parser (532 lines). |
| Effort | Large. The pages, store, board model and menu are written again, and a new test setup replaces the simulator. | Large. The work is to learn and trim a big code base (the protocol crate's largest files are 146 KB and 93 KB). |
| Risk | Not checked: whether the companion, a hotspot and a web server fit in the M2's memory. The build target is a 4 MB module with no PSRAM (POC-1b PROB-6), and MeshCoreTel limits its web panel to boards with enough memory. Each upstream release needs a merge. Upstream's rules for contributions (no dynamic memory after setup) do not match a web server, so the fork is unlikely to go upstream. The owner's visual-first simulator path ends. | The base has few users. Its update and network features add code the hub does not need. |
| License | The fork stays MIT with upstream's notice. The licenses of the Arduino libraries (RadioLib, ESPAsyncWebServer, the Arduino core) were not checked. | MIT with the port's notice. |
| How phones see the hub | The same hotspot and pages, written again in C++. | The same hotspot and pages; `hub-logic` can still build them. |
| How MeshCore users see the hub | A full companion with a stable identity, direct messages and acknowledgements, on the code that the rest of the mesh runs. | The same, on a port. |
| Power | The hotspot blocks sleep in upstream's code. Standby can use upstream's sleep. | PRJ-2 has light sleep between packets. |
| Decisions | Settles RT-4 (no Rust reuse question). Reopens the POC-1 design, PH-1 (the rungs change), and RT-10 in part (the stock OLED pages on FUNCTION must give way to the decided menu, or the menu changes to fit them). CF-3 stands: the companion's send call gives the D1 format. The display board plan reopens only if one language is wanted on both boards. PD-12: upstream has repeater and room server builds for the M2, as separate images. | Settles RT-4 the other way (build on a port). CF-3 and RT-10 stand. PD-12: PRJ-2's README describes a repeater and a room on one radio (state not checked). |

## 5. Recommendation

PATH-A, at level A-1 only for now, with one cheap step taken from PATH-C: flash a stock M2 build once as a hardware check (MC-5).

Reasons:

- The scope CF-1 to CF-7 needs two protocol items: receive channel text (built) and send channel text (PH-4). No role or fork supplies the parts that are the hub's point (CF-2, CF-4, CF-7).
- PATH-C with C-1 gives up the simulator, the fuzz target and CI to gain protocol features that are outside the scope. C-2 keeps them but moves the hub onto a young code base before it needs that code.
- PATH-B adds a board and a second awake processor, and it reopens RT-1 and RT-10.
- PATH-A keeps every later choice open. If the scope grows to an identity or a room (MC-3, MC-4), PRJ-2 is a source of Rust code on the same stack (MC-2).

When this recommendation is wrong: if direct messages, repeating, or a room server become core features soon, upstream has each of them today as an M2 build (in separate images), and the hub's own Rust code would repeat that work.

Not covered: the MeshCore Discord was not read. The project split noted in CF-3 (two sites, meshcore.io and meshcore.co.uk) is a risk for any path that follows upstream closely; PRJ-1 and chiyocore link to the second site. One search result title reports FCC rule concerns for LoRa mesh use in the ISM band; the article was not read.

## Decisions for the owner

### MC-1: Which path

- What it decides: where the MeshCore protocol code and the pages run.
- Example: a phone on the hotspot posts `water at the north gate` as `Robin`.
- Result: on every path the mesh sees `TrailHub: Robin: water at the north gate`. The paths differ in what else the hub can do and in what is built again.
- Cost: PATH-A, the hub writes and maintains its own protocol code. PATH-B, one more board and more power. PATH-C, the Rust firmware and the simulator are dropped (C-1), or the hub moves onto a young port (C-2).
- Options: MC-1-a PATH-A. MC-1-b PATH-B (B-1). MC-1-c PATH-C with C-1. MC-1-d PATH-C with C-2.
- Owner direction 2026-12-13: the hub does not create a new MeshCore client type, so PATH-A is out. The hub runs an existing client type and adds its features on top. A fork is for a written gap only, and it should be able to send changes upstream. The owner pictures one board that uses the M2's own Wi-Fi, which is C-1. The memory check (TST-3) decides between C-1 and PATH-B. Starting constraints: [`RT-13-poc-starting-constraints.md`](RT-13-poc-starting-constraints.md).
- Update 2026-12-14: the owner said on 2026-12-13 that "client type" means a mesh role (companion, repeater, bridge), not the stock C++ code base. A Rust port of MeshCore (C-2) is thus allowed. The memory check ran, and the owner chose a path that starts from neither C-1 nor PATH-B: [`docs/lora-hub/lora-hub-m2-path.md`](../../docs/lora-hub/lora-hub-m2-path.md).

### MC-2: Own protocol code, or the meshcore-rs crate

- What it decides: under PATH-A, whether new protocol work (transmit, identity, room) is written in `hub-logic` or taken from PRJ-2's `crates/meshcore`.
- Example: the hub needs a signed advert. Own code adds an Ed25519 crate and about one module. The crate has the advert, identity and timing code already.
- Result: own code stays small and fuzzed, and covers only what the hub uses. The crate brings direct messages, room and repeater logic at one step.
- Cost: own code, more work for each new protocol feature. The crate, a large dependency from a project with one main author, and a review of code with a Russian README. This reopens the RT-4 finding that POC-1 copies no code.
- Options: MC-2-a own code. MC-2-b depend on the crate. MC-2-c copy single modules with the MIT notice. MC-2-d decide at PH-4, after a read of the crate.

### MC-3: Does the hub have a mesh identity

- What it decides: whether the hub creates a key pair and sends signed adverts.
- Example: with an identity, a MeshCore app user near the hub sees a contact `TrailHub` of type chat node, and can send it a direct message.
- Result: without an identity the hub is seen only through its channel posts. With one, it is in contact lists and can be on maps if the advert has a location.
- Cost: signing code, advert airtime, and a stored private key (PD-5). A direct message to the hub needs an answer path, or the sender's app shows a failed delivery. An advert with a location publishes where the hub is.
- Options: MC-3-a no identity. MC-3-b an identity and adverts with no location, and direct messages ignored. MC-3-c an identity with direct messages shown on a page.

### MC-4: Room server support

- What it decides: whether the hub works with room servers, in which direction, and when.
- Example: an app user two hops away logs in to room `TrailHub` and receives the posts that hotspot phones made that day.
- Result: as a server, the hub's board reaches app users with history and delivery checks. As a client, the hub shows a community room's posts on a page.
- Cost: the largest protocol work in this file (logins, shared secrets, pushes with retries). One send for each post and each client. A correct clock (PD-9). Posts lost at a restart unless the store survives (PD-5).
- Options: MC-4-a none. MC-4-b client of a room server. MC-4-c be a room server. MC-4-d decide after PH-4 and field use.

### MC-5: Flash a stock MeshCore build on the M2 as a hardware check

- What it decides: whether to run stock firmware on the core board once, before or during POC-1b.
- Example: flash `ThinkNode_M2_companion_radio_usb`, watch the OLED pages and the FUNCTION button, see public channel messages arrive in the web app, and measure the current.
- Result: the radio pins, the OLED, the button and the US preset are proven on known-good firmware. POC-1b problems can then be told apart as board faults or hub code faults. The current figure is a baseline for PD-12.
- Cost: small: one flash of the stock build, and one flash of the hub firmware afterward. Stock firmware can transmit (adverts, and messages if someone sends), which touches the owner's rule of no transmit (PH-4). The radio preset must be set to the US values first; the compiled default is European (RT-4).
- Options: MC-5-a yes, before POC-1b rung 3 (radio receive). MC-5-b only if a POC-1b rung is blocked. MC-5-c no.

## Sources

Read on 2026-12-12 and 2026-12-13 (Pacific).

| ID | Source | Read |
|---|---|---|
| S-1 | [meshcore-dev/MeshCore README](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/README.md), commit `0ec9083` | Roles, clients, roadmap |
| S-2 | [variants/thinknode_m2/platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/platformio.ini) | M2 build targets and flags |
| S-3 | [examples/companion_radio](https://github.com/meshcore-dev/MeshCore/tree/0ec9083/examples/companion_radio): `main.cpp` L52, L234-L261; `MyMesh.cpp` L226-L244, L1020-L1036; `MyMesh.h` L57-L62, L87 | Wi-Fi mode, TCP port, sleep block, queue, repeat frequencies |
| S-4 | [docs/faq.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/faq.md) sections 1.2, 3.3, 3.4, 5.2, 5.5, 7.2, 7.6 | Roles, passwords, repeating, update hotspot, Wi-Fi companion |
| S-5 | [src/helpers/ESP32Board.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/ESP32Board.cpp) L18-L40; `platformio.ini` `[esp32_ota]` | Update hotspot and web server |
| S-6 | [examples/simple_room_server](https://github.com/meshcore-dev/MeshCore/tree/0ec9083/examples/simple_room_server): `MyMesh.h` L69-L110; `MyMesh.cpp` L43-L122, L340-L355, L1005-L1050; `main.cpp`. Also `src/helpers/ClientACL.h` L47, `src/helpers/BaseChatMesh.h` L60 | Post store, pushes, login roles, base classes |
| S-7 | [docs/payloads.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/payloads.md) L197-L229 | Text types, anonymous request, room login |
| S-8 | [examples/simple_repeater/main.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/simple_repeater/main.cpp) L203-L208; [docs/cli_commands.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/cli_commands.md) L503-L513 | Power saving |
| S-9 | [license.txt](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/license.txt) | MIT |
| S-10 | [samuk/awesome-meshcore](https://github.com/samuk/awesome-meshcore), commit `61d86a0` | README searched by keyword; the "Custom Firmware" section read |
| S-11 | [xJARiD/MeshCore-EastMesh](https://github.com/xJARiD/MeshCore-EastMesh), commit `6023dce` | README, first sections |
| S-12 | [VBart/MeshCoreTel-firmware](https://github.com/VBart/MeshCoreTel-firmware), commit `9aec474` | README (Russian) |
| S-13 | [dt267/MeshCore-Low-Power-Firmware-For-Heltec-V3-V4](https://github.com/dt267/MeshCore-Low-Power-Firmware-For-Heltec-V3-V4), commit `f218e84` | README in part, `Portal_Guide.md` first 45 lines, the stock firmware power profile file, the file list |
| S-14 | [ALLFATHER-BV/meshcomod](https://github.com/ALLFATHER-BV/meshcomod), commit `f7fd6b4` | README, first sections |
| S-15 | [cm4ker/meshcore-rs](https://github.com/cm4ker/meshcore-rs), commit `2d79a81` | README in part (Russian), the file list. No code read. |
| S-16 | Meshtastic docs source in [meshtastic/meshtastic](https://github.com/meshtastic/meshtastic): `docs/configuration/radio/network.mdx` L18, `docs/configuration/module/store-and-forward-module.mdx`, commit `632d9a9` | Keyword check of the first file, the overview of the second |
| S-17 | [library.json](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/library.json), `build_as_lib.py` | Library form and dependencies |
| S-18 | [docs/companion_protocol.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/companion_protocol.md), [docs/kiss_modem_protocol.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/kiss_modem_protocol.md) | Headings and first sections |
| S-19 | [nitrus21/meshcore-hub](https://github.com/nitrus21/meshcore-hub), commit `3d5cf41` | README (French), keyword check of the English README |
| S-20 | [carsten-walther/MeshCore-BBS](https://github.com/carsten-walther/MeshCore-BBS), commit `6329bb8`; [atomozero/MeshBBS](https://github.com/atomozero/MeshBBS), commit `e25ab67` | README, first sections |
| S-21 | [sudomesh/disaster-radio](https://github.com/sudomesh/disaster-radio), commit `b9ee858` | README, first 25 lines |
| S-22 | [kore-signet/chiyocore](https://github.com/kore-signet/chiyocore), commit `9a69d76` | README. Rust, experimental, no license file found. |
| S-23 | [TheNico14/LoRaMessenger](https://github.com/TheNico14/LoRaMessenger), commit `f569324` | Search summary and repository description only |
| S-24 | [ipnet-mesh/meshcore-hub](https://github.com/ipnet-mesh/meshcore-hub), [Guru-RF/meshcore-hub](https://github.com/Guru-RF/meshcore-hub), commits `9724e24` and `377e16c` | README first lines. Server software, not node firmware; not used. |
| S-25 | [wiki.eastmesh.au node roles](https://wiki.eastmesh.au/meshcore/node-roles/), [build guides](https://wiki.eastmesh.au/build-guides/overview/) | Search summary only |
| S-26 | [hackaday.com MeshCore tag](https://hackaday.com/tag/meshcore) ("FCC ISM Rules May Shatter Lora Mesh Communities") | Search summary only (title) |
| S-27 | Web searches on 2026-12-13 for a MeshCore hotspot or captive portal chat, room server deployment guides, and LoRa hotspot chat projects | Search summary only. No matching MeshCore project in the results. |
