# P4 hub firmware

Firmware in Rust for an ESP32-P4 touch display board, and a Mac simulator that runs the same app code. The board in hand is the Elecrow CrowPanel Advanced 7" V1.2 (ESP32-P4 at chip revision v1.3, 1024x600 MIPI-DSI panel, capacitive touch). The stack is the one chosen for PD-2 (display board stack and GUI toolkit): Rust `std` on ESP-IDF v5.5.2, with LVGL 9.5 through `lv_bevy_ecs`. The results that led to it are in `research/RT-6-gui-toolkit.md`, "POC-2 proof results". The status, the next steps and the decisions are in `docs/p4-hub/p4-hub-tracker.md`.

The firmware runs one app, the demo: a test screen with three pages. Controls has buttons, a switch, a backlight slider and a touch pad. Read has 196 KB of wrapped text with an automatic scroll test. Scripts has one line in each of several scripts.

## Goal and fixed points

A multi-purpose base firmware in Rust for the display board. When the base is complete, an app built on it starts on a board that works: the screen, touch, fonts, power, storage and radio are there, and the board recovers from faults by itself. The owner on 2026-12-15: "the final goal of this repo is somewhat up in the air. I'm leaning toward a multi-purpose base firmware for the board in rust, mainly because that directly supports the larger more specific goals I started with." Later that day he set the plan that the tracker keeps as "The plan (owner, 2026-12-15)".

