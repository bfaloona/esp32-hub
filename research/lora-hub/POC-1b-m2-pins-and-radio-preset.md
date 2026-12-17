# POC-1b: M2 pins and US radio preset
Status: research done 2026-12-12. First checks on the board 2026-12-13: see "Checked on the board".

For POC-1b on the ThinkNode M2 (the core board), the radio and OLED pins agree across sources; seven points (PROB-1 to PROB-7) need the board. The file covers the pin map, the SX1262 setup, the US radio preset, PSRAM, and the Rust crates. The marker `Needs the core board (POC-1b)` marks a fact that only the board can prove.

## Checked on the board (2026-12-13)

One M2 was checked over USB. Three things gave the results: `espflash board-info`, the start-up log of the factory firmware (Meshtastic 2.6.5), and a small test program on esp-hal 1.3.0 that reads pins and never transmits. The test program is not in the repo. A copy of the factory flash was saved first, outside git.

| ID | Item | Result | How |
|---|---|---|---|
| BRD-1 | Chip | ESP32-S3 revision v0.2, 40 MHz crystal, 4 MB flash. Secure boot and flash encryption are off. | `espflash board-info` |
| BRD-2 | USB serial on a Mac | The CH340K has USB ID `1a86:7522`. The driver built into macOS does not match that ID. The WCH driver (Homebrew cask `wch-ch34x-usb-serial-driver`) gives a `/dev/cu.wchusbserial` port. The port appears only when the board is switched on. | macOS driver `Info.plist`, then the port |
| BRD-3 | PSRAM (PROB-6) | Present: 8 MB. `Psram::new` with the default config (mode `Auto`) maps 8,388,608 bytes, and a write and read of the first and last word pass. The eFuse field `PSRAM_CAP` reads 1. `espflash board-info` lists "Embedded Flash" and no PSRAM; do not read that line as "no PSRAM". The factory firmware reports "Total PSRAM: 0" because it does not start the PSRAM. | Test program |
| BRD-4 | Radio pins and start | The SX1262 answers on SCK 12, MOSI 11, MISO 13, NSS 10, RESET 21, BUSY 14: status `0x2a`, and register `0x0320` reads the text `SX1261 V2D 2D02`. The factory firmware reports "SX1262 init success" with DIO1 on GPIO3, a 3.3 V TCXO on DIO3 and DIO2 as the RF switch. | Test program; factory log |
| BRD-5 | GPIO48 (PROB-2) | The radio answers SPI commands the same with GPIO48 low and with GPIO48 high. So GPIO48 does not switch the radio's supply. It can still switch an RF part: no receive or transmit test ran. | Test program |
| BRD-6 | Screen bus | A display answers at I2C address 0x3C on SDA 16 and SCL 15. The log does not tell an SH1106 from an SSD1306. | Factory log |
| BRD-7 | Battery pin | GPIO17 gives a reading. On this board the reading moved between about 1.0 V and 2.8 V at the pin from one second to the next, and GPIO42 changed with it. Meshtastic treats a GPIO42 that changes as "no battery". The owner confirmed that no battery was attached. So this is what the pins show with no cell: the factory firmware still reported 3,196 mV and 4% in that state. The divider (PROB-3) is not checked. | Test program |
| BRD-8 | Idle levels | GPIO7 is high with USB in. GPIO4 (power button) is low and GPIO47 (function button) is high when not pressed. GPIO1 reads low as an input. The factory firmware uses GPIO47 for the button and GPIO5 for the buzzer. | Test program; factory log |
| BRD-9 | Heap under the factory firmware | 295,352 bytes in total, 258,988 free at start, 209,812 free after the radio starts and before Bluetooth. | Factory log |
| BRD-10 | Console (item 8 below) | Output from Rust code reaches the CH340K port. The test program used esp-println 0.19.0 with the `uart` feature. | Test program |
| BRD-11 | esp-hal version | Two images on esp-hal 1.2.3 did not start on this board: the test program, and the repo's `firmware` debug build. Each loaded, printed nothing, and the watchdog reset the chip about every 9 seconds. The same test program on esp-hal 1.3.0 runs. A second bootloader (from the Arduino core) did not change the 1.2.3 result. Four crates changed together (esp-hal 1.3.0, esp-println 0.19.0, esp-backtrace 0.21.0, esp-bootloader-esp-idf 0.7.0), so the one at fault is not isolated. Update 2026-12-14: the test program on esp-hal 1.2.3 starts when the esp toolchain is version 1.97.0.0. Both images of this row came from toolchain 1.100.0.0, so esp-hal 1.2.3 together with that toolchain version is the likely cause ([MP-3 results](MP-3-oxymesh-on-the-m2.md), TCH-2 and TCH-4). | Test program |
| BRD-12 | Free heap under stock MeshCore with Wi-Fi started | The stock MeshCore Wi-Fi companion (`ThinkNode_M2_companion_radio_wifi`, upstream commit `0ec9083`, US preset 910.525 MHz, SF 7) ran for 60 seconds with a heap print added to `loop()`. Free heap stayed at 136,576 to 136,840 bytes, the lowest value seen was 134,236, and the largest free block was 126,964. The first run did not join a network. A second run joined a Wi-Fi network and the MeshCore phone app connected over TCP (port 5000) while the owner used it for some minutes: free heap stayed at 131,632 to 136,824 bytes over 67 readings, the lowest value the allocator recorded was 123,496 (while it joined the network), and the largest free block did not go below 118,772. So stock MeshCore leaves about 130 kB of internal heap on this board with Wi-Fi and one client, and it does not use the 8 MB of PSRAM. Limits: one client, a few minutes, few contacts and no stored message history; Bluetooth was off. | MeshCore serial log |
| BRD-13 | Power button (PROB-5, with USB power only) | A short press turns the board on and it stays on with no firmware pin holding power: stock MeshCore names no hold pin for this board and ran after a short press. A long press turns the board off, as the datasheet says. After USB is unplugged and plugged in again the board stays off until a short press, and the CH340K port is absent while the board is off. Not checked on battery. | Owner's presses; USB port presence |
| BRD-14 | Transmit | Not observed. The build sets `ENABLE_ADVERT_ON_BOOT=1`, but no file of the companion reads that flag, so the companion sends no advert at start (COR-1 in [`RT-15-next-step-sketches.md`](RT-15-next-step-sketches.md)). The antenna was attached, the log has no transmit line, and no second radio listened. An observed transmit needs a deliberate send from the app. Update 2026-12-14: the M2's transmit path works. Under the Rust port oxymesh, a second radio decoded the board's advert (M2R-8 in [`MP-3-oxymesh-on-the-m2.md`](MP-3-oxymesh-on-the-m2.md)). A transmit by the stock image is still not observed. | MeshCore serial log; upstream code at `0ec9083` |
| BRD-15 | Receive on the US preset | Works. The owner saw messages from other stations arrive on the public channel in the MeshCore phone app, with the board on 910.525 MHz, 62.5 kHz, SF 7, CR 5. | Owner's report from the app |

