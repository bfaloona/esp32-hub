# P4 hub firmware

Firmware in Rust for an ESP32-P4 touch display board, and a Mac simulator that runs the same app code. The board in hand is the Elecrow CrowPanel Advanced 7" V1.2 (ESP32-P4 at chip revision v1.3, 1024x600 MIPI-DSI panel, capacitive touch). The stack is the one chosen for PD-2 (display board stack and GUI toolkit): Rust `std` on ESP-IDF v5.5.2, with LVGL 9.5 through `lv_bevy_ecs`. The results that led to it are in `research/RT-6-gui-toolkit.md`, "POC-2 proof results". The plan for the firmware is in `docs/projects.md`, "PRJ-1: P4 hub firmware".

The firmware runs one app, the demo: a test screen with three pages. Controls has buttons, a switch, a backlight slider and a touch pad. Read has 196 KB of wrapped text with an automatic scroll test. Scripts has one line in each of several scripts.

## Structure

| Path | Crate | What it is |
|---|---|---|
| `base` | `p4-hub-base` | The base: the code every app on the board needs. It holds the board module, the platform interface and the base logic. It calls no ESP-IDF function and builds for the host. |
| `base/src/board` | | The board module: the facts of one physical board. Pins, part names, bus addresses, panel timings, supplies, flash and PSRAM sizes, and the list of parts. One file for each board; a cargo feature picks the board. |
| `demo` | `p4-hub-demo` | The demo app. The firmware and the simulator build the same code. |
| `firmware` | `p4-hub` | The board build. `src/main.rs` is start-up only. `src/platform` is the platform layer: the only code that calls ESP-IDF. |
| `sim` | `p4-hub-sim` | The Mac simulator. It implements the trait `Base` with SDL and runs the demo with `firmware/lv_conf.h` unchanged. |
| `fonts` | | Scripts to download the Noto fonts and pack them into one font file for the board. |
| `scripts` | | Build and flash scripts for the board. |

The link protocol (commands, replies, line reader) is the crate `crates/hub-link` in the repo's Cargo workspace. The four crates here are projects of their own, outside that workspace. `just ci` runs the base's lints and host tests; it does not build the firmware or the simulator.

Files of the base:

| File in `base/src` | What it holds | Cargo feature |
|---|---|---|
| `board/mod.rs`, `board/crowpanel_adv7_v12.rs` | The board module | `board-crowpanel-adv7-v12` (default) |
| `hal.rs` | `PowerHw`, the trait for the hardware under the power state machine | |
| `power.rs` | The power state machine: which part is off, the order to turn parts off and on, the log lines | |
| `app.rs` | The interface between the base and one app | |
| `fonts.rs` | The parser of the font file | |
| `shell.rs` | LVGL start, display and touch glue, the main loop; the traits `Sys`, `ScreenPort` and `TouchPort` | `lvgl` |
| `link.rs` | The optional link to the LoRa add-on: maps each command to calls on the power state machine; the trait `LinkPort` for the UART | `link` |
| `power_test.rs` | A test mode that steps through the power states on a timer | `power-test` |
| `fake.rs` | Fake hardware for host tests | `fake`, and every test build |

Files of the platform layer:

| File in `firmware/src/platform` | What it holds |
|---|---|
| `mod.rs` | Start of the runtime and the logger, time, delay, memory figures, the font partition |
| `bringup.rs` | Supplies, the touch bus and controller, the backlight PWM, the MIPI-DSI panel, the draw buffer and the flush |
| `parts.rs` | The calls that create the panel driver and the touch driver. The one file outside the board module that names a part. |
| `power.rs` | `EspPower`, the real `PowerHw`: backlight, panel commands, touch sleep, the radio chip's enable pin, frequency scaling, light sleep, deep sleep |
| `link.rs` | `EspLink`, the UART under the link (feature `link`) |

### Call rules

