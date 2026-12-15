# Display board

Firmware for the display board (Elecrow CrowPanel Advanced 7", ESP32-P4, 1024x600 MIPI-DSI, GT911 touch), and a Mac simulator that runs the same UI code. The stack is the one chosen for PD-2 (display board stack and GUI toolkit): Rust `std` on ESP-IDF v5.5.2, with LVGL 9.5 through `lv_bevy_ecs`. The results that led to it are in `research/RT-6-gui-toolkit.md`, "POC-2 proof results".

The UI is a test screen with three pages: Controls (buttons, a switch, a backlight slider, a touch pad), Read (196 KB of wrapped text with an automatic scroll test) and Scripts (one line in each of several scripts).

| Path | What it is |
|---|---|
| `firmware` | The board firmware. Board init (power, I2C, touch, MIPI-DSI, backlight) is in Rust; Espressif's EK79007 panel and GT911 touch components are in C. `src/ui.rs` is the UI. |
| `sim` | The Mac simulator. It includes `firmware/src/ui.rs` and `firmware/lv_conf.h` unchanged. |
| `fonts` | Scripts to download the Noto fonts and pack them into one font file for the board. |
| `scripts` | Build and flash scripts for the board. |

Neither crate is in the repo's Cargo workspace, and `just ci` does not build them.

## Simulator

Needs SDL2 from Homebrew (`brew install sdl2`) and the font file (see "Fonts"). Run Cargo from inside `display/sim`, so that it reads that folder's `.cargo/config.toml`.

```
cargo build
target/debug/hub-display-sim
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
scripts/flash.sh /dev/cu.usbserial-PORT
scripts/flash-fonts.sh /dev/cu.usbserial-PORT
```

Write the font file once; a firmware flash keeps it. It goes in the `ota_1` partition, so that partition does not hold an update image. Both flash scripts stop unless `espflash board-info` reports an ESP32-P4.

The board settings in `firmware/sdkconfig.defaults` (flash, PSRAM, memory) come from the sdkconfig of Elecrow's V1.2 LVGL lesson. With them, ESP-IDF builds the same configuration as the build measured in RT-6.
