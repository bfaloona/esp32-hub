# RT-19: Display firmware flash layout, fonts and boot time

Status: code and board runs done 2026-12-16, on the display board (Elecrow CrowPanel Advanced 7", board V1.2, ESP32-P4 at chip revision v1.3, 16 MB flash).

## Question

Which flash layout can the display board's base firmware keep, how does a build choose its fonts, and how much of the boot time is a fixed cost that can go?

## Short answer

- The flash has two app slots of 4 MB, a `fonts` partition of 4 MB and a reserved `storage` partition of 3.94 MB. There is no factory app. The board boots from this table.
- The firmware finds the fonts by the partition's name. The font file has a version, its length and a checksum, and the firmware checks all of it before use. Four damaged files each ended in a running board with the built-in font.
- A font set is a named list of scripts. The default set (Latin, Hebrew, emoji) is 1.32 MB, and the set with every script is 2.84 MB. Both ran on the board and in the simulator.
- The first frame is drawn 3.27 s after reset. It was 4.54 s. The PSRAM memory test (0.95 s) and LVGL's info-level log lines (0.36 s) are gone.
- The font check costs 98 ms of each boot with the default set, and 209 ms with every script.
- The wake from deep sleep takes 3.36 s from the timer to a drawn screen. It was 4.66 s.

## The partition table

`p4-hub/firmware/partitions.csv`. The offsets are fixed in the file, so a later edit cannot move a partition by accident.

| Partition | Offset | Size | Reason |
|---|---|---|---|
| `nvs` | 0x9000 | 16 KB | Settings store of ESP-IDF. The Wi-Fi code keeps its data here. Unchanged. |
| `otadata` | 0xD000 | 8 KB | Names the app slot that the bootloader starts. Unchanged. |
| `phy_init` | 0xF000 | 4 KB | Radio calibration data. Unchanged. |
| `ota_0` | 0x10000 | 4 MB | App slot 1. `espflash flash` writes the app here. |
| `ota_1` | 0x410000 | 4 MB | App slot 2, for an update with a way back. Empty today. |
| `fonts` | 0x810000 | 4 MB | The font file. The largest set is 2.84 MB (2,836,940 bytes), so 1.36 MB is free. |
| `storage` | 0xC10000 | 3.94 MB | Reserved. No file system is chosen, and nothing formats it. |

Room in an app slot: the normal image is 1.05 MB (1,053,184 bytes). A throwaway build with the Wi-Fi code, esp-hosted and the Bluetooth host (NimBLE) was 1.67 MB (1,665,296 bytes against 1,056,240 for the same code without them, measured before the two boot changes below: about 609 KB more). That fills 40 % of a slot.

The table before this work had a factory app and two slots of 0x3F0000 bytes each, and the font file sat in the second slot at an offset that three files held as a number.

The layout that was not taken: keep the factory app, and give the fonts the slot they were in. It leaves about 190 KB for storage. It was the fallback in case the board did not boot without a factory app.

## What was checked about the bootloader and espflash

| Check | Source | On the board |
|---|---|---|
| With a blank `otadata` and no factory app, the bootloader starts `ota_0`. | ESP-IDF v5.5.2, `bootloader_utility.c`, lines 408 to 417 | `otadata` erased, then a boot: `boot: No factory image, trying OTA 0`, then `Loaded app from partition at offset 0x10000` (`s2/blank-otadata-boot.log`). |
| `espflash flash` writes the app to `ota_0`. | espflash 4.7.0, `image_format/idf.rs`, lines 666 to 682: the partition named `factory`, or else the first app partition | The flash log gives the app's size against a 4,194,304 byte partition, and the boot after it runs the new build (the `build:` line). |
| The bootloader writes the first `otadata` entry. | `bootloader_utility.c`, `set_actual_ota_seq` | `otadata` read back after the boot holds 12 bytes that are not 0xFF: sequence 1, state valid, a checksum. |
| The tools read the table. | | ESP-IDF's `gen_esp32part.py` and `espflash partition-table` both accept it. The bootloader prints all seven rows. |

Logs are in `local/display-fw-2-3-4/s2/` (not in git).

## The font file

Format 2. All numbers are little-endian.

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | Magic `P4FT` |
| 4 | 4 | Format version, 2 |
| 8 | 4 | Total length of the file in bytes |
| 12 | 4 | CRC-32 (the zlib one) of the bytes from offset 16 to the end |
| 16 | 4 | Count of fonts |
| 20 | 16 | Name of the font set, padded with zero bytes |
| 36 | 24 for each font | Offset, length, and the script's name in 16 bytes |
| after the table | | The fonts, each padded to 4 bytes |

The parser (`p4-hub/base/src/fonts.rs`) checks the magic, the version, the length against the partition's size, the checksum, the count, each offset and length, and the first bytes of each font. It gives the reason when it refuses a file. The board then logs the reason and runs with the built-in font.

Host tests cover a good file, an erased partition, a file cut at every length, one changed byte, a wrong version, a wrong length, a wrong count and an offset outside the file.

On the board, the `fault-test` feature damages a copy of the file at start. Each of the four cases drew its first frame:

| Case | Log line (shortened) |
|---|---|
| `font-cut` | `refused: the header gives 1324864 bytes, 662432 are there` |
| `font-crc` | `refused: checksum 2767480b, the header gives cadfcb2b` |
| `font-version` | `refused: format version 1, this firmware reads 2` |
| `font-length` | `refused: the header gives 4294967295 bytes, 64 are there` |

### The cost of the check

The check reads every byte of the file from flash at each boot.

| Font set | File size | Check time |
|---|---|---|
| default | 1.32 MB | 98 ms |
| all | 2.84 MB | 209 ms |

That is about 74 ms for each MB. Likely cause: the read speed of the flash through the memory map. The checksum code reads 8 bytes in each step, and the rate of 13 MB a second is too low for the CPU to be the limit. This was not tested.

## Font sets

`p4-hub/fonts/font-sets.toml` holds each script's font with its download address at a fixed commit and its SHA-256, and the sets. `fetch.sh` checks each hash. `build_fonts.py --set NAME` writes `fonts-NAME.bin`. `flash-fonts.sh PORT NAME` reads the partition's offset and size from the built table, and stops when the file is missing, does not start with the magic, or is larger than the partition.

| Script name | What it holds | Bytes |
|---|---|---|
| `latin` | Noto Sans: Latin, Latin Extended, Greek, Cyrillic | 621,572 |
| `hebrew` | Noto Sans Hebrew | 26,860 |
| `arabic` | Noto Sans Arabic | 234,892 |
| `devanagari` | Noto Sans Devanagari | 243,520 |
| `cjk` | 3,755 common Chinese characters | 1,033,592 |
| `emoji` | Emoji, with the symbols from U+2600 to U+27BF | 676,324 |

| Set | Scripts | File size |
|---|---|---|
| `default` | latin, hebrew, emoji | 1,324,864 bytes |
| `all` | latin, hebrew, arabic, devanagari, cjk, emoji | 2,836,940 bytes |

The firmware image is the same for every set: the set is the file in the `fonts` partition. The boot log names it (`ui: fonts: set "default" from the partition fonts: latin, hebrew, emoji`). An app asks the base which scripts the file holds. The demo's Scripts page shows a line only when the file holds its script.

Text in a script that the file lacks shows the font's placeholder boxes. The simulator shows this for Thai, which no set holds (`local/display-fw-2-3-4/sim-s2-default/`, `sim-s2-all/`). Both sets ran on the board: the log names the set and each font, and the first frame is drawn. Whether each script looks right on the glass is a check for the owner.

## Boot time

One boot of each image, in ms after reset. Three boots of one image differ by 5 ms at most.

| Step | Baseline | Final | Change |
|---|---|---|---|
| Bootloader start to the end of the partition table | 28 to 108 | 28 to 111 | The table has one more row. |
| App image loaded and checked | to 317 | to 323 | |
| PSRAM found, timing tuned | to 553 | to 559 | |
| PSRAM memory test | 555 to 1507 | none | BT-1 (the PSRAM memory test at boot): off. |
| App start lines, to the `build:` line | to 1644 | to 700 | |
| Board up: panel, touch, backlight | 1852 | 907 | |
| Font check | none | 915 to 1013 | New: 98 ms. |
| Fonts and the app's screens built | 1852 to 2343 | to 1102 | BT-2 (LVGL log level INFO): about 150 log lines gone. |
| First frame drawn | 4542 | 3264 | |

The baseline is the firmware before this work (commit `5dc1bce`), with the font file of every script. The final image is the normal build with the default font set.

### The two fixed costs

| Item | Change | Before | After | Cost |
|---|---|---|---|---|
| BT-1 (the PSRAM memory test at boot) | `CONFIG_SPIRAM_MEMTEST=n` | First frame 4573 ms after reset | 3630 ms | A bad PSRAM is not found at boot. The owner accepted this. |
| BT-2 (LVGL log level INFO) | `LV_LOG_LEVEL_WARN` in `lv_conf.h` | First frame 2929 ms after app start | 2565 ms | LVGL's info lines are gone. The `perf:`, `power:`, `mem:` and `ui:` lines come from the firmware and stay. |

Each row is three boots of one image, with the first boot after the flash left out. The figures of BT-1 (the PSRAM memory test at boot) count from reset, because the figure from app start does not hold the test. The image before each change is the image of the step before it: for BT-1 the new layout with the font check, and for BT-2 (LVGL log level INFO) that image with the memory test off. Both sit about 30 ms above the baseline. Likely cause: the font check (98 ms), less the time for the three fonts that the default set does not hold. With the set of every script, which is the baseline's fonts, the first frame came at 3106 to 3107 ms after app start against 2894 to 2898 ms: 209 ms more, which is the check time for that set.

### Other figures against the baseline

| Figure | Baseline | Final | Limit |
|---|---|---|---|
| First frame, app start to drawn | 2894 to 2898 ms | 2564 to 2567 ms | Meant to change. |
| Frame time on the fast text scroll (`frame-test` build) | 106 frames, 45.2 ms | 107 frames, 44.9 ms | 0.5 ms: yes |
| Flush time for each call | 0.427 ms | 0.430 ms | 0.01 ms: yes |
| Free internal RAM after the app's screens are built | 294 KB | 298 KB | |
| Link self-test | 9 of 9 | 9 of 9 | yes |
| The ten `returned from` lines of the power test | 181, 50, 50, 170, 177, 179, 220, 234, 179, 216 ms | 181, 50, 50, 170, 176, 178, 220, 234, 178, 215 ms | 3 ms: yes |
| `dsi up in` | 157, 158, 156 ms | 157, 158, 156 ms | yes |
| Deep sleep, timer to a drawn screen | 4662 ms | 3359 ms | Meant to change. |
| Image size, normal build | 1,046,672 bytes | 1,053,184 bytes | |

## Build safety

- The auto-scroll at boot is a test. It is behind the cargo feature `frame-test`, so the normal build does not run it. The power test includes it.
- The `build:` line of the boot log names the features of the build, and the `ui: fonts:` line names the font set.
- `scripts/build.sh` builds with `--locked`.

## Still open

- OPEN-1: `espflash flash` always writes `ota_0`. When an updater has made `ota_1` the active slot, a flash by cable changes a slot that the bootloader does not start. The flash script must then erase `otadata` first. No updater exists yet.
- OPEN-2: the font check costs 74 ms for each MB at every boot. A checksum for each font, checked when the font is first used, would move the cost off the boot. Not built.
- OPEN-3: the `storage` partition has no file system.
- OPEN-4: the first frame's draw takes 2.15 s of the 3.27 s (the `draw` figure of the `perf: first frame` line, 2152 ms). It is the largest part of the boot, and it is not part of this work.

## For the owner

- Look at each script on the glass, for the default set and for the set with every script. The simulator's screenshots are the proof so far.
