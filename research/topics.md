# Research topics

Findings go in one file per topic in this folder.

## Terms

| Term | Meaning |
|---|---|
| Core board | The small always-on board (Elecrow ThinkNode M2 for now) |
| Display board | The 7" touchscreen board (Elecrow CrowPanel Advanced 7", ESP32-P4) |
| Core mode | Only the core board runs. The display board is powered off. |
| Expanded mode | Both boards run. The display board adds the touchscreen, apps and large content. |
| Standby | Core mode with the hotspot off. LoRa still listens and stores messages. |

## Topics

| ID | Question | Decides | State |
|---|---|---|---|
| RT-1 | Which board hosts the Wi-Fi hotspot, and does it stay up in core mode? | The core board chip | Decided: the core board hosts it. Standby is a later improvement. |
| RT-2 | How do the two boards talk, and how does the core board cut power to the display board? | Wiring, protocol, wake time | Pattern chosen (serial link and a load switch). Proof in POC-2. The display board side of the link is built and tested in RT-17 (display board power). |
| RT-3 | Does Rust work on the ESP32-P4 for display, touch, SD and Wi-Fi through the ESP32-C6? | Rust stack for the display board | Research done 2026-12-12 (`RT-3-rust-on-esp32-p4.md`). Board read 2026-12-15 (RT-3 section 7): board V1.2, chip revision v1.3, so esp-hal does not run on it; screen and touch work in C on ESP-IDF v5.5.2. PD-1 decided 2026-12-15: keep the board. PD-2 (DEC-4: display board stack and GUI toolkit) decided 2026-12-15: Rust `std` on ESP-IDF; board init runs in Rust, with Espressif's panel and touch components in C (RT-3 section 7). Radio proof 2026-12-16 (RT-3 section 8): the ESP32-C6 answers over SDIO with esp-hosted 2.12.3, and Wi-Fi and BLE each found devices in one scan. |
| RT-4 | Which MeshCore Rust code can be reused, and can one node be client and repeater? | Build on an existing port or write new | First check done (`RT-4-meshcore-rust-reuse.md`). Owner's call (2026-12-12): client only for now; decide repeating after POC-1b measures power. |
| RT-5 | What are the hub services and the offline content format? | Storage and web server design | Core features set (CF-1 to CF-7). Decided 2026-12-13 (SC-1c, replaces the 2026-12-12 answer to wait for the SD card): two tiers from one source folder. Review of content and integration in `RT-5-survival-content-integration.md`. Open: SC-2 to SC-12 wait for the owner. |
| RT-6 | Which GUI toolkit for the display board? | UI code, memory budget | Research done 2026-12-12 (`RT-6-gui-toolkit.md`). PD-2 (DEC-4: display board stack and GUI toolkit) decided 2026-12-15: LVGL 9.5 through `lv_bevy_ecs`. Proofs P-1 to P-5 ran on the board (RT-6, "POC-2 proof results"). |
| RT-7 | How do apps load from the SD card? | The app model | Research done 2026-12-12 (`RT-7-apps-and-content-from-sd.md`). OPT-1 proposed, not decided. Open checks (RT-7 CHK-1 to CHK-4): the board and chip revision in hand, the SD wiring, SD read speed at 10 and 40 MHz, and the serial link speed at 921,600 baud and higher (also feeds RT-2). |
| RT-8 | E-paper or small screen for core board status? | Core board choice | Open. The M2 has an OLED. |
| RT-10 | Which settings are essential, and which control changes each one: buttons on the core board, or a page over Wi-Fi? | Core board buttons, the settings pages | Decided 2026-12-12 (control scheme): all four settings (hotspot, radio, screen, wake the display board) go through a menu on the OLED, driven by the FUNCTION button (research in `RT-10-button-controls.md`, option A). A page may switch the hotspot off after a confirm step that gives the menu steps to bring it back. Open: option E (the PWR button for the screen) and the board checks RT-10 CHK-1 to CHK-6, mainly whether a short PWR press reaches the firmware. Risk: the hotspot restore needs a working OLED. |
| RT-9 | How does the hub store energy, take charge from several sources, and feed both boards? | Battery and charger hardware | Requirements and owner answers in `RT-9-power-design.md`. Design PWR-3 chosen 2026-12-12 (`RT-9-battery-options.md`). Open: Waveshare model (B, 10,000 mAh Li-Po; surveyed 2026-12-13 and recommended) or (C, three 18650 cells, about 7,800 mAh); OQ-4; the three checks that decide whether PWR-3 holds (the M2 power path, the CrowPanel 430 mA figure, the core board's lowest average draw against the low-load shutoff). |
| RT-11 | Localization (i18n and l10n): how does the hub show and accept text in more than one language, on three screens, inside its byte and memory limits? | See `RT-11-localization.md` (decisions L10N-n) | Open: L10N-1 to L10N-12 wait for the owner. Recommendations in `RT-11-localization-recommendations.md`; TR-1 (filter direction-control characters) needs no language choice. |
| RT-12 | Which MeshCore node role and deployment pattern fits the hub, and should the hub interoperate with it, run stock firmware beside it, or switch to it? | Firmware path, mesh identity, room server support | MC-1 direction 2026-12-13: no new client type; run stock MeshCore companion code and add the hub on top (C-1 on one board, or PATH-B if the memory check fails). The research recommendation to keep the Rust client is set aside. MC-2 to MC-5 open. Update 2026-12-13 (owner): "client type" means a mesh role (companion, repeater, bridge), not the stock C++ code base. A Rust port of MeshCore is thus allowed; the hub's own parser on the device stays on hold. The current path is in [`docs/plan-m2-path.md`](../docs/plan-m2-path.md). |
| RT-13 | What underlying constraints should the POC start with, so the hub reuses available software and does not become a one-off? | POC-1b scope, firmware stack | Advice in `RT-13-poc-starting-constraints.md`: constraints PC-1 to PC-10, gaps GAP-1 to GAP-4. Open: PCD-1 to PCD-6 wait for the owner. The memory check (TST-3) ran on 2026-12-13 (BRD-12 in the pins file). The path of 2026-12-13 does not wait for PCD-1 to PCD-6, and it keeps the Rust code that RT-13 retires. |
| RT-14 | How common is Rust firmware, and what changes if the always-on core moves to an ARM Cortex-M chip such as the nRF52? | The core board chip, when the hotspot is on, where Rust runs | Research done 2026-12-13 (`RT-14-cortex-m-core-and-rust.md`). Open: ARD-1 to ARD-3 wait for the owner. [`docs/scope-analysis.md`](../docs/scope-analysis.md) checks RT-13 against the owner's intent and gives an order for the decisions. |
| RT-15 | What is the next step for each open development effort, with one board (the M2) in hand? | The order of work on the core board | Sketches done 2026-12-13 (`RT-15-next-step-sketches.md`): efforts EFF-1 to EFF-8, shared steps SH-1 to SH-9, corrections COR-1 to COR-6. The owner chose a path on 2026-12-13: SH-6, then EFF-3, EFF-4 and EFF-2. The plan is [`docs/plan-m2-path.md`](../docs/plan-m2-path.md). Open: OWN-1 to OWN-4 wait for the owner. |
| RT-17 | How far can firmware bring down the display board's power use, and can the core board control it? | Display board power states, the link protocol, the load switch against deep sleep | Research and board runs done 2026-12-15 (`RT-17-display-board-power.md`). Every state returns to a drawn screen. Light sleep wakes in about 0.2 s, deep sleep and a cold start in about 4.6 s. Deep sleep and a cold start now take about 3.4 s (RT-19, display firmware flash layout, fonts and boot time). Stand-alone power done 2026-12-16: the board dims after 30 s, turns its screen off after 2 min and then sleeps by itself; a stand-in touch brings the screen back in about 0.2 s. A finger has not yet proved the touch wake. All current figures are estimates; the owner's checks (ME-1 to ME-9) are listed there. |
| RT-18 | Which faults leave the display board dark or in a reset loop, and does the firmware recover by itself? | The display firmware's fault handling, the link protocol's sleep replies | Code and board runs done 2026-12-16 (`RT-18-display-fault-recovery.md`). A hang, an assert and a panic reset the chip; a missing touch controller, a corrupt font file and three abnormal resets in a row no longer stop it; every sleep has a wake timer, and the link answers `ERR sleep` to a sleep that it refuses. Open: a dead panel is still a reset loop. |
| RT-19 | Which flash layout can the display firmware keep, how does a build choose its fonts, and which fixed boot costs can go? | The display board's partition table, the font file format, font sets, boot time | Code and board runs done 2026-12-16 (`RT-19-display-flash-layout-and-boot.md`). Two 4 MB app slots, a `fonts` partition found by name, a reserved `storage` partition. The font file is checked before use. The default font set is 1.32 MB. The screen is drawn 3.27 s after reset, was 4.54 s. |
| RT-20 | How fast does the display firmware draw a scrolling text and answer a drag, and where does the frame time go? | The render budget of a reader view, the draw buffer, the touch read period, font memory | Board runs done 2026-12-16 (`RT-20-display-render-baseline.md`). A fast scroll takes 44.8 ms a frame with the bitmap font and 68.5 ms with a TrueType font; 48.5 ms without kerning. The letters are 37 of the 45 ms. LVGL lays out 196 KB of TrueType text in about 6 s. No setting changed. |

## Other open items

| Item | Where |
|---|---|
| POC-1b hardware unknowns PROB-1 to PROB-7: LED pin, GPIO48, battery divider, GPS pins, power latch, PSRAM, ADC2 reads with Wi-Fi on. | `POC-1b-m2-pins-and-radio-preset.md` |
| The esp-radio version that matches esp-hal 1.2.x (1.0.0-rc.0 is the newest; 1.0.0-beta.1 is old). Update 2026-12-14: images on esp-hal 1.2.3 do not start on the M2 (BRD-11), and the firmware moves to the esp-hal 1.3.0 version set with `esp-radio` 1.0.0-rc.0 (SH-8 in RT-15). Second update 2026-12-14: esp-hal 1.2.3 starts on the M2 when the esp toolchain is version 1.97.0.0 (`MP-3-oxymesh-on-the-m2.md`). The move is now one of two ways. The other way, not tested yet, keeps `firmware/` on esp-hal 1.2.x and builds it with esp toolchain 1.97.0.0. | `POC-1b-m2-pins-and-radio-preset.md`, Q5 |
| Phases, next steps and pending decisions. | [`docs/roadmap.md`](../docs/roadmap.md) |

## Core features

| ID | Feature |
|---|---|
| CF-1 | MeshCore node that receives and stores public channel messages |
| CF-2 | Hotspot with a landing page that phones reach without an app |
| CF-3 | Shared message page: any phone reads stored public messages and posts. Read-only in POC-1; decided 2026-12-12: a post from a phone goes out as `HubName: TypedName: text` (research in `CF-3-post-names.md`). Open before posting: CF-3 Q2 (rate limit per phone and per hub), Q3 (which channels phones may post to), Q4 (a warning not to type a real name), and the typed-name length cap with removal of `:`, `[`, `]`. |
| CF-4 | Survival info as static text pages. Decided 2026-12-13 (SC-1c): two tiers from one source folder, a text set in core board flash and a larger pack on the display board's SD card. |
| CF-5 | Status page: battery, mesh neighbors, last message heard, clock |
| CF-6 | Small-screen status: unread count and battery |
| CF-7 | Wake the display board (switch to expanded mode) |
