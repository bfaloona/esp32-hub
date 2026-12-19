# MP-3: the Rust MeshCore port oxymesh on the M2

Date: 2026-12-14 (Pacific). Results of step MP-3 in [`docs/lora-hub/lora-hub-tracker.md`](../../docs/lora-hub/lora-hub-tracker.md) (EFF-4, a Rust MeshCore port on the M2, in [RT-15, the next-step sketches](RT-15-next-step-sketches.md)). This file covers EFF-4 steps 1 to 4: the board test program, the M2 board file, and the port on the board. The board file went to the port as [pull request 13](https://github.com/tduh42/oxymesh/pull/13) on 2026-12-14.

Since 2026-12-16 the hub firmware uses no oxymesh code: it uses meshcore-rs (OWN-5 in [`docs/lora-hub/lora-hub-tracker.md`](../../docs/lora-hub/lora-hub-tracker.md)).

## Result

The port needs no esp-hal version move. The board test program starts on the M2 on esp-hal 1.2.2, 1.2.3 and 1.1.2 when the esp toolchain is version 1.97.0.0. The same program on esp-hal 1.2.3 does not start when the esp toolchain is version 1.100.0.0. So the board is not the cause of BRD-11 in the [pins file](POC-1b-m2-pins-and-radio-preset.md) (images on esp-hal 1.2.3 do not start on the M2). The likely cause is esp-hal 1.2.3 together with esp toolchain 1.100.0.0: esp-hal 1.3.0 starts on that toolchain.

The port `tduh42/oxymesh` locks esp-hal 1.2.2, and its CI pins esp toolchain 1.97.0.0. Its M5 repeater builds unchanged on that toolchain on this Mac.

oxymesh runs on the M2 as a repeater. It starts, takes the stock node's key and name, receives packets from the local mesh, and a second radio decodes its advert (section "oxymesh on the M2"). The stopping point of MP-3 is met. The port's default radio settings are the EU preset (OXY-3), so the test image forces the US preset with a local edit.

How each claim is marked: a fact from the port's source has a path in the port. **[I]** is an inference of this file.

## What was tested

| Item | Content |
|---|---|
| Board | ThinkNode M2 (ESP32-S3, 4 MB flash, chip revision v0.2), with the stock MeshCore Wi-Fi companion before and after the test. |
| Backup (XR-7) | The full 4 MB flash, read twice with the same hash, in a file outside git (XR-4). |
| Test program | The read-only board test program of BRD-11. It prints seven `STEP` lines at start, then one block of readings in each round. It sends no radio command that transmits. Outside git. |
| Port | `tduh42/oxymesh`, commit `c19a7e0` (2026-11-30), a local clone. The toolchain test and the desk findings use it with no edit. The image for the board comes from a local branch on that commit. |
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

OXY-4 changes one line of the plan. The plan said that a Rust image in place of a MeshCore image loses the node's settings and key pair. With oxymesh, a repeater on the M2 takes the stock node's key and name, and the node shows as a repeater under the same key (M2R-2, M2R-8). Not shown: that the radio settings come from the import, because the test image forces them.

## oxymesh on the M2

Tested on 2026-12-14, from about 5:35 PM to 6:14 PM Pacific. The stock image was on the board before and after.

### The image

The M2 board file is new and local: a branch of the clone, 10 commits on `c19a7e0`, not pushed. It has the radio (an SX1262 with DIO2 as the RF switch and a 3.3 V TCXO on DIO3), the text console on UART0, the function button and the LED. It has no code for the screen, the battery, the buzzer, light sleep or power off, so the screen stays blank.

These parts of the image are local edits for a test in the United States, and are not for the port:

| ID | Local edit |
|---|---|
| LOC-1 | A build feature forces 910.525 MHz, 62.5 kHz, SF 7, CR 5 after the settings load. |
| LOC-2 | The M2 image never keys the transmitter unless a second build feature is set. Each frame that is due is dropped with a log line. |
| LOC-3 | With the transmitter on, each frame is checked at the transmit site: the occupied band must lie inside 902 to 928 MHz, and the last radio setup must have worked. A console command can retune the radio after the start, so a check at the start is not enough. |

The port's own default settings are not changed. Its host checks (`scripts/ci.sh` without the fuzz and firmware parts) pass on the branch, and the firmware lints pass with each feature set.

Two code reviews ran before the flash. The four findings below are fixed in the branch. Three lesser findings of the second review are open (the last list of this section).

| Review | Finding |
|---|---|
| First | A long press did nothing on a board with no code for the screen. |
| First | A change of the port's defaults broke its host tests. |
| First | A build without the test feature could transmit on any stored frequency. |
| Second | A failed radio setup could leave the chip on an earlier frequency while the band check read the new one. |

### Procedure

1. Read a new backup of the full flash, twice (XR-7).
2. Erase the port's store partition (0x1D0000, length 0xC0000).
3. Flash the listen-only image with `espflash flash --chip esp32s3 --partition-table` and the port's `partitions.csv`.
4. Read the start-up lines and the console command `get radio`.
5. Set a random admin password on the console. Send `set repeat off` on the console. Flash the same listen-only image again with no erase. Count the frames it drops in 2 minutes.
6. Flash the image with the transmitter on, with no erase. Set the node's clock (`time`). Send a zero-hop advert (`advert.zerohop`).
7. Restore the stock image with `espflash write-bin` at 0x0.

### Results

| ID | Result | Proof |
|---|---|---|
| M2R-1 | The port starts on the M2. | Serial line `oxymesh on the M2: repeater`. No reset in the captures. |
| M2R-2 | The import of OXY-4 works on the M2: the port reads the stock companion's key and name from the C++ file system. | Serial line `import: C++ node, 0 clients, 0 regions`. The console gives the stock node's name. The 32 bytes of the repeater ID in the port's banner occur one time in the stock backup, in the first block of the C++ file system. |
| M2R-3 | The radio runs on the US preset. | Console `get radio`: `910.5250244,62.5,7,5`. Serial line `radio: 910525 kHz, 62500 Hz, SF 7, CR 5, 22 dBm`. |
| M2R-4 | The port receives on the M2. | 11 lines `rx: packet N` in the first 40 seconds, RSSI from -96 to -103 dBm; 23 in a later 2 minutes. |
| M2R-5 | The listen-only image keys no transmitter. | Each received packet is followed by `listen only: dropped a N byte frame` while forwarding is on. Read in source: the one transmit call (`firmware/esp32s3/src/sx126x.rs`, `transmit`) has one caller, behind the switch. |
| M2R-6 | With forwarding off, the node wants to send one frame in 2 minutes: the start-up advert (115 bytes). | The second listen-only capture. The console gives `advert.interval` 0 and `flood.advert.interval` 47 after the import. |
| M2R-7 | The settings in the port's store survive a flash with no erase. | `get repeat` gives `off` after the second flash. |
| M2R-8 | The port transmits on the M2, and a second radio decodes it. | Serial `transmitter: on, 902 to 928 MHz only` and `tx: frame started` after `advert.zerohop` at 6:10 PM. The owner's phone app, through a BLE LoRa device, lists the node under "Discover Contacts" as a repeater, last heard 6:10 PM. The owner's report; no screenshot. |
| M2R-9 | The stock image comes back. | After `write-bin` of the backup, the serial output has the stock image's heap lines and no oxymesh line, and the node joins Wi-Fi. |

M2R-8 also closes BRD-14 in the pins file for the hardware: the M2's transmit path works. It does not show a transmit by the stock image.

Limits:

- The received packets of M2R-4 are traffic of the local mesh. No message of the owner's was sent during the test, and a repeater does not decode channel messages.
- GPIO48 stays low, as MeshCore's M2 target leaves it. Receive and transmit both work at that level. GPIO48 high was not tested.
- Not tested: forwarding with the transmitter on, a login, the button and the LED, a run longer than a few minutes, transmit power, and the port's room server role.
- The node's clock starts at the build time. An advert sent before the clock is set carries an old time; no test checked if a receiver drops it.
- Log lines written just before the console takes UART0 are lost. The board file logs the radio settings after that point.
- The app did not add the repeater to its contact list by itself.
- Open findings of the second review: dropped frames count as sent in the node's counters; the forced preset reaches the port's store on a later save; a short click can read as a long press if the main loop stalls for more than 600 ms.
- Three commits came after the second review and had no review: the check that the last radio setup worked (part of LOC-3), the move of the two log lines, and the log line for a sent frame. The first of them ran with the transmitter on.

### The clean branch on the M2

Tested on 2026-12-14, from about 9:05 PM to 9:30 PM Pacific: the branch `m2-repeater` at `0f9e4b8`, the one in pull request 13. It has no local US edit, so it transmits on the radio settings it finds in the port's store. The steps put the US preset in the store first, with the transmitter off.

1. Read the full flash twice. The two files differ in one byte of the NVS partition: the stock image ran between the reads.
2. Erase the port's store partition. Flash the listen-only image of the section above (LOC-1 and LOC-2, with the transmitter off).
3. On its console, send `set radio 910.525,62.5,7,5` and `set repeat off`, and set a new admin password.
4. Flash the `rpt-m2` image of the clean branch with no erase. Read the console.
5. Restore the stock image with `espflash write-bin` at 0x0.

| ID | Result | Proof |
|---|---|---|
| M2R-10 | The listen-only image keeps the transmitter off and receives. | Serial lines `radio: 910525 kHz, 62500 Hz, SF 7, CR 5, 22 dBm` and `transmitter: off (listen only)`, then received packets and `listen only: dropped a N byte frame`. |
| M2R-11 | `set radio` saves the settings. | Console `OK - reboot to apply`. In source, `set radio` saves the node settings (`crates/mc-server/src/console.rs`, `common`; `crates/mc-server/src/persist.rs`, `SavePrefs`). |
| M2R-12 | The clean branch starts on the stored US preset. | Console after the flash: `get radio` gives `910.5250244,62.5,7,5`, `get repeat` gives `off`, and `ver` gives `v1.18.0-oxymesh`. |
| M2R-13 | The clean branch answers `powersaving on` as its spec says. | Console `Board not supported`. |
| M2R-14 | The clean branch sends its start advert. | Console `stats-packets`: `"sent":1`, `"direct_tx":1`, `"flood_tx":0`. No second radio checked this transmit. |
| M2R-15 | The stock image comes back. | Its heap lines on the serial port, and the node joins Wi-Fi. |

Not tested on the clean branch: the button, the LED, `poweroff`, a login and the room server role. The owner stopped the test before these steps.

## Before the first oxymesh flash

This list is the state before the test above. Items 1 and 3 changed: the defaults stay as the port has them, and the forced preset and the transmitter switch are build features (LOC-1 to LOC-3).


1. Patch both default settings of OXY-3 in the clone to the US preset. Do not rely on the import of OXY-4 for the frequency.
2. Read the port's start-up path for each place that sets the radio, as for the forks of MP-2.
3. Make the first image listen only: the frequency forced to the US preset after the settings load, and each frame that is due dropped before the transmitter. Both are local edits in the clone, done on 2026-12-14.
4. Erase the port's own store partition, since unknown bytes there stop the start (`firmware/esp32s3/src/flashstore.rs:182`).
5. Decide with the owner whether the repeater takes the stock node's key (OXY-4). Decide with the owner whether the repeater forwards packets on the local mesh during the test.
6. Write the M2 board file (EFF-4 step 3). A first version builds in the clone (radio, console, one button, the LED), and is not flashed.
