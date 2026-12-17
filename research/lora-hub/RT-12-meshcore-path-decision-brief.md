# RT-12: MeshCore path decision brief (MC-1)

Status: research done 2026-12-13. The owner gave the MC-1 direction after this research: see the update below.

Update 2026-12-14, for the owner's statements of 2026-12-13. The text below is not changed. The owner gave the MC-1 direction: no new MeshCore client type, where "client type" means a mesh role (companion, repeater, bridge) and not the stock C++ code base. The owner then chose a path: [`docs/lora-hub/lora-hub-m2-path.md`](../../docs/lora-hub/lora-hub-m2-path.md). Its last step runs the Rust radio and Wi-Fi drivers on the M2, so those rungs are no longer on hold. That step uses a port's protocol crate (MC-2-b), and the hub's own parser on the device stays on hold. TST-3 ran on 2026-12-13. TST-6 is the path's first step, and TST-4 is a start condition of its last step.

This file supports decision MC-1 in [`RT-12-meshcore-deployment-models.md`](RT-12-meshcore-deployment-models.md). It uses the path names from that file: PATH-A (keep the Rust client), PATH-B (stock firmware on the M2 and a second board, variant B-1), PATH-C (fork: C-1 upstream C++, C-2 a Rust port).

IDs in this file: SCN-n (scenario), TST-n (test), FLIP-n (condition that changes the recommendation), S-n (source, from S-31). "RT-12 S-n" is a source from the RT-12 file. Example names (`TrailHub`, `Robin`) are invented.

What "estimate" means here: our arithmetic or a size comparison, not a measurement. Nothing in this file was run on a board.

## Answer first

Recommended: PATH-A at level A-1 (send channel text), plus two cheap steps that keep the other paths open (TST-1 and the "narrow mesh boundary" step in section 3).

The facts that decide it:

| Fact | Detail |
|---|---|
| The scope needs two protocol items, and both exist | Receive is built and fuzzed (364 lines of parser code). The send encoder exists too (about 40 lines), but only the simulator and the tests can call it today. PATH-B and PATH-C buy direct messages, contacts and rooms, which CF-1 to CF-7 do not ask for. |
| The part of upstream that PATH-A follows changes slowly | The two format documents had 1 commit in the last 3 months, and the core mesh code (`src/Mesh.cpp`) had 1. The full upstream repository, which a C-1 fork must merge, had 418 commits in the same 3 months. |
| The hotspot pages are new work on each path | The captive portal and the pages are written new on every path. What differs is the driver risk under them: PATH-B takes the LoRa radio off unproven Rust drivers, and C-1 takes both the radio and the Wi-Fi off them (upstream's update mode already runs a hotspot and a web server). PATH-A and C-2 carry both. |

Two corrections to how the choice looks in RT-12:

- The code that PATH-C would discard is small. The repository is one day old (first commit 2026-12-12), with about 3,300 lines of Rust. The loss under C-1 is the simulator-first way of work, not the line count.
- The largest risk in PATH-A is not the protocol. It is the Rust radio and Wi-Fi drivers on the M2, which have not run on the board. TST-1 and TST-2 test that risk for a small cost.

## The three paths in one picture

```mermaid
flowchart TB
    subgraph C["PATH-C: one board, fork"]
        c1["M2<br/>fork of a MeshCore firmware<br/>C-1: C++, C-2: Rust port<br/>hotspot and pages added"]
    end
    subgraph B["PATH-B (B-1): two boards"]
        b1["M2<br/>stock MeshCore companion (C++)"]
        b2["Second ESP32<br/>hub firmware (Rust)<br/>hotspot and pages"]
        b1 -- "serial link,<br/>companion protocol" --- b2
    end
    subgraph A["PATH-A: one board, Rust"]
        a1["M2<br/>hub firmware (Rust)<br/>own MeshCore parser<br/>hotspot and pages"]
    end
```

## 1. Scenarios

Each row says what happens, what a person sees, and the work it costs. "App user" means a person with the MeshCore phone app and their own radio.

### SCN-1: A phone on the hotspot posts to the public channel

| Path | What happens | What people see | Work |
|---|---|---|---|
| PATH-A | The hub builds the packet and sends it. | App users see sender `TrailHub`, text `Robin: water at the north gate`. | The planned PH-4 work. See "New code" in section 2. |
| PATH-B | The second board sends one "send channel text" command with `Robin: water at the north gate`. The stock companion puts its node name in front (CF-3 research). | The same. | The companion protocol client must exist first. |
| PATH-C | The fork calls the companion's send function. | The same. | The page and the form are new code in the fork. |

On each path the text limit is 160 bytes with both names, and the protocol has no delivery report for a channel message. One detail for PATH-A: a stock companion can send inside a region scope (2 code bytes worked out from a scope key, S-38). A repeater owner can limit or refuse packets with no scope (`flood.max.unscoped`, `region denyf *`, S-39). The hub's posts have no scope unless the hub adds that code (about 20 lines; the hub already has the HMAC code).

### SCN-2: A neighbor with the app sends a direct message to the hub

| Path | What happens | What the neighbor sees | Work and risk |
|---|---|---|---|
| PATH-A at A-1 | Not possible. The hub sends no advert, so it is in no contact list. | Posts from `TrailHub` in the channel, and no contact to message. | None. |
| PATH-A at A-2 | The hub is a contact. A direct message arrives, and the hub has no code to read it. | A failed delivery after the app's retries (RT-12, MC-3). | Direct message support is new code: shared secrets, acknowledgements, paths. |
| PATH-B, PATH-C | The stock mesh code decrypts the message and sends the acknowledgement itself; that code does not wait for an app (S-33). The sender must be in the companion's contact list. How that list fills with no app was not traced. | "Delivered". | The message is then in a queue. A page that shows it shows it to every phone on the open hotspot. With no such page, the sender sees "delivered" and nobody reads it. |

This scenario is the main gain of PATH-B and PATH-C, and it comes with a design problem that no path solves: the hub is one identity that many strangers share.

### SCN-3: Power cut and reboot

| Path | What is lost | What comes back | Note |
|---|---|---|---|
| PATH-A | The stored messages (PD-5 is open). | The hotspot and the pages. Posting works at once. | The hub has no clock (PD-9). Receivers do not check the time in a channel message: upstream calls the timestamp "mostly an extra blob to help make packet_hash unique" (S-32). So a hub with no clock can post. Inference from that comment and from the duplicate table (`wasSeen`, S-32): the same text with the same timestamp is one packet to a repeater, so each post needs a new timestamp value. |
| PATH-B | The companion's message queue (memory only: 16 entries in the serial build, RT-12). The stored messages on the second board. | The identity, contacts and channels (flash). | The M2 clock restarts at a fixed seed (1 Mar 2026) or at the newest contact time (S-34). A contact that has a newer advert from the hub drops the next ones as a replay (S-33) until the clock is ahead again. The phone app normally sets the clock. Here the second board must, and it has no clock either. Two boards must also find each other again. |
| PATH-C | As PATH-B, on one board. | As PATH-B. | The same clock problem. The C-2 base has its own time sync, which trusts a server and a key of its author (RT-12 S-15). |

An identity makes the clock (PD-9) and the surviving store (PD-5) matter. At A-1 neither blocks.

### SCN-4: The owner wants the hub to repeat for other nodes (PD-12)

| Path | What it takes |
|---|---|
| PATH-A | New Rust code for forwarding, plus an identity (a repeater puts part of its key in each path). For size: upstream's repeater is 1,519 lines on top of 740 and 389 lines of shared mesh code; the Rust port has 3,474 and 1,229 lines for the same parts (S-36, RT-12 S-15). |
| PATH-B | The stock companion has a "client repeat" setting, but the code accepts it on 433.000, 869.495 and 918.000 MHz only (S-35). The US preset is 910.525 MHz. The other way is the stock repeater image on the M2, which does not read channels, so the hub's message page stops. In practice: a third board. |
| PATH-C, C-1 | The frequency list in S-35 is a build flag (`ALLOWED_REPEAT_FREQ_RANGE`), so a fork can turn on client repeat for the US preset with a flag. Full repeater features stay in a separate image. |
| PATH-C, C-2 | The port has the repeater and a room on one radio, as a separate image from the companion (RT-12 S-15). One image with a companion and a repeater is not there. |

No path gives "client and repeater in one image" today, except C-1 with the client repeat flag.

### SCN-5: The M2 dies and another board takes its place

| Path | What changes |
|---|---|
| PATH-A | A new pin map, and a display driver if the screen differs. The board needs Wi-Fi, so an ESP32 family chip. `hub-logic` does not change. |
| PATH-B | The radio board can be any of upstream's 97 board variants, with or without Wi-Fi (S-36). Flash the stock build and connect the serial link. This is the easiest swap of the three. |
| PATH-C, C-1 | Any of upstream's ESP32 variants (43 variant files name the ESP32, S-36). The fork's pages come along. |
| PATH-C, C-2 | One of the port's 8 board folders, or a new board file (the T3-S3 folder is 762 lines, RT-12 S-15). |

### SCN-6: Upstream changes the protocol

A real case: firmware 1.14 (2026-03) added path hashes of 2 and 3 bytes. Upstream's FAQ says that older repeaters "silently drop" such packets (S-39).

| Path | What the hub depends on | Change rate | What a change costs |
|---|---|---|---|
| PATH-A | The packet format and two payload types (group text, advert). | Document commits: `packet_format.md` 3 in 12 months, 0 in the last 6; `payloads.md` 12 in 12 months, 1 in the last 3. Documents can lag the code, so also the code: `src/Mesh.cpp` 8 in 12 months, 1 in the last 3 (S-37). | Read the change, edit the parser, add a test packet. A change the hub misses shows as messages that stop arriving. |
| PATH-B | The companion protocol between the boards. | The protocol version code went from 8 to 14 between releases 1.12 (2026-01) and 1.18 (2026-10) (S-37). The client asks for the version at connect. | Flash a new stock binary on the M2. Update the client only if a command the hub uses changes. |
| PATH-C, C-1 | All of upstream. | 1,851 commits in 12 months, 418 in the last 3; 277 of the 12-month commits touch the companion folder (S-37). 10 companion releases from 2026-01-29 to 2026-12-03. | A merge for each release that the hub takes. |
| PATH-C, C-2 | A port by one main author, and through it upstream. | 321 commits since 2026-10-23, and 29 dev releases in the changelog (RT-12 S-15). | A merge for each release, of code that changes fast. |

Upstream's roadmap lists a V2 packet protocol (RT-12). When it lands, PATH-A has the most work and PATH-B the least.

## 2. What each path costs

### Code that exists (tree at `f31bc9c` plus uncommitted changes, counted 2026-12-13)

| Part | Lines | PATH-A | PATH-B | C-1 | C-2 |
|---|---|---|---|---|---|
| `hub-logic` pages, store, board model, events, hub type, text filter | 1,956 with `tests/router.rs` (1,475 outside tests) | Keep | Keep | Rewrite in C++ | Keep |
| `hub-logic` MeshCore parser (`meshcore.rs`) | 571 (364 outside its test module) | Keep | Keep for the simulator only | Drop | Drop, or keep for the simulator |
| `hub-sim` (simulator and its tests) | 510 | Keep | Keep. The fake traffic needs a second form: companion frames. | Drop | Keep |
| Fuzz target | 52 | Keep | Keep | Drop | Point it at the port's parser |
| `firmware` (main and build script) | 242 | Keep | Keep, on the second board | Drop | Replace with a board folder in the port |
| Tests | 89 test cases (`cargo test -- --list`) | Keep | Keep | Drop | Keep all but the parser tests |
| CI, `justfile`, scripts | 324 | Keep | Keep, plus a check of the stock binary version | Replace with a PlatformIO build | Keep, changed |

RT-12 gives 2,346 lines for `hub-logic` and 532 for the parser. Both files grew after that count.

### New code to write (all sizes are estimates by comparison)

| Path | New code | Compared with |
|---|---|---|
| PATH-A, A-1 | Open the send encoder to the firmware. Add the radio transmit call, send pacing (wait for a quiet channel, limit airtime), the post form, the rate limit, and name cleaning. Estimate: 300 to 500 lines with tests. | The encoder is 40 lines today. Upstream's send pacing is in `Dispatcher.cpp`, 389 lines, of which the hub needs a part (S-36). |
| PATH-A, A-2 | An identity, Ed25519 signing, the advert, key storage. Estimate: 400 to 600 lines plus a signing crate. | The Rust port: `identity.rs` 249 lines, `advert.rs` 130 (RT-12 S-15). |
| PATH-A, A-3 | Room support. Estimate: 1,000 lines or more, after A-2. | Upstream room server 1,092 lines; the port's `room.rs` 481 lines plus shared login code, with 32 test functions (S-36, RT-12 S-15). |
| PATH-B | A companion protocol client in `no_std` Rust (about 8 of the commands), a serial task, a third firmware target, and a local build of the stock firmware. Estimate: 500 to 800 lines with tests. | The closest project's client: 2,119 lines of C++ for the full command set, plus 909 lines of tests (RT-12 S-19). The JavaScript client: 2,410 lines (S-44). A Rust client crate exists (`meshcore-rs` on crates.io, MIT), but it is built on Tokio, so it fits the Mac simulator and not the firmware (S-45, README only). |
| PATH-C, C-1 | The hotspot, a DNS server, the pages, the store and the board model in C++, and a new test setup. Estimate: 1,500 to 2,500 lines. | The 1,475 lines of `hub-logic` to write again. The closest project's web server file: 1,102 lines (RT-12 S-19). |
| PATH-C, C-2 | An M2 board folder, an SH1106 screen driver (a search of the port found none; the same search finds its SSD1306 code in 4 files), the hotspot glue for `hub-logic`, and a review that turns off the port's own extensions. Estimate: 800 to 1,200 lines, plus the review. | The port's T3-S3 board folder: 762 lines (RT-12 S-15). |

Under each path the hotspot, the captive portal and the TCP server on the M2 are still to write. On PATH-A and C-2 that code is Rust on `esp-radio`. The port runs `esp-hal` 1.2.2 with `esp-radio` 1.0.0-beta.1 (its lock file, RT-12 S-15), which is the hub's `esp-hal` version. This also answers an open item in `research/topics.md`: one working version pair exists.

### Hardware and power

| Path | Hardware added | Power |
|---|---|---|
| PATH-A | None. | Estimate from the datasheet figures in `crates/hub-logic/src/board.rs`: processor 32.9 mA, hotspot 55.1 mA, LoRa receive 4.6 mA, about 93 mA in core mode. Elecrow's own figure for the board is 136 mA with the screen off (RT-9). Not measured. |
| PATH-B | One ESP32 board, 4 wires (2 data, power, ground), and room in the enclosure. | Estimate: the second chip with the hotspot draws about 88 mA, and the M2 without Wi-Fi about 37.5 mA, about 125 mA in total. That is about a third more current than PATH-A, so about a quarter less run time on the same pack. Not measured. |
| PATH-C | None. | One chip with the hotspot on: about the same as PATH-A (inference). Upstream blocks sleep while Wi-Fi is on (RT-12 S-3). |

The only measured figures found are from a third party, on a Heltec V3 with firmware 1.13: a stock Bluetooth companion idles at about 113 mA, and a stock repeater with power saving idles at about 10.5 mA (RT-12 S-13). The second figure shows what upstream's sleep code can reach with Wi-Fi off. It matters for standby and for the low-load shutoff question in RT-9.

### Memory fit on the M2 for C-1

| Item | Figure | Source |
|---|---|---|
| App slot in the default table for a 4 MB module | 1,310,720 bytes (`0x140000`). The M2 board file sets no other table. | S-40 |
| M2 companion, Bluetooth build, release 1.19.0 | 1,223,552 bytes: 93 % of the slot | S-31 |
| M2 companion, USB build | 620,512 bytes: 47 % | S-31 |
| M2 repeater (has Wi-Fi and the update web server) | 1,106,832 bytes: 84 % | S-31 |
| M2 room server | 1,100,592 bytes: 84 % | S-31 |
| Companion with a hotspot, a web server and pages | Estimate: 1.0 to 1.2 MB. It fits the default slot with little room, and not together with Bluetooth. A table with one large app slot solves flash, and gives up the two-slot update. | Inference from the rows above |
| RAM, M2 | No figure found. The release assets state no RAM use, and upstream's CI build check does not build an M2 target (S-47). The M2 builds do not use the module's PSRAM (POC-1b PROB-6). | RT-12 S-2, S-47 |
| RAM, nearest build in CI | Heltec V3 (the same ESP32-S3 chip, the same 350 contacts and 256 message queue): the Bluetooth companion uses 195,164 bytes of static RAM, 59.6 % of the 327,680 bytes that the build tool counts. The repeater uses 63,104 bytes (19.3 %) and the room server 66,808 (20.4 %). | S-47 |
| RAM, what it means for C-1 | The companion's fixed tables take about 130 KB more than a repeater. About 130 KB is then left for the heap, and the Wi-Fi driver, the web server and the pages must share it (inference; the Wi-Fi driver's own need was not checked). Smaller contact and queue tables are build flags. | Inference from the row above |

