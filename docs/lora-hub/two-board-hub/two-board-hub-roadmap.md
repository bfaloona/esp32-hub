# Roadmap

> **Scope, 2026-12-15, updated 2026-12-18.** This document describes the two-board offline survival hub (PRJ-3 in [`projects.md`](../../projects.md)), an idea that moves to the `lora-hub` repo with the LoRa Hub. It does not cover the P4 hub firmware (PRJ-1). It stays as written until that move.

For the terms (core board, display board, core mode, expanded mode, standby), see [`research/topics.md`](../../../research/topics.md).

IDs in this file:

- PH-n: a phase.
- NS-n: a next step.
- PD-n: a decision that waits on the owner.
- MP-n: a step of the LoRa Hub path in [`docs/lora-hub/lora-hub-tracker.md`](../../lora-hub/lora-hub-tracker.md).
- RT-n, CF-n: research topics and core features in `research/topics.md`. PR-n (power requirements), OQ-n (power questions) and PWR-n (power designs): `research/lora-hub/two-board-hub/RT-9-power-design.md` and `research/lora-hub/two-board-hub/RT-9-battery-options.md`. SC-n: survival content decisions in [`research/lora-hub/two-board-hub/RT-5-survival-content-integration.md`](../../../research/lora-hub/two-board-hub/RT-5-survival-content-integration.md).

"Proposed" marks a phase, a field or a step that has no source in the repo. No dates are set.

## Phases

Only PH-1 and PH-2 come from the repo. PH-3 to PH-9 are proposed.

Update 2026-12-14: the PH-1 row is older than the board work and the owner's path of 2026-12-13. The work on the core board now follows the LoRa Hub path, steps MP-1 to MP-4 in [`docs/lora-hub/lora-hub-tracker.md`](../../lora-hub/lora-hub-tracker.md). MP-4 covers the PH-1 rungs for firmware start, radio receive, the message store, the hotspot and the pages, with a protocol crate from a Rust port in place of the hub's own parser. The OLED, the status values and `/debug` come after MP-4.

