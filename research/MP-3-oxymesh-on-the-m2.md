# MP-3: the Rust MeshCore port oxymesh on the M2

Date: 2026-12-14 (Pacific). Results of step MP-3 in [`docs/plan-m2-path.md`](../docs/plan-m2-path.md) (EFF-4, a Rust MeshCore port on the M2, in [RT-15, the next-step sketches](RT-15-next-step-sketches.md)). This file covers EFF-4 step 1 and the desk half of step 2. Steps 3 to 6 are open.

## Result

The port needs no esp-hal version move. The board test program starts on the M2 on esp-hal 1.2.2, 1.2.3 and 1.1.2 when the esp toolchain is version 1.97.0.0. The same program on esp-hal 1.2.3 does not start when the esp toolchain is version 1.100.0.0. So the board is not the cause of BRD-11 in the [pins file](POC-1b-m2-pins-and-radio-preset.md) (images on esp-hal 1.2.3 do not start on the M2). The likely cause is esp-hal 1.2.3 together with esp toolchain 1.100.0.0: esp-hal 1.3.0 starts on that toolchain.

The port `tduh42/oxymesh` locks esp-hal 1.2.2, and its CI pins esp toolchain 1.97.0.0. Its M5 repeater builds unchanged on that toolchain on this Mac.

No oxymesh image is flashed yet. The port's default radio settings are the EU preset, so its source needs a patch first (OXY-3).

How each claim is marked: a fact from the port's source has a path in the port. **[I]** is an inference of this file.

## What was tested

| Item | Content |
|---|---|
| Board | ThinkNode M2 (ESP32-S3, 4 MB flash, chip revision v0.2), with the stock MeshCore Wi-Fi companion before and after the test. |
| Backup (XR-7) | The full 4 MB flash, read twice with the same hash, in a file outside git (XR-4). |
| Test program | The read-only board test program of BRD-11. It prints seven `STEP` lines at start, then one block of readings in each round. It sends no radio command that transmits. Outside git. |
| Port | `tduh42/oxymesh`, commit `c19a7e0` (2026-11-30), a local clone with no edit. |
| Toolchains | `esp` 1.100.0.0 (rustc 1.100.0-nightly, 2026-11-16) and `esp` 1.97.0.0 (rustc 1.97.0-nightly, 2026-07-08). Both came with the same linker package, `xtensa-esp-elf` 16.1.0_20260609. |
| Flash | `espflash flash --chip esp32s3`, with the bootloader that espflash brings. |
| Capture | 30 seconds of serial output after a reset, for each image. |

Each version was pinned with `=` in the test program's manifest. The other crate versions follow a lock file of a port that uses that esp-hal version: oxymesh for 1.2.2 and 1.2.3, `neilalexander/mcrs` for 1.1.2.

| esp-hal | esp-bootloader-esp-idf | esp-backtrace | esp-println | esp-rom-sys | xtensa-lx-rt |
|---|---|---|---|---|---|
| 1.1.2 | 0.5.0 | 0.20.0 | 0.18.0 | 0.1.5 | 0.22.0 |
| 1.2.2 | 0.6.0 | 0.20.0 | 0.18.0 | 0.1.5 | 0.23.0 |
| 1.2.3 | 0.6.0 | 0.20.0 | 0.18.0 | 0.1.5 | 0.23.0 |
| 1.3.0 (control) | 0.7.0 | 0.21.0 | 0.19.0 | not read | not read |

Three source lines of the test program differ for the older versions: the ADC calls return a value there, not a `Result`.

## The test program on the M2

| ID | esp-hal | esp toolchain | Links | Result on the M2 in 30 seconds |
|---|---|---|---|---|
| TCH-1 | 1.2.2 | 1.97.0.0 | Yes | Starts. 7 `STEP` lines, 5 rounds, no reset. |
| TCH-2 | 1.2.3 | 1.97.0.0 | Yes | Starts. 7 `STEP` lines, 5 rounds, no reset. |
| TCH-3 | 1.1.2 | 1.97.0.0 | Yes | Starts. 7 `STEP` lines, 5 rounds, no reset. |
| TCH-4 | 1.2.3 | 1.100.0.0 | Yes | Does not start. No `STEP` line, and 3 watchdog resets (`RTCWDT_RTC_RST`). This repeats BRD-11. |
| TCH-5 | 1.3.0 | 1.100.0.0 | Yes | Starts. 7 `STEP` lines, 5 rounds, no reset. The control: the image built on 2026-12-13. |
| TCH-6 | 1.2.2 | 1.100.0.0 | No | Not flashed. The linker stops with `dangerous relocation: l32r: literal placed after use` in `__pre_init`. |
| TCH-7 | 1.1.2 | 1.100.0.0 | No | Not flashed. The same linker error. |

TCH-2 and TCH-4 use the same source and the same lock file.