Upstream publishes only the USB and Bluetooth companion builds (S-31, `build.sh`). The Wi-Fi and serial builds named in RT-12 exist as build targets, not as release files.

For contrast on PATH-A: the hub firmware has a 73,744 byte heap today. The Rust port's ESP32-S3 companion uses that heap plus a second one of 150 KB (RT-12 S-15).

### Licenses

| Path | Obligation |
|---|---|
| PATH-A | None new. The hub's parser is written from the format documents. Copied code from a port keeps its MIT notice (RT-4). |
| PATH-B | The stock binary is MIT (RT-12 S-9). The hub repository does not need to hold it. If a release ships the binary, the MIT notice goes with it. A build from source also links the libraries in the C-1 row. |
| PATH-C, C-1 | MIT for MeshCore and RadioLib. LGPL for three parts that link into the image: the Arduino core for ESP32 (LGPL-2.1), ESPAsyncWebServer and AsyncTCP (both LGPL-3.0) (S-46). The LGPL asks that a person who gets the binary can rebuild it with a changed library. A public repository with the full build meets that in practice, but each release needs the notices. Three libraries show no license through the GitHub API (Adafruit SH110X, Adafruit GFX, the Crypto library); read their files before a release. This is not legal advice. |
| PATH-C, C-2 | MIT with the port's notice (RT-12 S-15). The port vendors changed copies of other crates (`curve25519-dalek`, `trouble-host`); their licenses were not read. |