| ID | Phase | Goal | Entry condition | Exit proof | Open decisions | Linked IDs |
|---|---|---|---|---|---|---|
| PH-1 | POC-1b: core board | Bring the core features that run in the simulator up on the ThinkNode M2, one rung at a time: firmware start, OLED, radio receive, message store, hotspot and pages, status values, `/debug`. | The core board is in hand. The POC-1b goal prompt has the pins and decisions in it. | Each rung proven by a serial log line or test output, or recorded as blocked with the reason. `just ci` passes. The owner's hand steps are listed. A code review and a copy review have run. | PD-5, PD-6, PD-7, PD-8, PD-9, PD-16, PD-17 | CF-1, CF-2, CF-3 (read-only), CF-4, CF-5, CF-6; RT-4 (current figures), RT-9 (PWR-3 checks), RT-10 (board checks CHK-1 to CHK-6). Proposed: the code review items marked for POC-1b (set `MAX_PAGE_BYTES` from the heap left after Wi-Fi; one TCP loop for `serve_web`, shared and fuzzed; panic and watchdog behavior; radio and web as Embassy tasks). |
| PH-2 | POC-2: display board | The display board ladder, ending with the serial link to the core board. | The board version and chip revision of the board in hand are known (met 2026-12-15: V1.2, revision v1.3; RT-3 section 7). PD-1 and PD-2 are decided (both 2026-12-15). | From the repo: the RT-3 first proof step (a color fill on the screen); RT-6 proofs P-1 to P-5 (run 2026-12-15, except the SD card read in P-1 and the PPA option in P-3); RT-7 OPT-1 steps 1 and 2; RT-7 CHK-3 and CHK-4 measured; the RT-2 serial link and load switch shown; CF-7 wake shown. Proposed: one request and reply over the serial link, logged on both boards. | PD-1, PD-2, PD-10, PD-13 | RT-2, RT-3, RT-6, RT-7, CF-7 |
| PH-3 | Settings and controls (proposed) | The decided control scheme: hotspot, radio, screen and display board wake through the OLED menu on the FUNCTION button. A page may switch the hotspot off after a confirm step that gives the menu steps. | PH-1 rungs for the OLED and the hotspot. RT-10 CHK-1 to CHK-6 done. | Proposed: the hotspot comes back through the menu with the screen off at the start, shown by a serial log line. | PD-7 | RT-10, CF-6 |
| PH-4 | Posting from phones (proposed) | CF-3 posts in the decided format, `HubName: TypedName: text`. | PH-1 receive proven. The owner lifts the rule of no transmit. | Proposed: a post from a phone shows on another MeshCore client in that format. Check the US radio preset again first. | PD-11 | CF-3, RT-4 |
| PH-5 | Power hardware, PWR-3 (proposed as a phase; the design is decided) | One pack and one charger feed both boards. The M2 cell is the reserve. | PH-1 current figures. PD-3. The three PWR-3 checks in `research/lora-hub/two-board-hub/RT-9-battery-options.md`. | Proposed: both boards run from the pack; the core board stays up when the 5 V feed stops; the charge time is measured against PR-3 (under 5 hours). | PD-3, PD-4. Also open: the hand crank open-circuit voltage, the load switch part. | RT-9, RT-2, PR-1 to PR-6 |
| PH-6 | Real survival content (proposed) | Replace the placeholder pages with real content, in two tiers (SC-1c, decided 2026-12-13): a text set in core board flash and a larger pack on the display board SD card. | SC-1, SC-3, SC-5 and SC-7 decided. For content on the SD card: the PH-2 SD read proven. | Proposed: a phone opens a real content page with its source line, in core mode or through the serial link, as SC-1 and SC-2 decide. | PD-10, PD-14 | CF-4, RT-5, RT-7, RT-11 |
| PH-7 | Both boards in one unit (proposed) | Both boards on the PWR-3 power feed. Expanded mode, core mode and standby are real modes. PH-2 shows CF-7 wake first. | PH-2 link and wake. PH-5 power hardware. | Proposed: each mode switched on the combined unit, with a current figure for each mode. | PD-13. Also open: the standby design. | CF-7, RT-1 (standby), RT-2 |
| PH-8 | Enclosure (proposed) | No requirement in the repo. The enclosure is not designed (RT-10). | TBD (Brandon to fill) | TBD (Brandon to fill) | Requirements: TBD (Brandon to fill) | RT-10 (button access), RT-9 (power inputs) |
| PH-9 | Field test (proposed) | No requirement in the repo. Candidates from the stubs in the docs: several days in core mode on the pack (PR-1), radio range, how many phones at once. | TBD (Brandon to fill) | TBD (Brandon to fill) | Requirements and success figures: TBD (Brandon to fill) | PR-1, CF-1, CF-2 |

## Next steps

In order. For the core board, the current steps are NS-17 to NS-20: the LoRa Hub path that the owner chose on 2026-12-13. They replace NS-5, NS-6 and NS-16, because the POC-1b goal prompt is out of date.