- **Board V2.0 (not owned):** the same board with an ESP32-P4 at chip revision v3.2, two microphones and a clock chip ([Elecrow's readme](https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/blob/master/readme.md), read 2026-12-15). esp-hal needs revision v3.0 or later, so esp-hal can run on V2.0 and not on V1.2. On 2026-12-15, esp-hal on the P4 has no Wi-Fi through the C6 and no backlight dimming ([RT-3](../research/RT-3-rust-on-esp32-p4.md)). Elecrow's product page does not say which board version ships. A V2.0 purchase reopens PD-1 of the two-board hub roadmap (keep or exchange the display board), decided "keep" on 2026-12-15.
- **Stands alone:** it does not rely on another board. It wakes and manages power by itself: touch, a timer, its own idle policy. No load switch is assumed.
- **The link to another board** is an optional module (cargo feature `link`). The two-board hub idea would turn it on.
- **Names** (decided 2026-12-15): the folder is `p4-hub/` and the crates are `p4-hub` (the board build), `p4-hub-base`, `p4-hub-demo` and `p4-hub-sim`. The word "demo" stays for the first app. At the split the repo becomes `panel-hub` (owner, 2026-12-18).
- **Other board versions:** TBD, Brandon to fill.

### Terms

| Term | Meaning |
|---|---|
| Base | The code every app on this board needs. It never calls into an app. Its parts: the board module, the platform layer, and the base logic. The crate `p4-hub-base` (`p4-hub/base`) holds the board module, the base logic and the traits that the platform layer implements. |
| Board module | The facts and part choices of one physical board. `p4-hub/base/src/board`, one file for each board. |
| Platform layer | The only code that calls ESP-IDF. `p4-hub/firmware/src/platform`. |
| Base logic | The rest of the base: state machines, parsers, rules. It names no pin and calls no ESP-IDF function. The power state machine (`power.rs`), the link's command handling (`link.rs`) and the shell (`shell.rs`). |
| Shell | The part of the base logic that starts LVGL, hands the screen to one app and runs the main loop. |
| App | What a user sees and does. It is built on the base through one small interface (`p4-hub/base/src/app.rs`: the traits `Base` and `App`). The app model for the product (PD-10 of the two-board hub roadmap) is open; the interface here is only the smallest seam that lets one app run. |
| Demo | The first app, the crate `p4-hub-demo` (`p4-hub/demo`): the three test pages (Controls, Read, Scripts). It is the fixed load for measurements. It is not optimized, and it is not the product. |

### Existing projects

A search on 2026-12-15 found no project that combines Rust on ESP-IDF, LVGL and this board. The closest, and how each differs:

| Project | What it is | How it differs |
|---|---|---|
| [Tactility](https://github.com/TactilityProject/Tactility) | An OS for ESP32 touch devices: launcher, settings, files, Wi-Fi, apps from SD card. C++, ESP-IDF, LVGL. | Has a device folder for this board on its main branch (first commit 2026-12-15; not in its v0.8.0 release). Not run here. Apps are C or C++, not Rust. Its website lists Meshtastic and MeshCore. GPL-3.0 firmware. |
| [mym5stack](https://github.com/ikegam/mym5stack) | Rust `std` firmware for the M5Stack Tab5 (ESP32-P4), with Wi-Fi through esp-hosted | An app, not a base. A different board. No LVGL. Its esp-hosted setup from Rust is a pattern to read. |
| [p4os](https://github.com/sonpython/p4os) | A Rust OS for the ESP32-P4 at chip revision v1.x: touch desktop, apps, Wi-Fi, SD card, settings, a host simulator | Bare metal: no ESP-IDF, its own GUI toolkit. A different board. |
| [ESP32-P4 Launcher](https://github.com/giltal/ESP32_P4_Launcher) | Firmware that loads apps from SD card, with updates | C apps, for games and emulators. This board is not listed. |
| [Meck-P4](https://github.com/pelgraine/Meck-P4) | A MeshCore client with a reader and maps for the LilyGo T-Display P4 | A finished client in C, not a base. A different board. It covers two of the larger aims directly. |

## Structure

| Path | Crate | What it is |
|---|---|---|
| `base` | `p4-hub-base` | The base: the code every app on the board needs. It holds the board module, the platform interface and the base logic. It calls no ESP-IDF function and builds for the host. |
| `base/src/board` | | The board module: the facts of one physical board. Pins, part names, bus addresses, panel timings, supplies, flash and PSRAM sizes, and the list of parts. One file for each board; a cargo feature picks the board. |
| `demo` | `p4-hub-demo` | The demo app. The firmware and the simulator build the same code. |
| `firmware` | `p4-hub` | The board build. `src/main.rs` is start-up only. `src/platform` is the platform layer: the only code that calls ESP-IDF. |
| `sim` | `p4-hub-sim` | The Mac simulator. It implements the trait `Base` with SDL and runs the demo with `firmware/lv_conf.h` unchanged. |
| `fonts` | | The font sets, and scripts to download the Noto fonts and pack one set into one font file for the board. |
| `scripts` | | Build and flash scripts for the board. |

The link protocol (commands, replies, line reader) is the crate `crates/hub-link` in the repo's Cargo workspace. The four crates here are projects of their own, outside that workspace. `just ci` runs the base's lints and host tests; it does not build the firmware or the simulator.

Files of the base:

| File in `base/src` | What it holds | Cargo feature |
|---|---|---|
| `board/mod.rs`, `board/crowpanel_adv7_v12.rs` | The board module | `board-crowpanel-adv7-v12` (default) |
| `hal.rs` | `PowerHw`, the trait for the hardware under the power state machine; what the chip reports at start (`BootInfo`, with the reset reason's name and class) | |
| `power.rs` | The power state machine: which part is off, the order to turn parts off and on, the log lines; the sleep calls, which start a sleep only when its wake timer is armed; the health check of the touch controller | |
| `boot.rs` | The boot record: a count of boots and of abnormal resets in a row, kept in memory that survives a reset | |
| `app.rs` | The interface between the base and one app | |
| `fonts.rs` | The parser of the font file. It checks the format version, the length, the checksum and every offset, and returns the reason when it refuses a file | |
| `idle.rs` | The idle policy: when the screen dims, goes off and comes back; the gate that skips touch reads with no signal | |
| `shell.rs` | LVGL start, display and touch glue, the main loop; the traits `Sys`, `ScreenPort` and `TouchPort` | `lvgl` |
| `link.rs` | The optional link to the LoRa Hub: maps each command to calls on the power state machine; the trait `LinkPort` for the UART | `link` |
| `power_test.rs` | A test mode that steps through the power states on a timer | `power-test` |
| `fault_test.rs` | The fault test: which fault this build makes, and when | `fault-test` |
| `fake.rs` | Fake hardware for host tests | `fake`, and every test build |

Files of the platform layer:

| File in `firmware/src/platform` | What it holds |
|---|---|
| `mod.rs` | Start of the runtime and the logger, time, delay, memory figures, the font partition (found by its label), the task watchdog, the main task's stack figure |
| `bringup.rs` | Supplies, the touch bus and controller, the backlight PWM, the MIPI-DSI panel, the draw buffer and the flush |
| `parts.rs` | The calls that create the panel driver and the touch driver. The one file outside the board module that names a part. |
| `touch_io.rs` | The touch controller's bus IO, in place of ESP-IDF's I2C panel IO: the same calls, each with a time limit of 50 ms |
| `power.rs` | `EspPower`, the real `PowerHw`: backlight, panel commands, touch sleep, the radio chip's enable pin, frequency scaling, light sleep, deep sleep, the reset reason, the boot record's memory |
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
| `Base` | The shell on the board, `SimBase` in the simulator | `fonts`, `now_us`, `mem_report`, `flush_report`, `set_brightness`, and the power calls in "Power by itself" |
| `App` | The app | `build`: create the UI on LVGL's active screen. `power_changed`: the idle policy changed the state (optional). |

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
4. Check `firmware/sdkconfig.defaults` and `firmware/partitions.csv` against the board's chip revision, flash size and PSRAM size. The partition table must have a data partition with the label that the board module gives in `fonts_partition`.

Some facts of the board in hand are still in the platform layer, because moving them needs a second board to check against: the backlight's PWM timer and channel numbers, the I2C settings that the touch controller's driver needs, and the number of UART edges that wake the chip.

### Places for parts with no code yet

The board module lists every part of the board with its state (`BOARD.parts`). Of these files, only `base/src/hal.rs`, `base/src/link.rs`, `base/src/storage.rs`, `platform/power.rs`, `platform/link.rs` and `platform/storage.rs` exist. The settings store has its own files: `base/src/settings.rs` and `platform/nvs.rs`.

| Part | Trait in the base | Real code in the platform layer |
|---|---|---|
| Storage (SD card, settings store) | `base/src/storage.rs` (SD card exists), `base/src/settings.rs` (settings store exists) | `platform/storage.rs` (SD card exists), `platform/nvs.rs` (settings store exists) |
| Wi-Fi through the radio chip | `base/src/net.rs` | `platform/wifi.rs` |
| BLE through the radio chip | `base/src/net.rs` | `platform/ble.rs` |
| Speakers | `base/src/audio.rs` | `platform/audio.rs` |
| Microphone | `base/src/audio.rs` | `platform/audio.rs` |
| Battery reading | `base/src/hal.rs` (with `PowerHw`) | `platform/power.rs` |
| LoRa Hub, control link | `base/src/link.rs` (exists) | `platform/link.rs` (exists) |

### Tied to ESP-IDF

What a move to esp-hal or another Rust system would still have to change outside the platform layer.

| Item | Where | Why it stays |
|---|---|---|
| The panel driver and the touch driver are ESP-IDF components in C | `firmware/src/platform/parts.rs`, `firmware/Cargo.toml` | The exception to call rule 3. Another system needs drivers in Rust for the same chips. |
| Log lines print ESP-IDF error names (`ESP_OK`) and the ESP-IDF reset reason number | `hal::Outcome::name`, `hal::BootInfo::reset_reason`, used in `power.rs` | The names keep the log lines as they were. Another platform layer fills them with its own words. The reset reason also has a name and a class (`reset_name`, `reset_class`) that the platform layer gives, so the base's logic does not read the number. |
| The task watchdog and the boot record's memory | `Sys::feed_watchdog`, `Sys::store_boot_record`, `hal::BootInfo::prior_record` | The watchdog is ESP-IDF's, set to reset the chip. The record sits in a linker section (`.rtc_noinit`) that ESP-IDF's start-up code leaves alone. Another system needs its own watchdog and a memory that a reset does not clear. |
| The board module's numbers are in ESP-IDF's terms | `base/src/board` | GPIO numbers, the regulator's channel numbers, and the I2C and UART port numbers are the values that ESP-IDF calls take. |
| The sleep model | `hal::PowerHw` (`arm_light_sleep`, `light_sleep`, `arm_deep_sleep`, `disarm_sleep`, `deep_sleep`) | It follows ESP-IDF: set the wake sources, then sleep; a deep sleep ends in a reset, with a record kept in RTC memory. |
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
| `link` | The link to the LoRa Hub on a UART. A byte on the UART wakes the board from light sleep. |
| `frame-test` | The frame time run: 3 s after start the demo opens its Read page, and 1 s later it scrolls the page for 5 s, then logs `perf: autoscroll done` with the frame times. It also adds a fourth page, TrueType: the Read page's text in a TrueType font of the font set. A normal build has neither. See "Frame time run". |
| `power-test` | The test mode that steps through the power states on a timer. It turns on `link`, because its first step is a self-test of the link, and `frame-test`, because its timing counts on that run. `P4_POWER_TEST_FROM=N` at build time starts at step N. |
| `radio-test` | The radio proof: one run after start that reaches the radio chip and uses Wi-Fi and BLE. Only `scripts/build.sh` builds it. See "Radio test". |
| `fault-test` | The fault test: one fault, chosen at build time with `P4_FAULT=name`. See "Fault test". |
| `card-test` | The SD card test: 5 s after start, a scripted list, read, safe write, streamed write and UTF-8 names, each step logged under `card:`. `P4_CARD_LOAD=clean` at build time instead removes the test folder `p4test/`. See "SD card". |
| `settings-test` | The scripted test of the settings store, chosen at build time with `P4_SETTINGS_RUN=name`: `script` (five boots that set, check and reset every value), `keep` (stores brightness 70 and a dim time of 45 s), `reset` (a factory reset, then a check of the defaults), `loop` (a reset in a write) and `full-time` (write time on a full store). Every write counts against a limit of 5,000 a boot. See "Settings store". |

The line `power: build: ...` in the boot log names the features of the image that runs. The line `ui: fonts: set "NAME" ...` names the font set in the font partition and its scripts.

### Frame time run

To measure frame times, build and flash the frame time run, then read the `perf:` lines of the boot log:

```
scripts/build.sh --features frame-test
scripts/flash.sh PORT
```

The build setting `P4_FRAME_RUN` picks what runs (`P4_FRAME_RUN=ttf scripts/build.sh --features frame-test`). The boot log's `power: build:` line names it.

| `P4_FRAME_RUN` | Run |
|---|---|
| `read` (the default) | The scroll on the Read page (bitmap font). |
| `ttf` | The scroll on the TrueType page. The page is built when it is first shown, two paragraphs in each step, and logs `perf: page TrueType built` with its layout time (about 9 s). |
| `ttf-mixed` | The same, with a line in each other script of the font set between the sentences. |
| `pages` | Each page once, for the memory lines. |
| `read-drag`, `ttf-drag` | The page, then ten scripted drags from 14 s after the first frame. The script stands in for the touch controller (`base/src/drag_test.rs`). Each drag logs `perf: drag start: ... first step at N ms`, and the line `perf: drag stand-in done` gives the times the finger went down. |

Lines to read:

| Line | What it gives |
|---|---|
| `perf: autoscroll done` | Frames in the 5 s, `render_avg_ms` and `render_max_ms`. Judge by `render_avg_ms`: the 33 ms refresh period caps the frame rate at 30. |
| `perf: autoscroll flush` | Calls and time of the copy to the panel. In this build also the time inside LVGL's handler and the touch input read. |
| `perf: page NAME first show` and `mem: after the first show of NAME` | In every build: the time from the request to the page's first draw, and the free memory then. |
| `mem: after the fonts` | In every build: free memory after the font file is checked. |

Two more build settings, for trials: `P4_DRAW_LINES=N` sets the draw buffer's height in lines (100 by default), and `P4_TOUCH_READ_MS=N` sets how often LVGL reads the touch input (33 ms by default). RT-20 (display firmware render and touch baseline, `research/RT-20-display-render-baseline.md`) has the figures for both.

## Power by itself

The board stands alone, so the base manages its own power. The logic is `base/src/idle.rs`; RT-17 (display board power, `research/RT-17-display-board-power.md`) has the runs and what each proves.

| After | The board | Back by |
|---|---|---|
| 30 s without a touch | Dims to 10 % | A touch, which acts as normal |
| 2 min without a touch | Turns the screen off (backlight off, panel asleep) | A touch. The base swallows it, so it does not press a button under the finger. |
| 10 s more | Enters the low state: the panel's video chain down, the CPU clock at 40 MHz while idle, and the chip asleep between the 250 ms touch reads | The same |

The touch controller stays awake in all three states. Its interrupt line (the board module's `Touch::int_gpio`) is the wake signal, and a read every 250 ms is the fallback. The radio chip is off from boot.

Calls an app has (`Base` in `base/src/app.rs`):

| Call | Effect |
|---|---|
| `keep_awake`, `release_awake` | Hold the screen on and bright, for example while a page is read. Each `keep_awake` needs one `release_awake`. |
| `idle_config`, `set_idle_config` | Read or set the three times and the dim level (`IdleConfig`: `dim_after_s`, `off_after_s`, `low_after_s`, `dim_percent`). |
| `set_radio(on)` | Let the radio chip run, or hold it off. While it runs, the low state keeps the CPU clock up and the chip does not sleep. |
| `deep_sleep(secs, word)` | Sleep with everything off and restart after `secs`. A touch cannot end this sleep. The brightness and the radio request are kept. |
| `deep_wake` | After that restart: the `word` the app gave. |
| `App::power_changed(state)` | The base calls this at each change: `Active`, `Dimmed`, `ScreenOff`, `Low`. |

Limits: with the cargo feature `link`, the low state lowers the clock but the chip does not sleep (a UART loses bytes in a sleep). The test builds (`frame-test`, `power-test`, `fault-test`, `radio-test`) hold the board awake, so they do not dim.

To see it: flash a normal build, open a serial monitor and wait. The log shows `idle: dimmed`, `idle: screen off` and `idle: low state` at 30 s, 2 min and 2 min 10 s. A touch then logs `returned from idle ...: screen drawn N ms after wake`, and `idle: a touch ended ..., seen by the interrupt line` (or `a timed read` when only the fallback found the finger).

### Power test

`scripts/build.sh --features power-test` builds the test that steps through the power states on a timer, with no touch. Each step logs its state, and each return logs the time to a drawn screen.

| Steps | What they do |
|---|---|
| 0 | The link's self-test |
| 1 to 6 | Each turns off one more part: dim, panel, touch, radio chip, video chain, CPU clock |
| 7, 8 | A commanded light sleep, with the video chain kept and with it down |
| 9, 10 | The idle policy by itself with short times, to screen off and to the low state. A stand-in for a touch ends each. |
| 11 | The same with the radio chip on: the low state keeps the clock and does not sleep |
| 12 | A control: with the touch line's wake level set to the level the line rests at, the chip must refuse every sleep |
| 13 | Deep sleep for 5 s, with the brightness at 40 to show that the sleep keeps it |

Build settings, each in front of the build command:

| Setting | Effect |
|---|---|
| `P4_POWER_TEST_FROM=N` | Start at step N |
| `P4_POWER_HOLD_S=N` | Hold each state and each sleep for N seconds (6 and 5 by default), for a reading with a current meter. Each state logs `power: test: state X held for N s` when it ends. |
| `P4_DEEP_HOLD_PADS=1` | A trial, off by default: hold every pad through a deep sleep, so the radio chip's enable pin stays low. The wake logs `hold-all-pads: radio enable pin read ...`. `control` in place of `1` holds the pin high, to check the read. If the board prints nothing after the sleep, flash a build without the setting. |

## Radio test

The board's radio is an ESP32-C6 with Espressif's esp-hosted firmware. The P4 reaches it over SDIO. The radio test proves that the C6 answers and that Wi-Fi and BLE receive and send. It joins no network and gives an app nothing: RT-3 (Rust on the ESP32-P4, `research/RT-3-rust-on-esp32-p4.md`) has the result and what stays open.

```
scripts/build.sh --features radio-test
scripts/flash.sh PORT radio
```

The radio code is in this build only (it adds about 634 KB to the image, and esp-hosted starts itself before `main`). So the build has its own files in `firmware/radio/` (the C components, the settings, the lock file) and its own output folder, `firmware/target/radio`. `flash.sh PORT radio` flashes from that folder.

Eight seconds after the first frame, the test:

1. Holds the board awake and turns the radio chip on with `set_radio`.
2. Compares the SDIO pins that esp-hosted was built with against the board module, and stops on a difference.
3. Opens the link and logs `radio: C6 firmware version ...`.
4. Runs one Wi-Fi scan and one BLE scan, and logs the count of each. It logs no name and no address.
5. Starts an access point named `radio-proof-ap` and a BLE advertisement named `radio-proof-ble` for 60 s. Nobody can join the access point: its password is random and is not logged.
6. Takes both down, turns the radio chip off, and logs `radio: test: done: ...` with each result, the enable pin's level and whether the parts are as before.

`P4_RADIO_WINDOW_S=N` in front of the build command sets the 60 s. To look for both names with a phone, use 10 minutes:

```
P4_RADIO_WINDOW_S=600 scripts/build.sh --features radio-test
scripts/flash.sh PORT radio
```

Flash a normal build afterward (`scripts/build.sh`, `scripts/flash.sh PORT`).

## What the board does when something fails

| Fault | What the board does |
|---|---|
| The main task hangs (a loop that never ends, or a wait that never returns) | The task watchdog resets the chip after 5 s. The next boot logs `reset reason 6 (task watchdog)`. The main loop feeds the watchdog; so does the flush, once a second, while a long draw runs. |
| An LVGL assert, a Rust panic, an abort | The chip resets. The next boot logs `reset reason 4 (panic)`. |
| The touch controller does not answer at start | The board runs without touch and looks for the controller again every 10 s. Until it answers, the idle policy stops at the dimmed state: a dark screen would have nothing to wake it. |
| The touch controller stops answering while it must be awake | After 3 failed reads the wake signal goes out again. After 6 the controller is reset and looked for at both addresses. |
| The font partition holds no valid font file (empty, cut short, a changed byte, another format version) | The log names the reason, and the board runs with the fonts in the image. |
| The link's UART does not open (feature `link`) | The board runs without the link. |
| A read or write on the touch controller's bus that does not finish | It stops at the time limit of 50 ms and the log says so. At start the board then runs without touch, and the touch search finds the controller later. |
| Three abnormal resets in a row (panic, a watchdog, a brownout) | The next boot is a safe boot: it starts with no flash fonts, no touch and no link. A run of 30 s clears the count and brings touch and the link back; the flash fonts come back at the next boot. The wake from a deep sleep also clears the count. |
| The wake timer of a sleep cannot be armed | The sleep does not start. Over the link the reply is `ERR sleep`. |
| Nobody wakes a sleeping board | The wake timer ends every sleep: 10 minutes unless the caller names a shorter time. After a light sleep that the link asked for, the screen comes back on. |

The backlight, the panel and the draw buffer are required: a failure there is a panic, and after three of them the safe boot still needs those parts. When the safe boot does not end the row, each later boot waits before it starts the board: 2 s after the fourth abnormal reset in a row, then 4 s, 8 s and so on, up to 60 s. The log line `boot: N abnormal resets in a row, the safe boot did not end them: pause of N s` names the wait. The healthy run of 30 s counts from the end of the wait. So a board with a dead panel still resets, but at most once a minute.

`boot.rs` counts the resets in memory that a reset does not clear. A power-on starts the count again. A reset by the serial adapter's pin, which every flash and every serial capture makes, counts as a power-on.

## Fault test

The feature `fault-test` builds an image that makes one fault. `P4_FAULT=name` at build time picks the fault:

```
P4_FAULT=spin p4-hub/scripts/build.sh --features fault-test
```

A fault at a set time happens 5 s after the first frame, on the first three boots after a power-on, and never on a safe boot. So every run ends with a board that works. Three faults have their own rule: `panel-dead` acts on boots 1 to 7, `touch-hang` sleeps on boot 1 only, and `deep-loop` sleeps on boots 1 to 30.

| Name | The fault |
|---|---|
| `spin` | The main task loops forever. |
| `block` | The main task waits forever. |
| `lv-assert` | An LVGL call with a null object. |
| `panic` | A Rust panic. |
| `restart` | A restart that the firmware asks for (not abnormal). |
| `resets` | A panic on boot 1, a hang on boot 2, a restart on boot 3. |
| `touch-absent` | The touch controller does not answer. |
| `touch-late` | The touch controller answers only from the third search. |
| `touch-stuck` | Twice, the controller misses its wake signal; the second time it misses the repeat too. |
| `touch-cycle` | 50 sleep and wake cycles of the touch controller, with a count of failed reads. |
| `font-cut`, `font-crc`, `font-version`, `font-length` | The font file ends at half its length, has one changed byte, has format version 1, or gives a length far past the partition's end. |
| `sleep-no-timer` | The wake timer cannot be armed. The image then asks for each kind of sleep, and with `link` sends both sleep commands. |
| `sleep-no-line` | The wake line cannot be armed. The image asks for a light sleep of 5 s. |
| `sleep-long` | Not a fault: a light sleep of 12 s, longer than the watchdog's 5 s. |
| `link-sleep` | Not a fault, needs `link`: `SLEEP LIGHT` and then `SLEEP DEEP` with nothing to wake the board. Build with a short `P4_SLEEP_MAX_S`. |
| `panel-dead` | The panel's init step fails on boots 1 to 7 after a power-on, safe boots included, then works. Shows the pause between resets. |
| `touch-hang` | A deep sleep of 3 s on the first boot. At the start after the wake, every read of the touch controller is held to the time limit. |
| `deep-loop` | Not a fault: a deep sleep of 3 s on each boot, 30 times, to count hangs at the start after a wake. |
| `card-absent` | No SD card answers. |
| `card-corrupt` | The SD card's sector 0 reads as zeros, as on a card with no file system. The card's own bytes do not change. |
| `nvs-no-pages` | The settings store's start reports no free pages once: the one allowed erase of the `nvs` partition, and a notice on the screen. |
| `nvs-no-mem` | The store's start reports no memory: no store this boot, and a notice. |
| `nvs-newer` | The store's start reports a format from another ESP-IDF: the store is not used or changed, and a notice. |
| `nvs-start-hang` | The main task spins inside the store's start on boot 1. The watchdog resets it, and the next boot skips the store. |
| `nvs-full` | Every store write reports no space. 5 s after the first frame, a brightness change logs `store full` and stays in RAM. |
| `settings-bad` | Boot 1 stores values out of range and of the wrong type. Boot 2 logs each and uses the defaults, then a factory reset. |
| `settings-newer` | Boot 1 stores a `schema` newer than this firmware's. Boot 2 runs on defaults, shows a notice and writes nothing, then a factory reset. |
| `touch-stale-read` | At the start, 20 rounds of a touch read cut short by a 1 ms limit, each followed by the quick search of the touch addresses. Every search must find the controller. |

`P4_SLEEP_MAX_S=N` at build time sets the longest sleep (default 600 s) for any build.

## SD card

The card is on SDMMC slot 0, at 1 bit and 20 MHz. The radio link uses slot 1 of the same controller. RT-21 (SD card on the display board, `research/RT-21-display-sd-card.md`) has the board runs and what stays open.

- An app reaches the card through `Base::storage()`, the trait `Storage`. No call waits: `submit` gives a ticket, and `poll` gives the reply later. A task of its own does the card work.
- A write is safe against a power cut: the data goes to `NAME.p4new` first, and a rename puts it in place. The leftovers of a cut are cleaned up at the next mount.
- The firmware never formats a card. A card that is missing, unreadable or not FAT leaves a running board, and `card: state ...` in the log says why.
- A safe boot mounts the card only after the healthy run of 30 s. While the screen is off, the card's removal check stops. The card unmounts before a deep sleep or a planned restart.
- esp-hosted's stop takes the whole controller down. So the firmware's radio stop unmounts the card first and mounts it again after, and it refuses to stop while the card still holds slot 0.

## Settings store

The values that survive a reset: the brightness, the four idle values, the hotspot's name and two secrets (the hotspot password and the admin secret). They live in ESP-IDF's key-value store (NVS) in the `nvs` partition, in the namespaces `hub` and `hubsec`. The namespace `crash` is kept for R2-6 (crash record). RT-22 (settings store on the display board, `research/RT-22-display-settings-store.md`) has the board runs, the size budget and what stays open.

- An app reads and changes values through `Base::settings()`, the trait `SettingsApi`. A value out of its range is held to the range.
- A flash write blocks the screen for up to 47 ms when NVS erases a page. So the firmware writes while the screen is off, before a deep sleep and before a restart. A slider release and an idle-time change are saved at once (at most once a second), and an app calls `save_now` when a page with changes closes.
- Every NVS call runs on the main task before the main loop, or on the thread `settings-writer`, whose stack is in internal RAM. The boot log shows `settings: writer stack internal=true`.
- A secret never shows in a log: its type prints only its length.
- The start never erases the store by itself, except on "no free pages". A store with a `schema` newer than this firmware's is not changed: the hub runs on defaults and shows a notice. A factory reset (`SettingsApi::request_factory_reset`) erases `hub` and `hubsec` and restarts.
- The boot log line `settings: start: brightness N (stored|deep sleep|default), dim N s, off N s, low N s, state STATE, schema N` shows what the boot uses.

## Host tests

The power state machine, the link's command mapping and the power test mode run on the Mac against the fake hardware in `base/src/fake.rs`. From the repo root:

```
just p4-base
```

It runs the lints, the tests and a build without `std`. `just ci` includes it. To run the tests alone: `cargo test --manifest-path p4-hub/base/Cargo.toml --features power-test,fault-test,radio-test`. The tests put failures into the fake hardware: a touch controller that is absent or stops answering, a wake timer that does not arm, a light sleep that the chip refuses, and font files that are cut short, changed, of another version or of a wrong length. The link protocol's own tests run with the workspace tests (`just test`).

## Simulator

Needs SDL2 from Homebrew (`brew install sdl2`) and a font file (see "Fonts"). Run Cargo from inside `p4-hub/sim`, so that it reads that folder's `.cargo/config.toml`.

```
cargo build
target/debug/p4-hub-sim
```

`--shots DIR` writes one PNG for each page. `--drag-test` times a scripted drag on the Read page. `--font-set NAME` loads `fonts/fonts-NAME.bin` in place of the default set. `--card DIR` uses a folder as the SD card; without it the card is absent. `--settings FILE` names the settings file (default `target/sim-settings.txt`), one line a key; `--set KEY=VALUE` changes one value and saves it (`--set brightness=40`).

## Fonts

The image holds LVGL's built-in Latin font. All other text is drawn with TrueType fonts from a font file in the `fonts` partition. A font set is a named list of scripts, and the font file holds one set.

| Font set | Scripts | Size of the font file |
|---|---|---|
| `default` | `latin` (Latin, Latin Extended, Greek, Cyrillic), `hebrew`, `emoji` (emoji and symbols) | 1,324,864 bytes |
| `all` | `latin`, `hebrew`, `arabic`, `devanagari`, `cjk` (the 3,755 most common Chinese characters), `emoji` | 2,836,940 bytes |

`fonts/font-sets.toml` defines the sets and the scripts. To carry another script in a build, add a set there (for example the default scripts plus `cjk`), build its font file and flash it. Text in a script that the font file lacks shows as empty boxes. An app asks the base which scripts are there: `Base::fonts()` gives the set's name and `has(script)`.

Needs Python 3.11 or later with the package in `fonts/requirements.txt`.

```
fonts/fetch.sh
python3 fonts/build_fonts.py --set default
```

`fetch.sh` downloads each font from the commit that `font-sets.toml` pins and checks its SHA-256 hash. `build_fonts.py` writes `fonts/fonts-NAME.bin`; `--list` prints the sets. Git ignores the font files and the downloads.

The font file has a header with a magic, a format version, its length, a CRC-32 checksum, and the set's name; `base/src/fonts.rs` describes the format. The firmware checks all of it at each start, and runs with the built-in font when a check fails.

## Flash layout

`firmware/partitions.csv`, for the 16 MB flash:

| Partition | Offset | Size | What it is for |
|---|---|---|---|
| `nvs` | 0x9000 | 16 KB | ESP-IDF's key and value store: the settings store (see "Settings store"). |
| `otadata` | 0xD000 | 8 KB | Which app slot the bootloader starts. Blank means `ota_0`. |
| `phy_init` | 0xF000 | 4 KB | Radio calibration data. Kept from the stock layout. |
| `ota_0` | 0x10000 | 4 MB | App slot 1. A flash over USB writes the app here. |
| `ota_1` | 0x410000 | 4 MB | App slot 2, for an update that the firmware downloads. No updater exists yet. |
| `fonts` | 0x810000 | 4 MB | The font file. The firmware finds it by this name. |
| `storage` | 0xC10000 | 3.94 MB | Reserved for files and settings. No file system yet: nothing reads or formats it. |

There is no factory app: an updater needs two slots, and a third copy of the app would take the space of `storage`. The layout, the checks behind it and the sizes are in `research/RT-19-display-flash-layout-and-boot.md`.

## Board

Needs the `esp` Rust toolchain from `espup` (`~/export-esp.sh`), `ldproxy`, `espflash`, and ESP-IDF v5.5.2 (`IDF_PATH`, default `~/esp/esp-idf-v5.5.2`).

```
scripts/build.sh
scripts/flash.sh PORT
scripts/flash-fonts.sh PORT
```

`scripts/build.sh --features link` builds with the link. The build uses `Cargo.lock` as it is (`--locked`). `scripts/flash.sh` writes the bootloader, the partition table and the app. `scripts/flash-fonts.sh PORT [SET]` writes one font set's file (default `default`) to the `fonts` partition; it reads the partition's place and size from the partition table of the last build, and stops when the font file is missing, lacks its magic or does not fit. Write the font file once; a firmware flash keeps it. Both flash scripts stop unless `espflash board-info` reports an ESP32-P4.

A board that ran a firmware with another partition table needs the firmware flash and the font flash once each.

The board settings in `firmware/sdkconfig.defaults` (flash, PSRAM, memory) come from the sdkconfig of Elecrow's V1.2 LVGL lesson. With them, ESP-IDF builds the same configuration as the build measured in RT-6 (GUI toolkit).
