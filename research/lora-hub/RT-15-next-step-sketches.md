# RT-15: Next-step sketches for each open effort

Date: 2026-12-13 (Pacific). Sketches, not decisions.

Update 2026-12-14, for the owner's statements of 2026-12-13. The owner answered ND-1: "client type" means a mesh role (companion, repeater, bridge), not the stock C++ code base **[O]**. EFF-2 and EFF-4 are thus open, and EFF-1 stays on hold. The owner then chose a path **[O]**: SH-6 (the simulator takes live packets from the stock node), then EFF-3 (two existing forks on the M2), then EFF-4 (a Rust MeshCore port on the M2), then EFF-2 (the repo's Rust hub on the M2). The plan for that path is [`docs/lora-hub/lora-hub-tracker.md`](../../docs/lora-hub/lora-hub-tracker.md). EFF-5, EFF-7, EFF-8 and the steps of EFF-6 after SH-6 are not on the path. The sketches below are not changed, so each line "Against the direction" still gives both readings of ND-1.

Each sketch is a short plan that a session can start from: a stopping point, the first steps, and the proof of each step. Nothing here was built, flashed or run. One board is in hand, the ThinkNode M2 **[O]**, so the efforts take turns on it.

How each claim is marked: a repo fact has a path. A fact from a source has a REF-n row in section 9. **[O]** is the owner's statement. **[I]** is an inference of this file. "Estimate" marks each size.

Short names: "RT-13" is `research/lora-hub/RT-13-poc-starting-constraints.md`, "the brief" is `research/lora-hub/RT-12-meshcore-path-decision-brief.md`, "RT-12" is `research/lora-hub/RT-12-meshcore-deployment-models.md`, "RT-14" is `research/lora-hub/RT-14-cortex-m-core-and-rust.md`, "the pins file" is `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`, and "the scope analysis" is `docs/lora-hub/two-board-hub/two-board-hub-scope-analysis.md`. Upstream is `meshcore-dev/MeshCore` at commit `0ec9083`.

IDs in this file: EFF-n (effort), SH-n (shared step), IMG-n (an image on the board), RES-n (a research item of this file), REF-n (source), COR-n (a correction to the record), CHG-n (a change to offer to another project), OWN-n (a decision for the owner).

## 1. Summary

- Eight efforts become six sketches. EFF-2 is a branch of EFF-1, and EFF-7 is a branch of EFF-5. Five more options are placed or dropped (section 3).
- New on 2026-12-13: two forks serve a chat page from the companion's own image, and each has an M2 target (COR-6). EFF-3 is now two flashes away from an answer to "does available software do the job".
- The first PCD-1 input is in: stock MeshCore leaves about 130 kB of heap on the M2 with Wi-Fi joined and one app (BRD-12).
- The Rust client crate for the companion protocol exists, for a computer only (COR-4). EFF-6 reuses it, and its first proof needs no flash: the image on the board serves it over TCP.
- `cm4ker/meshcore-rs`, the base of C-2, was archived on 2026-12-08. The nearest Rust port to the M2 is `tduh42/oxymesh`, which runs on the ThinkNode M5.
- The repo's `firmware/` does not start on the board until SH-8 moves it to the esp-hal 1.3.0 version set. Wi-Fi for that set is a release candidate, `esp-radio` 1.0.0-rc.0.
- These shared steps need no flash: SH-1 (save the image, for each effort), SH-2 (the long heap reading, for EFF-5) and SH-6 (the simulator fed by the stock node, for EFF-6 and EFF-1).
- This file picks no effort. The owner picked a path after it was written: see the update at the top.

## 2. Current state

The board work of 2026-12-13 is in the pins file, rows BRD-1 to BRD-15. `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md` (NS-15, NS-16) and the "Not verified" section of RT-13 are older than that work.

| Done | Result |
|---|---|
| Chip and memory | ESP32-S3 revision v0.2, 4 MB flash, 8 MB PSRAM present (BRD-1, BRD-3). |
| Pins | Radio, screen bus, buttons and battery pin checked (BRD-4 to BRD-8). The upstream variant `variants/thinknode_m2` runs as it is. |
| Factory firmware | Meshtastic 2.6.5. A full flash backup exists as a record outside git **[O]**. The restore is not proven. |
| Memory check (TST-3), with a flash | Stock target `ThinkNode_M2_companion_radio_wifi`: static RAM 170,024 bytes, flash 80.0% of the app slot (record outside git). Free heap with Wi-Fi joined and one phone app on TCP port 5000: 131.6 to 136.8 kB, lowest 123.5 kB (BRD-12). |
| Receive | Works on the US preset (BRD-15). |
| Transmit | Not observed (BRD-14). The owner lifted the rule of no transmit for testing on 2026-12-13 **[O]**. |
| Rust on the board | A test program on esp-hal 1.3.0 runs. Two images on esp-hal 1.2.3 do not start (BRD-11). `firmware/Cargo.toml` pins `~1.2.2`. |
| Board state | IMG-1: the stock Wi-Fi companion with a heap print added, joined to a Wi-Fi network, antenna attached, no battery, USB power **[O]**. |
| Mac tools | PlatformIO, the `esp` Rust toolchain, `espflash`, `just`, `cargo-nextest` **[O]**. |
| Repo | Branch `poc/core-esp-hal`. The firmware's radio, web server, screen and battery functions are stubs (`firmware/src/bin/main.rs:90-110`). |

Corrections to the record, from code read for this file (REF-1):

