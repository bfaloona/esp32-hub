# RT-13: Starting constraints for the POC

Status: advice written 2026-12-13. No decision is made. PCD-1 to PCD-6 wait for the owner.

Update 2026-12-14, for the owner's statements of 2026-12-13. The text below is not changed. Three points in it are out of date:

- The owner said that "client type" in the direction means a mesh role (companion, repeater, bridge), not the stock C++ code base. A Rust port of MeshCore is thus allowed. The summary line "The current Rust firmware and its parser do not fit the owner's direction and retire" no longer holds for the firmware. The hub's own parser on the device stays on hold.
- The summary line "No project found serves pages for visitors from a hotspot on the same board as a MeshCore client" is out of date. Two forks now come close: `Pietwars/DisAHRsterRadio-MeshCore` and `eastmesh/serenity` (COR-6 in [`RT-15-next-step-sketches.md`](RT-15-next-step-sketches.md)).
- The memory check ran with a flash (BRD-12 in `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`). The owner chose a path that does not start from this file's recommendation: [`docs/lora-hub/lora-hub-tracker.md`](../../docs/lora-hub/lora-hub-tracker.md).

This file uses the owner's direction of 2026-12-13: the hub does not create a new MeshCore client type. It runs an existing client type and adds its features on top. Custom firmware is acceptable. A one-off design ("snowflake") is not, where available software does the job.

IDs in this file: XP-n (existing project), PC-n (constraint), GAP-n (a written gap in the stock code), PCD-n (decision for the owner), PS-n (source). TST-n, PATH-n and "RT-12 S-n" come from [`RT-12-meshcore-path-decision-brief.md`](RT-12-meshcore-path-decision-brief.md) and [`RT-12-meshcore-deployment-models.md`](RT-12-meshcore-deployment-models.md). Upstream is `meshcore-dev/MeshCore` at commit `0ec9083`. Example names (`TrailHub`, `Robin`) are invented.

Nothing in this file was built or run on a board.

## Summary

Recommended: start from the stock MeshCore companion firmware for the M2 (C++, Arduino, PlatformIO), and add the hub as a small layer that talks to the companion through its documented app protocol. Keep that layer in new files, so that the changes to upstream files stay at a few lines. Run the memory build check (TST-3) before any hub code, because it decides if one board is enough. If the M2 has too little memory, move the hub layer to a second board: the protocol and the hub logic stay the same, and the link code between the boards is new. One existing project, TastyPiece (XP-1), already does the two-board form with a captive portal, so read its code before you write the hub layer. No project found serves pages for visitors from a hotspot on the same board as a MeshCore client. The nearest on one board is XP-4, an admin page that upstream did not merge. The current Rust firmware and its parser do not fit the owner's direction and retire. The page designs, the tests and the research stay.

## 1. Existing projects

Searched on 2026-12-13: GitHub repository search (with forks), upstream pull requests and issues, and five web searches. A project that does not use the words "MeshCore", "hotspot", "portal", "captive" or "web" in its name or description can be missing.

### The closest five