1. The base never calls an app or `main.rs`. An app reaches the base through `app.rs` only.
2. Only `firmware/src/platform` calls ESP-IDF (`esp_idf_sys`, `esp_idf_svc`, or a raw `esp_*` function).
3. Only `base/src/board` names a GPIO number or a part. `platform/parts.rs` is the one exception.
4. The base logic and the app do not use `std::thread`, `std::time`, `std::fs` or `std::net`. Time and delay come through the platform interface.
5. The base and an app may call LVGL. LVGL runs on other systems too.

The crates enforce rule 1: `p4-hub-base` depends on `hub-link`, `log` and LVGL, and on no other crate of this folder. `p4-hub-demo` depends on the base. `p4-hub` and `p4-hub-sim` depend on both.

Checks for rules 2 to 4, run from `p4-hub`. Each prints nothing when the rule holds. Comment lines do not count in the first two.

```
grep -rnE "esp_idf_sys|esp_idf_svc|\besp_[a-z0-9_]+\(" --include=*.rs base demo sim/src firmware/src firmware/build.rs | grep -v "^firmware/src/platform/" | grep -vE "^[^:]+:[0-9]+:\s*//"
grep -rniE "gpio[_ ]?(num)?[ :=]*[0-9]+|GPIO[0-9]+|ek79007|gt911|ESP32-C6|\bC6\b|LDO[0-9]|0x5d|0x14\b" --include=*.rs base demo sim/src firmware/src | grep -v "^base/src/board/" | grep -v "^firmware/src/platform/parts.rs" | grep -vE "^[^:]+:[0-9]+:\s*//"
grep -rnE "std::(thread|time|fs|net)" base demo
```

### The interface between the base and an app

`base/src/app.rs` holds two traits. It is the smallest interface that lets one app run; PD-10 (app model) is open.

| Trait | Who implements it | What it has |
|---|---|---|
| `Base` | The shell on the board, `SimBase` in the simulator | `fonts`, `now_us`, `mem_report`, `flush_report`, `set_brightness` |
| `App` | The app | `build`: create the UI on LVGL's active screen. |

`set_brightness` goes through the power state machine. The link's `STATUS` reply reports the value, and a screen-on restores it.

### How to add an app

1. Create a crate beside `demo` that depends on `p4-hub-base` and `lv_bevy_ecs`.
2. Implement `App`. In `build`, keep the `Rc<dyn Base>` and create the widgets.
3. In `firmware/src/main.rs`, pass the new app to `shell.run` in place of `Demo`.
4. To see it on the Mac, call its `build` from `sim/src/main.rs` in the same way.

The firmware runs one app. A way to hold more than one waits for PD-10 (app model).

### How to add a board

1. Copy `base/src/board/crowpanel_adv7_v12.rs` to a new file and change the facts.
2. Add a cargo feature for the board in `base/Cargo.toml` and make it the default one. Add the two `cfg` lines in `base/src/board/mod.rs`, and name the feature in the `compile_error!` check there.
3. For a new panel driver or touch controller: add a value to `PanelPart` or `TouchPart`, an arm in `firmware/src/platform/parts.rs`, and the ESP-IDF component in `firmware/Cargo.toml`.
4. Check `firmware/sdkconfig.defaults` and `firmware/partitions.csv` against the board's chip revision, flash size and PSRAM size.

Some facts of the board in hand are still in the platform layer, because moving them needs a second board to check against: the backlight's PWM timer and channel numbers, the I2C settings that the touch controller's driver needs, the number of UART edges that wake the chip, and the partition that holds the fonts.

### Places for parts with no code yet

The board module lists every part of the board with its state (`BOARD.parts`). Of these files, only `base/src/hal.rs`, `base/src/link.rs`, `platform/power.rs` and `platform/link.rs` exist.