### Maintenance and trust

| Path | Load |
|---|---|
| PATH-A | The hub owns a small protocol surface and must watch two documents. |
| PATH-B | Two firmware images and their version match. The stock side gets fixes for free. |
| PATH-C, C-1 | Merges from a project with about 250 contributors and 963 open issues (S-37). The hub's web server breaks upstream's rule of no dynamic memory after setup (RT-12), so the fork does not go back upstream. |
| PATH-C, C-2 | The port has features that upstream does not: firmware that updates itself over LoRa and Wi-Fi (off by default), and a time sync that trusts a server and a public key of the author (RT-12 S-15). A fork must review these and turn them off. Its README and changelog are in Russian. 3 stars, 5 open issues. |

Rust ports are a fast-moving field. A search on 2026-12-13 found three more that are under two months old: FerrixCore, oxymesh (a ThinkNode M5 build with companion, repeater and room server) and ember-meshcore (a protocol crate with test vectors made from the C++ code) (S-45, READMEs only). The port in RT-12 S-15 is itself seven weeks old, and mcrs (RT-4) had a push on 2026-12-10. The best base for C-2 or for MC-2 can be a different project in two months. This is a reason not to pick one now.

## 3. Reversibility

| From | To | Cost of the move |
|---|---|---|
| PATH-A | PATH-B | Medium. Write the protocol client and add the board. The pages do not change. Nothing is thrown away. |
| PATH-A | C-2 | Medium. Swap the 364-line parser for the port's crate and add a board folder. |
| PATH-A | C-1 | Large. The same rewrite as a C-1 start today, plus the A-1 code. |
| PATH-B | PATH-A | Small, if the parser stays in CI. Remove the second board. |
| PATH-B | C-1 | Large, as from PATH-A. The M2 already runs the stock code. |
| C-2 | PATH-A | Medium. `hub-logic` is still there; the parser comes back. |
| C-1 | Any Rust path | Large. The pages live in C++, and the Rust code has not followed them. |