| ID | Record | Correction |
|---|---|---|
| COR-1 | BRD-14: the companion build "sends one advert at start". | The flag `ENABLE_ADVERT_ON_BOOT` is set, but no file in `examples/companion_radio` reads it. The companion sends nothing at start, as the brief's source S-35 says. An observed transmit needs a deliberate send (SH-3). |
| COR-2 | Wi-Fi details are compiled into the image. | True for IMG-1. Stock code reads stored settings first, and the companion console has `set wifi.ssid` and `set wifi.pwd` since version 1.18. A clean build needs no Wi-Fi details. Not run. |
| COR-3 | BRD-11: images on esp-hal 1.2.3 do not start. | Only 1.2.3 was tested, and four crates changed together. "A port on 1.2.2 or 1.1.2 does not start" is an inference. |
| COR-4 | The brief's test TST-6 names a Rust client crate from 45 lines of its README. | Confirmed in its code: `meshcore-rs` 0.2.0 is a client for the companion protocol over USB serial, TCP and Bluetooth, built on Tokio (REF-2). |
| COR-5 | Several phone apps on the stock Wi-Fi companion. | The stock TCP server holds one client. A new client disconnects the one before it (REF-1). |
| COR-6 | RT-13, summary: no project found serves pages for visitors from a hotspot on the same board as a MeshCore client. | Two forks now come close (REF-5). `Pietwars/DisAHRsterRadio-MeshCore` serves a page on an open network of the node's own, for at most 4 phones. `eastmesh/serenity` serves a chat page behind a web password. Each has an M2 target that its authors did not run. Neither has a read-only visitor page or survival pages. |

Still open on the board: a current reading in each state, a long heap reading, an observed transmit, the LED pin, and each battery check (no cell is attached).

## 3. The efforts after the merges

| ID | Effort | Image | First proof |
|---|---|---|---|
| EFF-1, with EFF-2 as a branch | The Rust hub POC on the M2: own parts (EFF-1) or existing crates (EFF-2) | IMG-4 | The repo's firmware prints its page lines on the board (SH-8) |
| EFF-3 | A stock target or an existing fork for several readers | IMG-1, IMG-2 | A fork's M2 target serves its page to a phone |
| EFF-4 | A Rust MeshCore port on the M2, then a contribution | IMG-5 | The port's start-up line on the M2 |
| EFF-5, with EFF-7 as a branch | A fork of the stock companion with the hub layer in the image: C++ (EFF-5) or `hub-logic` as a library (EFF-7) | IMG-3 | A fixed page from the M2's own hotspot, with a heap reading |
| EFF-6 | An unchanged stock node, and the Rust hub layer on the Mac | IMG-1 | SH-6 |
| EFF-8 | A small change for upstream | IMG-2 | The M2 targets build with the change |

The merges:

| IDs | What they share | Where they divide |
|---|---|---|
| EFF-1, EFF-2 | IMG-4 and SH-8. Also the radio, Wi-Fi and network crates: `firmware/src/bin/main.rs:90-108` already names `lora-phy`, `esp-radio` and `embassy-net` for EFF-1. | After the first proof. EFF-2 replaces the parser, the HTTP loop and the DHCP and DNS code. |
| EFF-5, EFF-7 | IMG-3, the hub target, the hotspot, the fixed page and the hub interface (steps 1 to 4) | Step 5: the language of the store and the pages |
| EFF-6, DSN-4, TST-6 | IMG-1 and one link to the node. TST-6 is SH-6. | EFF-6 step 5 runs an existing web program in place of the simulator. |
| EFF-3, EFF-8 (the M2 build for a fork) | One image and one proof: the fork's M2 target on the board | EFF-3 step 7: the report or pull request |
| EFF-1, B-3 (its receive half) | The hub's own parser on live packets behind stock radio code | B-3 needs a flash of `ThinkNode_M2_kiss_modem`. SH-6 gets the same packets from IMG-1: the companion pushes each raw packet to its client (REF-1). |

Placed or dropped:

| Option | Where it goes |
|---|---|
| B-3, the stock KISS modem | Not sketched. Its receive half is SH-6. Its transmit half comes after EFF-1's stopping point. |
| A-2 and A-3, an identity or rooms in the Rust hub | Not sketched. They come after EFF-1's stopping point and after posting (PH-4). Under EFF-4 the port brings them. |
| W-2, a Rust image that calls the C++ mesh code | Dropped: RT-14 section 4 found no example, and both languages want the main loop. |
| DSN-4, a computer with an existing web client | Merged into EFF-6 as step 5, with the Mac as the computer. |
| The factory Meshtastic firmware | Not an effort. It is IMG-0, for SH-9. Its documents say the hotspot mode is not supported (RT-13 section 1). |

Needs hardware that is not in hand:

| Work | What is missing |
|---|---|
| Display board work (PH-2) | A display board for development **[O]** |
| XP-1 and XP-2 as they are, and a visitor mode for either; CivicMesh and open-lantern as they are (REF-5) | A second ESP32, or a small Linux computer |
| The second chip of EFF-6; TST-5 | A second ESP32; a USB serial adapter |
| An nRF52 core (RT-14) | An nRF52 board |
| Battery checks (PROB-3, PROB-5); SH-4 | A cell; a USB power meter (not known) |

Closest new projects from RES-5, with how each differs from the hub (REF-5):

| Project | What it is | Differences |
|---|---|---|
| `rekab/CivicMesh` (Python, Apache-2.0, last commit 2026-06-21) | A walk-up captive portal on a Raspberry Pi beside a stock companion on USB: public channels, posting with limits, reference files | Two boards and about 2.1 W by its README. A visitor page with no login, which the hub also wants. Not Rust. |
| `eastmesh/serenity` (C++, MIT, 22 commits since 2026-12-08) | A companion fork with a chat page in the image, for 47 boards | One board, with an M2 target. A web password and a full client, not a visitor page. Not tested on hardware by its authors. |
| `Pietwars/DisAHRsterRadio-MeshCore` (C++, MIT) | A MeshCore 1.18 fork with an open network and a page with chat, reports and maps | One board, open to 4 phones, anyone can send. An M2 target in its device file; its README lists 868 MHz boards only. |
| `nfurfaro/open-lantern` (Rust, 19 commits since 2026-12-08) | A check-in board with no JavaScript on a Pi or laptop beside a stock node | Two boards. A notice board, not a channel reader. A Rust host program that speaks to a stock companion. |
| `meshkeep/meshkeep-proxy` (Rust, AGPL-3.0) | A proxy that holds one companion and serves several apps and a web page | A computer on a network, with a password. Its license differs from this MIT repo. |

## 4. Shared steps

The images:

| ID | Image | Source |
|---|---|---|
| IMG-0 | Factory Meshtastic 2.6.5 | The backup file, a record outside git |
| IMG-1 | Stock MeshCore Wi-Fi companion with a heap print, US preset, Wi-Fi details compiled in | On the board now |
| IMG-2 | Another stock target from the SH-5 clone, or an existing fork's target | SH-5, or the fork's repository |
| IMG-3 | The hub fork: the stock companion with a hub layer | EFF-5 |
| IMG-4 | The repo's `firmware/` on the esp-hal 1.3.0 version set | SH-8 |
| IMG-5 | A Rust port's firmware with an M2 board file | EFF-4 |

What an image change costs:

- One flash over USB. The owner presses the power button after a replug (BRD-13).
- Between two MeshCore targets, upstream's FAQ says a flash keeps the settings (RT-13, "Flashing and updates"). The contacts, the channels and the node's key pair stay.
- A Rust image or IMG-0 in place of a MeshCore image: treat the settings and the node's key pair as lost **[I]**. A new key pair is a new node to each app that knew the old one.
- IMG-1 holds the Wi-Fi details in the image. A rebuild needs them again, from a record outside git, unless SH-5 moves them to stored settings (COR-2).
- SH-1 removes most of this cost: one file brings back an image with its settings.

| ID | Step | Serves | Image on the board | Proof | Who |
|---|---|---|---|---|---|
| SH-1 | Save the image on the board with its settings: read the full 4 MB flash to a file outside git. The file holds a private key and the Wi-Fi details. Repeat before each change away from an image worth keeping. | Each effort that leaves an image | IMG-1 first | The file has 4,194,304 bytes. The method is proven when a saved IMG-1 is written back and the node joins Wi-Fi with the same name. | Claude with the board |
| SH-2 | The long heap reading: 30 minutes or more of real use with contacts and message history (the pins file, "Tests to run later on the board"). | EFF-5, PCD-1 | IMG-1 | A serial log with the free heap, the lowest value and the largest free block every 5 seconds. | Claude with the board; the owner uses the app |
| SH-3 | The observed transmit. The owner sends an advert or a test message from the app on the M2, with the second radio near it. Then the other direction. | EFF-3, EFF-5, EFF-6, EFF-8; later EFF-1 and EFF-4; BRD-14 and the open half of PROB-2 | IMG-1 | The second radio's app shows the M2's advert or message. | The owner by hand |
| SH-4 | A current reading of the stock image in each state: Wi-Fi joined with a client, Wi-Fi off, screen on and off. It needs a USB power meter. No file says that one is in hand. | ARD-1, PCD-1, each effort's baseline (the current half of TST-1) | IMG-1, then the USB companion (IMG-2) | A figure in mA for each state, in the pins file. | The owner by hand |
| SH-5 | A clean upstream clone at a pinned commit, outside this repo, with the US preset as build flags and no Wi-Fi details in the build (COR-2). | EFF-3, EFF-5, EFF-6, EFF-8 | None (a desk step) | `pio run -e ThinkNode_M2_companion_radio_usb` ends with its RAM and flash lines, and `git diff` shows the flags only. | Claude at the desk |
| SH-6 | TST-6: the Mac simulator takes live traffic from the stock M2 through the client crate (REF-2). First form: the node's raw packet push goes to `Hub::on_packet` with no change to `hub-logic`. | EFF-6 (its first proof); EFF-1 (the hub's parser on live packets, with no Rust radio driver); EFF-5 (frames for host tests, kept outside git by PD-6) | IMG-1 over TCP, or the USB companion (IMG-2) | A public channel message from the air shows on the simulator's `/messages` page. | Claude with the board |
| SH-7 | The narrow mesh boundary in `hub-logic`: the store takes "message heard" and "node heard" values, not the parser's types (the brief, section 3). Today `Store::add_message` takes the parser's `GroupText` (`crates/hub-logic/src/store.rs:42`). | EFF-2, EFF-6, EFF-7 | None (a desk step) | `just ci` passes with a test that stores a message from a value with no packet bytes. | Claude at the desk |
| SH-8 | Move `firmware/` to the version set that runs on the board: esp-hal 1.3.0, esp-println 0.19.0, esp-backtrace 0.21.0, esp-bootloader-esp-idf 0.7.0 (BRD-11). The firmware also needs esp-rtos 0.5.0 and esp-alloc 0.12.0, which the board test did not use (REF-6). Another session can own `firmware/`: get the owner's go first **[O]**. | EFF-1, EFF-2 | IMG-4 | `just ci` passes. Then the serial log shows the five `page ... -> 200` lines of `firmware/src/bin/main.rs:61-69`. | Claude at the desk, then with the board |
| SH-9 | Restore the factory backup. | No effort. It proves the backup file. | IMG-0 | The Meshtastic start-up log of BRD-9 appears again. | Claude with the board |

## 5. Sketches

Each size is an estimate. "Desk" means no board is needed.

### EFF-1 with EFF-2: the Rust hub POC on the M2

The repo's `firmware/` with `hub-logic` on the M2. EFF-1 keeps the hub's own parser and its own glue code (PATH-A, PH-1, TST-2). EFF-2 is the same image with existing crates in place of own parts (MC-2, TST-4, Q5 in the pins file).

Stopping point: a phone on the M2's own hotspot opens `/messages` and reads a public channel message that the M2's radio heard. The effort can rest there: the brief names the Rust radio and Wi-Fi drivers as PATH-A's largest risk, and both have then run on the board. The screen, the battery and `/debug` are later rungs of PH-1.

Steps:

1. SH-6, before the board changes image. Image: IMG-1. Proof: the hub's parser reads live packets on the Mac. Size: hours, in EFF-6. A later receive fault is then a driver fault.
2. SH-8. Image: IMG-4. Size: hours.
3. Radio receive: fill `radio_receive` (`firmware/src/bin/main.rs:94`) with an SX1262 task on `lora-phy` from git, at the revision and with the settings in the pins file (Q3, Q5). Image: IMG-4. Proof: `[store ] kept message from` on the serial port after the second radio sends. Size: days.
4. Hotspot: fill `serve_web` with `esp-radio` 1.0.0-rc.0 in access point mode, `embassy-net` 0.9.1 and a DHCP server. Image: IMG-4. Proof: a phone joins and opens `/` at the hub's address, and the log prints the free heap. Size: days.
5. Captive portal: answer DNS requests. Image: IMG-4. Proof: the phone opens the landing page by itself. Then the stopping point. Size: a day.