| ID | Step | Owner | Blocked by | Done when |
|---|---|---|---|---|
| NS-1 | Run a copy review on the new research files and the changed docs, then commit them as `docs:` commits with explicit paths. | Claude | None | `git status` shows none of these paths. |
| NS-2 | Read the version on the display board silkscreen. Run `espflash board-info` on its UART0 USB-C port. | Owner | None | The board version and chip revision are recorded. |
| NS-3 | Done 2026-12-15. PD-1: keep the display board. PD-2 (DEC-4: display board stack and GUI toolkit): Rust `std` on ESP-IDF with LVGL 9.5 through `lv_bevy_ecs`. Next step: TBD, Brandon to fill. | Owner | NS-2 | Both answers are in `research/topics.md`. |
| NS-4 | Answer the POC-1b scope decisions: PD-7, PD-9, PD-16 (PD-5, PD-6 and PD-17 answered 2026-12-13; PD-8 (hotspot password) 2026-12-19). | Owner | None | Each has an answer, or the owner says to wait. |
| NS-5 | Replaced 2026-12-13 by NS-17 to NS-20. Was: Read the updated POC-1b goal prompt (kept outside git). When the core board is in hand, connect it over USB-C, read the band from the label, and start the goal session. | Owner | The core board; NS-4 for the "ask first" items | The goal session has started. |
| NS-6 | Replaced 2026-12-13 by NS-17 to NS-20. Was: Run POC-1b rungs 1 to 7 (PH-1). | Claude | NS-5 | Each rung proven or recorded as blocked. |
| NS-7 | Hand steps on the board: join a phone to the hotspot; press buttons for RT-10 CHK-1 and CHK-6; measure the battery voltage with a multimeter; measure core mode current and the lowest draw; pull USB under load to test the M2 power path. | Owner | NS-20 reaches the matching step | The figures are recorded. |
| NS-8 | Survey the Waveshare Solar Power Manager (B): charge current, no-load shutoff, inputs, power path. The battery options file covers (C) and (D) only. | Claude | None | A (B) row is in the charger survey in `research/lora-hub/two-board-hub/RT-9-battery-options.md`. |
| NS-9 | Decide PD-3 (Waveshare (B) or (C)) and PD-4 (OQ-4). | Owner | NS-8; better after NS-7 | Both answers are in the RT-9 files. |
| NS-10 | Decide PD-12 (client only, or client and repeater). | Owner | NS-7 current figures | The RT-4 row has the answer. |
| NS-11 | Release `0.1.0-beta.1` with `scripts/release.sh`, at the point PD-16 picks. | Claude, on the owner's go | PD-16; NS-14 item on partial releases | The tag and the pre-release exist on GitHub. |
| NS-12 | Answer SC-2 to SC-12 (survival content) and the RT-11 localization decisions. | Owner | RT-11 research done | The answers are in those files. |
| NS-13 | POC-2 desk work: find the DSI PHY supply and whether the board has an external 32 kHz crystal, in the V2.0 schematic. | Claude | None | The result is in RT-3. |
| NS-14 | Proposed: fix the open code review findings that need no board: the firmware lint and `no_std` checks run without `--locked`; a partial release has no recovery (do this before NS-11); test gaps in the parser, the store and the router; the simulator writes to its terminal while it holds the hub lock. | Claude, on the owner's go | None | Each is fixed or left with a reason. |
| NS-15 | Done 2026-12-13. Run the memory check for one board (TST-3 in `research/lora-hub/RT-12-meshcore-path-decision-brief.md`): build the stock M2 Wi-Fi companion target with PlatformIO and read the RAM and flash figures. The target was also flashed and measured. | Claude | None | The heap figures are in `research/lora-hub/POC-1b-m2-pins-and-radio-preset.md` (BRD-12). The static RAM and flash figures of the build are in section 2 of `research/lora-hub/RT-15-next-step-sketches.md`. They do not answer PCD-1 (one board or two) alone. |
| NS-16 | Replaced 2026-12-13 by NS-17 to NS-20. Was: decide PCD-1 to PCD-6 in `research/lora-hub/RT-13-poc-starting-constraints.md`, then rewrite the POC-1b goal and PH-1 around the stock MeshCore companion. PCD-1 to PCD-6 stay open, and the path does not wait for them. | Owner, then Claude | None | Not applicable. |
| NS-17 | Done 2026-12-14. MP-1: the Mac simulator takes live packets from the stock MeshCore node on the M2. No flash. | Claude with the board | The owner accepts that the phone app loses the node while the Mac holds it (OWN-4 in `research/lora-hub/RT-15-next-step-sketches.md`) | A public channel message from the air shows on the simulator's `/messages` page. |
| NS-18 | Done 2026-12-14, with a phone and a Mac as the two browsers. The results are in [`research/lora-hub/MP-2-two-forks-on-the-m2.md`](../../../research/lora-hub/MP-2-two-forks-on-the-m2.md). MP-2: flash the two forks that serve a chat page from the M2, and record the results. | Claude with the board; the owner with two phones | The image on the board is saved with its settings (SH-1 in RT-15) | Two phone browsers read the same new message from the M2's own network, or the stop rule of MP-2 applies. The results are in `research/`. |
| NS-19 | Stopping point met 2026-12-14. The board test program starts on esp-hal 1.2.2 when the esp toolchain is version 1.97.0.0, so the port needs no version move. oxymesh starts on the M2 as a repeater, receives mesh packets, and a second radio decodes its advert. Open: the offer of the M2 board file to the port, on the owner's approval. The results are in [`research/lora-hub/MP-3-oxymesh-on-the-m2.md`](../../../research/lora-hub/MP-3-oxymesh-on-the-m2.md). MP-3: run the Rust MeshCore port oxymesh on the M2, then offer the board to that project. | Claude; the owner approves each public action | NS-18 for the board; its first step can run earlier | The port's start-up line and one received packet are in the serial log, or the stop rule of MP-3 applies. |
| NS-20 | Done 2026-12-15: a phone on the M2's hotspot read a public channel message that the M2's radio heard; see the MP-4 result in `docs/lora-hub/lora-hub-tracker.md`. MP-4: run the repo's Rust hub on the M2 with a port's protocol crate in place of the hub's own parser. | Claude | None now | A phone on the M2's own hotspot reads a message that the M2's radio heard, or the stop rule of MP-4 applies. |