What locks in:

| Choice | Why it is hard to undo |
|---|---|
| The C-1 rewrite | The pages, the store and the tests move to C++. The simulator ends. |
| A mesh identity (MC-3) | Other people's apps store the hub's public key as a contact. A new key is a new contact. Stock firmware can export and import the private key (build flags on by default, S-36), so the key can move between paths if the hub code can load it. |
| Answering direct messages | Once senders see "delivered", people expect an answer. |
| The PATH-B enclosure and power design | A second board changes PH-5, PH-7 and PH-8. |

Cheap steps that keep the options open:

- Keep the mesh boundary narrow. Today `Hub::on_packet` takes raw bytes and calls the parser. If the store takes "message heard" and "node heard" values instead, the source can be the hub's parser (PATH-A), a companion frame (PATH-B) or a port's crate (C-2), and the pages and the simulator do not change. This is a small refactor in `hub-logic`, and PH-4 needs a matching "post" call anyway.
- Run TST-1. It proves the board and gives a current baseline that each path can use.
- Do not create an identity until MC-3 is decided.

## 4. Tests that can settle the choice

Transmit risk refers to the owner's rule of no transmit before PH-4.

| ID | Test | Cost | Result that points to a path | Risk |
|---|---|---|---|---|
| TST-1 | Flash the stock USB companion on the M2 (this is MC-5). Set the US preset. Watch the public channel in the web app for a day. Read the current. | About 1 hour of hands-on time, and a day of waiting. | Messages arrive: the board, the antenna and the preset are good, and a later Rust radio fault is a code fault. No messages: no path can receive here, so check the location before any more work. The current figure sets a baseline for PATH-B and C-1. | Transmit: the release binary starts on 869.618 MHz, which is outside the US band, and the frequency is a build flag (S-36). The companion sends no advert at boot (no boot advert code in the companion folder, S-35), but a press on the advert page of the OLED sends one, and the app can send. Set the preset first and do not press the button on that page. The stock firmware writes a key pair to flash: erase the flash before the hub firmware returns. License: none. |
| TST-2 | POC-1b rung 3: receive on the M2 with the hub firmware. Already planned. | Planned work. | Works: PATH-A's largest risk is gone. Blocked for more than a few sessions after TST-1 passed: FLIP-2. | None. Receive only. |
| TST-3 | Build the M2 Wi-Fi companion target with PlatformIO and read the RAM and flash lines in the build output. Then flash it and read the free heap with Wi-Fi on. | About 30 minutes for the build. PlatformIO is on this Mac. The build runs upstream's build scripts. | Static RAM near the Heltec figure (195 KB, S-47) and a free heap of some tens of KB with Wi-Fi on: C-1 fits only with smaller contact and queue tables. A free heap near zero: FLIP-5. | The build step: none. The flash step: transmit as TST-1. |
| TST-4 | Add the port's protocol crate to a scratch project and feed it the hub's test packets on the Mac. | About 1 hour. | It reads the same packets, and its API can give "message heard" values: MC-2-b and C-2 are real options. | License: MIT, nothing ships. |
| TST-5 | Build the stock serial companion with the pins set to two free header pins (`SERIAL_TX` and `SERIAL_RX` are build flags, S-35; POC-1b lists GPIO 2, 8, 18 to 20 and 38 to 41 as free). Talk to it from the Mac with a USB serial adapter. | About 2 hours and an adapter. | Frames arrive: the B-1 link is proven with no new firmware. RT-12 left open if GPIO43 and GPIO44 reach the header; with other pins that question does not matter. | Transmit as TST-1. |
| TST-6 | Connect the Mac simulator to a stock M2 over USB, through the Rust client crate (S-45). | About half a day. | Real mesh messages show in the simulator's pages. This is a development tool on any path, and it is the first half of the PATH-B client. | Transmit as TST-1. The crate is MIT and stays out of the firmware. |