| Part | Trait in the base | Real code in the platform layer |
|---|---|---|
| Storage (SD card, settings store) | `base/src/storage.rs` | `platform/storage.rs` |
| Wi-Fi through the radio chip | `base/src/net.rs` | `platform/wifi.rs` |
| BLE through the radio chip | `base/src/net.rs` | `platform/ble.rs` |
| Speakers | `base/src/audio.rs` | `platform/audio.rs` |
| Microphone | `base/src/audio.rs` | `platform/audio.rs` |
| Battery reading | `base/src/hal.rs` (with `PowerHw`) | `platform/power.rs` |
| LoRa add-on, control link | `base/src/link.rs` (exists) | `platform/link.rs` (exists) |

### Tied to ESP-IDF

What a move to esp-hal or another Rust system would still have to change outside the platform layer.

| Item | Where | Why it stays |
|---|---|---|
| The panel driver and the touch driver are ESP-IDF components in C | `firmware/src/platform/parts.rs`, `firmware/Cargo.toml` | The exception to call rule 3. Another system needs drivers in Rust for the same chips. |
| Log lines print ESP-IDF error names (`ESP_OK`) and the ESP-IDF reset reason number | `hal::Outcome::name`, `hal::BootInfo::reset_reason`, used in `power.rs` | The names keep the log lines as they were. Another platform layer fills them with its own words. |
| The board module's numbers are in ESP-IDF's terms | `base/src/board` | GPIO numbers, the regulator's channel numbers, and the I2C and UART port numbers are the values that ESP-IDF calls take. |
| The sleep model | `hal::PowerHw` (`arm_light_sleep`, `light_sleep`, `arm_deep_sleep`, `deep_sleep`) | It follows ESP-IDF: set the wake sources, then sleep; a deep sleep ends in a reset, with a record kept in RTC memory. |
| The shell blocks in a delay between LVGL runs | `shell.rs`, `Sys::delay_ms` | It fits a thread on FreeRTOS. An async system such as Embassy needs another loop. |
| The shell turns off one log target by name | `shell.rs`, `Sys::mute_log` | It relies on a logger with a level for each target, as ESP-IDF has. |
| The base and the demo allocate; the demo uses `std::ffi::CString` and `std::rc::Rc` | `demo/src/lib.rs` | A bare-metal system needs an allocator. The demo's two `std` items have equals in `alloc`. |
| Build settings | `firmware/sdkconfig.defaults`, `firmware/partitions.csv`, `firmware/build.rs` | ESP-IDF's own formats. |

### Desk check: two other boards

What each board would change. No code was written and neither board was in hand. Sources: Elecrow's readme for V2.0, Waveshare's documentation pages for the 4.3" board, both read 2026-12-15. "Not stated" means the pages read do not give the fact; the schematic would.