## Decisions that wait on the owner

The options come from the repo unless marked "proposed".

| ID | Decision | Options |
|---|---|---|
| PD-1 | Keep or exchange the display board | Decided 2026-12-15: keep it. The board is V1.2 with a v1.3 chip, so it uses the esp-idf std path (RT-3 section 7). The other option was a V2.0 board (v3.x chip, one Rust stack). |
| PD-2 | DEC-4: display board stack and GUI toolkit | Decided 2026-12-15: Rust `std` on ESP-IDF v5.5.2 with LVGL 9.5 through `lv_bevy_ecs`; C only for Espressif's panel and touch components. Results: RT-6, "POC-2 proof results". Other options: Rust calling Elecrow's C board files with LVGL 8.4 (ran; under 2 frames a second as Elecrow sets it up), C only, Slint and `oxivgl` (not tried). esp-hal and Embassy cannot run on the kept board (PD-1). |
| PD-3 | Which Waveshare unit for PWR-3 | Model (B) with a built-in 10,000 mAh Li-Po, or model (C) with three 18650 cells (about 7,800 mAh, bought separately). Both are surveyed in `research/lora-hub/two-board-hub/RT-9-battery-options.md`; the survey recommends (B), with three bench tests (low-load shutoff, idle drain, charge time). |
| PD-4 | OQ-4: what the firmware must know about power | Battery voltage only (fits PWR-3), or charge source and level (PWR-5, BQ25798 class). |
| PD-5 | POC-1b: does the message store survive a restart? | Decided 2026-12-13: not in POC-1b. The store stays in RAM; storage that survives a restart waits for a later phase. |
| PD-6 | POC-1b: live packets as test data in a public repo | Decided 2026-12-13: synthetic only. Live captures stay in the git-ignored `local/` folder; the repo gets only packets the encoder builds with invented names. |
| PD-7 | POC-1b: scope for buttons and settings | Run RT-10 CHK-1 to CHK-6 as checks only (RT-10, "Checks for POC-1b"), or build the menu in POC-1b (proposed). The confirm step for "hotspot off" must give the menu steps. |
| PD-8 | Hotspot password | Decided 2026-12-19 by the owner ("secure WPA2 is the default"): a password. The LoRa Hub's build feature `hotspot-password` (LF-9) is now a default feature; an open network needs a build with `--no-default-features`. The earlier planning default was an open network with an invented name. |
| PD-9 | Clock source | Time from message timestamps, or "N min ago" from uptime only (architecture, "A clock"). |
| PD-10 | RT-7 app model | OPT-1 to OPT-7. The research fit is OPT-1: a built-in reader with content built on a computer. |
| PD-11 | CF-3 follow-ups before posting | Q2 rate limits (examples in CF-3: 3 s between sends, 30 s per user), Q3 channels (Public, a hub channel, or both), Q4 a warning against real names. |
| PD-12 | Repeater | Client only, or client and repeater. Decide after POC-1b measures power (RT-4). |
| PD-13 | RT-2 serial protocol between the boards | In two parts. Control (screen, brightness, sleep, wake, status): a line protocol is built and tested on the display board side at 115,200 baud (RT-17, display board power, "The P4 side"); the core board side is not written, and no second device was wired, so it is not yet a decision. Content: TBD (Brandon to fill). RT-7 sketches "the core board asks for a page by ID and relays the bytes". |
| PD-14 | Survival content and localization | SC-2 to SC-12 in RT-5, and the RT-11 decisions. |
| PD-15 | Parked repo items | Branch protection on `main`; correct the POC-1 design spec, which lists a `screen` module that does not exist; a forced light theme on the sequence diagram. Each: do or leave. |
| PD-16 | When to release `0.1.0-beta.1` | After the first build runs on the core board (development guide, version table), or when POC-1b is done (proposed). |
| PD-17 | The `/debug` page on the real hub | Decided 2026-12-13: off by default. The firmware turns the teaching output on only when built with `--features teaching`. Unscheduled follow-up: admin permissions, so that only an admin can see `/debug` and change settings. |