TST-1 and TST-3 are the cheapest pair. Together they answer "is the board good" and "does C-1 fit" in about 2 hours of work.

## 5. Fit with the hub's goals

Goals come from the repository. The weight column is inferred, not stated by the owner.

| Goal | Source | PATH-A | PATH-B | C-1 | C-2 | Weight (inferred) |
|---|---|---|---|---|---|---|
| CF-1 receive and store public messages | `topics.md` | Built in the simulator | Stock code, proven on the air | Stock code, proven | Port code, tested by its author with a v1.18 companion | High |
| CF-2 hotspot and landing page, no app | `topics.md` | To build (Rust) | To build (Rust, second board) | To build (C++) | To build (Rust) | High |
| CF-3 read and post as `HubName: TypedName: text` | `topics.md`, CF-3 file | Read built; post is A-1 | Post comes with the stock send | Post comes with the stock send | Post comes with the port | High |
| CF-4 survival pages | `topics.md` | Built, placeholder text | Kept | Rewrite | Kept | High |
| CF-5 status page | `topics.md` | Built | Kept. Battery and nodes come over the link. | Rewrite | Kept | Medium |
| CF-6 small-screen status and the OLED menu | `topics.md`, RT-10 | As decided | Conflict: the M2's OLED and button belong to the stock pages (RT-12) | Change the stock OLED pages | The port has its own OLED pages to change | Medium |
| CF-7 wake the display board | `topics.md` | Planned | Possible from the second board | New code | Planned | Medium |
| Phones need no app | CF-2 | Yes | Yes | Yes | Yes | High |
| Low power: several days in core mode | PR-1 | Baseline | About a third more current (estimate) | As PATH-A | As PATH-A | High |
| Simplicity: fewer parts, less firmware | PR-6 | One board, one image | Two boards, two images | One board, one image | One board, one image | High |
| Simulator first: the simulator and the firmware run the same logic | `architecture.md` | Yes | Yes | No | Yes | High |
| Public repository practice: no real node names or keys in tracked files | PD-6 | No change | The stock board holds a private key; keep exports out of git | Same as PATH-B | Same as PATH-B | Medium |
| Client only for now, repeater later | RT-4, PD-12 | Open, large work | Poor on the US preset | Client repeat by a flag | Repeater in a separate image | Low for now |

## 6. Recommendation

PATH-A at A-1, with TST-1 before POC-1b rung 3 and the narrow mesh boundary in the PH-4 work. Decide MC-2 (own code or a crate) at PH-4, not now.

Reason: PATH-A gives the full scope CF-1 to CF-7 with one board, one image and the simulator, and it depends on the slowest-moving part of upstream. The other paths add features that the scope does not ask for, and each has a cost against a stated goal: PR-1 and PR-6 for PATH-B, the simulator for C-1, and trust in a young code base for C-2. A move from PATH-A to PATH-B or C-2 later throws nothing away.