| Item | Elecrow CrowPanel Advanced 7" V2.0 | Waveshare ESP32-P4-WIFI6-Touch-LCD-4.3 |
|---|---|---|
| Chip | ESP32-P4 at revision v3.2. Board module: the chip name. Build settings: the minimum chip revision; ESP-IDF v5.5.5 or later for this revision (`research/RT-3-rust-on-esp32-p4.md`). | ESP32-P4NRW32X, revision not stated. Same two places. |
| Flash and PSRAM | Not stated as changed. | 32 MB and 32 MB. Board module: the two sizes. Build settings follow. |
| Panel | 1024x600, not stated as changed. Board module: check the timings and the supply against the V2.0 lesson code. | 480x800, MIPI-DSI with 2 lanes, driver chip not stated. Board module: a new `Panel` (size, timings, lanes, supply). Platform layer: a new arm in `parts.rs` and a new component, if the driver chip differs. |
| Screen size in the app | No change. | The demo places its widgets for 1024x600. It needs a layout for 480x800. The base takes the size from the board module. |
| Backlight | Pin not stated. Board module only, if it moved. | Pin and method not stated. Board module if it is a PWM pin. Platform layer too, if an I2C chip sets the brightness. |
| Touch | GT911, pins not stated as changed. | Controller not stated. I2C on GPIO7 and GPIO8. Board module: the pins and addresses. Platform layer: a new arm in `parts.rs` if the chip differs. |
| Radio chip | ESP32-C6, enable pin not stated as changed. | ESP32-C6-MINI-1 over SDIO, enable pin not stated. Board module: `Radio`. |
| Audio codec | ES8311 with ES7210, in place of the NS4168. Board module: the parts list. Platform layer: no audio code exists for either version. | ES8311 with ES7210, and an NS4150B amplifier with its enable on GPIO53. Same. |
| Microphones | Two, in place of one. Board module: the parts list. | Two. Same. |
| Clock chip | Added, name not stated. Board module: the parts list. Platform layer: a driver when the firmware needs the time. | None named; a header for a clock battery. Board module: the parts list. |
| SD card | Not stated as changed (1-bit wiring on V2.0, `research/RT-7-apps-and-content-from-sd.md`). | 4-wire, GPIO39 to GPIO44. Board module: the pins, when storage is built. |
| Battery | Not stated as changed. | A connector for a 3.7 V cell with charging; charger chip not stated. Board module: the parts list. |
| Link UART and wake line | Not stated as changed. | Board module: pins from the 40-pin header. |
| Base logic | No change. | No change. |

A possible gap in the board module: `Backlight` describes a PWM pin only. If the Waveshare board sets brightness through a chip, it needs a second kind. Its schematic was not read.

## Cargo features of the firmware

| Feature | What it adds |
|---|---|
| (none) | The demo on the base. The board stands alone: no UART is opened. |
| `link` | The link to the LoRa add-on on a UART. A byte on the UART wakes the board from light sleep. |
| `power-test` | The test mode that steps through the power states on a timer. It turns on `link`, because its first step is a self-test of the link. `P4_POWER_TEST_FROM=N` at build time starts at step N. |

## Host tests

The power state machine, the link's command mapping and the power test mode run on the Mac against the fake hardware in `base/src/fake.rs`. From the repo root:

```
just p4-base
```

It runs the lints, the tests and a build without `std`. `just ci` includes it. To run the tests alone: `cargo test --manifest-path p4-hub/base/Cargo.toml --features power-test`. The link protocol's own tests run with the workspace tests (`just test`).

## Simulator

Needs SDL2 from Homebrew (`brew install sdl2`) and the font file (see "Fonts"). Run Cargo from inside `p4-hub/sim`, so that it reads that folder's `.cargo/config.toml`.

```
cargo build
target/debug/p4-hub-sim
```

`--shots DIR` writes one PNG for each page. `--drag-test` times a scripted drag on the Read page.

## Fonts

Needs Python with `fontTools`.

```
fonts/fetch.sh
python3 fonts/build_fonts.py fonts/download fonts/fonts.bin
```

The Chinese font is cut to the 3,755 most common characters (GB2312 level 1) and the emoji font to the main emoji blocks. The font file is about 2.8 MB. Git ignores it and the downloaded fonts.

## Board

Needs the `esp` Rust toolchain from `espup` (`~/export-esp.sh`), `ldproxy`, `espflash`, and ESP-IDF v5.5.2 (`IDF_PATH`, default `~/esp/esp-idf-v5.5.2`).

```
scripts/build.sh
scripts/flash.sh PORT
scripts/flash-fonts.sh PORT
```

`scripts/build.sh --features link` builds with the link. Write the font file once; a firmware flash keeps it. It goes in the `ota_1` partition, so that partition does not hold an update image. Both flash scripts stop unless `espflash board-info` reports an ESP32-P4.

The board settings in `firmware/sdkconfig.defaults` (flash, PSRAM, memory) come from the sdkconfig of Elecrow's V1.2 LVGL lesson. With them, ESP-IDF builds the same configuration as the build measured in RT-6 (GUI toolkit).