| ID | Project | What it is | How it differs from the hub |
|---|---|---|---|
| XP-1 | [TastyPiece](https://github.com/snail3d-lab/tastypiece-source) (MIT, C++, Arduino and PlatformIO, 0 stars, 5 commits, all on 2026-09-24) | Firmware for a second ESP32. It connects to a stock MeshCore or Meshtastic node over Bluetooth, starts its own hotspot with a captive portal, and serves a web page where phones read and send channel messages with no app. It keeps the last 60 messages in memory. (PS-1) | Two boards. A Bluetooth link, so the M2 needs the Bluetooth build. The hotspot has a password. Every phone gets the full client, with node settings and direct messages. No survival pages. Its author states that the MeshCore path works on hardware; no other report was found. Its README also offers the source for a fee, while the public repository holds source files and an MIT license. |
| XP-2 | [nitrus21/meshcore-hub](https://github.com/nitrus21/meshcore-hub) (MIT, C++, 1 star, last push 2026-11-06) | Firmware for a second ESP32 next to a stock companion, over Bluetooth or TCP. A web app with chats, contacts, channels and a map, plus a Telegram bridge. (RT-12 S-19) | Two boards. One owner with a password. Its README marks the TCP link as not tested. |
| XP-3 | [meshcomod](https://github.com/ALLFATHER-BV/meshcomod) (MIT, C++, 107 stars, last push 2026-12-04) | A fork of the stock companion. One image serves USB, Bluetooth and TCP clients at one time, and adds a WebSocket port for browser clients. Its README says: "we sync from upstream and add our addon customizations on top". (PS-2) | It joins a Wi-Fi network; it is not a hotspot. Each client is a full app. No M2 build. It is the closest example of a companion fork that follows upstream. |
| XP-4 | Upstream pull request [#2623](https://github.com/meshcore-dev/MeshCore/pull/2623) (closed, not merged, 2026-06) | Stock code on one board with a setup hotspot and a captive portal, for ESP32-S3 boards. On repeaters and room servers it adds an admin web page with decoded public channel chat, a live packet feed and MQTT. On Wi-Fi companions it adds the setup portal only. 2,914 added lines in 35 files. Its branch is still public (`zfouts/MeshCore`, `feature/wifi-esp32s3`). (PS-3) | An admin page with no login, on a repeater, not a page for visitors on a companion. The hotspot is for Wi-Fi setup; the description does not say if the admin page also serves in hotspot mode. No posting. It shows what upstream did not take: a large web feature in one pull request. |
| XP-5 | [mc-webui](https://github.com/MarekWo/mc-webui) (MIT, Python, 69 stars, last push 2026-12-13) and [RemoteTerm](https://github.com/jkingsman/Remote-Terminal-for-MeshCore) (MIT, Python, 355 stars) | Web clients on a Linux computer or Raspberry Pi. They talk to a stock companion over USB, Bluetooth or TCP with the `meshcore` Python library. (PS-4) | A Linux computer beside the radio, with more power draw than an ESP32 (inference, not measured). One trusted owner: RemoteTerm's README says "Do not put this on an untrusted network". No hotspot or captive portal of their own. |

Also seen, and less close:

| Project | Note |
|---|---|
| EastMesh, MeshCoreTel, MeshCore Low-Power | Forks with a web panel for the admin of a repeater or room server (RT-12 S-11 to S-13). |
| [Meck](https://github.com/pelgraine/Meck) | A companion fork for the T-Deck Pro, with Wi-Fi companion builds and a hotspot for file transfer and updates. (PS-5) |
| [meshcore-tcp-multiplexer](https://github.com/atulrnt/meshcore-tcp-multiplexer), coresplitter (RT-12 S-45) | Programs that let several apps share one companion. They show that the stock protocol expects one app. |
| Upstream pull requests [#1648](https://github.com/meshcore-dev/MeshCore/pull/1648) (Wi-Fi setup portal, open since 2026-02), [#3828](https://github.com/meshcore-dev/MeshCore/pull/3828) (several TCP clients, open), [#3985](https://github.com/meshcore-dev/MeshCore/pull/3985) (WebSocket for browser tools, open) | Small Wi-Fi changes that wait for review. (PS-3) |
| Meshtastic | Its firmware has a web client on ESP32 boards, but its documentation says the hotspot mode is not supported (RT-12 S-16). A forum thread asks for a hub-like page; no finished project was found. (PS-6) |
| disaster-radio | The same idea on its own mesh protocol, not maintained (RT-12 S-21). |

### What to reuse, extend or contribute to

| Item | Use |
|---|---|
| Stock companion firmware for the M2 (upstream, MIT) | Reuse. It is the mesh side of the hub on each option. |
| The companion protocol document and the client libraries: [meshcore_py](https://github.com/meshcore-dev/meshcore_py), [meshcore.js](https://github.com/meshcore-dev/meshcore.js), [meshcore-cli](https://github.com/meshcore-dev/meshcore-cli) (all MIT) | Reuse for setup and tests. Example: set the node name and the radio preset with `meshcore-cli` over USB, with no settings page in the hub. |
| XP-1 TastyPiece | Read first. Its captive portal code and its companion client are the hub's two new parts, already written in the same framework. Reuse code with the MIT notice, or use the whole project if PCD-1 picks two boards. A contribution (survival pages, a visitor mode with no settings) is possible; the project is too young to judge how it takes changes. |
| XP-3 meshcomod | Read as a pattern for a fork that stays close to upstream. |
| XP-4, the branch of pull request #2623 | Read as a second example of a captive portal, written inside the upstream tree. Not opened for this file. |
| Upstream | Contribute small, general changes only. See section 2, "A fork that can merge". |

## 2. Embedded practice that applies

Each part says what is normal, and where a project becomes a snowflake.

### Framework

- Three frameworks are in common use on the ESP32. ESP-IDF is the chip maker's own C framework. Arduino-ESP32 is a C++ layer on top of ESP-IDF, most often built with PlatformIO (a build tool that fetches the compiler and the libraries). Rust with `esp-hal` is a newer path that the chip maker's `esp-rs` group maintains. (PS-7)
- The MeshCore ecosystem lives in Arduino and PlatformIO: upstream, its 97 board variants (RT-12 brief S-36), RadioLib (the radio driver library), and each fork in section 1. Upstream pins the ESP32 platform to version 6.11.0. (PS-8)
- Snowflake line: a different language or framework for the mesh side. The Rust ports are real (the RT-12 files list several), but the ones with dates there are weeks old and none is the code that the rest of the mesh runs.

### Board definitions

- Normal: a board has a variant folder upstream, and each firmware role is a named build target. The M2 has both: `variants/thinknode_m2` with targets for the USB, Bluetooth, Wi-Fi and serial companion. (RT-12 S-2)
- Snowflake line: a private pin map. The hub's Rust pin map came from desk research and has medium and low confidence rows (`POC-1b-m2-pins-and-radio-preset.md`). The upstream variant is the one that M2 owners run.

### Flashing and updates

- Normal: flash over USB with `esptool` or PlatformIO. Upstream builds a "merged" file (boot loader, tables and app in one file, written at address 0) and a plain app file (written at `0x10000`). The FAQ says that both keep the settings, and that the plain file also keeps the Bluetooth pairing data. Users flash release files from the web flasher. Updates over Wi-Fi need a flash layout with two app slots. (PS-9)
- The default layout for a 4 MB module has two app slots of 1.25 MB each. The Arduino core also ships `min_spiffs` (two slots of 1.875 MB, a small file system) and `huge_app` (one slot of 3 MB, no update over Wi-Fi). TastyPiece uses `huge_app`. (PS-10)
- Snowflake line: a hand-made flash layout, or an update method of the hub's own. Not checked: if the companion's stored contacts and settings fit the small file system of `min_spiffs`.

### Published interfaces and internal code

- The companion protocol is the published interface. It is documented, it carries a version number, and three client libraries follow it. (PS-11)
- Inside the firmware, the companion sends and receives protocol frames through a small interface class (`BaseSerialInterface`: enable, write a frame, read a frame). A manager class (`MultiSerialInterface`) holds up to four such interfaces at one time: Bluetooth, USB, Wi-Fi, Ethernet or a serial port. (PS-12)
- This is the seam for the hub. A hub layer that registers as one more interface speaks the published protocol from inside the same image. It needs no call into the mesh classes. Read from the code, not built.
- The two classes are internal code, not a published interface. `BaseSerialInterface` dates from 2025-01 and has 4 commits. `MultiSerialInterface` dates from 2026-07 and has 1. Open pull requests #3717, #3828 and #3214 change this area. The frames that pass through it are the stable part. (PS-12)
- Limits of the seam, from the code: the manager sends each reply to every interface. A "next message" request removes the message from the queue for all readers. A write counts as failed if any one interface fails. So the hub layer must ignore replies it did not ask for, and an app on USB at the same time can take messages the hub layer then never sees. (PS-12)
- The Wi-Fi interface of the stock Wi-Fi companion is a TCP server on port 5000 that carries the full protocol. Its code starts the server and leaves the Wi-Fi setup to the caller, so on a hotspot it would give each phone every command (inference from `SerialWifiInterface.cpp`; not run). The hub build must leave it out. (PS-12)
- Snowflake line: calls into `MyMesh` or `BaseChatMesh` internals, which change with each release (277 commits touched the companion folder in 12 months, RT-12 brief S-37).

### A fork that can merge

- Normal: new work goes in new files. Edits to upstream files stay small. The fork pins an upstream release tag and merges release by release. New build targets carry the feature, and existing targets do not change.
- Upstream's rules for contributions: pull requests go to the `dev` branch, an issue comes first for larger changes, and "No dynamic memory allocation, except during setup/begin functions". Its contribution guide says that changes of about 10 lines merged 64% of the time and changes over 1,000 lines 10%, and that a person must read and understand each line of a change an AI agent wrote. (PS-13)
- What this means: the hub feature as a whole is not a candidate for upstream. XP-4 is the precedent. Small enabling changes can be: for example, a hook that lets a build add one more interface (GAP-4), or a fix found on the way.
- Upstream can also be used as a PlatformIO library with one of its example programs, "to provide your own support files without touching the tree" (a comment in `build_as_lib.py`). A few projects do this. Not tried for the M2 companion; `library.json` still states version 1.10.0. (PS-14)

### Tests on a computer

- Upstream has host tests: two PlatformIO `native` targets with googletest, run in CI with `pio test -e native -e native_kiss_modem`. They cover helpers (packet tables, settings, text), not the companion as a whole. (PS-15)
- Normal for a PlatformIO project: logic in plain C++ files that do not include Arduino headers, tested in a `native` target.
- Snowflake line: a second language for tests, or logic that only runs on the board. Upstream has no simulator and no fuzz target; the hub's Rust simulator has no match there.

### Radio band defaults

- The compiled default is 869.618 MHz, a European setting. A US node must get the US preset (910.525 MHz, bandwidth 62.5 kHz, spreading factor 7, coding rate 5) from a build flag or from an app before it transmits. (PS-8, PS-16)
- Open upstream: issue [#945](https://github.com/meshcore-dev/MeshCore/issues/945) (424 comments) says that FCC rule 47 CFR 15.247(a)(2) asks for a bandwidth of at least 500 kHz, which the US preset does not meet. Others in the thread and in a news article dispute that reading. The FCC has made no public statement, and the preset has not changed. (PS-16) This is not legal advice.
- Normal: use the community preset for the region, unchanged. A node on other settings hears nothing.
- A name search of the companion code found no receive-only build flag. Stock firmware can transmit: a press on the advert page of the OLED sends an advert, a connected app can send, and the mesh code acknowledges a direct message from a known contact by itself (PS-12, RT-12 brief S-33, S-35).

### Licenses

- MeshCore and RadioLib are MIT. The Arduino core for ESP32 is LGPL-2.1, and it links into each Arduino image. ESPAsyncWebServer and AsyncTCP are LGPL-3.0; upstream uses them in the update mode of repeaters and room servers, and the M2 companion targets do not include them. (PS-17, RT-12 brief S-46)
- The Arduino core has its own `WebServer` and `DNSServer` libraries, which TastyPiece uses for its captive portal. They add no new license. (PS-1, PS-17)
- Normal: a public repository with the full build, and a notice file in each release. This is not legal advice.

### Power

- Normal: measure the stock firmware first. The only measured figures found are from a third party on another board: about 113 mA for an idle Bluetooth companion (RT-12 S-13). Elecrow gives 136 mA for the M2 with the screen off (RT-9).
- The stock companion blocks sleep while Wi-Fi is on (RT-12 S-3). The hotspot sets most of the current, so the two one-board options (Rust or a fork) differ little for PR-1 (inference). A second board adds about a third (RT-12 estimate).
- Snowflake line: sleep code of the hub's own inside the mesh loop.

## 3. Starting constraints

| ID | Title | Constraint | Why | Rules in | Rules out |
|---|---|---|---|---|---|
| PC-1 | Stock mesh code | The mesh side is the stock MeshCore companion at a pinned release tag, changed only where the GAP list says so. | The owner's direction, and the stock code is what the mesh runs. | The upstream M2 variant and its build targets. | The hub's own parser, encoder or radio driver; a Rust port as the mesh side. |
| PC-2 | Written gaps | Each change to an upstream file has a GAP row with the missing item, the evidence, the lines changed, and if upstream could take it. | "Unless there is a well documented gap" needs a place where the gap is written. | A short, reviewable difference from upstream. | Edits for style or taste; features with no GAP row. |
| PC-3 | Protocol boundary | The hub layer talks to the companion only in companion protocol frames, as one more in-process interface when it runs on the M2. | The protocol is the published, versioned interface, and the hub logic can then move to a second board with new link code only. | Tests with recorded frames; a later move between one and two boards. | Calls into `MyMesh` or `BaseChatMesh`. |
| PC-4 | New files, new targets | Hub code lives in new files in its own folder and in new build targets, and existing targets build as before. | Merges of upstream releases stay cheap. | One merge for each release that the hub takes. | Changes spread through upstream files. |
| PC-5 | Upstream's build | The build uses Arduino and PlatformIO at upstream's pinned versions, with the libraries upstream already links plus the Arduino core's own web server and DNS server. | One toolchain and no new license. | `pio run` and `pio test` as the two commands. | ESP-IDF-only code, Rust in the firmware image, a new web server library. |
| PC-6 | Memory first | TST-3 runs before any hub code, and the hub build has Bluetooth off and a flash layout that the Arduino core ships. | The Bluetooth companion fills 93% of the app slot, and the free RAM with Wi-Fi on is not known (RT-12 brief). | A go or no-go for one board after a build of about 30 minutes (the RT-12 estimate). | A hand-made flash layout; work on pages before the figures exist. |
| PC-7 | Closed protocol, open pages | Phones reach only a fixed list of pages (read public messages, status and survival pages, later post), never companion frames, and the hub build has no TCP frame server and no private key export. | The hotspot is open, and the protocol has commands for settings, a factory reset and key export. | Server-made pages with no login; setup by the owner over USB. | The stock Wi-Fi interface (port 5000) in the hub build; a WebSocket bridge; settings or direct messages on a page. |
| PC-8 | Region preset, no intended transmit | The hub target sets upstream's preset for the board's region as build flags, and no hub code sends until the owner lifts the rule of no transmit. | A node on other settings hears nothing, the compiled default is European, and stock code has no receive-only mode. | The US preset in the hub target. Known leftover transmit paths: the OLED advert page, an app on USB, and acknowledgements to known contacts. | A release file flashed as it is; radio settings of the hub's own; a post form before the rule is lifted. |
| PC-9 | Host tests | Hub logic is plain C++ with host tests in a `native` target, and the test data is synthetic. | It is upstream's own test pattern, and PD-6 asks for synthetic data. | Page output checked on a Mac with no board. | Logic that needs the board to test; live packets in the repository. |
| PC-10 | One proof first | The first proof is a phone on the M2's hotspot that reads public messages the stock mesh code heard, before posting, the OLED menu or the display board. | It is the smallest result that shows the approach works on this board. | A short list of steps with a stop rule. | Work on CF-4 to CF-7 before that proof. |

PC-7 names two build settings. The hub target starts from the USB companion target, which has no `ENABLE_WIFI_INTERFACE`. Key export and import are on by default in upstream's base flags (`ENABLE_PRIVATE_KEY_EXPORT`, `ENABLE_PRIVATE_KEY_IMPORT`), with the comment "comment these out for more secure firmware"; the hub target turns them off. Not built.

### The GAP list at the start

Each row is a gap between the stock M2 USB companion and the hub. Line counts are not estimated here.

| ID | Gap | Evidence | Can upstream take it? |
|---|---|---|---|
| GAP-1 | No companion target starts a hotspot. The Wi-Fi companion joins a network, and its TCP server must not run on an open hotspot (PC-7). | `main.cpp` calls `WiFi.begin`; the only `softAP` call is in the update mode (RT-12 S-3, S-5). | No, as the hub needs it. The hotspot start goes in the hub's folder. |
| GAP-2 | No DNS server, no captive portal, no pages for visitors. | A search for `DNSServer` and `captive` found nothing (RT-12). XP-4 was not merged. | Not likely. It stays in the hub's folder. |
| GAP-3 | No message history for many readers. The queue holds 256 messages in RAM and each read removes one. | `MyMesh.cpp`, "next message" handling (PS-12). | No. The hub layer keeps its own store. |
| GAP-4 | No way to add an in-process interface without an edit to `main.cpp`. The stock code also blocks sleep only inside its own Wi-Fi setup. | `main.cpp` adds each interface by name (PS-12). | Possible as a small hook. Ask in an issue first. |

The order of work that follows from PC-6 and PC-10:

1. Run TST-3. Build the M2 Wi-Fi companion target and read the RAM and flash figures. That target is a size check only; the hub does not use it.
2. Build the stock USB companion target with the US preset as build flags, and flash it. This is TST-1 with a local build in place of the release file, so the board never starts on the European default. Watch the public channel and read the current. Do not press the button on the advert page.
3. Add GAP-1 and one fixed page. Read the free heap with a phone connected.
4. Add the hub layer as an interface (GAP-4), with its store and the messages page.

Stop rule: if step 1 or step 3 shows that memory does not fit, move the hub layer to a second board (PCD-1) and keep the M2 on an unchanged stock build.

## 4. What this means for the existing repo

| Part | Size | Action | Note |
|---|---|---|---|
| `firmware` (Rust, `esp-hal`) | 242 lines | Retire | It has not run on the M2. Keep it in git history. |
| `hub-logic` parser (`meshcore.rs`) and the fuzz target | 571 and 52 lines | Retire | The stock code parses. PC-1 rules the parser out. |
| `hub-logic` pages, store, text filter, events | About 1,475 lines outside tests | Port to C++ | The design, the page text and the test cases carry over. The code is written again. See PCD-3. |
| `hub-logic` board model | Part of the row above | Keep as a document | Its current estimates feed RT-9. Measured figures replace them. |
| `hub-sim` | 510 lines | Keep, frozen, until the C++ pages exist | It is the reference for how the pages look. Then retire, or keep by PCD-3. |
| Tests | 89 cases | Port the page, store and filter cases | The parser cases retire with the parser. |
| CI, `justfile`, scripts | 324 lines | Replace the commands, keep the shape | `pio run` for the hub target and `pio test -e native`. The Rust jobs stay while Rust code stays. |
| Research files and `docs/` | | Keep | After the decision, update `docs/lora-hub/two-board-hub/two-board-hub-architecture.md`, `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md` (the PH-1 rungs) and `research/topics.md` (RT-4, RT-10, RT-12 rows). |
| The POC-1b goal prompt (outside git) | | Rewrite | Its fixed decision "bare-metal Rust with esp-hal" no longer holds. |

The loss is real: the simulator-first way of work ends unless PCD-3 keeps it. The line count lost is small (the repository is one day old).

## 5. Open decisions for the owner

### PCD-1: One board or two for the POC

- What it decides: where the hub layer runs.
- Example: a phone joins the hotspot and opens the messages page. On one board, the M2 serves it. On two boards, a second ESP32 serves it and asks the M2 for messages over a link.
- Result: the phone sees the same page on each option.
- Cost: one board needs a fork (GAP-1 to GAP-4) and must fit in memory, which is not checked. Two boards need a second board, more current (about a third more by the RT-12 estimate) and link code, but the M2 runs an unchanged stock build and XP-1 exists. A Linux computer with XP-5 needs no new firmware and the most power, and its web clients are made for one trusted owner.
- Options: PCD-1-a one board, with two boards as the fallback if TST-3 fails. PCD-1-b two boards from the start. PCD-1-c a Linux computer beside a stock M2.
- Recommendation: PCD-1-a. It matches the owner's picture, and PC-3 keeps PCD-1-b open at low cost.

### PCD-2: Where the firmware code lives

- What it decides: how the hub's code relates to the upstream repository.
- Example: upstream releases companion 1.20. The hub takes it.
- Result: with a fork, one merge. With upstream as a library, a version number changes and the hub's own copy of `main.cpp` is compared by hand.
- Cost: a GitHub fork of a public repository is public from the first push and shows in upstream's fork list. The library form is not tried for the M2 companion and can be out of date (PS-14).
- Options: PCD-2-a a fork of upstream with a hub branch and a hub folder; this repository keeps the research and the docs. PCD-2-b this repository becomes a PlatformIO project that uses upstream as a library at a pinned tag. PCD-2-c a local clone only, pushed as a fork when the first proof works.
- Recommendation: PCD-2-c now, then PCD-2-a. A fork is the normal route to upstream pull requests.

### PCD-3: What happens to the pages and the simulator

- What it decides: the language of the hub layer, and how the owner sees a page before it runs on the board.
- Example: the messages page gets a new line for the hop count.
- Result: with a C++ port, a host test writes the page to an HTML file and the owner opens it in a browser. With a Rust library linked into the C++ image, the simulator shows it as today.
- Cost: the port writes about 1,475 lines again and ends the live simulator. The linked Rust library keeps the simulator but adds a second toolchain to an Arduino build; it is not a common setup and it is not verified here.
- Options: PCD-3-a port to plain C++, with page snapshots from host tests. PCD-3-b link `hub-logic` as a Rust static library. PCD-3-c port to C++, and keep `hub-sim` as a design tool that is not part of the firmware.
- Recommendation: PCD-3-a. It is the one option with no snowflake part. PCD-3-c is the fallback if the snapshots are not enough for visual work.

### PCD-4: The OLED and the FUNCTION button

- What it decides: if the stock companion's screen pages stay, or the decided RT-10 menu replaces them.
- Example: the owner wants the hotspot off. The stock pages include an advert page and a shutdown page, and a Bluetooth on and off page in Bluetooth builds only. No page switches Wi-Fi (PS-12).
- Result: with the stock pages, the hotspot switch is one new page (a new GAP row). With the RT-10 menu, the hub replaces the stock screen code.
- Cost: the stock pages reopen the RT-10 decision. A press on the advert page transmits, which PC-8 lists as a known leftover path; to remove that page is one more GAP row. The RT-10 menu is a larger change to upstream files and makes each merge harder.
- Options: PCD-4-a stock pages as they are for the POC. PCD-4-b stock pages plus one hotspot page. PCD-4-c the RT-10 menu.
- Recommendation: PCD-4-a for the POC, then PCD-4-b.

### PCD-5: The hub's identity on the mesh

- What it decides: what the hub does with the key pair that each stock companion creates.
- Example: an app user sees a contact `TrailHub` after the hub sends an advert, and sends it a direct message. The stock code answers "delivered" by itself (RT-12 brief, SCN-2).
- Result: with no advert, the hub is in no contact list and people see only its posts. With adverts, people can message a hub where nobody reads direct messages, or every phone reads them.
- Cost: no advert costs nothing. Adverts cost airtime and create the direct message problem. The private key is in the board's flash on each option; an export must never go into git.
- Options: PCD-5-a no adverts in the POC, and no direct messages on any page. PCD-5-b adverts with no location, direct messages not shown. PCD-5-c adverts, and direct messages on a page.
- Recommendation: PCD-5-a. This replaces MC-3, because "no identity" is not possible on stock code.

### PCD-6: Posting and the US preset

- What it decides: when the hub transmits, and on which settings.
- Example: a phone posts `water at the north gate` as `Robin`. The hub sends it on 910.525 MHz at 62.5 kHz bandwidth.
- Result: the mesh sees `TrailHub: Robin: water at the north gate` (CF-3). Posts from strangers go out under the owner's node.
- Cost: issue #945 on the 500 kHz rule is open (section 2). A hub on a 500 kHz setting of its own reaches no node on the community preset. A rate limit (PD-11) is new hub code. On stock code an app sets the clock; with no app, the clock restarts at a fixed date after each power cut (RT-12 brief, SCN-3), so the hub needs a time source before it posts. TastyPiece takes the time from a phone's browser (PS-1), which an open hotspot cannot trust without a check.
- Options: PCD-6-a the POC reads only; decide posting after the first proof, with a new look at #945. PCD-6-b posting in the POC on upstream's preset. PCD-6-c no posting until upstream settles #945.
- Recommendation: PCD-6-a. It is the standing rule of no transmit, and it costs nothing now.

## Not verified

- No build and no flash. TST-3 was not run. The fit of the companion, a hotspot and pages in the M2's RAM is not known.
- The interface seam in section 2 was read in the code at `0ec9083`. No hub interface was written or run.
- TastyPiece was not built or run. Only its README, one architecture document, the build file, the license and part of `main.cpp` were read.
- The library form of upstream (PS-14) was not built.
- The `min_spiffs` layout was not checked against the companion's stored data.
- Meck, mc-webui, RemoteTerm and meshcomod: READMEs only.
- Pull request #2623: the description only. Its branch was not opened, and it is not known if its admin page serves in hotspot mode.
- The build settings in PC-7 (no Wi-Fi interface, key export off) were read in the build files and not built.
- The news article on the FCC rule was read in part (the first two thirds). The rule text itself was not read on the eCFR site; the quote comes from issue #945.
- The MeshCore Discord was not read.
- The M2 board's own FCC approval for LoRa was not checked.

## Sources

Read on 2026-12-13 (Pacific).

| ID | Source | Read |
|---|---|---|
| PS-1 | [snail3d-lab/tastypiece-source](https://github.com/snail3d-lab/tastypiece-source), commit `bebc9d8` | README, `docs/ARCHITECTURE.md`, `platformio.ini`, `LICENSE` first lines, the include and hotspot lines of `src/main.cpp`, the file list, the commit list. A second address in its build file gave "not found". |
| PS-2 | [ALLFATHER-BV/meshcomod](https://github.com/ALLFATHER-BV/meshcomod) | README, first 90 lines; repository facts from the GitHub API |
| PS-3 | Upstream pull requests [#2623](https://github.com/meshcore-dev/MeshCore/pull/2623), [#1648](https://github.com/meshcore-dev/MeshCore/pull/1648), [#3828](https://github.com/meshcore-dev/MeshCore/pull/3828), [#3985](https://github.com/meshcore-dev/MeshCore/pull/3985) | State, size and dates from the GitHub API; the full description and the branch name of #2623. Found by a search of pull requests for hotspot, access point, captive, web and WebSocket terms. |
| PS-4 | [MarekWo/mc-webui](https://github.com/MarekWo/mc-webui), [jkingsman/Remote-Terminal-for-MeshCore](https://github.com/jkingsman/Remote-Terminal-for-MeshCore) | README, first 90 lines of each; repository facts from the GitHub API |
| PS-5 | [pelgraine/Meck](https://github.com/pelgraine/Meck) | README contents list; a search summary of its wiki |
| PS-6 | [Meshtastic forum: "Web Server for devices without the app"](https://meshtastic.discourse.group/t/web-server-for-devices-without-the-app/427) | Search summary only |
| PS-7 | [ESP-IDF](https://github.com/espressif/esp-idf), [arduino-esp32](https://github.com/espressif/arduino-esp32), [esp-rs/esp-hal](https://github.com/esp-rs/esp-hal) | Repository facts and license fields from the GitHub API. The description of each framework is general knowledge, not read from these pages today. |
| PS-8 | [platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/platformio.ini) L16-L70 | Framework, pinned platform, default frequency, the update mode libraries |
| PS-9 | [docs/faq.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/faq.md) L592-L613, L736-L765; [merge-bin.py](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/merge-bin.py); [RELEASE.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/RELEASE.md) | Flash commands, merged and plain files, release tags |
| PS-10 | Arduino core 2.0.17 partition tables: [default.csv](https://github.com/espressif/arduino-esp32/blob/2.0.17/tools/partitions/default.csv), [min_spiffs.csv](https://github.com/espressif/arduino-esp32/blob/2.0.17/tools/partitions/min_spiffs.csv), [huge_app.csv](https://github.com/espressif/arduino-esp32/blob/2.0.17/tools/partitions/huge_app.csv) | The three files. The core version behind platform 6.11.0 is not confirmed (as RT-12 brief S-40). |
| PS-11 | [docs/companion_protocol.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/companion_protocol.md) (1,014 lines) | Presence and length; command numbers read in `MyMesh.cpp` |
| PS-12 | [BaseSerialInterface.h](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/BaseSerialInterface.h), [MultiSerialInterface.h](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/MultiSerialInterface.h), [main.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/main.cpp) L205-L330, [MyMesh.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/MyMesh.cpp) L225-L260, L1406-L1414, L1519-L1527, [UITask.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/ui/companion-new/UITask.cpp) L125-L145, L486-L500, L711-L740 | Code, from a clone at `0ec9083`. Also [SerialWifiInterface.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/wifi/SerialWifiInterface.cpp) L1-L60, the key export flags in [platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/platformio.ini) L32-L33, the commit lists of the two interface files and the state of pull requests #3717 and #3214 from the GitHub API. |
| PS-13 | [CONTRIBUTING.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/CONTRIBUTING.md), [README.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/README.md) L90-L98 | Whole file; the contribution section |
| PS-14 | [build_as_lib.py](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/build_as_lib.py), [library.json](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/library.json); a GitHub code search for `EXCLUDE_FROM_EXAMPLE` | Both files. The search shows a few projects with their own pre-build scripts; none was opened. |
| PS-15 | [platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/platformio.ini) L163-L193, the [test](https://github.com/meshcore-dev/MeshCore/tree/0ec9083/test) folder, [run-unit-tests.yml](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/.github/workflows/run-unit-tests.yml) | Targets, the file list, the workflow |
| PS-16 | Upstream issues [#945](https://github.com/meshcore-dev/MeshCore/issues/945) and [#4053](https://github.com/meshcore-dev/MeshCore/issues/4053); [docs/faq.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/faq.md) L188-L196; [Hackaday, 2026-09-17](https://hackaday.com/2026/09/17/fcc-ism-rules-may-shatter-lora-mesh-communities/); [47 CFR 15.247](https://www.ecfr.gov/current/title-47/part-15/section-15.247) | Issue state and first text; the FAQ lines; the article in part; the rule page was not opened |
| PS-17 | GitHub API license field for `espressif/arduino-esp32`, `ESP32Async/ESPAsyncWebServer`, `ESP32Async/AsyncTCP`, `jgromes/RadioLib`; the M2 companion targets in [variants/thinknode_m2/platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/platformio.ini) | API field only; the target library lists |