| ID | The recommendation flips when | To |
|---|---|---|
| FLIP-1 | Direct messages, contacts or room login for app users become a core feature. The scope in `topics.md` would need a new CF row first. | PATH-B for the fastest result, or C-2 if one board matters more. |
| FLIP-2 | TST-1 passes, and the Rust radio or the Rust hotspot still does not work on the M2 after a fair try. | PATH-B if only the radio fails. C-1 if the hotspot fails too. |
| FLIP-3 | A Rust port shows a long run on a live network and supports the M2's screen, and the owner wants an identity (MC-3). | C-2, or MC-2-b (the port's crate inside PATH-A). |
| FLIP-4 | The owner decides that the hub must also repeat on the US preset, in one image, soon. | C-1 with the client repeat flag. |
| FLIP-5 | TST-3 shows that the C++ companion with a hotspot does not fit in RAM. | Removes C-1. |

### If you choose PATH-A, the next three steps are

1. Run TST-1 (the same step as MC-5), then erase the flash.
2. Run POC-1b as planned. At rung 3, a receive fault after TST-1 passed is a code fault.
3. In the PH-4 design, change `hub-logic` so that the store takes "message heard" values, and add the send path with pacing, the rate limit (PD-11) and a unique timestamp rule.

### If you choose PATH-B, the next three steps are

1. Run TST-5 to prove the serial link on free header pins.
2. Pick the second board, and reopen RT-1, RT-10 and the RT-9 power budget with the estimate of about 125 mA.
3. Write the companion client in `hub-logic` against recorded frames, so that the simulator covers it. TST-6 gives the frames.

### If you choose PATH-C with C-1, the next three steps are

1. Run TST-3 for the RAM figure.
2. Fork upstream, add an M2 target with the US preset and a partition table with one large app slot, and serve one page from a hotspot.
3. Decide what replaces the simulator and the fuzz target (upstream has host tests with googletest, S-36), and read the three library license files.

### If you choose PATH-C with C-2, the next three steps are

1. Run TST-4, and read the port's update and time sync code (RT-12 S-15) to list what to turn off.
2. Compare the port with the other Rust ports in S-45 on one point: which has run longest on a live network.
3. Write the M2 board folder with an SH1106 driver, and put `hub-logic` behind the port's companion.

## Not covered

- The official phone app is closed source. How it shows the time of a channel message, and what it shows when a hub name matches no contact, was not checked.
- The MeshCore Discord was not read (as in RT-12).
- No code was compiled or flashed for this file. TST-3 was not run, because the build runs upstream scripts and gives static RAM only. The RAM figures come from upstream's CI log for another board.
- The second-board current under PATH-B and the stock companion's sleep behavior on the ESP32 were not traced in the code.
- The other Rust ports in S-45 were found by search. Only their READMEs were read.

## Sources

Read on 2026-12-13 (Pacific). Upstream is `meshcore-dev/MeshCore` at commit `0ec9083`, which was still the head of `main` on that day.

Rows S-34, S-35 and S-38 cite other lines of the companion files in RT-12 S-3. Row S-39 cites other lines of the two documents in RT-12 S-4 and RT-12 S-8. They have their own rows here because the line ranges differ.