EFF-2 divides from EFF-1 after step 2. What each crate replaces (REF-6, from dependency lines; nothing was compiled):

| Own part in EFF-1 | Crate in EFF-2 | State |
|---|---|---|
| The parser, `crates/hub-logic/src/meshcore.rs` | A port's protocol crate, after TST-4 on the Mac and SH-7. Candidates: `ember-meshcore` (its own repo, no allocation, test vectors from the C++ code), `mc-air` of oxymesh, `meshcore-wire` of FerrixCore. | None is on crates.io: a git dependency. All MIT. |
| The HTTP loop over a TCP socket | `picoserve` 0.21.0 | Fits `embassy-net` 0.9.1 |
| The DHCP server | `edge-dhcp` 0.8.1 with `edge-nal-embassy` | The `esp-radio` access point example uses it |
| The DNS answers for the portal | `edge-captive` 0.8.1 | Fits by its dependency lines; no example read |
| The radio driver and the screen driver | `lora-phy` and `oled_async`, in both EFF-1 and EFF-2 | `lora-phy` 3.0.1 still requires `defmt`; the git form does not |

Reuses: `hub-logic`, the simulator and `just ci`. Closest existing code for the radio task: `platform/peripherals/sx1262` in `neilalexander/mcrs`, on Heltec pins and an older esp-hal. For the hotspot: the access point example of `esp-radio`, which has a DHCP task and no DNS answers and no pages.

Retires or freezes: nothing under EFF-1. Under EFF-2 the parser leaves the device and `fuzz/` points at the crate.

Decisions it forces: ND-1, PD-8 (the hotspot password) and, for EFF-2, MC-2. It can leave PD-9 (the clock) and each PCD open.

Stop rule: FLIP-2 in the brief. SH-6 and BRD-15 show that the board and the air are good; if step 3 or step 4 still fails, the effort stops for EFF-6 or EFF-5.

Against the direction: on hold under both readings of ND-1 while the hub's own parser runs on the device (CHK-1). The EFF-2 branch with a port's crate is open only if "client type" means a role.

### EFF-3: a stock target or an existing fork for several readers

Flash targets that exist and record who can read at one time. Existing IDs: the roles table in RT-12 section 1, XP-3, XP-4. The branch to EFF-8 is a test report for each fork (step 7).

Stopping point: two phone browsers read the same new public channel message at one time from the M2 itself, on the M2's own hotspot, with a fork's existing M2 target and no new code. With DisAHRsterRadio-MeshCore each phone can also send; the hub wants a read-only page. The effort can rest there, or at the stop rule: both results answer the direction's test, "does available software do the job".

No stock target does this, and pull requests #3828 and #3985 change the Ethernet code of one nRF52 board, not the Wi-Fi companion (REF-3). RES-5 found two forks that serve a chat page from the companion's own image (REF-5, COR-6). What each candidate gives:

| Candidate | Who reads at one time | What a reader needs | For the M2 |
|---|---|---|---|
| Stock Wi-Fi companion (IMG-1) | 1 app (COR-5) | The app, on the same Wi-Fi network | On the board |
| Stock companion with two or three interfaces in one target | 1 app for each interface. One shared queue: a message that one app takes is gone for the others. | The app | Build flags only; a Heltec V3 target does it |
| Stock room server | Up to 32 clients. It carries room posts, not the public channel. | The app, a MeshCore radio of their own, and the room password | `ThinkNode_M2_room_server` |
| `eastmesh/serenity`, first commit 2026-12-08 | Browsers on the node's network. The device keeps 160 messages when the build flag `BOARD_HAS_PSRAM` is not set (`src/helpers/web/WebPrefs.cpp:12`), and 2,000 when it is. Its M2 variant folder does not set the flag. Apps still connect on TCP port 5000. | A browser and the web password. Each browser is the full client: it can send and change settings. The node joins a Wi-Fi network, or keeps its own network on with a WPA password. | `ThinkNode_M2_companion_radio_web` exists. Its README says no board is tested yet. |
| `Pietwars/DisAHRsterRadio-MeshCore`, last commit 2026-10-31 | At most 4 phones on an open network of the node's own, with chat and quick reports. Anyone can send. | A browser | `dar_ThinkNode_M2_wifi` exists in `platformio.devices.ini`, with Bluetooth on too. Its README lists 868 MHz boards and no M2; README in German. |
| meshcomod (XP-3) | USB, Bluetooth, 3 TCP and 2 WebSocket clients. Its issues #42 and #53 report lost and doubled messages with two clients. | The app, or a browser that loads the project's web client from the internet. The node joins a Wi-Fi network. | No M2 target; one would be build settings |
| Pull request #2623 (XP-4) | Browsers on the same network see decoded public chat on an admin page with no login. Not served in hotspot mode. | A browser | No M2 target. The branch is deleted. |

Steps:

1. Connect a second app to IMG-1 while the first is connected. Image: IMG-1. Proof: the first app shows a lost connection. Size: minutes.
2. Clone both forks outside this repo. Build `dar_ThinkNode_M2_wifi` and serenity's `ThinkNode_M2_companion_radio_web`, each with the US preset. Read what a browser with no password can reach. Desk. Proof: the RAM and flash lines of each build. Size: hours.
3. Flash the DisAHRsterRadio target: it is the closer match, an open network with no password. Join it with one phone. Image: IMG-2. Proof: the page opens at the node's address. Size: hours.
4. Join with a second phone. Send a channel message from the second radio. Image: IMG-2. Proof: the stopping point. Size: an hour.
5. Flash the serenity target and set its own network to stay on. Repeat step 4, and open the `/eink` page, which needs no JavaScript. Image: IMG-2. Proof: as step 4. Size: hours.
6. Only if steps 4 and 5 fail: flash `ThinkNode_M2_room_server` and log in from the second radio's app. Image: IMG-2. Proof: a record of what a room gives. Size: an hour. A second room reader needs a third radio: hardware that is not in hand.
7. Branch to EFF-8: send each M2 result to its fork as a test report (CHG-5). Desk. Proof: the report's text. Size: an hour.

Reuses: both forks (MIT), upstream targets. Repo parts that stay: all of them. No new part is written. Retires or freezes: nothing.