The linker error of TCH-6 has a likely cause in source. esp-hal 1.2.3 differs from 1.2.2 in the start-up code of `src/soc/mod.rs`: it puts the section switch and the code of `__pre_init` in one assembly block. Its comment says that rustc does not emit separate assembly blocks in source order. The other differences are formatting, one change to how a pin's output is switched off (`src/gpio/mod.rs`), and clock code for another chip. So esp-hal 1.2.3 holds a fix for linking on a newer compiler **[I]**.

Not known: the fault that stops TCH-4 after it links. Not tested: esp-hal 1.3.0 on toolchain 1.97.0.0, and any toolchain version between 1.97.0.0 and 1.100.0.0.

## What this changes

| ID | Change |
|---|---|
| CHG-1 | BRD-11 says that images on esp-hal 1.2.3 do not start on the M2. With TCH-2, that holds only for esp toolchain 1.100.0.0. |
| CHG-2 | EFF-4 step 2 planned a move of the port to the esp-hal 1.3.0 version set if 1.2.2 did not start. 1.2.2 starts, so that move is not needed. The port's own toolchain version is enough. |
| CHG-3 | The stop rule of MP-3 ("the port does not build on the esp-hal 1.3.0 version set after a day") does not apply. |
| CHG-4 | MP-4 has the start condition that `firmware/` moves to the esp-hal 1.3.0 version set (AP-4, OWN-1). A second way exists now: keep `firmware/` on esp-hal 1.2.x and build it with esp toolchain 1.97.0.0. Not tested: the repo's `firmware` image on that toolchain on the M2. The choice is the owner's. |

## oxymesh at the desk

| ID | Finding | Source in the port |
|---|---|---|
| OXY-1 | The lock file resolves esp-hal 1.2.2, esp-bootloader-esp-idf 0.6.0, esp-backtrace 0.20.0, esp-println 0.18.0, esp-rtos 0.4.0 and esp-radio 1.0.0-beta.1. | `firmware/esp32s3/Cargo.lock` |
| OXY-2 | The CI build and the release build pin esp toolchain 1.97.0.0. The README names no version. | `.github/workflows/ci.yml`, `.github/workflows/release.yml` |
| OXY-3 | A new install starts the radio on 869.618 MHz, 62.5 kHz, SF 8, CR 5, at 22 dBm. That is the EU preset, not the US preset (910.525 MHz, 62.5 kHz, SF 7, CR 5). | `crates/mc-node/src/node.rs:211` and `:264` |
| OXY-4 | At the first start, the port reads the C++ firmware's file system at 0x290000 and imports the node's key and its settings from `/prefs.json`. It never writes that file system. The M2's stock image has its file system at the same address. | `docs/decisions/0006-partitions-and-migration.md`, `firmware/esp32s3/src/run/server.rs:170`, `crates/mc-spiffs/src/repeater.rs:166` |
| OXY-5 | If the import finds a key but no settings file, the port keeps the default radio settings of OXY-3. If the import fails, the port makes a new key and keeps the same defaults. | `crates/mc-spiffs/src/repeater.rs:166`, `firmware/esp32s3/src/run/server.rs:178` |
| OXY-6 | The repeater transmits without a command. It sends one advert 16 seconds after the start. With the default settings it then sends a local advert every 2 minutes and a flood advert every 47 hours, and a button sends one too. A repeater also forwards packets and answers logins and requests. | `crates/mc-server/src/server.rs:84`, `:119-120` and `:333-400`, `firmware/esp32s3/src/bin/server/m5.rs:412` |
| OXY-8 | The radio code has the image calibration band for 902 to 928 MHz, and the stored settings have no range check on the frequency. | `firmware/esp32s3/src/sx126x.rs:434-440`, `crates/mc-node/src/persist.rs:180` |
| OXY-7 | The unchanged M5 repeater `rpt-m5` builds in release mode on esp toolchain 1.97.0.0 on this Mac. | Build output |

OXY-4 changes one line of the plan. The plan says that a Rust image in place of a MeshCore image loses the node's settings and key pair. With oxymesh, a repeater on the M2 would likely take the stock companion's key and radio settings **[I]**. The node would then show as a repeater under the same key. Not tested on the board.

## Before the first oxymesh flash

1. Patch both default settings of OXY-3 in the clone to the US preset. Do not rely on the import of OXY-4 for the frequency.
2. Read the port's start-up path for each place that sets the radio, as for the forks of MP-2.
3. Make the first image listen only: the frequency forced to the US preset after the settings load, and each frame that is due dropped before the transmitter. Both are local edits in the clone, done on 2026-12-14.
4. Erase the port's own store partition, since unknown bytes there stop the start (`firmware/esp32s3/src/flashstore.rs:182`).
5. Decide with the owner whether the repeater takes the stock node's key (OXY-4). Decide with the owner whether the repeater forwards packets on the local mesh during the test.
6. Write the M2 board file (EFF-4 step 3). A first version builds in the clone (radio, console, one button, the LED), and is not flashed.