| ID | Source | Read |
|---|---|---|
| RT-12 S-2 | [variants/thinknode_m2/platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/platformio.ini) | Read again: build flags for each M2 target |
| RT-12 S-3 | [examples/companion_radio](https://github.com/meshcore-dev/MeshCore/tree/0ec9083/examples/companion_radio) | As in RT-12 |
| RT-12 S-9 | [license.txt](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/license.txt) | As in RT-12 |
| RT-12 S-13 | [dt267/MeshCore-Low-Power-Firmware-For-Heltec-V3-V4](https://github.com/dt267/MeshCore-Low-Power-Firmware-For-Heltec-V3-V4), commit `f218e84` | The stock firmware power profile file, read again |
| RT-12 S-15 | [cm4ker/meshcore-rs](https://github.com/cm4ker/meshcore-rs), commit `2d79a81`, full clone: `crates/meshcore/src` (file list and line counts; `lib.rs`, `repeater/room.rs` first 40 lines), `crates/meshcore/tests`, `firmware/common/Cargo.toml`, `firmware/models/t3s3` (file list, lock file, heap lines), `LICENSE`, README lines on roles, commit history ; `crates/meshcore/src/timesync.rs` L1-L25 and L62, `crates/meshcore/src/repeater/autoupdate.rs` L1-L13 | RT-12 read the README and the file list. Here: code in part. Not built, not run. |
| RT-12 S-19 | [nitrus21/meshcore-hub](https://github.com/nitrus21/meshcore-hub), commit `3d5cf41`: line counts of `src/protocol`, `src/core`, `src/web`, `test/test_protocol`; `platformio.ini`; `partitions`; `README.en.md` L117 | RT-12 read the README. Here: file list, build file, README line. The client code itself was not read line by line. |
| S-31 | [Release companion-v1.19.0](https://github.com/meshcore-dev/MeshCore/releases/tag/companion-v1.19.0), and the repeater and room server releases of the same version, through the GitHub API; [build.sh](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/build.sh) L217-L233 | Asset names and sizes for the M2; which companion targets a release builds |
| S-32 | [src/helpers/BaseChatMesh.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/BaseChatMesh.cpp) L420-L442, L530-L554 | Channel text receive (no time check) and send. Also the duplicate table, [SimpleMeshTables.h](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/SimpleMeshTables.h) L34-L52 (names only; the hash input was not read) |
| S-33 | Same file, L123-L140 (advert replay check), L239-L260 (direct message receive and acknowledgement) | Code |
| S-34 | [src/helpers/ESP32Board.h](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/ESP32Board.h) L212-L255; `BaseChatMesh.cpp` L61-L71; [MyMesh.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/MyMesh.cpp) L1280-L1287 | Clock seed, clock from contacts, set-time command |
| S-35 | [examples/companion_radio/main.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/main.cpp) L84-L89, L309-L315 (serial pins); `MyMesh.cpp` L1017-L1037 (client repeat frequencies); [UITask.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/ui/companion-new/UITask.cpp) L720-L733 (advert on a button press); a search of the companion folder for `ENABLE_ADVERT_ON_BOOT` (no match; the repeater, room server and terminal chat have it) | Code |
| S-36 | [platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/platformio.ini) (default frequency, key export flags, library list, host test targets); line counts of `examples/simple_repeater/MyMesh.cpp`, `src/Mesh.cpp`, `src/Dispatcher.cpp`, `examples/simple_room_server/MyMesh.cpp`; a count of the `variants` folder | File and counts, from a clone at `0ec9083` |
| S-37 | GitHub API for `meshcore-dev/MeshCore`: commit counts by path and date, the release list, `FIRMWARE_VER_CODE` in `examples/companion_radio/MyMesh.h` at each companion release tag, repository statistics | API results |
| S-38 | [src/helpers/TransportKeyStore.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/TransportKeyStore.cpp) L4-L18; `MyMesh.cpp` L478-L512, L955-L963 | Scope codes; the default scope is empty unless a build sets one |
| S-39 | [docs/cli_commands.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/cli_commands.md) L746-L756, L818-L839; [docs/faq.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/faq.md) L310 | Limits on packets with no scope; path hash sizes |
| S-40 | [boards/ESP32-S3-WROOM-1-N4.json](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/boards/ESP32-S3-WROOM-1-N4.json); [default.csv](https://github.com/espressif/arduino-esp32/blob/2.0.17/tools/partitions/default.csv) in the Arduino core, tag 2.0.17 | The board file names no partition table. The exact core version of PlatformIO platform 6.11.0 was not confirmed. |
| S-44 | [meshcore-dev/meshcore.js](https://github.com/meshcore-dev/meshcore.js), commit `af77cb0`: `src/connection/connection.js` | Line count |
| S-45 | crates.io search for "meshcore" and GitHub repository search (Rust), 2026-12-13: [andrewdavidmackenzie/meshcore-rs](https://github.com/andrewdavidmackenzie/meshcore-rs) `ef55714`, [navmad/FerrixCore](https://github.com/navmad/FerrixCore) `032bbfa`, [tduh42/oxymesh](https://github.com/tduh42/oxymesh) `c19a7e0`, [embermesh-rs/ember-meshcore](https://github.com/embermesh-rs/ember-meshcore) `98f171f`, [ogarcia/coresplitter](https://github.com/ogarcia/coresplitter) `17b084f` (GPL-3.0, a proxy for many companion clients; not used) | README first 45 lines of each. Search summary only for the rest of the results. |
| S-47 | Upstream CI, workflow "PR Build Check", [run 49004089507](https://github.com/meshcore-dev/MeshCore/actions/runs/49004089507) on branch `dev`, 2026-12-12: the `RAM:` and `Flash:` lines of each build | Log read through `gh run view --log`. 19 targets, none for the M2. The release build logs were not read. |
| S-46 | GitHub API license field for RadioLib, RTClib, CayenneLPP, ESPAsyncWebServer, AsyncTCP, arduino-esp32, base64_arduino, NonBlockingRTTTL, Melopero RV-3028, Adafruit SH110x, Adafruit GFX, rweather/arduinolibs | API field only. No license file was opened. |
