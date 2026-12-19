# What this repo holds

Status: the owner's statements of 2026-12-15, with the state of the work on 2026-12-16, and the split decisions of 2026-12-18. It decides nothing that a project tracker lists as open.

This repo is the P4 hub repo. Its main project is PRJ-1, the P4 hub firmware. The repo began as one product, a hub with two boards and a LoRa radio, and two projects from that time stay here until they move to a repo of their own.

## The plan (owner, 2026-12-15)

- Go forward with the display board in hand, on ESP-IDF.
- The firmware stays in Rust with its own base. Tactility and p4os (see "Existing projects") are code to read, not a base.
- Abstract the board, so that other boards can be added.
- Take reasonable measures to isolate the base from ESP-IDF, so that a later move to esp-hal or another Rust system stays possible.
- PRJ-1 (the P4 hub firmware) takes over this repo. The LoRa part is an add-on. (Replaced on 2026-12-18; see "The split".)

## The split (owner, 2026-12-18)

These decisions replace the 2026-12-15 rule that no other repo is created now.

- **Two repos.** This repo is renamed `panel-hub` and keeps PRJ-1 (the P4 hub firmware). PRJ-2 (the LoRa Hub) moves to a new repo, `lora-hub`, and brings its own git history.
- **No MeshCore in panel-hub.** `crates/hub-link` (a serial line protocol with no MeshCore code) stays in panel-hub. PRJ-3 (the two-board hub) moves to `lora-hub` as a later idea there; if it is built, lora-hub takes `hub-link` as a git dependency.
- **Order.** The planning docs are thinned first, and each project folder is shaped as a future repo root. The split follows as a folder move. No date is set.
- **Doc shape.** One tracker per project holds status, next steps and decisions. The P4 hub tracker replaces the P4 hub roadmap. The lora-hub tracker merges the feature list and the path doc, with the board proof log as a section. A plan leaves `docs/` when its feature is finished. This file becomes a short map of the repos.

## Priorities and where work goes

The owner asked on 2026-12-16 for rules that keep the three projects from being mixed up. Until the split, the repo stays one repo.

- **Priority.** The owner set on 2026-12-18 that PRJ-1 (the P4 hub firmware) and PRJ-2 (the LoRa Hub) are equal. Neither is the default: a session works on the project the owner names. PRJ-3 (the two-board hub) gets work only when the owner asks for it by name.
- **Folders.** The root folder `firmware/` belongs to PRJ-2 (the LoRa Hub), not to PRJ-1 (the P4 hub firmware). The firmware of PRJ-1 is `p4-hub/firmware`. In `docs/` and `research/`, the files of PRJ-2 are in a `lora-hub/` folder, and the files of PRJ-3 are in `lora-hub/two-board-hub/`, because the two-board hub idea moves with the LoRa Hub (owner, 2026-12-18); the files of PRJ-1 and the shared files stay at the top. A new file for a project goes into that project's folder from the start, and a document name carries its project (`two-board-hub-roadmap.md`, not `roadmap.md`). The table in [`../README.md`](../README.md), "Where things are", maps each folder to its project.
- **Where decisions go (owner, 2026-12-18).** A decision about one project goes into that project's tracker ([`p4-hub/p4-hub-tracker.md`](p4-hub/p4-hub-tracker.md) or [`lora-hub/lora-hub-tracker.md`](lora-hub/lora-hub-tracker.md)) in the same piece of work as the task prompt or session note that records it. A decision about priority or the repos goes into this file. Where an older document differs from these files, these files are right.
- **Branches.** New work starts from `main`. A branch is named for its project and topic: `p4-hub/reader-view`, `lora-hub/battery-reading`, `docs/roadmap`. Do not put work for one project on a branch named for another. The branch `poc/core-esp-hal` holds work of both kinds from before this rule.
- **Research numbers.** A new research file takes the next free RT number in [`../research/topics.md`](../research/topics.md), and its row there is added in the same commit, so two sessions do not pick the same number. RT-21 to RT-26 are reserved for stage 2 of the P4 hub tracker; new research for PRJ-2 starts at RT-27.
- **A document from before 2026-12-15** that says "the hub" means PRJ-3 (the two-board hub).
- **The survival source program** (RT-16, research on survival content and its sources) will get a repo of its own at some point (owner, 2026-12-16). No date is set. Until then its file is in `research/lora-hub/two-board-hub/`, and it is not part of PRJ-1 (the P4 hub firmware). At the split it goes to `lora-hub` with PRJ-3.