Decisions it forces: none. Its result informs PCD-1, PCD-3 and MC-4 (room server support).

Stop rule: neither fork's image starts, fits and holds two browsers. The result is then "no available software gives several readers on one M2 today", and the hub layer is custom in each design.

Against the direction: it fits under both readings of ND-1. It is the direction's own test.

### EFF-4: contribute to a Rust MeshCore port, starting with a build for the M2

Run an existing Rust port on the M2, then offer the M2 board to that project. Existing IDs: C-2, PRJ-2, the brief's source S-45, `research/lora-hub/RT-4-meshcore-rust-reuse.md`.

RES-1 changes the base (REF-4). `cm4ker/meshcore-rs` (PRJ-2) was archived on 2026-12-08. No Rust port has an M2 board, and each port for the ESP32-S3 locks an esp-hal older than 1.3.0.

| Port | For | Against |
|---|---|---|
| `tduh42/oxymesh` | Runs on the ThinkNode M5: 4 MB flash, console on UART0, a 3.3 V TCXO as one constant. Companion, repeater and room server. A partition table for 4 MB. | esp-hal `~1.2.2`. One author, no pull request from outside. No Wi-Fi and no SH1106 driver. |
| `embermesh-rs/embermesh`, branch `dev` (by an agent, not checked) | An ESP32-S3 firmware with each role, Bluetooth and a Wi-Fi TCP companion link. A board file of 97 lines; the TCXO voltage and DIO2 are board fields. | esp-hal `=1.2.2`. Its console is USB-Serial-JTAG only, and the M2's console is UART0. One author, no pull request from outside. |
| `neilalexander/mcrs` | Merged board pull requests from outside (#1, #17). The TCXO voltage is a board setting. | Repeater only. The ESP32 pins are fixed to the Heltec layout. esp-hal 1.1.2. A partition table for 8 MB. |

Stopping point: the serial line `oxymesh on the M2: repeater`, then one received packet in the log on the US preset. The effort can rest there: the board file is then ready to offer, and the next part (the SH1106 driver, the companion binary) is a second contribution.

Steps:

1. Build the board test program of BRD-11 on esp-hal 1.2.2 and on 1.1.2. Flash each. Image: the test program. Proof: its print lines, or the watchdog reset of BRD-11. Size: hours. This closes COR-3 and says if a port needs a version move.
2. Fork oxymesh. If 1.2.2 does not start, move its esp crates to the 1.3.0 set (with esp-rtos 0.5.0 and esp-radio 1.0.0-rc.0) and build `rpt-m5` unchanged. Desk. Proof: the build passes. Size: a day. The port's patched Bluetooth crate is the risk.
3. Add an M2 module to `firmware/esp32s3/src/lib.rs`, a board file `src/bin/server/m2.rs` after the Heltec V4 one, and `src/bin/rpt-m2.rs`. Pins from the pins file, Q1. Desk. Proof: the build passes. Size: days (the Heltec V4 file has 397 lines).
4. Flash `rpt-m2` with the `debug-log` feature. Image: IMG-5. Proof: the first half of the stopping point. Size: hours.
5. Set the US preset on the console. Send from the second radio. Image: IMG-5. Proof: the second half of the stopping point. Size: hours.
6. Open an issue at the port that offers the M2 board, before a pull request. The owner decides if it is opened, and in whose name. Desk. Proof: the issue's text. Size: an hour.

Reuses: oxymesh (MIT), the pins file. Repo parts that stay: `hub-logic` and the simulator, not used by this effort.

Retires or freezes: `firmware/` and the parser in `crates/hub-logic/src/meshcore.rs` freeze if the hub later sits on the port.

Decisions it forces: ND-1, and the base of C-2. It can leave MC-2 and each PCD open.

Stop rule: step 2 does not build after a day, or the port's author declines the board.

Against the direction: on hold if "client type" means the stock code base. Open if it means a role (W-3 in RT-14).

### EFF-5 with EFF-7: a fork of the stock companion with the hub layer in the same image

A fork of upstream adds a hotspot, a captive portal, a store and pages to the M2's companion, behind the companion protocol (PC-3). EFF-5 writes the hub layer in C++ (DSN-1, C-1, PC-1 to PC-10). EFF-7 links `hub-logic` into the same image as a Rust library (DSN-3, W-1, PCD-3-b). Both close GAP-1 to GAP-4.

Stopping point: a phone on the M2's own hotspot opens a page with a public channel message that the stock mesh code heard (PC-10). The effort can rest there: the memory fit and the in-process form of PC-3, the two claims RT-13 did not build, are then measured.

Steps:

1. SH-1, SH-2 and SH-5. Image: IMG-1. Proof: as the shared steps. Size: hours.
2. Add a hub target that extends `ThinkNode_M2_companion_radio_usb`, with key export off (RT-13, the note under PC-7). Flash it. Image: IMG-3. Proof: the node's start-up lines on the serial port. Size: hours.
3. GAP-1 and GAP-2: start a hotspot and serve one fixed page with the Arduino core's `WebServer` and `DNSServer`, in a new folder. Image: IMG-3. Proof: a phone joins, the page opens by itself, and the log prints the free heap with the phone connected. Size: a day.
4. GAP-4: add a hub interface with `MultiSerialInterface::addInterface`. It sends the app start command, sets the clock, and asks for each waiting message. Image: IMG-3. Proof: one log line for each channel message frame that the hub interface gets. Size: a day or two.
5. The division. EFF-5: write the store and the messages page in plain C++ with a `native` host test (PC-9). EFF-7: after SH-7, build `hub-logic` as a static library for the ESP32-S3 with a C header, link it in the PlatformIO build, and call `Hub::handle`. Image: IMG-3. Proof: the stopping point. Size: days. EFF-7 can try its link at the desk after step 1: the stock target plus the library, build only.
6. Read the heap again with two phones and 30 minutes of traffic. Image: IMG-3. Proof: a log as in SH-2. Size: an hour.

Reuses: the upstream companion and its M2 variant. Closest existing code for the hotspot and the page: `examples/companion_radio/DisasterPortal.h` and `WebFrontend.cpp` in DisAHRsterRadio-MeshCore, an open network and a page inside the companion image; it calls the mesh code directly and lets each phone send. Second: `src/helpers/web` in serenity, which sits behind a password. Third: TastyPiece (XP-1), on a second ESP32 over Bluetooth. Closest for the hub interface: the protocol client of `nitrus21/meshcore-hub` (XP-2), written for Bluetooth and TCP and not for an in-process interface. Repo parts that stay under EFF-5: the page designs, the test cases, the research. Under EFF-7: `crates/hub-logic`, `crates/hub-sim` and `just ci`.

Retires or freezes: `firmware/` and `fuzz/` retire under both. EFF-5 also retires `crates/hub-logic` as running code and freezes `crates/hub-sim` (RT-13 section 4). EFF-7 keeps the parser for the simulator only.

Decisions it forces: PCD-1-a at step 2, PCD-3 at step 5, PCD-4-a, PD-8 (the hotspot password), and ND-2 (license) before a release. PCD-2-c is enough up to the stopping point. It can leave PCD-5, PCD-6 and ARD-1 open.

Stop rule: at step 3 or step 6 the free heap leaves no room for a second phone (FLIP-5), or step 4 needs a call into the mesh classes (PC-3). The hub layer then moves off the M2 (EFF-6).

Against the direction: it fits under both readings of ND-1. It is RT-13's reading of the direction.

### EFF-6: an unchanged stock node, and the Rust hub layer on the Mac

The M2 runs an unchanged stock companion. The Mac takes the place of a second chip: the simulator gets its messages from the node through the companion protocol. Existing IDs: DSN-2, B-1, W-4, TST-5, TST-6. DSN-4 is step 5.

Stopping point: a phone browser opens the simulator's `/messages` page and reads a public channel message that the M2 heard, taken from companion frames, with the hub's parser out of the path. The effort can rest there: CHK-7's test of a Rust layer over the protocol has its answer, and the next step needs a second board.

Steps:

1. SH-1. Then disconnect the phone app, because the node holds one TCP client (COR-5). Image: IMG-1. Proof: the SH-1 file. Size: minutes.
2. SH-6: add a node source to `crates/hub-sim` on the `meshcore-rs` client crate, over TCP port 5000. It gives each raw packet that the node pushes to `Hub::on_packet`. Image: IMG-1. Proof: a live message on `/messages`, and `[store ] kept message from` in the terminal. Size: hours. Closest existing code: the crate's `rf_packet_monitor` example, which prints each packet and does not hand it on.
3. SH-7. Desk. Proof: as SH-7. Size: a day.
4. Take the node's channel message frames into the store, and set the node's clock from the Mac. Image: IMG-1. Proof: the stopping point. Size: a day.
5. DSN-4 as a comparison: run the web part of CivicMesh on the Mac with the same node, and mc-webui (XP-5) if that fails. CivicMesh has the visitor page; its hotspot setup is for a Raspberry Pi. Image: the USB companion (IMG-2). Proof: a table of what its pages give a visitor against CF-1 to CF-5. Size: hours.
6. List the commands and frames that steps 2 and 4 used. The list is the size of a client with no `std` for a second chip (the brief estimates about 8 commands). Desk. Proof: the list. Size: an hour.

The step that needs a second board comes after the stopping point: a second ESP32 with that client and the hotspot. TST-5 (the serial link on header pins) needs a USB serial adapter. Neither is in hand.

Reuses: the stock image as it is, `meshcore-rs` 0.2.0 (MIT, Mac only), `hub-logic`, `hub-sim`. A new client is not sketched.

Retires or freezes: nothing retires. `firmware/` freezes. The parser leaves the path at step 4 and stays for the simulator's own traffic and the tests.

Decisions it forces: none up to the stopping point. After it: PCD-1-b with ARD-2, and RT-1 (which board hosts the hotspot). Live frames stay outside git (PD-6).

Stop rule: the frames lack a value that the pages need, or the owner does not accept that the hub layer and a phone app cannot hold the node at one time.

Against the direction: it fits under both readings of ND-1, with no change to stock code.

### EFF-8: a contribution to upstream MeshCore

A change small enough for upstream's rules (PS-13 in RT-13), proven on the M2. Existing IDs: GAP-4, PS-13. The M2 target for a fork is EFF-3 step 7. A visitor mode for a project with a captive portal (XP-1, XP-2) needs a second ESP32: hardware that is not in hand.

Stopping point: a pull request to upstream's `dev` branch, opened by the owner, with the M2 proof in its text. The effort can rest there: the merge is upstream's decision. Upstream's guide gives 31% for a first pull request and 64% for a change of about 10 lines (REF-3).

Candidates, each read in the code at `0ec9083` with no open issue or pull request found (REF-3):

| ID | Change | Size |
|---|---|---|
| CHG-1 | `variants/thinknode_m2/pins_arduino.h` names MOSI and MISO the wrong way round. The radio code passes its own pins, so the radio does not change. | 2 lines |
| CHG-2 | The M2 target names the console pins 43 and 44 as GPS pins. The board has no GPS (PROB-4). | About 4 lines |
| CHG-3 | The board file says "No PSRAM". The module has 8 MB (BRD-3). Not small: the file is shared, and the memory layout changes. | An issue first |
| CHG-4 | A way to add an in-process interface with no edit to `main.cpp` (GAP-4). Only if EFF-5 is chosen. | An issue first |
| CHG-5 | A test report for the M2 target of serenity and of DisAHRsterRadio-MeshCore (EFF-3 step 7). | A report |

Steps:

1. SH-5, from the `dev` branch. Search the open pull requests again. Desk. Proof: the build lines and the search result. Size: an hour.
2. Make CHG-1 on a branch. Build the nine M2 targets. Desk. Proof: nine builds pass. Size: hours.
3. Flash the USB companion from that branch. Run SH-3. Image: IMG-2. Proof: the second radio's app shows the M2's advert. Size: hours.
4. The owner reads each line and opens the pull request. Upstream asks that a person reads and understands each line of a change an agent wrote. Desk. Proof: the pull request's address. Size: an hour of the owner's time.
5. Write CHG-3 as an issue with the BRD-3 result. The owner decides if it is posted. Desk. Proof: the issue's text. Size: an hour.

Reuses: the SH-5 clone and the board results in the pins file. No repo part changes.

Retires or freezes: nothing.

Decisions it forces: the owner's name on a public pull request. It leaves each PCD open.

Stop rule: upstream closes the pull request, or gives no answer by a date the owner sets.

Against the direction: it fits under both readings of ND-1. It is the direction's "fork that can send changes upstream", with no fork.

## 6. Board schedule

The order keeps the image changes few.

| Order | Image | Step | Effort | Cost of the change to this image |
|---|---|---|---|---|
| 1 | IMG-1 | SH-1: save the image | Each | None |
| 2 | IMG-1 | EFF-3 step 1: a second app | EFF-3 | None |
| 3 | IMG-1 | SH-2: the long heap reading | EFF-5 | None. The owner uses the app for 30 minutes. |
| 4 | IMG-1 | SH-3: the observed transmit | Each | None. The owner sets up the second radio. |
| 5 | IMG-1 | SH-4: a current reading, if a meter is in hand | Each | None |
| 6 | IMG-1 | SH-6 (EFF-6 step 2), then EFF-6 step 4 | EFF-6, EFF-1 | None. The phone app is disconnected while the Mac holds the node. |
| 7 | IMG-2, USB companion from SH-5 | SH-4 with Wi-Fi off; EFF-6 step 5; EFF-8 step 3 | EFF-6, EFF-8 | One flash. Settings stay. |
| 8 | IMG-2, the two forks | EFF-3 steps 3 to 5 | EFF-3 | One flash for each fork. Not known: if a fork reads the stock settings. |
| 9 | IMG-3 | EFF-5 steps 2 to 6 | EFF-5, EFF-7 | One flash, then one for each step. Settings stay **[I]**. |
| 10 | The board test program | EFF-4 step 1 | EFF-4 | SH-1 first. One flash for each version. Settings and keys lost. |
| 11 | IMG-4 | SH-8, then EFF-1 steps 3 to 5 | EFF-1, EFF-2 | One flash for each build |
| 12 | IMG-5 | EFF-4 steps 4 and 5 | EFF-4 | One flash |
| 13 | IMG-1 from the SH-1 file, or IMG-0 | The proof of SH-1, or SH-9 | Each | One flash. The node's name, key and Wi-Fi details come back with the SH-1 file. |

Desk steps that can run while another effort has the board: SH-5; SH-7; the edit and `just ci` half of SH-8; TST-4 for EFF-2; EFF-3 step 2; EFF-4 steps 2 and 3; the link build of EFF-7; EFF-6 steps 3 and 6; EFF-8 steps 1 and 2.

## 7. Comparison

Each hour figure is an estimate of this file **[I]**, for the work up to the stopping point.

| Effort | Hours | What a phone user sees at the stopping point | Language of new code | Repo parts kept | Largest unknown |
|---|---|---|---|---|---|
| EFF-1 | 40 to 70 | The hub's `/messages` page from the M2's own hotspot | Rust | All | The Rust radio and Wi-Fi drivers on this board; Wi-Fi rests on a release candidate |
| EFF-2 | 40 to 70 | The same | Rust | All but the parser on the device | Which port's crate lasts; none is published |
| EFF-3 | 8 to 14 | A fork's chat page from the M2's own network: open with one fork, behind a password with the other | None | All, not used | If a fork that no one ran on hardware works on the M2 |
| EFF-4 | 25 to 45 | Nothing: a serial log | Rust, in the port | All, not used | The port's move to esp-hal 1.3.0; a project with one author |
| EFF-5 | 40 to 70 | A messages page from the M2's own hotspot | C++ | Designs, test cases, research | The heap with a hotspot, a web server and two phones |
| EFF-7 | 35 to 60 | The same, built by `hub-logic` | C++ glue, Rust pages | `hub-logic`, the simulator, `just ci` | The link of a Rust library into the PlatformIO build |
| EFF-6 | 8 to 14 | The simulator's `/messages` page with live messages, from the Mac | Rust, on the Mac | All | If the frames and the one-client rule suit a hub layer |
| EFF-8 | 4 to 8, then a wait | Nothing | C++, 2 to 4 lines | All | If upstream answers |

## 8. Which first steps serve the most efforts

| Step | Board | What it gives |
|---|---|---|
| SH-1 | IMG-1, no flash | Each later image change can be undone with one file. |
| SH-6 | IMG-1, no flash | EFF-6: go or stop on the client crate and the link. EFF-1: the hub's parser reads live packets, or does not. |
| SH-2 | IMG-1, no flash | EFF-5 and EFF-7: a stop if the heap falls with history and contacts. It cannot give a go (CHK-7); the go is EFF-5 step 3. |
| EFF-3 steps 2 to 5 | One flash for each fork | EFF-3: its answer. Also a first heap figure for a web server in the companion image, which EFF-5 needs. |
| EFF-4 step 1 | One flash for each version | EFF-4: with or without a version move in the port. It closes COR-3. |
| SH-8 | One flash | EFF-1 and EFF-2: the repo's firmware starts, or does not. |
| EFF-8 steps 1 and 2 | Desk | EFF-8: the change builds, and no one else has opened it. |

SH-2 needs the owner on the app, and SH-6 needs OWN-4.

The decisions that pick an effort, in the order of the scope analysis, section 9:

1. ND-1, answered on 2026-12-13: a role **[O]**. If "client type" means the stock code base, EFF-1, EFF-2 and EFF-4 stay on hold. If it means a role, EFF-2 and EFF-4 open; EFF-1 stays on hold under both.
2. ARD-1, then PCD-1 with ARD-2: one board (EFF-5, EFF-7, or EFF-3's fork as it is) or two (EFF-6, then a second chip). SH-2, SH-4 and EFF-3 feed it.
3. PCD-3 with ARD-3: the language of the hub layer. It picks between EFF-5 and EFF-7, and SH-6 feeds it.

If a fork works on the M2 in EFF-3, "write a hub layer" has a third answer, "add a visitor page to a fork that exists".

Before the first board step the owner decides these:

| ID | Decision |
|---|---|
| OWN-1 | A go for SH-8, because another session can own `firmware/` **[O]**. It blocks no step before order 11. |
| OWN-2 | For SH-3: an advert or a test message on the public channel, and the second radio set to the US preset. |
| OWN-3 | For SH-4: is a USB power meter in hand? |
| OWN-4 | For SH-6: the phone app loses the node while the Mac holds it. |

## 9. Not verified, and sources

Not verified:

- Nothing in this file was built, flashed or run. Each "fits" for a crate is a reading of dependency lines (REF-6).
- serenity and DisAHRsterRadio-MeshCore: the README in part, the M2 target and the hotspot call. The page code was not read. Neither fork's authors report a run of its M2 target on a board: serenity's README says no board is tested yet, and the DisAHRsterRadio-MeshCore README lists no M2. What a browser with no password can reach on serenity is not known.
- CivicMesh, open-lantern and meshkeep-proxy: READMEs only, by a research agent. If the web part of CivicMesh runs on a Mac is not known.
- The size of each new part and each hour figure is an estimate.
- If a flash between a stock target and a fork keeps the settings: upstream's FAQ covers stock targets only.
- Which esp-hal versions other than 1.2.3 and 1.3.0 start on the M2 (COR-3). esp-rtos 0.5.0 has not run on the board.
- The link of a Rust static library into the PlatformIO build (EFF-7). RT-14 found one prototype from 2021.
- The default of the fork's DIO2 switch setting in `lora-phy` at the pinned revision was not read again.
- The console command that stores Wi-Fi details (COR-2) was read in the code and the document, and not run.
- The search limits: GitHub search covers repositories that name "meshcore". Web search did not return the close projects, also when named. Codeberg, GitLab, Discord and forums were not searched.
- The pull request counts and dates are GitHub API values of 2026-12-13, in UTC.

The research items: RES-1 (the Rust ports), RES-2 (stock targets and forks for several readers), RES-3 (crates for esp-hal 1.3.0), RES-4 (upstream's rules and small changes), RES-5 (new projects), RES-6 (the client crate). Research agents did RES-1 to RES-6 on 2026-12-13. The rows marked "checked" were read again for this file.

| ID | Source | How it was read |
|---|---|---|
| REF-1 | Upstream at `0ec9083`: [companion main.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/main.cpp) L205-L320; [MyMesh.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/MyMesh.cpp) L292-L302 (the raw packet push) and L2171 (stored Wi-Fi name); [SerialWifiInterface.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/wifi/SerialWifiInterface.cpp) L56-L65; [companion_cli.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/companion_cli.md) L446-L474; [the M2 targets](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/platformio.ini); a search for `ENABLE_ADVERT_ON_BOOT` with the repeater's match as the control | Code, checked |
| REF-2 | [andrewdavidmackenzie/meshcore-rs](https://github.com/andrewdavidmackenzie/meshcore-rs) at `ef55714` (2026-12-09), crate `meshcore-rs` 0.2.0 (2026-08-16, MIT): `Cargo.toml`, `src/meshcore/`, `examples/rf_packet_monitor.rs`. The repository is 143 commits past the release. | Code, checked; the command list by an agent |
| REF-3 | RES-2 and RES-4: upstream [CONTRIBUTING.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/CONTRIBUTING.md); pull requests [#3828](https://github.com/meshcore-dev/MeshCore/pull/3828), [#3985](https://github.com/meshcore-dev/MeshCore/pull/3985), [#2623](https://github.com/meshcore-dev/MeshCore/pull/2623), [#1648](https://github.com/meshcore-dev/MeshCore/pull/1648); [docs/faq.md](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/faq.md) L145-L156 and the room server code; [meshcomod](https://github.com/ALLFATHER-BV/meshcomod) at `f7fd6b4` (README, targets, issues #42 and #53); [pins_arduino.h](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/pins_arduino.h); issue and pull request searches for each CHG row | By an agent: code and API. The meshcomod targets were checked. |
| REF-4 | RES-1: [tduh42/oxymesh](https://github.com/tduh42/oxymesh) at `c19a7e0` (2026-11-30); [neilalexander/mcrs](https://github.com/neilalexander/mcrs) at `cb387e6` (2026-12-10); [cm4ker/meshcore-rs](https://github.com/cm4ker/meshcore-rs), archived; [navmad/FerrixCore](https://github.com/navmad/FerrixCore) and [embermesh-rs/ember-meshcore](https://github.com/embermesh-rs/ember-meshcore) (nRF52 only, or a protocol library); [embermesh-rs/embermesh](https://github.com/embermesh-rs/embermesh), branch `dev` at `6f25cfe5`; [jagoda/meshcadet](https://github.com/jagoda/meshcadet) (ESP-IDF, GPL-3.0) | By an agent: manifests and code in clones, the GitHub API. The esp-hal lines, the archive flag and the M5 constants were checked. |
| REF-5 | RES-5: [eastmesh/serenity](https://github.com/eastmesh/serenity) at `7f52c4b` (2026-12-12); [Pietwars/DisAHRsterRadio-MeshCore](https://github.com/Pietwars/DisAHRsterRadio-MeshCore) at `ff24a10` (2026-10-31); [rekab/CivicMesh](https://github.com/rekab/CivicMesh) at `b93af59`; [nfurfaro/open-lantern](https://github.com/nfurfaro/open-lantern) at `e3b533d`; [meshkeep/meshkeep-proxy](https://github.com/meshkeep/meshkeep-proxy). Found by 21 GitHub term searches and 9 web searches. | By an agent: READMEs in full or in part. For the first two, the README, the M2 target (`variants/thinknode_m2/platformio.ini:43`, `platformio.devices.ini:1238`) and the hotspot call were checked in a clone. |
| REF-6 | RES-3: the crates.io record and dependency list of each crate on 2026-12-13 (`https://crates.io/api/v1/crates/NAME` and `.../NAME/VERSION/dependencies`); the [access point example](https://github.com/esp-rs/esp-hal/tree/esp-radio-v1.0.0-rc.0/examples/wifi/embassy_access_point) of `esp-radio`; [lora-rs](https://github.com/lora-rs/lora-rs) main | By an agent: API and code in part. The example's address was not opened for this file. |

The repo's other files: `research/topics.md` has a row for RT-15, and `docs/lora-hub/two-board-hub/two-board-hub-roadmap.md` has the next steps NS-17 to NS-20 in place of NS-5, NS-6 and NS-16.