Still open on the board: the LED pin (PROB-1; the test program holds GPIO6 high for 3 seconds in each round, and a person must watch), the divider (PROB-3), the power latch on battery (PROB-5; see BRD-13 for USB power), ADC2 reads with Wi-Fi on (PROB-7), and an observed transmit by the stock image (BRD-14; the transmit path works under oxymesh).

Tests to run later on the board:

- **Long heap reading (for PCD-1).** Leave stock MeshCore on the board with Wi-Fi joined and the phone app connected for 30 minutes or more of real use, with contacts and message history. Record the free heap, the lowest value and the largest free block every 5 seconds, as in BRD-12.
- **Transmit and receive (for BRD-14).** Put a second MeshCore radio on the US preset near the board. Send an advert or a test message from the phone app on the board, and check that the second radio's app shows it. A restart sends no advert (BRD-14). Receive already works (BRD-15).

## Sources

| ID | Source | Read |
|---|---|---|
| SRC-1 | MeshCore M2 variant, commit `0ec9083` (2026-12-10): [platformio.ini](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/platformio.ini), [variant.h](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/variant.h), [target.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/target.cpp), [ThinknodeM2Board.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/variants/thinknode_m2/ThinknodeM2Board.cpp) | 2026-12-12 |
| SRC-2 | MeshCore radio setup, same commit: [CustomSX1262.h](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/radiolib/CustomSX1262.h), [SH1106Display.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/ui/SH1106Display.cpp), [MomentaryButton.cpp](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/ui/MomentaryButton.cpp) | 2026-12-12 |
| SRC-3 | Meshtastic M2 variant, commit `1620563` (2026-12-12): [variant.h](https://github.com/meshtastic/firmware/blob/1620563/variants/esp32s3/ELECROW-ThinkNode-M2/variant.h), [platformio.ini](https://github.com/meshtastic/firmware/blob/1620563/variants/esp32s3/ELECROW-ThinkNode-M2/platformio.ini) | 2026-12-12 |
| SRC-4 | Meshtastic shared code, same commit: [SX126xInterface.cpp](https://github.com/meshtastic/firmware/blob/1620563/src/mesh/SX126xInterface.cpp), [Power.cpp](https://github.com/meshtastic/firmware/blob/1620563/src/Power.cpp), [InputBroker.cpp](https://github.com/meshtastic/firmware/blob/1620563/src/input/InputBroker.cpp), [configuration.h](https://github.com/meshtastic/firmware/blob/1620563/src/configuration.h) | 2026-12-12 |
| SRC-5 | Elecrow M2 datasheet, 20 pages: [PDF](https://www.elecrow.com/download/product/CIL13002M/ThinkNode_M2_Meshtastic_Signal_Transceiver_DataSheet.pdf) (the same file is in [Elecrow-RD's M2 repo](https://github.com/Elecrow-RD/ThinkNode-M2-Meshtastic-LoRa-Signal-Transceiver-Powered-By-ESP32-S3-with-1.3-OLED-Display)) | 2026-12-12 |
| SRC-6 | Elecrow wiki: [ThinkNode M2 page](https://www.elecrow.com/wiki/ThinkNode-M2_Transceiver_Device(Meshtastic)_Power_By_NRF52840.html). Read through a web-fetch summary, not as raw page text. The Elecrow user manual PDF was not opened. | 2026-12-12 |
| SRC-7 | Espressif [ESP32-S3-WROOM-1 datasheet](https://documentation.espressif.com/esp32-s3-wroom-1_wroom-1u_datasheet_en.pdf), version 1.8 | 2026-12-12 |
| SRC-8 | MeshCore app presets: `https://api.meshcore.nz/api/v1/config`, key `config.suggested_radio_settings.entries` | 2026-12-12 |
| SRC-9 | Crate sources from crates.io: esp-hal 1.2.2 and 1.3.0, lora-phy 3.0.1, oled_async 0.2.1, esp-println 0.18.0. lora-rs main at `164b7bf` (2026-12-12): [lora-phy CHANGELOG](https://github.com/lora-rs/lora-rs/blob/164b7bf/lora-phy/CHANGELOG.md), [lora-phy Cargo.toml](https://github.com/lora-rs/lora-rs/blob/164b7bf/lora-phy/Cargo.toml). esp-alloc 0.11.0. [ESP-IDF oneshot ADC, ESP32-S3](https://docs.espressif.com/projects/esp-idf/en/v6.0.1/esp32s3/api-reference/peripherals/adc/adc_oneshot.html). | 2026-12-12 |
| SRC-10 | neilalexander/mcrs, commit `cb387e6` (2026-12-10): [sx1262 crate](https://github.com/neilalexander/mcrs/tree/cb387e6/platform/peripherals/sx1262), [esp32 Cargo.toml](https://github.com/neilalexander/mcrs/blob/cb387e6/platform/esp32/Cargo.toml) | 2026-12-12 |

No schematic was found. Elecrow's M2 repo (SRC-5 link) holds the datasheet, the user manual, a 3D file and Home Assistant examples. The datasheet has a block diagram only. So no source gives the resistor values of the battery divider, and no source settles the disagreements below.

Confidence levels: **High** means two or more sources agree, one of them a primary source. **Medium** means one source, or sources agree but none is from Elecrow. **Low** means the sources disagree or the fact is inferred.

## Q1: Pin map

### SX1262 radio

| Signal | GPIO | Sources | Confidence |
|---|---|---|---|
| SPI SCK | 12 | SRC-1, SRC-3, SRC-5 | High |
| SPI MOSI | 11 | SRC-1, SRC-3, SRC-5 | High |
| SPI MISO | 13 | SRC-1, SRC-3, SRC-5 | High |
| NSS (chip select, active low) | 10 | SRC-1, SRC-3, SRC-5 | High |
| DIO1 (interrupt) | 3 | SRC-1, SRC-3, SRC-5 | High |
| BUSY (high when busy) | 14 | SRC-1, SRC-3, SRC-5 | High |
| RESET (active low) | 21 | SRC-1, SRC-3, SRC-5 | High |
| DIO2 | Not on a GPIO. Drives the RF switch (`SX126X_DIO2_AS_RF_SWITCH`). | SRC-1, SRC-3, SRC-5 | High |
| DIO3 | Not on a GPIO. Powers the 32 MHz TCXO. Both firmwares set 3.3 V. | SRC-1, SRC-3 (3.3 V); SRC-5 (TCXO on DIO3, 32 MHz, no voltage) | High for DIO3, Medium for 3.3 V |
| RF switch GPIOs (RXEN, TXEN) | None | SRC-1, SRC-3 define none | High |
| Radio power enable | GPIO48, see PROB-2 | SRC-3 only | Low. Needs the core board (POC-1b) |

Notes:
- MeshCore also sets the SX1262 current limit to 140 mA, TX power to 22 dBm, and RX boosted gain on (SRC-1).
- MeshCore retries the radio start with TCXO voltage 0 V if the first start fails with an SPI command error (SRC-2). This is a fallback for boards without a TCXO. The M2 has a TCXO (SRC-5).
- MeshCore's `pins_arduino.h` swaps MOSI and MISO in the Arduino default SPI names. The radio code does not use those names: it calls `spi.begin(P_LORA_SCLK, P_LORA_MISO, P_LORA_MOSI)` (SRC-1). Use GPIO11 for MOSI and GPIO13 for MISO.

### OLED

| Item | Value | Sources | Confidence |
|---|---|---|---|
| Driver chip | SH1106, 128 x 64, blue | SRC-5 (section 7), SRC-6, SRC-1 (`SH1106Display`), SRC-3 (`USE_SH1106`) | High |
| Bus | I2C | SRC-5, SRC-1, SRC-3 | High |
| SCL | GPIO15 | SRC-1, SRC-3, SRC-5 | High |
| SDA | GPIO16 | SRC-1, SRC-3, SRC-5 | High |
| I2C address | 0x3C. MeshCore tries 0x3C, then 0x3D. | SRC-2 | Medium. Needs the core board (POC-1b) |
| Power enable (VEXT) | GPIO46, high is on | SRC-1, SRC-3, SRC-5 ("IO46: controls the screen's on/off function") | High |
| Start-up order | MeshCore drives GPIO46 low, waits 20 ms, drives it high, waits 120 ms, then starts I2C | SRC-1 `ThinknodeM2Board.cpp` | Medium |

The I2C bus also carries any RTC the firmware finds. MeshCore probes for one (`AutoDiscoverRTCClock`). No source says the M2 has an RTC chip.

### Battery and power

| Item | Value | Sources | Confidence |
|---|---|---|---|
| Battery voltage pin | GPIO17 (ADC2 channel 6) | SRC-1, SRC-3 (`BATTERY_PIN 17`, `ADC_CHANNEL_6`, `BAT_MEASURE_ADC_UNIT 2`), SRC-7 (GPIO17 is ADC2_CH6) | High |
| Divider multiplier | 1.509 (MeshCore) or 1.548 (Meshtastic). See PROB-3. | SRC-1, SRC-3 | Low. Needs the core board (POC-1b) |
| ADC setup in MeshCore | 11 dB attenuation, 12 bits, mean of 8 reads | SRC-1 | Medium |
| USB power present | GPIO7 (`EXT_PWR_DETECT`), high when USB is in | SRC-3, SRC-4 (default level HIGH) | Medium |
| Battery connected | GPIO42 (`ADC_V`), read as a digital pin. Meshtastic counts the battery as absent if the pin changes state during 500 reads. | SRC-3, SRC-4 | Low |
| Charger chip | IP2301, 1 A from USB | SRC-5 block diagram | Medium |
| 3.3 V regulator | Printed as `TPAP2112K-3.3TRG1` | SRC-5 block diagram (`TPAP2112K-3.3TRG1`) | Medium |
| Shutdown current | 5 uA, battery connected | SRC-5 section 8 | Medium (vendor figure) |

### Buttons, LED, buzzer, serial

| Item | Value | Sources | Confidence |
|---|---|---|---|
| Function (user) button | GPIO47, active low | SRC-1 (`MomentaryButton(47, 1000, true)`, where `true` means pressed is LOW), SRC-3 (default `BUTTON_ACTIVE_LOW true`, internal pull-up on), SRC-5 | High for the pin, Medium for the level |
| Power button | GPIO4, active high, no internal pull | SRC-3 (`ALT_BUTTON_ACTIVE_LOW false`, `ALT_BUTTON_ACTIVE_PULLUP false`), SRC-5 (net `P3.3_IO4_POWER`), SRC-1 (`PIN_PWRBTN 4`, not used in MeshCore code) | Medium. See PROB-5 |
| BOOT button | GPIO0 | SRC-5, SRC-6 | High |
| RESET button | EN pin (resets the ESP32-S3) | SRC-5 | High |
| LED | GPIO6 in both firmwares, GPIO1 in the Elecrow documents. See PROB-1. | SRC-1, SRC-3, SRC-5, SRC-6 | Low. Needs the core board (POC-1b) |
| Buzzer | GPIO5 | SRC-1, SRC-3, SRC-5 (section 5.5) | High. Active or passive buzzer: not found |
| USB serial | UART0: TX GPIO43, RX GPIO44, through a CH340K USB-to-UART chip to the Type-C port | SRC-5 (block diagram and section 5.2), SRC-3 (`UART_TX 43`, `UART_RX 44`) | High |
| Native USB (GPIO19, GPIO20) | Not on the Type-C port. The datasheet lists both on the 12-pin header. | SRC-5 | Medium |
| GPS | None. See PROB-4. | SRC-3 (`HAS_GPS 0`), SRC-5 (no GPS in the block diagram) | High |
| Free header GPIOs | 2, 8, 18, 19, 20, 38, 39, 40, 41 | SRC-5, SRC-6 | High |

The console goes through UART0 and the CH340K, not the ESP32-S3's built-in USB. esp-println 0.18.0 has the `auto` feature on by default (SRC-9), which should fall back to UART0 when no USB host talks to the built-in USB. Needs the core board (POC-1b): confirm that log lines appear in `espflash monitor`.

### Disagreements and open points

| ID | Point | What each source says | What POC-1b does |
|---|---|---|---|
| PROB-1 | LED pin | MeshCore and Meshtastic: GPIO6 (`PIN_STATUS_LED`, `LED_POWER`). Elecrow datasheet (and the wiki summary): red PWR LED on "IO1" (signal names `IO1_LED` and `CHGLED`). This may be two LEDs: one driven by the charger and one by GPIO6. | Toggle GPIO6 and watch. Do not drive GPIO1 until the LED question is settled. Needs the core board (POC-1b) |
| PROB-2 | GPIO48 | Meshtastic: `SX126X_POWER_EN 48`, driven HIGH before the radio starts and LOW at sleep. MeshCore: sets GPIO48 as an output and never writes a level. MeshCore also sets GPIO21 (RESET) as an input before RadioLib takes it. Elecrow documents do not name GPIO48. | Drive GPIO48 HIGH before the first SPI command, as Meshtastic does. Then test with it LOW to learn whether it gates radio power. Checked 2026-12-13: it does not gate the radio's supply (BRD-5). The RF path is not checked. |
| PROB-3 | Battery divider | MeshCore multiplies by 1.509, Meshtastic by 1.548. No resistor values found. Both are close to 1.5. | Start with 1.509. Compare with a multimeter at full charge and near empty. Needs the core board (POC-1b) |
| PROB-4 | GPS | MeshCore sets `GPS_RX=44`, `GPS_TX=43`. These are UART0 pins to the CH340K, not a GPS header. | Treat GPIO43 and GPIO44 as the console. No GPS. |
| PROB-5 | Power button and power latch | GPIO4 reads the power button (active high). The datasheet says a short press powers on and a 3-second press powers off. No source names a GPIO that holds power on, so the latch may be all hardware. | Read GPIO4 as an input only. Check whether the board stays on with the firmware running and nothing driving a hold pin. Needs the core board (POC-1b) |
| PROB-6 | Module and PSRAM | Elecrow datasheet and readme: ESP32-S3-WROOM-1-N4R8 (8 MB PSRAM). Both firmwares build for the board file `ESP32-S3-WROOM-1-N4`, which has no PSRAM. So neither firmware uses the PSRAM. | See Q4. Checked 2026-12-13: the PSRAM is present (BRD-3). |
| PROB-7 | Battery ADC and Wi-Fi | GPIO17 is on ADC2. The ESP-IDF page for the ESP32-S3 says "ADC2 is also used by Wi-Fi", that ESP-IDF "has provided protection between the Wi-Fi driver and ADC oneshot mode driver", and that a read "may fail when the ADC is in use by other drivers/peripherals, and return ESP_ERR_TIMEOUT. Under this condition, the ADC raw result is invalid." (SRC-9 link, quotes checked at the source 2026-12-13). esp-hal 1.2.2 and 1.3.0 return `Adc2InUse` on the ESP32 only. The S3 code has no such check (SRC-9; not checked again 2026-12-13). If so, an esp-hal read under Wi-Fi may return a wrong value with no error. The hub runs a Wi-Fi hotspot all the time in core mode. | Read the battery while the hotspot runs and check for stuck or wrong values. If reads fail, read with Wi-Fi briefly stopped, or move to an estimate. Needs the core board (POC-1b) |

## Q2: SX1262 regulator mode

Both firmwares use DC-DC.

| Firmware | Evidence | Confidence |
|---|---|---|
| MeshCore | `useRegulatorLDO = false` unless `SX126X_USE_REGULATOR_LDO` is set. The M2 build does not set it. (SRC-2 lines 33-37, SRC-1) | High |
| Meshtastic | `bool useRegulatorLDO = false;` for all SX126x boards, with the comment "currently all SX126x variant files use the DC-DC regulator option" (SRC-4, `SX126xInterface.cpp` line 133) | High |

In lora-phy this is `Config { use_dcdc: true, .. }`. No source shows the M2 circuit around the SX1262, so the DC-DC inductor is not proven. Both firmwares run in DC-DC mode on this board, which is good evidence that it is there. Needs the core board (POC-1b): measure receive current.

## Q3: MeshCore US radio preset

Read from SRC-8 on 2026-12-12. Unchanged from the values in `research/lora-hub/RT-4-meshcore-rust-reuse.md`.

| Setting | Value | Source | Confidence |
|---|---|---|---|
| Frequency | 910.525 MHz | SRC-8, entry "USA" | High |
| Bandwidth | 62.5 kHz | SRC-8 | High |
| Spreading factor | 7 | SRC-8 | High |
| Coding rate | 5 (4/5) | SRC-8 | High |
| Sync word | RadioLib private, `0x12`. In SX126x registers this is `0x1424`, the same as lora-phy's private-network sync word. | SRC-2 line 56, SRC-9 (lora-phy `LORA_MAC_PRIVATE_SYNCWORD: u16 = 0x1424`), SRC-10 (comment on `MESHCORE_SYNC_WORD`) | High |
| Preamble | 16 symbols | SRC-2 line 56 | High |
| CRC | On | SRC-2 (`setCRC(1)`) | High |
| Header | Explicit. MeshCore's SX1262 code sets no header mode, so the RadioLib default applies. The RadioLib default was not read. | SRC-2 | Medium |
| IQ | Not inverted. MeshCore's SX1262 code sets no IQ mode. Same caveat. | SRC-2 | Medium |
| TX power | Not part of the preset. The M2 build sets 22 dBm (`LORA_TX_POWER=22`). | SRC-1 | High |

The list also has "USA - Southern California" (927.875 MHz, same modulation, path hash size 3). The presets can change. Check SRC-8 again on the day the radio first transmits. In POC-1b the hub only listens.

For SF7 at 62.5 kHz, one symbol lasts about 2 ms, so low data rate optimization stays off. lora-phy 3.0.1 sets it off for this pair (SRC-9, `sx126x/mod.rs` lines 273-279), and maps 62.5 kHz to the SX126x register value `0x03` (`radio_kind_params.rs` line 275).

## Q4: PSRAM on the N4R8

The module has 4 MB Quad SPI flash and 8 MB Octal SPI PSRAM (SRC-7, ordering table). Octal PSRAM takes GPIO35, GPIO36 and GPIO37 (SRC-7, pin table note b). No M2 function uses those pins.

| Question | Answer | Source | Confidence |
|---|---|---|---|
| Does the firmware need PSRAM to boot? | No. PSRAM is off until the code starts it, and both C++ firmwares run without it (PROB-6). | SRC-1, SRC-3, SRC-9 | High |
| How to start it in esp-hal 1.2.2 (the version the firmware pins) | One call: `esp_alloc::psram_allocator!(peripherals.PSRAM, esp_hal::psram, PsramConfig { mode: PsramMode::OctalSpi, ..Default::default() })`. The macro in esp-alloc 0.11.0 calls `Psram::new` with that config and adds the PSRAM to the heap. The `psram` module sits in esp-hal's `unstable_module!` block, and the firmware already turns on `unstable`. | SRC-9 (esp-alloc 0.11.0 `src/macros.rs` lines 47-66; esp-hal 1.2.2 `src/lib.rs`, `src/psram/esp32s3.rs`) | Medium: read, not compiled. Needs the core board (POC-1b) for the result |
| Default mode | `PsramMode::Auto`: tries octal first, then quad. The esp-hal comment calls auto "not entirely reliable", so set `OctalSpi`. | SRC-9 (same in 1.2.2 and 1.3.0) | High |
| Build note | The esp-hal PSRAM example says it must be built in release mode. | SRC-9 (1.3.0 `src/psram/mod.rs` doc) | Medium |

POC-1b does not need PSRAM. The 73,744-byte heap is the first limit to check. PSRAM is the next step if the pages outgrow it.

## Q5: Rust crates

| Need | Crate | Latest on crates.io (2026-12-12) | Fit | Confidence |
|---|---|---|---|---|
| HAL | esp-hal | 1.3.0 (2026-12-08). The firmware pins `~1.2.2`. | Use 1.3.0: images on 1.2.3 did not start on the board (BRD-11). Fits. Uses embedded-hal 1.0 and embedded-hal-async 1.0. | High |
| Wi-Fi | esp-radio | 1.0.0-rc.0 (2026-12-10). The POC-1a build was tried with 1.0.0-beta.1, which is now old. | Check which esp-radio version matches esp-hal 1.2.x before adding it. | Medium |
| Network | embassy-net | 0.9.1 | Same version as mcrs uses. | Medium |
| LoRa | lora-phy | 3.0.1 (2024-07-11). Main branch is `3.0.2-alpha`, not released. | See below. Not compiled for this firmware. | Medium |
| SH1106 | oled_async | 0.2.1 (2026-04-03) | Has `Sh1106_128_64`. Uses display-interface 0.5 and embedded-hal 1.0. Works with display-interface-i2c 0.5, which uses embedded-hal-async 1.0 (SRC-9). Not compiled for this firmware. | Medium |
| SH1106 | sh1106 | 0.5.0 (2023-08-30) | Does not fit: embedded-hal 0.2. | High |

### lora-phy details

- SX1262 support: `Sx126x<SPI, GenericSx126xInterfaceVariant<CTRL, WAIT>, Sx1262>`. The interface takes the reset pin, DIO1 and BUSY (both as async `Wait` inputs), and optional RX and TX switch pins (`None` for the M2). The SPI side is an `embedded_hal_async::spi::SpiDevice`.
- M2 config: `Config { chip: Sx1262, tcxo_ctrl: Some(TcxoCtrlVoltage::Ctrl3V3), use_dcdc: true, rx_boost: true }`. The `Sx1262` type turns on DIO2 as the RF switch by default (`sx126x/variant.rs`).
- Problem: 3.0.1 has a required `defmt` 0.3 dependency and calls defmt macros (for example `sx126x/mod.rs` line 946). The firmware logs with `log`. A defmt macro with no defmt logger can fail to link. Two ways out:
  1. Use lora-phy from git at revision `15332dab3b4dd39d809990b712cf3ce1f73b14a9` (2026-10-30), the one mcrs pins. At that revision `defmt` is optional (feature `defmt-03`, off by default), the same as at `164b7bf`. Its changelog already lists the breaking changes: RSSI and SNR are newtypes in 0.25 dB units, and `rx()` reports a payload CRC failure as `RadioError::CrcError` instead of passing a bad buffer up. It also has the low data rate optimization (LDRO) fix for narrow bandwidths. The two later breaking changes on main (`PhyRxTx::tx` return type, CAD result) touch LoRaWAN and CAD only.
  2. Keep 3.0.1 and turn on esp-println's `defmt-espflash` feature, which installs a defmt logger beside `log` output (SRC-9, esp-println README). Not tested.
- Option 1 matches the reference port and drops frames with a bad CRC in the driver. Not compiled for this firmware.
- With 3.0.1, a frame with a bad CRC reaches the hub's parser. For a group text message the parser checks the MeshCore MAC (see `research/lora-hub/RT-4-meshcore-rust-reuse.md`), so a damaged group text fails there. Adverts carry a signature, which the parser does not check today (`crates/hub-logic/src/meshcore.rs` line 267).

### Reference code

mcrs (SRC-10) runs an SX1262 with lora-phy on esp-hal 1.1.2 and Embassy, with esp-radio 0.18.0 and embassy-net 0.9.1. It is the closest working example for the POC-1b radio task. Its boards use a 1.8 V TCXO. The M2 needs 3.3 V.

## What only the board can prove

All marked `Needs the core board (POC-1b)`:

1. The LED pin (PROB-1).
2. What GPIO48 does (PROB-2).
3. The battery multiplier (PROB-3), and whether ADC2 reads work with the hotspot on (PROB-7).
4. Whether the board stays powered with no hold pin driven (PROB-5).
5. The OLED address (0x3C expected). Checked 2026-12-13: 0x3C (BRD-6).
6. That the SX1262 starts with a 3.3 V TCXO and DC-DC mode, and receives on the US preset.
7. That octal PSRAM starts, if POC-1b needs it. Checked 2026-12-13: PSRAM starts in `Auto` mode (BRD-3). Which mode `Auto` chose is not known.
8. That console output reaches the CH340K port. Checked 2026-12-13 (BRD-10).
