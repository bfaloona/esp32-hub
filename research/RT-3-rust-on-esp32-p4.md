# RT-3: Rust on the ESP32-P4
Status: research done 2026-12-12. Board read 2026-12-15 (section 7): chip revision v1.3, so the esp-hal path does not run on the board in hand. The Rust `std` path ran on the board on 2026-12-15 (section 7).

Question: does Rust work on the ESP32-P4 for display, touch, SD and Wi-Fi through the ESP32-C6? The answer decides the Rust stack for the display board (Elecrow CrowPanel Advanced 7", ESP32-P4).

Sources were read on 2026-12-12 unless a row gives another date. Dates in the tables are the dates of the source (release, commit, issue or post). Some GitHub dates are in UTC and can show 2026-12-13.

## Short answer

| Path | Answer |
|---|---|
| esp-hal (no_std) + Embassy | Display, touch, SD and UART work on a similar board (same panel controller and touch controller, chip revision v3.2). Wi-Fi through the C6 is not yet usable. Chip revisions below v3.0 do not run at all. |
| esp-idf (std) | Every feature has a working driver, including Wi-Fi through the C6 with `esp_wifi_remote`. It runs on v1.x and v3.x silicon. It is a second stack beside the core board's esp-hal stack. |
| Mixed C + Rust | Rust app on esp-idf-sys that calls Elecrow's or Espressif's C components (panel, touch, esp_hosted). One public Rust project runs this way on a P4 board with a C6 today. |

## 1. esp-hal (no_std) on the ESP32-P4

### Versions and dates

| Item | Fact | Source |
|---|---|---|
| First P4 release | esp-hal v1.2.0-rc.0 (2026-08-24) has "Initial ESP32-P4 (chip revision v3.0+) support", plus GPIO, UART, I2C, SPI, DMA, USB Serial/JTAG, MIPI-DSI, SDMMC, sleep and PSRAM entries. | https://github.com/esp-rs/esp-hal/blob/main/esp-hal/CHANGELOG.md (v1.2.0-rc.0 section, lines 400 to 662) |
| Stable release | esp-hal v1.2.0, 2026-09-01. | Same CHANGELOG, https://github.com/esp-rs/esp-hal/releases |
| Latest release | esp-hal v1.3.0, 2026-12-07 (crates.io 2026-12-08). Adds P4 code in PSRAM, PPA SRM, JPEG, camera, RGB and I8080, TWAI, TRNG, temperature sensor. Fixes light sleep that corrupted PSRAM (#6988). | Same CHANGELOG (v1.3.0 section, lines 22 to 385); https://crates.io/crates/esp-hal |
| Embassy | esp-rtos 0.5.0 (2026-12-08) has an `esp32p4` feature and an `embassy` feature. A P4 project runs Embassy through esp-rtos 0.4.0. | https://github.com/esp-rs/esp-hal/blob/main/esp-rtos/Cargo.toml; https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples/blob/main/Cargo.toml |
| Toolchain | Target `riscv32imafc-unknown-none-elf`. This is RISC-V, so stable Rust and `rustup target add` are enough; the Xtensa toolchain from espup is not needed for this board. | https://github.com/esp-rs/esp-hal/blob/main/README.md (supported devices table); the P4 example project builds with stable Rust: https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples |
| Chip revision | "Revisions below v3.0 are not supported." Requests for v1.3 support were closed as not planned (2026-07-11, 2026-08-24). | https://github.com/esp-rs/esp-hal/blob/main/README.md; https://github.com/esp-rs/esp-hal/issues/5880; https://github.com/esp-rs/esp-hal/issues/6179 |
| Build setting | Flash operations, light and deep sleep on the P4 need esp-hal built at `opt-level` 2 or 3. At 0 or 1 they panic. | CHANGELOG v1.3.0, line 143 |
| Unstable APIs | esp-hal marks DSI, SDMMC, PSRAM, sleep and DMA on the P4 as partial. A P4 project pins esp-hal with `~` because its display, SD and DMA code use the `unstable` feature, which can change in minor releases. | https://github.com/esp-rs/esp-hal/blob/main/esp-metadata/devices/esp32p4/soc.toml; https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples/blob/main/README.md |

### Peripheral status (from esp-hal's own P4 metadata, main branch, 2026-12-12)

"Supported" and "partial" are esp-hal's words. Each partial driver has a "feature completeness" issue that lists what is missing (all opened 2026-11-10).

| Peripheral | esp-hal status | What is missing or notable | Source |
|---|---|---|---|
| GPIO | Supported | | soc.toml; issue #6758 |
| UART | Supported | LP UART and UART DMA (UHCI) are partial. | soc.toml; issue #6782 |
| I2C master | Supported | | soc.toml; issue #6760 |
| SPI master | Supported | | soc.toml; issue #6776 |
| SDMMC / SDIO host | Partial | Supports 2 slots, 1/4/8-bit bus, SDIO interrupts, DMA, async; implements `sdio::MmcBus`. Missing: DDR, UHS-I, delay-line tuning. Has a P4 hardware-in-loop test. Both slots share one transfer engine. Init always turns on LDO4 at 3.3 V (#6572). | https://github.com/esp-rs/esp-hal/issues/6774; https://github.com/esp-rs/esp-hal/issues/6572; https://github.com/esp-rs/esp-hal/blob/main/esp-hal/src/sdmmc/mod.rs |
| MIPI-DSI | Partial | 1 or 2 lanes, DBI commands, DPI video in RGB565 and RGB888, frame buffers, VSYNC wait (blocking and async). Missing: RGB666, non-burst video modes, APLL clock, hardware-in-loop test. | https://github.com/esp-rs/esp-hal/issues/6769 |
| PPA and 2D-DMA | Partial | PPA SRM (scale, rotate, mirror) added in v1.3.0 (#6840). | soc.toml; CHANGELOG v1.3.0 |
| PSRAM | Partial | Hex PSRAM, DMA to and from PSRAM, octal timing tuning work. Missing: ECC, execute-in-place. | https://github.com/esp-rs/esp-hal/issues/6773 |
| USB | Partial | USB Serial/JTAG, USB OTG FS and HS are partial. | soc.toml; issues #6785, #6786, #6787 |
| Sleep | Partial | Light and deep sleep. Deep-sleep wake: timer, EXT1 and the LP-pin path. Digital GPIO wake and UART wake: light sleep only (CHANGELOG #5804, #5901, #5931, #6060). Missing: deep-sleep wake stub, light sleep with peripheral power-down, any hardware-in-loop sleep test. | https://github.com/esp-rs/esp-hal/issues/6743 |
| LEDC (PWM) | Not supported | The Elecrow code dims the backlight with LEDC on GPIO31. With esp-hal the backlight is on/off only, unless SDM or RMT (both partial) can drive it. Not tried. | soc.toml line 391 |
| Wi-Fi | None on the chip | The P4 has no radio. esp-radio has no `esp32p4` feature (it has `esp32c6`, `esp32s3` and others). | https://github.com/esp-rs/esp-hal/blob/main/esp-radio/Cargo.toml |

### esp-hal display and touch code that exists

| Code | What it shows | Source |
|---|---|---|
| esp-hal QA example `lcd-mipi-dsi` | Code written for the EK79007 1024x600 DSI panel on the ESP32-P4-Function-EV-Board v1.5: 2 lanes at 1000 Mbps, RGB565, frame buffer in PSRAM, DSI PHY powered from on-chip LDO3. A run was not seen. The Elecrow board uses the same panel controller. | https://github.com/esp-rs/esp-hal/blob/main/examples/qa/src/bin/lcd-mipi-dsi.rs |
| ESP32-P4X-Function-EV-Board Rust examples (one-person project, created 2026-11-10) | esp-hal 1.2.x + Embassy on chip revision v3.2: EK79007 display from PSRAM, GT911 touch over I2C, microSD in 4-bit mode at 40 MHz with `sdio` and `embedded-sdmmc`, Ethernet. No Wi-Fi demo. | https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples |

## 2. The std path: esp-idf-sys, esp-idf-hal, esp-idf-svc

The three crates moved into one repository, https://github.com/esp-rs/esp-idf (2026-09-18).

| Item | Fact | Source |
|---|---|---|
| Target | `riscv32imafc-esp-espidf`, Tier 3, nightly Rust with `build-std`. | https://doc.rust-lang.org/rustc/platform-support/esp-idf.html |
| esp-idf-sys builds for the P4 | Yes. 0.37.0 (2026-03-09) added bindings for `esp_lcd_mipi_dsi.h`, `esp_ldo_regulator.h`, `esp_wifi_remote` and `esp_hosted`. 0.37.1 (2026-03-10) fixed P4 compile errors. Latest 0.39.0 (2026-11-23). | https://github.com/esp-rs/esp-idf/blob/main/esp-idf-sys/CHANGELOG.md |
| ESP-IDF version | The native builder defaults to ESP-IDF v5.5.5. Set it in the project to match the chip revision (next row). | https://github.com/esp-rs/esp-idf/blob/main/esp-idf-sys/BUILD-OPTIONS.md |
| ESP-IDF and chip revision v3.x | "When using ESP32-P4 chip revision v3.x, you must upgrade ESP-IDF to v5.5.3 or later, or v6.0 or later, and rebuild the firmware." v1.x and v3.x chips cannot share one image. (ESP32-P4 Chip Revision v3.x User Guide v1.1, 2026-08, section 2.1.2.) | https://documentation.espressif.com/esp32-p4-chip-revision-v3.x_user_guide_en.pdf |
| ESP-IDF and chip revision v3.2 with an external 32 kHz crystal | Minimum ESP-IDF v5.5.5 or v6.0.1. With an older version, slow clock detection at boot can take too long and cause repeated LP watchdog resets. Elecrow's V2.0 code uses 5.5.4 (RT-6). Whether this board has the crystal and selects it is not known. (Advisory AR2026-004, 2026-05-15, read 2026-12-13.) | https://documentation.espressif.com/AR2026-004_Compatibility_Advisory_for_ESP32-P4_Chip_Revision_v3.2_EN.html |
| Old silicon | "Instruction access fault" on boot is caused by flashing a v3.x build on a chip below v3.0. Fix: set the minimum revision in sdkconfig. | https://github.com/esp-rs/esp-idf-sys/issues/376 |
| MIPI-DSI | esp-idf-hal 0.46.0 (2026-03-09) added an LCD driver with DSI and LDO support for the P4. 0.47.0 (2026-09-15) added ESP-IDF 6.1 DSI bus flags. The EK79007 init sequence is in a C component (`espressif/esp_lcd_ek79007`), or the app sends it as DBI commands. | https://github.com/esp-rs/esp-idf/blob/main/esp-idf-hal/CHANGELOG.md; https://github.com/esp-rs/esp-idf/blob/main/esp-idf-hal/src/lcd.rs |
| GT911 touch | No Rust wrapper. Use the I2C driver from Rust, or the C component `espressif/esp_lcd_touch_gt911` (1.2.2, "supports all targets") through `extra_components`. | https://components.espressif.com/components/espressif/esp_lcd_touch_gt911 |
| SDMMC | esp-idf-hal has an SD card driver (0.45.0) and a fix for ESP-IDF 5.5+ (0.46.0). | esp-idf-hal CHANGELOG |
| Wi-Fi through the C6 | esp-idf-svc 0.52.0 (2026-03-09): "This chip has no radio, but can use wifi via esp_wifi_remote." The pull request shows a P4 log with a station connect. | https://github.com/esp-rs/esp-idf/blob/main/esp-idf-svc/CHANGELOG.md; https://github.com/esp-rs/esp-idf-svc/pull/640 |
| Extra components | `esp_hosted`, `esp_wifi_remote` and panel drivers come in as `remote_component` entries in `Cargo.toml`. | https://github.com/esp-rs/esp-idf/blob/main/esp-idf-sys/BUILD-OPTIONS.md |

## 3. Wi-Fi through the ESP32-C6 (esp-hosted)

### Rust support

| Path | State | Source |
|---|---|---|
| no_std | `embassy-net-esp-hosted` speaks esp-hosted-fg and esp-hosted-mcu. An SDIO interface was merged on 2026-06-27 and runs on top of the `sdio` crate's `MmcBus`, which esp-hal's SDMMC slot implements. It is not released: crates.io has 0.3.0 (2026-03-20) without it. It supports packet mode only, and the PR says it is "not compatible with streaming-mode SDIO in esp-hosted-mcu just yet". Not found in these searches: any project that runs it on a P4. | https://github.com/embassy-rs/embassy/blob/main/embassy-net-esp-hosted/src/iface/sdio.rs; https://github.com/embassy-rs/embassy/pull/6424; https://crates.io/crates/embassy-net-esp-hosted |
| no_std, co-processor default | esp-hosted-mcu uses stream mode by default (`CONFIG_EH_TRANSPORT_CP_SDIO_STREAMING_MODE`). The no_std path needs a C6 firmware built in packet mode. | https://github.com/espressif/esp-hosted-mcu/blob/main/docs/design/sdio.md |
| std | Works on P4 boards through `esp_wifi_remote` and `esp_hosted` (see section 2). | esp-idf-svc PR 640; ha-kiosk below |

### What the C6 on this board runs

| Fact | Source |
|---|---|
| A V1.0 board shipped with esp_hosted v2.3.0 on the C6. Its owner reports Wi-Fi drops after a few minutes and SDIO OTA update failures (2026-02-15). The C6 UART pads are under the screen (reply, 2026-02-23). | https://community.home-assistant.io/t/esp32-c6-co-processor-firmware-on-the-crowpanel-7-esp32-p4/986735; https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/issues/5 |
| Elecrow publishes C6 firmware V2.12.3 dated 2026-04-08 and a guide to update the C6 from the P4 over SDIO. | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/master/example/CrowPanel_Advance_ESP32-P4%20Display_Firmware_Upgrade_Guide |
| A community tool updates the C6 over SDIO OTA on CrowPanel Advanced P4 boards (5", 7", 9", 10.1"). | https://github.com/mverch67/crowpanel-advanced-p4-c6-upgrade |
| Elecrow's V1.0 Wi-Fi example (ESP-IDF 5.4.2) uses host `esp_hosted` ~2.7.0 (2.7.4 locked), `esp_wifi_remote` ^0.16.1, SDIO slot 1, a **1-bit bus** (CMD IO19, CLK IO18, D0 IO14, D1 IO15), C6 reset on IO32, and host RX streaming mode. | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/master/example/V1.0/idf-code/Lesson17-Wi-Fi_function/ESP32_P4-station (`sdkconfig`, `sdkconfig.defaults`, `main/idf_component.yml`) |
| The C6 firmware version and its SDIO mode on a V2.0 board. | Needs the display board (POC-2). The V1.2 board in hand: version 2.12.3, streaming mode (section 8). |

## 4. Rust on the P4 today

| Project | Stack | What it proved | Source |
|---|---|---|---|
| esp-hal QA example | esp-hal, no_std | Code for the EK79007 1024x600 DSI panel with frames from PSRAM. A run was not seen. | https://github.com/esp-rs/esp-hal/blob/main/examples/qa/src/bin/lcd-mipi-dsi.rs |
| ESP32-P4X-Function-EV-Board Rust examples (2026-11) | esp-hal 1.2 + Embassy | Demos for PSRAM 32 MB, EK79007 display, GT911 touch, microSD 4-bit, Ethernet, audio. The README shows bring-up output from a v3.2 chip (PSRAM test, GT911 found at 0x5D). Not Wi-Fi. | https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples |
| ha-kiosk (2026-08 to 2026-11) | esp-idf-svc 0.52/0.53 (std) + C BSP + `esp_hosted` and `esp_wifi_remote` | A Home Assistant wall panel on a third-party P4 board with a C6: DSI display and touch through a vendored C BSP, Wi-Fi station and setup access point through the C6. Built for v1.x silicon (`CONFIG_ESP32P4_REV_MIN_100`). | https://github.com/mbround18/ha-kiosk |
| Xila (platforms repo, 2026-12) | esp-hal 1.3.0 | Has a board target for the P4 Function EV board (revision v3.0+) with PSRAM heap, UART console and ADC. Display and SD card are set to `None`; no Wi-Fi. Code read only. | https://github.com/xila-project/platforms/blob/main/examples/boards/esp32-p4-function-ev-board/src/firmware.rs |
| embedded-devkit (one-person project, created 2026-11-27) | Own Rust crates, no Espressif SDK | Targets P4 revisions **before** v3 and the M5Stack Tab5. Has its own DSI code. Not read in depth. | https://github.com/Hiroki-Kawakami/embedded-devkit |
| esp-devkit (one-person project) | Rust in an ESP-IDF build | Has a Rust esp-hosted 2.12 SDIO link behind the IDF `esp_wifi_remote` API. Not read in depth. | https://github.com/Hiroki-Kawakami/esp-devkit/tree/main/libs/bsp_rs/src/driver/esp_hosted |
| EspressoOS | Rust, no ESP-IDF | ESP32-S3 only. Nothing proved for the P4. | https://github.com/JorgeGBeltre/EspressoOS |

Not found in these searches: a Rust project on the Elecrow CrowPanel Advanced P4.

## 5. Matrix

Cell values: Works, Partial, Not yet, Unknown. "Similar board" means the ESP32-P4X-Function-EV-Board: same EK79007 panel controller, GT911 touch and chip revision v3.2, different pins. Nothing in this table ran on the Elecrow board.

| Feature | esp-hal (no_std) | esp-idf (std) | Mixed C + Rust |
|---|---|---|---|
| Display (EK79007, DSI) | Works on a similar board. Backlight on/off only (no LEDC). Driver unstable, no hardware-in-loop test. [QA example; P4X EV examples; #6769] | Partial: DSI bus and DPI panel are wrapped; EK79007 init must come from the app or the C component. [esp-idf-hal 0.46.0 CHANGELOG] | Works: Elecrow C example with `esp_lcd_ek79007`; ha-kiosk runs a DSI panel from Rust through a C BSP. [Elecrow Lesson07; ha-kiosk] |
| Touch (GT911, I2C) | Works on a similar board. I2C is a stable driver. [P4X EV examples; soc.toml] | Partial: I2C driver present; no Rust GT911 project on P4 std found. [esp-idf-hal CHANGELOG] | Works: Elecrow C example with `esp_lcd_touch_gt911`; ha-kiosk touch through the C BSP. [Elecrow Lesson05; ha-kiosk] |
| SD card | Partial: works on a similar board in 4-bit mode at 40 MHz. The Elecrow code uses slot 0, 1-bit, 10 MHz on other pins (esp-hal supports 1-bit). LDO4 is forced to 3.3 V on init. [P4X EV examples; #6774; #6572; Elecrow Lesson08] | Works: SD card driver, fixed for ESP-IDF 5.5+. [esp-idf-hal 0.45.0, 0.46.0] | Works: Elecrow C example (1-bit, IO43/44/39). [Elecrow Lesson08] |
| Wi-Fi via the C6 | Not yet: SDIO transport unreleased, packet mode only, no P4 user found, C6 reflash to packet mode likely needed. [embassy PR 6424; esp-hosted-mcu sdio.md] | Works on other P4 boards through `esp_wifi_remote`. [esp-idf-svc 0.52.0; PR 640; ha-kiosk] | Works: Elecrow C example; factory C6 v2.3.0 reported to drop Wi-Fi. [Elecrow Lesson17; HA forum thread] |
| UART link to the core board | Works: UART is a stable driver. Header pins: Needs the display board (POC-2). [soc.toml] | Works: esp-idf-hal exposes UART2 to UART4 on the P4 (0.47.0). [esp-idf-hal CHANGELOG] | Works: Elecrow UART example. [Elecrow Lesson04] |
| Deep sleep | Partial: deep-sleep wake by timer, EXT1 and LP pins; no hardware-in-loop sleep test. [#6743; esp-hal CHANGELOG] | Works per the ESP-IDF docs (sleep API called through esp-idf-sys); no Rust P4 project seen using it. [ESP-IDF sleep modes page] | Works per the ESP-IDF docs; no project seen. [ESP-IDF sleep modes page] |

Power-off of the whole display board comes from the core board's load switch (RT-2). It is hardware and is the same on every path, so a cold boot time matters more than P4 deep sleep.

Chip revision limit by path:

| Chip revision | esp-hal (no_std) | esp-idf (std) | Mixed C + Rust |
|---|---|---|---|
| Below v3.0 | Does not run. [esp-hal README] | Runs with a v1.x build. [esp-idf-sys #376] | Runs with a v1.x build. [ha-kiosk] |
| v3.0 or later | Runs. [esp-hal README] | Needs ESP-IDF v5.5.3+ or v6.0+. [Espressif v3.x guide] | Same as std. [Espressif v3.x guide] |

Sources for the bracketed short names:

| Short name | URL |
|---|---|
| QA example | https://github.com/esp-rs/esp-hal/blob/main/examples/qa/src/bin/lcd-mipi-dsi.rs |
| P4X EV examples | https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples |
| soc.toml | https://github.com/esp-rs/esp-hal/blob/main/esp-metadata/devices/esp32p4/soc.toml |
| #6769, #6774, #6572, #6743 | https://github.com/esp-rs/esp-hal/issues/6769, /6774, /6572, /6743 |
| esp-idf-hal CHANGELOG, esp-idf-svc 0.52.0 | https://github.com/esp-rs/esp-idf (`esp-idf-hal/CHANGELOG.md`, `esp-idf-svc/CHANGELOG.md`) |
| PR 640 | https://github.com/esp-rs/esp-idf-svc/pull/640 |
| embassy PR 6424 | https://github.com/embassy-rs/embassy/pull/6424 |
| esp-hosted-mcu sdio.md | https://github.com/espressif/esp-hosted-mcu/blob/main/docs/design/sdio.md |
| Elecrow LessonNN | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/master/example/V1.0/idf-code |
| HA forum thread | https://community.home-assistant.io/t/esp32-c6-co-processor-firmware-on-the-crowpanel-7-esp32-p4/986735 |
| ESP-IDF sleep modes page | https://docs.espressif.com/projects/esp-idf/en/stable/esp32p4/api-reference/system/sleep_modes.html |
| ha-kiosk | https://github.com/mbround18/ha-kiosk |
| esp-hal README | https://github.com/esp-rs/esp-hal/blob/main/README.md |
| esp-idf-sys #376 | https://github.com/esp-rs/esp-idf-sys/issues/376 |
| esp-hal CHANGELOG | https://github.com/esp-rs/esp-hal/blob/main/esp-hal/CHANGELOG.md |
| Espressif v3.x guide | https://documentation.espressif.com/esp32-p4-chip-revision-v3.x_user_guide_en.pdf |

## Conflicts with the board facts on file

An earlier project note (not in the repo) says the C6 link is 4-wire SDIO on IO14-17 and the UART1 header is RX IO48, TX IO47. The sources below disagree. The "Schematic check" below resolves CON-1 to CON-3 and part of CON-4 from the schematics. The board in hand must still confirm them (Needs the display board (POC-2)).

| ID | Item | On file | What the sources say | Source |
|---|---|---|---|---|
| CON-1 | C6 SDIO bus | 4-wire, IO14-17 | Elecrow's V1.0 Wi-Fi example uses a 1-bit bus: CMD IO19, CLK IO18, D0 IO14, D1 IO15, reset IO32. | Elecrow Lesson17 `sdkconfig.defaults` |
| CON-2 | SD card pins | Not on file | Elecrow's SD example uses slot 0, 1-bit, CLK IO43, CMD IO44, D0 IO39. A V1.2 hardware guide says the schematic labels IO14-19 as SD pins and calls this a schematic and code conflict. That guide states that an AI tool compiled it; give it low weight. | Elecrow Lesson08; https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/blob/master/Eagle_SCH%26PCB/1.2/readme.md |
| CON-3 | UART on IO47/48 | UART1 header | The same V1.2 guide says IO47/48 also go to the C6 UART. If so, the header and the C6 share these pins. The guide lists UART3-IN (IO33/34) as a 5 V side behind level shifters. | Same V1.2 readme |
| CON-4 | Board version | V2.0, revision v3.2 | Elecrow's V1.0 examples build for revision v1.x (`CONFIG_ESP32P4_REV_MIN_1`, max 1.99). The repository has schematics for V1.0 to V1.3 and V2.0. A V2.0 schematic exists and can be checked for CON-1 to CON-3 before the board arrives. | Elecrow Lesson07 `sdkconfig`; repository folder `Eagle_SCH&PCB/2.0` |

### Schematic check (2026-12-12)

The Eagle `.sch` files for V1.0, V1.1, V1.2, V1.3 and V2.0 were read as XML and the nets on the P4 (part U7) were traced. Source: the repository folder `Eagle_SCH&PCB` (https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/master/Eagle_SCH%26PCB). Nothing below ran on a board.

| ID | Result |
|---|---|
| CON-1 | Resolved. All five versions wire a 4-bit SDIO bus plus CLK and CMD from the P4 to the C6: CLK IO18, CMD IO19, data on IO14 to IO17. V1.0 has D0 on IO14 and D3 on IO17. V1.1 and later reverse it: D0 on IO17, D3 on IO14. The 1-bit bus in Elecrow's V1.0 example (D0 IO14) is a software choice that matches V1.0 wiring only. C6 enable is IO32. |
| CON-2 | Resolved. The microSD socket (J5) connects to IO43 (CLK), IO44 (CMD) and IO39 (D0) through series resistors, in all five versions. The "SD" pins on IO14 to IO19 are the C6 link (net names `SD2_*`), not the card. |
| CON-3 | Resolved for the P4 side. IO47 (TXD1) and IO48 (RXD1) go only to the 4-pin header J2 and two test pads, in V1.0 and V2.0. No net joins them to the C6. |
| CON-4 | Partly resolved. The P4 symbol is named `ESP32-P4NRW32` in all five versions. That name is a library symbol, not proof of silicon: Espressif's v3.2 part is `ESP32-P4NRW32X`. The proof is pad 54. In V1.0 to V1.3 pad 54 is not connected (symbol pin `NC`). In V2.0 pad 54 is on a net `VDD_HP`, fed from `VDD_1V2` through a 0 Ω resistor (R203), with 100 nF and 10 µF to ground. Chip revision v3.x changes pin 54 to the power pin VDD_HP_1, which needs this connection (CNX Software, 2026-03-23). Likely result: V1.x boards carry v1.3 chips and V2.0 boards carry v3.x chips. |

How to tell the version: the V2.0 board file prints `ESP32 P4-Advance HMI Display 7.0 V2.0` on the top silkscreen (layer 21). The CNX Software review shows the same label with `V1.0` on an earlier board. Confirm the chip with `espflash board-info`.

Sources for CON-4:

- Espressif PCN202600801 (v1.3 to v3.2 upgrade, v1.3 end of life): https://documentation.espressif.com/en/PCN202600801_ESP32-P4_Chip_Revision_v3.2_Upgrade_Chip_Revision_v1.3_Demand_Collection_and_EOL_Plan_Description.html
- CNX Software, 2026-03-23, on the v3.0 power rail: https://www.cnx-software.com/2026/03/23/esp32-p4-revision-3-0-gains-new-power-rail-requires-new-pcb-design-and-firmware/
- CNX Software review of the CrowPanel Advanced 7": https://www.cnx-software.com/2025/12/23/crowpanel-advanced-7inch-review-part-1-esp32-p4-hmi-ai-display-hands-on-with-lvgl-factory-firmware/

## 6. Lowest-risk path for POC-2

### Recommendation

Superseded for the board in hand: RISK-1 (chip revision below v3.0) happened (section 7). The recommendation below holds only for a board with chip revision v3.0 or later.

Use esp-hal (no_std) + Embassy for the display board in POC-2, and leave Wi-Fi on the display board out of POC-2.

| Reason | Source |
|---|---|
| RT-1 puts the hotspot on the core board, and POC-2 ends at the serial link. Display-board Wi-Fi is not shown to be on POC-2's critical path. Wi-Fi is the only feature where esp-hal is "Not yet". | research/topics.md (RT-1, RT-2); handoff note "Decisions (2026-12-12)" |
| Display, touch, SD and UART have esp-hal code on a board with the same panel controller, touch controller and chip revision. | P4X EV examples; esp-hal QA example |
| Same stack as the core board (esp-hal 1.x + Embassy). One toolchain style, one set of habits, and the P4 needs only stable Rust. | esp-hal README |

| Fallback | When |
|---|---|
| Std path with C components (the ha-kiosk pattern): esp-idf-svc + `esp_wifi_remote` + `esp_hosted`, Elecrow's C panel and touch drivers through `extra_components`. | The chip revision is below v3.0, or Wi-Fi on the display board becomes a requirement. Use ESP-IDF v5.5.3 or later for v3.x silicon. |

| Risk | Effect |
|---|---|
| RISK-1: chip revision below v3.0 | esp-hal does not run. Switch to the fallback. |
| RISK-2: esp-hal P4 drivers are unstable and partial | API changes in minor releases; pin esp-hal with `~`. |
| RISK-3: no LEDC | Backlight is on/off only until SDM or RMT dimming is tried. |
| RISK-4: pins confirmed from schematics only (CON-1 to CON-3) | The board in hand can differ. Wrong pins for SD or UART. |
| RISK-5: C6 firmware | A later no_std Wi-Fi attempt likely needs a C6 reflash to packet mode; the V1.0 C6 UART pads are under the screen. |

### First proof step

Needs the display board (POC-2).

1. Read the board version from the PCB silkscreen.
2. Connect the USB port that goes to the CH340K (UART0, IO37/38). Run `espflash board-info`. Record the chip revision and flash size.
3. If the revision is v3.0 or later, build a bring-up binary from esp-hal 1.3: print the chip revision, test PSRAM, and scan I2C0 (SDA IO45, SCL IO46) for the GT911 at 0x5D or 0x14.
4. Then adapt the esp-hal `lcd-mipi-dsi` QA example to Elecrow's values: 2 lanes, RGB565, 1024x600, timings from Elecrow Lesson07 (lane rate 900 Mbps; HSYNC back porch 160, pulse 70, front porch 160; VSYNC back porch 23, pulse 10, front porch 12; DPI clock 51 MHz), backlight on IO31. The QA example powers the DSI PHY from LDO3; Elecrow's display code makes no LDO call, so the PHY supply on this board is not known. A color fill on the screen is the proof.
5. If the revision is below v3.0, stop the esp-hal path and build Elecrow's Lesson07 C example as the baseline for the fallback.

Desk work that does not need the board: the V2.0 schematic read for CON-1 to CON-3 is done (2026-12-12, "Schematic check"). Still to read: the DSI PHY supply (on-chip LDO or a board regulator), and whether the board has an external 32 kHz crystal (AR2026-004 row above).

## 7. The board in hand (2026-12-15)

The display board was connected over USB to its CH340K serial chip (UART0) on 2026-12-15. Nothing was written to the ESP32-C6.

### Facts read from the board

| Item | Value | Source |
|---|---|---|
| Chip | ESP32-P4, **revision v1.3**, 40 MHz crystal | `espflash board-info` (espflash 4.7.0) |
| Flash | 16 MB | `espflash board-info` |
| PSRAM | 32 MB, 200 MHz | factory firmware boot log |
| Board version | "Hardware=V1.2" | factory firmware boot log. The silkscreen was not read. |
| Factory firmware | "Demo_for_P4", ESP-IDF v5.5.2, built for chip revisions v0.1 to v1.99; LVGL; EK79007 panel over MIPI-DSI; GT911 touch found (ID "911") | factory firmware boot log |
| Backlight | The factory firmware logs "ledc: GPIO 31 is not usable, maybe conflict with others". | factory firmware boot log |

CON-4 (board version) result: the board is V1.x with a v1.3 chip, as the schematic check predicted. Espressif plans the end of life of revision v1.3 (PCN202600801, under "Sources for CON-4").

### Effect on section 6

- RISK-1 happened: esp-hal does not run on this chip. The fallback (std path with C components) is the path for this board.
- First proof steps 1 and 2: done, except the silkscreen. Steps 3 and 4 do not apply. Step 5: done with Elecrow's Lesson09 (LVGL), not Lesson07.
- A board with a v3.x chip (likely V2.0) would have brought the esp-hal path back. Decision PD-1, keep or exchange the display board (`docs/lora-hub/two-board-hub/two-board-hub-roadmap.md`), was decided 2026-12-15: keep.

### What ran on the board

| Run | Result | Proof |
|---|---|---|
| Elecrow V1.0 Lesson09 (LVGL, two buttons), unchanged, built with ESP-IDF v5.5.2 | Boot log clean: LDO, I2C, GT911, LCD and backlight init. The build selects `CONFIG_ESP32P4_SELECTS_REV_LESS_V3`, chip revision min 0.1, max 1.99. | serial boot log |
| A test screen built on Lesson09's board files: counter buttons, a switch, a backlight slider and a touch pad | 47 touch events in 2 minutes, logged with coordinates: button taps, switch on and off, pad press, drag and release. No errors after init. | serial log, `ui:` lines |
| Backlight slider (LEDC PWM on GPIO31) | Each change returned `ESP_OK` (41 % to 100 %), and the screen dimmed. | serial log; the owner saw the screen dim |
| The same test screen in Rust `std` on ESP-IDF v5.5.2, calling Elecrow's C board files, `esp_lvgl_port` and LVGL 8.4 | Buttons, switch, backlight and touch pad work. | serial log; the owner tested each control |
| The same test screen in Rust `std` on ESP-IDF v5.5.2 with LVGL 9.5 through `lv_bevy_ecs`. Board init in Rust (LDO, I2C, GT911, MIPI-DSI, backlight); Espressif's EK79007 and GT911 components in C. | Buttons, switch, backlight and touch pad work. RT-6 proofs P-1 to P-5 ran on this build. | serial log; the owner tested each control; RT-6 "POC-2 proof results" |

Both builds log `esp_lcd_panel_swap_xy(50): swap_xy is not supported by this panel`; the factory firmware logs it too, and the screen still runs.

### Answers to open desk questions

- DSI PHY supply: Elecrow's V1.0 Lesson09 powers it from on-chip LDO3 at 2500 mV and also sets LDO4 to 3300 mV (`main/main.c`, `system_init`). The factory log says "MIPI DSI PHY Powered on". This updates step 4 above, which was based on Lesson07.
- External 32 kHz crystal: still open. It matters only for revision v3.2 (Espressif advisory AR2026-004), not for this chip.

### Toolchain used

ESP-IDF v5.5.2 (the factory firmware's version), RISC-V GCC 14.2.0, `idf.py` with cmake and ninja from Homebrew. `idf.py set-target` resets a project's `sdkconfig` to the defaults and drops Elecrow's settings; build Elecrow projects without it.

### Still open

- The board version on the silkscreen.
- The Rust `std` path: done 2026-12-15 ("What ran on the board", last two rows). The owner chose the `lv_bevy_ecs` build for PD-2 (display board stack and GUI toolkit).
- Why ESP-IDF reports an I2C driver conflict at boot on the `lv_bevy_ecs` build (RT-6, "Costs of build A").
- The C6 firmware version and its SDIO mode: answered 2026-12-16. Version 2.12.3, streaming mode (section 8).

## 8. Radio proof on the board (2026-12-16)

A test build of the display firmware talked to the ESP32-C6 for the first time. The C6 answers, and both radios receive. Nothing was written to the C6: its firmware is as shipped, and the test keeps its Wi-Fi settings in RAM. The build is the cargo feature `radio-test` (`p4-hub/README.md`, "Radio test"). The log is `local/display-fw-2-3-4/s3/radio-1.log` (not in git).

### Result

| Item | Result | Proof | Strength |
|---|---|---|---|
| The C6 answers over SDIO | Yes. The link was up 1.9 s after the enable pin went high (1.5 s of it is esp-hosted's fixed wait after the reset pulse). | `radio: bus: link to the C6 after 1888 ms: ESP_OK` | Strong |
| C6 firmware version | esp-hosted 2.12.3. This is the version Elecrow publishes for the board (section 3). | `radio: C6 firmware version 2.12.3; esp-hosted on this side 2.12.3` | Strong |
| SDIO mode of the C6 firmware | Streaming | `transport: SDIO mode: slave: streaming, host: streaming` | Strong |
| What the C6 firmware offers | Wi-Fi, HCI over SDIO, BLE only (no Bluetooth Classic) | esp-hosted's feature lines at the link start | Strong |
| Wi-Fi receives | One scan found 27 networks, the strongest at -39 dBm | `radio: wifi: scan found 27 networks` | Strong |
| BLE receives | One passive scan of 5 s found 30 advertisers | `radio: ble: scan found 30 advertisers in 5 s` | Strong |
| Wi-Fi sends | An access point `radio-proof-ap` started on channel 6 and was still up after the 20 s window. On 2026-12-16 the owner saw `radio-proof-ap` in a phone's Wi-Fi list, with a 10 minute window. | `softap started`, then `access point still up: true`; the phone check: seen by the owner on a phone (no log line can show it: the firmware has no station event) | Strong: seen by the owner on a phone |
| BLE sends | An advertisement `radio-proof-ble` started and was still active after the window. On 2026-12-16 the owner saw `radio-proof-ble` in a BLE scanner app on a phone, in the same window. | `advertisement still up: true`; the phone check: seen by the owner on a phone (the advertisement is not connectable, so no log line can show it) | Strong: seen by the owner on a phone |
| The board after the test | The C6 is off again, the parts list equals the one from before, and the enable pin reads low 3 s later | `radio: test: done: ...; enable pin reads low after the test; parts as before the test: true` | Medium for the base's state; weak for the C6 being off (a pin level) |

A second run, on the code after the stage reviews, gave the same result lines with other counts: 24 networks and 42 advertisers (`radio: test: done: chip answered=true, wifi scan=24 found, wifi sent=true, ble scan=42 found, ble sent=true`). Its image is 1,726,768 bytes. The counts differ between runs because the devices near the board change.

The scan results are private: the log and this file hold counts only.

### Versions and settings

| Item | Value |
|---|---|
| P4 side | ESP-IDF v5.5.2, `espressif/esp_hosted` 2.12.3, `espressif/esp_wifi_remote` 1.6.5, the NimBLE host of ESP-IDF, esp-idf-svc 0.54.2 |
| C6 side | esp-hosted 2.12.3, as shipped |
| Bus | SDIO slot 1, 4 data lines, 40 MHz, host receive in streaming mode |
| Pins (board V1.1 and later) | CLK GPIO18, CMD GPIO19, D0 GPIO17, D1 GPIO16, D2 GPIO15, D3 GPIO14. The C6 enable pin, GPIO32, is esp-hosted's reset pin, active high. |
| Where the pins are | The board module (`Radio::sdio`) and `p4-hub/firmware/radio/sdkconfig.radio`. esp-hosted 2.x takes its pins from the build settings, so the test compares the two before its first call and stops on a difference. |
| BLE path | `CONFIG_BT_CONTROLLER_DISABLED`, the NimBLE host on the P4, HCI through esp-hosted (`CONFIG_ESP_HOSTED_NIMBLE_HCI_VHCI`) to the controller in the C6 |

Three facts from the build:
- `esp_wifi_remote` 1.6.5 has no folder for ESP-IDF v5.5.2 and uses its `idf_v5.5` folder. That worked for a scan and an access point.
- esp-idf-sys 0.39.0 leaves out the esp-hosted and NimBLE headers on a chip with no radio. A second bindings header on the `esp_hosted` component brings them in (`p4-hub/firmware/radio/bindings_radio.h`).
- The Elecrow V1.2 Wi-Fi lessons set the reset pin to GPIO54, the component's default. GPIO32 is right: the link came up with it.

### What the radio code costs

| Figure | Normal build | Radio test build | Difference |
|---|---|---|---|
| App image | 1,093,392 bytes | 1,727,504 bytes | +634,112 bytes (15 % of a 4 MB app slot) |
| Free internal RAM after the first frame, radios off | 271 KB | 220 KB | -51 KB: esp-hosted starts itself before `main` |
| Free internal RAM with the access point and the advertisement up | (no radio) | 159 KB | -112 KB against the normal build |
| Free internal RAM after the test | (no radio) | 250 KB, the largest free block 88 KB (148 KB before the test) | The test's memory comes back, in smaller blocks |
| Reset to a drawn screen | 3265 ms | 3375 ms | +110 ms |
| App start to a drawn screen | 2550 ms | 2556 ms | Within the spread of two images |

### Memory with every page and both radios (2026-12-16)

R1-3 (memory with everything on) of the roadmap. Until then the two loads were measured apart: every demo page shown left 180 KB of internal RAM free (largest block 110 KB), and both radios up left 159 KB (largest block 88 KB). This run has both: the `pages` frame run and the radio test in one image (`P4_FRAME_RUN=pages P4_RADIO_WINDOW_S=120`, features `frame-test` and `radio-test`, app image 1,737,408 bytes). Each boot shows every page (the TrueType page last, its first show at 16.0 s) before both radios are up (22.3 s). Two boots of 150 s for each font set. Logs: `local/p4-hub-stage-1/r13/` (not in git).

| Font set | Internal free with both radios up | Lowest internal free | Largest free block | In the 10 s lines of the window | After the window | PSRAM free |
|---|---|---|---|---|---|---|
| Default (Latin, Hebrew, emoji) | 68 KB, both boots | 66 KB | 31 KB | 68 KB in all 12 lines | 159 KB | 31,366 KB |
| Every script | 49 KB, both boots | 42 and 44 KB | 31 KB | 49 KB in all 12 lines | 140 KB | 31,366 KB |

- Nothing failed: both radios started, sent for the whole 120 s window, and the test ended with `parts as before the test: true`. No allocation failed and no watchdog fired.
- The two loads add up: 112 KB for the radios and 90 KB for the pages would leave about 69 KB, close to the 68 KB measured.
- The largest free block is 31 KB. Any later buffer in internal RAM larger than that fails, even with 68 KB free. R2-5 (radio soak and memory budget) decides what moves to PSRAM.

Decision: the radio code stays in the test build. Three reasons. The normal build has no use for it yet, because no app has a network call. esp-hosted starts itself before `main` and takes 51 KB of internal RAM with the radio chip off. And a build that has the two components but turns them off does not compile: esp-idf-svc's Wi-Fi module then misses its settings (tried 2026-12-16). When Wi-Fi becomes a feature, the radio code moves into every build, and the 634 KB fit: the app slot is 4 MB.

### What stays open

- That each radio sends: closed 2026-12-16. Both names were seen by the owner on a phone, during a 10 minute window of the radio test (`P4_RADIO_WINDOW_S=600`). The proof is the owner's report, not a log line.
- Joining a network, data transfer, and a BLE connection. The proof stops at a scan and at sending a name.
- Wi-Fi and BLE in use at the same time over a long run. A V1.0 owner reported Wi-Fi drops after a few minutes with esp-hosted 2.3.0 (section 3); the first test ran both radios for 20 s, the longest for 10 minutes.
- The SDIO link through a light sleep, and esp-hosted's power save. Until one is shown, the base does not lower the clock or sleep while the radio chip is on (RT-17, display board power, "The low state").
- What the C6 draws in each mode. No current is measured.
- Whether esp-hosted on the P4 can start later than before `main`, so a build can carry the radio code at no cost while the radio chip is off.
- A C6 firmware update was not needed and was not tried. The owner's answer to Q-P2 (a C6 that does not answer) allowed one only if the C6 did not answer or its version did not match.