## The projects

| Project | Board | Where | State |
|---|---|---|---|
| PRJ-1: P4 hub firmware (first named "display board base firmware") | Elecrow CrowPanel Advanced 7" (ESP32-P4) | `p4-hub/`, `crates/hub-link` | The main project. Board bring-up, a demo app, power states. The base, the demo, the board module and the platform layer are separate (2026-12-15); see [`../p4-hub/README.md`](../p4-hub/README.md). |
| PRJ-2: LoRa Hub (`lora-hub`) | Elecrow ThinkNode M2 (ESP32-S3, LoRa) | `firmware/`, `crates/`, `docs/lora-hub/`, `research/lora-hub/` | Kept for a later move. Listens on the MeshCore radio, opens a hotspot, serves pages to phones. See [`lora-hub-tracker.md`](lora-hub/lora-hub-tracker.md). |
| PRJ-3: two-board offline survival hub with mesh (`two-board-hub`) | Both | `docs/lora-hub/two-board-hub/`, `research/lora-hub/two-board-hub/` | Kept for a later move. The product in [`two-board-hub-roadmap.md`](lora-hub/two-board-hub/two-board-hub-roadmap.md) and [`two-board-hub-architecture.md`](lora-hub/two-board-hub/two-board-hub-architecture.md): PRJ-2 always on, PRJ-1 as its large screen, joined by a serial link and a load switch. |

How they relate:

- PRJ-3 (the two-board hub) is what the roadmap, the architecture document and most research files describe. They stay valid for it.
- PRJ-1 (the P4 hub firmware) and PRJ-2 (the LoRa Hub) each stand alone. Neither is forced to share firmware with the other.
- PRJ-3 adds the link between the boards, the shared power design, and the content.
- A document written before 2026-12-15 that says "the hub" means PRJ-3 (the two-board hub). The roadmap and the architecture document carry a scope note that says so.

## Hardware needs for a flexible hub

The owner's list of 2026-12-15 for a hub project that is not tied to one board. The owner added the battery and the microphone on a proposal from Claude. The level of those two items is proposed, not decided.

| Need | Level |
|---|---|
| Touchscreen | Required |
| BLE | Required |
| Wi-Fi | Required |
| SD card | Required |
| Medium or more RAM and flash | Required |
| Decent processor speed | Required |
| Battery with charging | Required (proposed) |
| LoRa | Ideal |
| Good power management | Ideal |
| Speakers | Ideal |
| Microphone | Ideal (proposed) |

## PRJ-1: P4 hub firmware

A multi-purpose base firmware in Rust for the display board. When the base is complete, an app built on it starts on a board that works: the screen, touch, fonts, power, storage and radio are there, and the board recovers from faults by itself. On 2026-12-16 recovery and power are built, the radio is proved in a test build, and storage is missing. The owner on 2026-12-15: "the final goal of this repo is somewhat up in the air. I'm leaning toward a multi-purpose base firmware for the board in rust, mainly because that directly supports the larger more specific goals I started with." Later that day he fixed the plan above.

Fixed points:

- **Board:** Elecrow CrowPanel Advanced 7", board V1.2, ESP32-P4 at chip revision v1.3. Other board versions: TBD, Brandon to fill.
- **Board V2.0 (not owned):** the same board with an ESP32-P4 at chip revision v3.2, two microphones and a clock chip ([Elecrow's readme](https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/blob/master/readme.md), read 2026-12-15). esp-hal needs revision v3.0 or later, so esp-hal can run on V2.0 and not on V1.2. On 2026-12-15, esp-hal on the P4 has no Wi-Fi through the C6 and no backlight dimming ([RT-3](../research/RT-3-rust-on-esp32-p4.md)). Elecrow's product page does not say which board version ships. A V2.0 purchase reopens roadmap PD-1 (keep or exchange the display board), decided "keep" on 2026-12-15.
- **Stack:** Rust `std` on ESP-IDF v5.5.2, LVGL 9.5 through `lv_bevy_ecs` (roadmap PD-2, display board stack and GUI toolkit).
- **Board module:** what belongs to one physical board (pin numbers, part names, bus addresses, which parts it has) sits in one place, chosen at build time. A second board adds a second module. Built 2026-12-15: `p4-hub/base/src/board`.
- **Platform layer:** only one layer calls ESP-IDF. The base logic and the apps reach the chip through it. Built 2026-12-15: `p4-hub/firmware/src/platform`.
- **Stands alone:** it does not rely on the core board. It wakes and manages power by itself: touch, a timer, its own idle policy. No load switch is assumed.
- **The link to a core board** is an optional module. PRJ-3 (the two-board hub) turns it on.

### Terms

| Term | Meaning |
|---|---|
| Base | The code every app on this board needs. It never calls into an app. Its parts: the board module, the platform layer, and the base logic. The crate `p4-hub-base` (`p4-hub/base`) holds the board module, the base logic and the traits that the platform layer implements. |
| Board module | The facts and part choices of one physical board. `p4-hub/base/src/board`, one file for each board. |
| Platform layer | The only code that calls ESP-IDF. `p4-hub/firmware/src/platform`. |
| Base logic | The rest of the base: state machines, parsers, rules. It names no pin and calls no ESP-IDF function. The power state machine (`power.rs`), the link's command handling (`link.rs`) and the shell (`shell.rs`). |
| Shell | The part of the base logic that starts LVGL, hands the screen to one app and runs the main loop. |
| App | What a user sees and does. It is built on the base through one small interface (`p4-hub/base/src/app.rs`: the traits `Base` and `App`). The app model for the product (roadmap PD-10) is open; the interface here is only the smallest seam that lets one app run. |
| Demo | The first app, the crate `p4-hub-demo` (`p4-hub/demo`): the three test pages (Controls, Read, Scripts). It is the fixed load for measurements. It is not optimized, and it is not the product. |

### Layers of the base

| Layer | What it gives an app | State on 2026-12-16 | Planned work |
|---|---|---|---|
| Board bring-up | Panel, touch, backlight, supplies | Exists, in the platform layer (`platform/bringup.rs`), with its facts in the board module | Separated from the demo 2026-12-15 |
| Recovery | A hang or a failed part ends in a reset or a degraded run, never a dark board or a reboot loop | Since 2026-12-16 a hang, an assert and a panic reset the chip, and a missing touch controller, a corrupt font file and three abnormal resets in a row do not stop the board (RT-18, display fault recovery). A dead panel is still a reset loop. | The dead panel case: not yet planned |
| Power | Dim, screen off, sleep, wake on touch; an app can ask to stay awake | Since 2026-12-16 the base dims after 30 s, turns the screen off after 2 min and then sleeps by itself, and an app can hold it awake (RT-17, display board power, "Stand-alone power"). A finger has not yet proved the touch wake, and no current is measured. | The owner's finger and meter checks |
| Fonts | TrueType text in many scripts; the scripts are a build-time choice | Since 2026-12-16 a build picks a font set, and the font file has its own partition and is checked before use (RT-19, display firmware flash layout, fonts and boot time) | The owner's look at each script on the glass |
| UI building blocks | Pages, a long-text reader view, input handling | The shell (LVGL start, input, main loop) is in the base; pages and views are demo code only. The render budget for a reader view is measured (RT-20, display firmware render and touch baseline). | The reader view after SD card read |
| Storage | SD card, a settings store | Missing | Not yet planned |
| Radio | Wi-Fi and BLE through the ESP32-C6 | Proved on 2026-12-16 in a test build: the C6 answers over SDIO with esp-hosted 2.12.3, and one Wi-Fi scan and one BLE scan each found devices (RT-3, Rust on the ESP32-P4, "Radio proof on the board"). That it sends waits for the owner's phone check. The normal build has no radio code, and an app has no network call yet. | Wi-Fi and BLE as features: not yet planned |
| Update path | A second app slot and a way to fill it | The flash layout has two app slots of 4 MB since 2026-12-16, and the fonts have their own partition (RT-19, display firmware flash layout, fonts and boot time). Nothing fills the second slot yet. | The updater: not yet planned |
| Link to a core board (optional) | Control commands over a UART | The display board side exists behind the cargo feature `link`, off by default, and is tested on the host and without a second device | Low priority |

### Flash layout needs

One partition table change costs a full reflash, so the table should change once. It needs: two app slots (for an update with a way back), a fonts partition sized for every script, a settings store, and a storage partition.

### Order of work

1. Separate the base from the demo, the board module from the rest, and the ESP-IDF calls from the rest, with no change in behavior. Done 2026-12-15.
2. Recovery. Done 2026-12-16 (RT-18, display fault recovery).
3. Flash layout, font sets, and two boot costs: the PSRAM memory test and LVGL's info-level logging. Done 2026-12-16 (RT-19, display firmware flash layout, fonts and boot time).
4. Power that the board manages by itself, and the proof that Wi-Fi and BLE answer. Done 2026-12-16, but for the owner's finger, phone and meter checks and one deep sleep trial (RT-17, display board power).
5. A render and touch baseline with TrueType fonts. Measured 2026-12-16; a last set of board checks is open (RT-20, display firmware render and touch baseline).
6. Then the stages of the P4 hub tracker, [`p4-hub-tracker.md`](p4-hub/p4-hub-tracker.md): finish what is nearly done, core utility (SD card, settings, a UI kit, update), hub features (hotspot, pages for phones, files, a reader), and later work.

### Existing projects

A search on 2026-12-15 found no project that combines Rust on ESP-IDF, LVGL and this board. The closest, and how each differs:

| Project | What it is | How it differs |
|---|---|---|
| [Tactility](https://github.com/TactilityProject/Tactility) | An OS for ESP32 touch devices: launcher, settings, files, Wi-Fi, apps from SD card. C++, ESP-IDF, LVGL. | Has a device folder for this board on its main branch (first commit 2026-12-15; not in its v0.8.0 release). Not run here. Apps are C or C++, not Rust. Its website lists Meshtastic and MeshCore. GPL-3.0 firmware. |
| [mym5stack](https://github.com/ikegam/mym5stack) | Rust `std` firmware for the M5Stack Tab5 (ESP32-P4), with Wi-Fi through esp-hosted | An app, not a base. A different board. No LVGL. Its esp-hosted setup from Rust is a pattern to read. |
| [p4os](https://github.com/sonpython/p4os) | A Rust OS for the ESP32-P4 at chip revision v1.x: touch desktop, apps, Wi-Fi, SD card, settings, a host simulator | Bare metal: no ESP-IDF, its own GUI toolkit. A different board. |
| [ESP32-P4 Launcher](https://github.com/giltal/ESP32_P4_Launcher) | Firmware that loads apps from SD card, with updates | C apps, for games and emulators. This board is not listed. |
| [Meck-P4](https://github.com/pelgraine/Meck-P4) | A MeshCore client with a reader and maps for the LilyGo T-Display P4 | A finished client in C, not a base. A different board. It covers two of the larger aims directly. |

### Open

- When PRJ-2 (the LoRa Hub) and PRJ-3 (the two-board hub) move out: TBD, Brandon to fill.
- Names: decided 2026-12-15. The folder is `p4-hub/` and the crates are `p4-hub` (the board build), `p4-hub-base`, `p4-hub-demo` and `p4-hub-sim`. The word "demo" stays for the first app.
- Roadmap decisions that touch PRJ-1: PD-10 (app model), PD-13 (serial protocol between the boards, content part), PD-9 (clock source).
- [`two-board-hub-roadmap.md`](lora-hub/two-board-hub/two-board-hub-roadmap.md) has no phase for PRJ-1 (the P4 hub firmware). Its phase PH-2 (display board) describes the display board inside PRJ-3. PRJ-1 has its own plan since 2026-12-16, now its tracker: [`p4-hub-tracker.md`](p4-hub/p4-hub-tracker.md).

## PRJ-2: LoRa Hub

Scope (owner, 2026-12-16): a firmware for a LoRa board that serves MeshCore messages as web pages over its own Wi-Fi hotspot. Phones join the hotspot to read messages and post them. It is not a platform, and it has no apps. The owner's M2 has no battery attached.

See [`../README.md`](../README.md), [`lora-hub-tracker.md`](lora-hub/lora-hub-tracker.md) and [`development.md`](development.md).

## PRJ-3: two-board offline survival hub with mesh

See [`two-board-hub-roadmap.md`](lora-hub/two-board-hub/two-board-hub-roadmap.md), [`two-board-hub-architecture.md`](lora-hub/two-board-hub/two-board-hub-architecture.md) and [`two-board-hub-scope-analysis.md`](lora-hub/two-board-hub/two-board-hub-scope-analysis.md). Not changed by this document. The scope analysis asked for the platform intent in a tracked file (its item ND-3); this document is that file for PRJ-1.
