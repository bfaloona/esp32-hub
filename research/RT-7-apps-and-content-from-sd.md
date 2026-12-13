# RT-7: Apps and content from the SD card
Status: research done 2026-12-12, decision open.

## Question

How do apps and large offline content load from the SD card on the display board (Elecrow CrowPanel Advanced 7" ESP32-P4)? The question also covers the file system, and whether the core board can serve SD content to phones over the serial link.

Source IDs (S1, S2, ...) point to the Sources table at the end. The research used sources from 2026-12-12; the Sources table marks the few that came from a search summary only. This research built and ran no code. Numbers marked "estimate" are arithmetic, not measurements.

## Summary

| Topic | Finding |
|---|---|
| Content format | Every ESP32 offline-Wikipedia project found converts ZIM on a computer first. None reads ZIM on the chip. (S1, S2, S3, S4) |
| Why not ZIM | ZIM packs articles in zstd clusters, 2 MiB by default. One project reports that one cluster must fit in RAM, and that about 300 KB heap is too small. (S2, S5) The P4 board has 32 MB PSRAM (S16, S17), so the RAM limit is weaker there, but no P4 ZIM reader was found. |
| Closest precedent | The xiaovault survival wiki: Markdown guides, one host tool, and one data file plus a sorted index on the SD card. (S1) |
| SD wiring on this board | SDMMC 1-bit only. The V2.0 schematic connects CLK, CMD and D0 to the P4. DATA1 and DATA2 go only to test pads, and CS (D3) has a 10K pull-up and a test pad. (S16) Elecrow examples use 1-bit at 10 MHz. (S6, S7) 4-bit mode and SPI mode both need board rework. |
| Chip revision (affects RT-3) | Corrected 2026-12-12: the V2.0 schematic's `ESP32-P4NRW32` is a library symbol name, and its pad 54 wiring matches a v3.x chip. V1.0 to V1.3 boards likely carry v1.3 chips. See RT-3, "Schematic check". Original text: the V2.0 schematic names the ESP32-P4NRW32, a chip revision v1.3 part. (S16, S17) The project's known risks say esp-hal rejects P4 silicon below v3.0. If the board in hand has v1.3 silicon, only the ESP-IDF (std) path is open. Check the board in hand. |
| Rust SD path | ESP-IDF FAT over SDMMC with std file access is the documented path. (S8, S9) The no_std path has one working example on a similar P4 board: esp-hal's SD host, embassy's `sdio` crate and `embedded-sdmmc` (FAT16 and FAT32), 4-bit at 40 MHz on a v3.2 chip (Hahihula P4 examples, `sdcard.rs`, README read 2026-12-13: https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples). Not shown in 1-bit mode on this board. The esp-hal `sdmmc` driver is unstable. (S10, S11, S46) |
| App models | ESP32 evidence exists for wasm3, WAMR, wasmi, Berry, MicroPython and the ELF loader. The sources read show none for tinywasm, Rhai or Lua. wasmi is the only one that is Rust, no_std and audited. (S12) The ESP-IDF ELF loader supports the P4, but apps are C and it needs ESP-IDF. (S13) |
| Serial link to phones | Estimate: at most about 500 kB/s at the S3 UART ceiling, about 92 kB/s at 921,600 baud. Enough for text pages, slow for images. |
| Simplest first step | A built-in reader in the firmware. Content is plain text or Markdown, built on a computer into one data file plus an index, read-only on FAT32. No app runtime in POC-2. |

## 1. App models

### 1.1 Runtimes and approaches

| Model | Flash and RAM cost | Speed | Sandbox | App authoring | Rust support | Maturity | Sources |
|---|---|---|---|---|---|---|---|
| wasm3 (Wasm interpreter, C) | Minimum about 64 KB code, about 10 KB RAM | Not benchmarked in the sources read | Wasm memory isolation | Any language that compiles to Wasm | C library; Rust bindings not checked | Minimal maintenance: no new features, PRs still merged. MIT. | S18 |
| WAMR (Wasm runtime, C) | Core about 56 to 59 KB text for the interpreters, about 29 KB for the AOT runtime (Cortex-M4F) | CoreMark on ESP32-C6: 5.3 (classic), 8.0 (fast) | Wasm memory isolation | Any Wasm language; AOT needs a host compile step | C library; needs ESP-IDF on ESP32 | Lists ESP32-P4 under ESP-IDF. Apache 2.0 with LLVM exception. | S19, S20, S21 |
| wasmi (Wasm interpreter, Rust) | Largest code of the runtimes tested (exact numbers only in a chart) | CoreMark on ESP32-C6: 14.5, the fastest interpreter in that paper | Wasm isolation, fuel metering (a step budget) | Any Wasm language, Rust included | Rust, no_std | Two audits (2023, 2024). Apache-2.0 or MIT. | S12, S21 |
| tinywasm (Wasm interpreter, Rust) | Can be below 300 KB binary with only the archive feature | No figures | Wasm isolation | Any Wasm language | Rust, no_std | Pre-1.0 beta (0.12.0-beta.1) | S22 |
| Rhai (script language, Rust) | No figures | 1 million loop steps in 0.14 s on a 2.6 GHz desktop VM (not a chip figure) | Limits on operations, data size and stack; host can stop a script | Small script language close to Rust | Rust, no_std | Apache-2.0 or MIT | S23 |
| Berry (script language, C) | RAM starts at about 10 KB in Tasmota; uses PSRAM if present | No figures | Not checked | Small script language; Tasmota ships LVGL bindings for it | C library; Rust bindings not checked | In all Tasmota ESP32 builds | S24, S25 |
| MicroPython | No figures found | No figures found | Not checked | Python | C; a whole firmware, not a library for a Rust host (not checked further) | P4 support since v1.27. Open SD card bugs on some P4 boards. Elecrow ships its own build for this board. | S26, S27 |
| Lua | Not checked | Not checked | Not checked | Lua | C library; Rust bindings not checked | Not checked | none |
| ELF modules (ESP-IDF `elf_loader`) | Native code; runs from PSRAM on the P4 | Native speed | None: an app can crash the host | C, built with ESP-IDF CMake. Symbols must match the host firmware. | Needs ESP-IDF (std path only). Rust apps not covered. | Version 2.1.0. Lists ESP32-P4. | S13 |
| Apps as data (declarative screens plus built-in widgets) | Only the parser and data | Native widgets | Strong: data cannot run code | Write a file (XML, JSON, Markdown) | Any | LVGL XML loader: experimental, open beta. The full runtime loader is in LVGL Pro, not public. | S28 |

### 1.2 How existing projects load apps

| Project | What it is | App model | P4 | Sources |
|---|---|---|---|---|
| Xila-Project/Core | Rust OS with LVGL, task manager, VFS | Wasm apps on wasmi; Calculator and Weather apps | The ESP32-P4X-Function-EV-Board is "build-only". The project's prior-art list says Xila uses esp-hal on the P4; the READMEs read here do not show this. Apache-2.0. | S29, S30 |
| JorgeGBeltre/EspressoOS | Rust no_std OS for ESP32-S3, esp-hal 0.23.1 | ELF binaries from PSRAM, relocated at load time | ESP32-S3 only. Other repos use the same name (aquasock/EspressoWatch, aquasock/EspressoNode); the project's prior-art list does not say which one it means. | S31 |
| ByteWelder/Tactility | C/C++ OS with LVGL | ELF apps built with its SDK and `tt` tool. A package holds binaries for each platform. GPL-3.0. | Device folders include `generic-esp32p4`, `m5stack-tab5` and `guition-jc1060p470ciwy`. No CrowPanel 7" P4 folder. | S32, S33, S34 |
| Tasmota | C firmware | Berry scripts with LVGL bindings | Not checked | S24, S25 |

## 2. Content formats

### 2.1 What offline-content projects do

| Project | Board | Content on SD | Index | Compression | How users read | Sources |
|---|---|---|---|---|---|---|
| everyday3d/xiaovault-survival-wiki | XIAO ESP32-C6, SD over SPI | `wiki.dat` (guide text), `search.tsv`, `categories.tsv`, `img/` | `wiki.idx`, sorted by title, binary search | Not stated in the part read | Phone over an open hotspot with a captive portal. 5 guides also in flash for use without a card. | S1 |
| alunmorris/Offline-Wikipedia-ESP32 | ESP32 CYD (320x240), also ESP32-C3 | Article chunks, JPEG and QOI images | Fixed 80-byte records sorted by title, plus a sparse index (one entry per 64 articles, about 7 KB in RAM) | LZ4 per article | On the device screen | S2 |
| Circuit-Digest/Offline-Wikipedia-ESP32-master | ESP32-S3 | `/wiki/` folder: `articles_NNNN.dat`, image chunks | `index.bin`, `sparse_index.bin`, `id_index.bin` | Re-compressed by a host tool | Phone browser over an open hotspot | S3, S35 |
| davygotgit/PortableWiki | LILYGO T-Dongle-S3 | Assets from a ZIM conversion script | SQLite (Sqlite3Esp32 library) | Not stated | Phone browser; some pages take 30 to 45 s | S4 |
| webbdrew20-cmd/The_Beacon | ESP32-P4 board plus S3 boards | README claims ZIM databases on SD | README claims "ZIM database search indexing" on the P4 | Not stated | Phone over a captive portal | S36 |

The project's prior-art notes (not in the repo) name "wikibox" (ESP32-C6 captive portal offline Wikipedia). GitHub repository and code searches on 2026-12-12 did not locate it. xiaovault is a different project with a similar design.

The_Beacon's ZIM claim is from its README only. This research did not read its code, so this note does not count it as a working ZIM reader on the P4.

### 2.2 ZIM on a microcontroller

| Fact | Source |
|---|---|
| ZIM uses Zstandard by default since 2021, and also supports LZMA2 (xz). | S5 |
| The libzim writer default cluster size is 2 MiB (`DEFAULT_CLUSTER_SIZE 2*1024*1024`). | S37 |
| One project states that a zstd cluster must be held whole in RAM, that clusters are typically 1 to 4 MB, and that this exceeds about 300 KB of heap. It re-compresses each article with LZ4 instead. | S2 |
| The same project states that ZIM images are WebP, which it converts to JPEG or QOI for the chip. | S2 |
| The board's schematic names the ESP32-P4NRW32, a part with 32 MB in-package PSRAM. | S16, S17 |
| `ruzstd` (pure Rust zstd decoder) builds as `#![no_std]` when the default `std` feature is off. Its decoder is 1.4 to 3.5 times slower than C zstd on a desktop. | S38, S39 |
| The `zim` crate depends on `memmap` and the C `zstd` and `xz2` crates, so it needs std. | S40 |
| On a desktop, LZ4 decompresses at about 5,060 MB/s and zstd -1 at about 1,570 MB/s (one core, i7-9700K). Use this only as a ratio, not as a chip figure. | S41 |

The chip revision finding for this part is in the Summary (CHK-1).

Inference, not tested: a 2 MiB cluster fits in 32 MB PSRAM, so a ZIM reader on the P4 is possible in principle. No ESP32 ZIM reader was found, and ZIM also brings WebP images and Wikipedia HTML that a small renderer must handle. (S2)

### 2.3 Format options

| Option | Work on the computer | Work on the chip | Size on card | Fit |
|---|---|---|---|---|
| ZIM as is | None | zstd or xz decoder, cluster cache in PSRAM, ZIM index parser, HTML and WebP handling | Smallest (cross-article compression) | Possible on the P4 only; no precedent found |
| Pre-processed chunks plus sorted index (S1, S2, S3) | A conversion script | Binary search on a fixed-width index, per-article LZ4 or none | Larger than ZIM; S2 reports about 10 GB from a 3.3 GB ZIM, mostly images | Used on smaller ESP32 chips |
| Folder of plain text or Markdown files, one per article | None or little | Directory listing, file read, simple text render | Large overhead per small file on FAT32; no search without an index | Simplest for tens to hundreds of articles |
| Per-article compressed files (`.lz4` or `.zst`) | A compression script | One decoder | Smaller | Adds a decoder for little gain at small sizes |

## 3. File system on the SD card

### 3.1 FAT32 or exFAT

| Item | Finding | Sources |
|---|---|---|
| ESP-IDF FatFs | FAT with long file names. exFAT is off by default with no menuconfig option; enabling it needs a manual config change, and the docs advise a license and patent review first. | S8 |
| `embedded-sdmmc` (Rust, no_std, no heap) | FAT16 and FAT32 only. The provided SD driver uses SPI. Version 0.10.0. | S10 |
| `exfat-slim`, `embedded-exfat` (Rust) | no_std with `alloc`, async; `embedded-exfat` 0.3.0 was yanked. | S42 |
| FAT32 file size limit | 4 GB per file. The Circuit Digest project splits data into chunks for this reason. | S3 |
| Elecrow examples | Require a FAT32 card. | S6 |

FAT32 fits: the chunk-plus-index format keeps every file small, and both the ESP-IDF path and `embedded-sdmmc` read it.

### 3.2 Rust access paths

| Path | How | Status | Sources |
|---|---|---|---|
| std (esp-idf) | `esp_vfs_fat_sdmmc_mount`, then standard file calls; in Rust, `std::fs`. Elecrow's ESP-IDF lesson uses this mount on this board. | Documented | S6, S8, S9 |
| no_std (esp-hal) | esp-hal 1.2.0 lists an `sdmmc` module for the P4, marked unstable. It offers block transfers and an async `sdio::MmcBus`; SPI mode and UHS-I are not implemented. `embedded-sdmmc` defines a `BlockDevice` trait. A GitHub code search found `BlockDevice` bridges for STM32 and CH32 SDMMC drivers, but none for esp-hal. Correction 2026-12-13: the Hahihula P4 examples show the bridge on a P4 board (esp-hal SD host, embassy `sdio`, `embedded-sdmmc`, 4-bit at 40 MHz). Not shown in 1-bit mode on this board. | Shown on a similar board | S10, S11, S46; https://github.com/Hahihula/ESP32-P4X-Function-EV-Board-rust-examples |
| no_std over SPI | `embedded-sdmmc` with esp-hal SPI. On this board, the card's CS pin has no P4 connection (see 3.3), so SPI mode needs rework. | Not available without rework | S10, S16 |

### 3.3 Speed: SPI, SDMMC 1-bit, SDMMC 4-bit

The P4 SDMMC host supports 20 MHz (default speed) and 40 MHz (high speed) at 1 or 4 bits on slot 1, and UHS-I up to 200 MHz at 1.8 V on slot 0. (S9) The Espressif docs give no throughput figures. (S9, S15)

| Mode | Bus ceiling (estimate: clock times data lines, before protocol overhead) | On this board |
|---|---|---|
| SDMMC 1-bit at 10 MHz (Elecrow example setting) | 1.25 MB/s | Works in Elecrow's examples (S6) |
| SDMMC 1-bit at 40 MHz | 5 MB/s | Untested |
| SDMMC 4-bit at 40 MHz | 20 MB/s | Not wired (DATA1, DATA2 and D3 have no P4 connection) |
| SPI | One data line, so the same per-clock ceiling as 1-bit | Needs rework (CS has no P4 connection) |

Board wiring detail (S7, S16): Elecrow's `board_config.h` defines `SD_GPIO_MMC_CLK` 43, `SD_GPIO_MMC_CMD` 44 and `SD_GPIO_MMC_D0` 39, and maps SPI CLK, MOSI and MISO onto the same pins with no CS pin. A rendered image of the V2.0 schematic shows the card socket J5. Its DATA1 and DATA2 pins go to nets `DA1` and `DA2`, which end at test pads. Its CS (D3) pin has a 10K pull-up, a "10K_NC" (not fitted) resistor to ground, and a test pad named `SDCS`. CLK, CMD and D0 go to the `SD1_SCK`, `SD1_CMD` and `SD1_D0` nets. Inference: a card enters SPI mode only when CS is low, so SPI mode needs a wire from the `SDCS` pad to a GPIO. This research read the V2.0 schematic and the V1.0 Eagle file; V1.1 to V1.3 may differ. Checked 2026-12-13 against the V1.0 Eagle file: the socket wiring is the same (DA1, DA2 and SDCS end at test pads; SD1_SCK, SD1_CMD and SD1_D0 go to IO43, IO44 and IO39).

Text at 1.25 MB/s is fast enough for a reader. Example: a 20 KB article takes about 16 ms at the bus ceiling (estimate).

### 3.4 Wear and sudden power loss

| Finding | Sources |
|---|---|
| Power loss during a write is the most common cause of SD card corruption; the data being written is lost. | S43 |
| FAT has no journal, so an interrupted write can damage the allocation table or directories. | S44 |
| A read-only mount removes the risk, because no write can be cut off. | S43 |
| ESP-IDF FatFs options: `CONFIG_FATFS_IMMEDIATE_FSYNC` improves consistency at a speed cost; a `read_only` mount flag blocks writes at the VFS level; `disk_status_check_enable` helps when a card is pulled without unmount. | S8 |
| littlefs is built to survive sudden power loss (an option for internal flash, not for a card a computer must read). | S45 |

Fit: mount the content card read-only. A computer writes the content, not the hub. Store logs or user data in internal flash, or keep writes rare and follow each with a sync.

## 4. Serving SD content to phones through the core board

Flow: phone, then core board (S3) web server, then serial link, then display board (P4), then SD card. The core board asks for a page by ID and relays the bytes.

| Item | Value |
|---|---|
| S3 UART maximum | 5,000,000 bit/s (`SOC_UART_BITRATE_MAX` in ESP-IDF `soc_caps.h`). (S14) |
| P4 UART maximum | Not found: the P4 `soc_caps.h` has no `SOC_UART_BITRATE_MAX` line |
| Ceiling at 5 Mbit/s (estimate) | 8N1 framing sends 10 bits per byte: 5,000,000 / 10 = 500,000 bytes/s, about 500 kB/s |
| At 921,600 baud (estimate) | 921,600 / 10 = 92,160 bytes/s, about 92 kB/s |
| 20 KB text page (estimate) | About 0.04 s at 5 Mbit/s; about 0.22 s at 921,600 baud |
| 100 KB image (estimate) | About 0.2 s at 5 Mbit/s; about 1.1 s at 921,600 baud |

The estimates ignore protocol overhead, flow control, cable length and the P4 side. The link's real baud rate is open until POC-2 measures it. Hardware flow control (RTS and CTS) is available on the S3 UART. (S15)

Fit: text pages through the link are practical even at 921,600 baud. Large images and many phones at once are not. The display board must be awake (expanded mode) for this to work, which ties SD content on phones to the power design (RT-9).

## 5. Options and the simplest first step

| ID | Option | Rust fit | Depends on RT-3 (std or no_std on the P4) | Depends on the no_std SD gap | Effort | Notes |
|---|---|---|---|---|---|---|
| OPT-1 | Built-in reader plus pre-processed content (chunks plus sorted index) | Any | No | Only on the no_std path | Low | xiaovault and the Wikipedia projects use this pattern |
| OPT-2 | Apps as data: screens in JSON, XML or Markdown, drawn by built-in widgets | Any | No | Only on the no_std path | Low to medium | LVGL XML loader is experimental (S28) |
| OPT-3 | Wasm apps on wasmi | Rust, no_std | No | Only on the no_std path | Medium | Xila uses this model (S29) |
| OPT-4 | Rhai scripts | Rust, no_std | No | Only on the no_std path | Medium | No chip figures found |
| OPT-5 | ELF apps (`elf_loader`) | C apps, ESP-IDF host | Yes: ESP-IDF only | No | Medium to high | No sandbox (S13) |
| OPT-6 | WAMR, MicroPython, Berry or Lua | C runtimes | Mostly ESP-IDF | No | Medium to high | Mixed-language build |
| OPT-7 | ZIM read on the P4 | std crate today | Yes, for the `zim` crate | Only on the no_std path | High | No precedent found |

Fit, for the owner's decision: OPT-1 fits a first POC-2 step best. It needs no app runtime, it follows the proven pattern, and it works with either RT-3 answer. Concretely:

1. Mount the SD card read-only as FAT32 in SDMMC 1-bit mode (ESP-IDF mount on the std path; on the no_std path this step needs the bridge from 3.2 shown in 1-bit mode on this board).
2. Read one plain text or Markdown file and draw it on the screen with a built-in reader.
3. Later, add a host tool that builds the xiaovault-style data file and sorted index from a folder of Markdown files.

App runtimes (OPT-3 or OPT-4) can wait until a real app needs code that data cannot express. If that happens, wasmi is the closest fit for a Rust, no_std project.

Open checks:

| ID | Check |
|---|---|
| CHK-1 | Read the board revision and chip revision of the board in hand. V1.x boards likely carry v1.3 chips, V2.0 boards v3.x chips (see Summary and RT-3, "Schematic check"). |
| CHK-2 | Compare the SD wiring on the board in hand with the V2.0 schematic. |
| CHK-3 | Measure SD read speed in 1-bit mode at 10 and 40 MHz. |
| CHK-4 | Measure the serial link at 921,600 baud and higher. |

## Sources

Accessed 2026-12-12 unless the text gives another date. "Search summary only" means that this research saw a search engine summary of the page but did not open the page; treat those facts as weaker.

| ID | Source |
|---|---|
| S1 | https://github.com/everyday3d/xiaovault-survival-wiki (README; last push 2026-11-10) |
| S2 | https://github.com/alunmorris/Offline-Wikipedia-ESP32 (README, "Why a preprocessor is needed") |
| S3 | https://circuitdigest.com/tutorial/run-wikipedia-offline-on-esp32 (dated 2026-10-27) |
| S4 | https://github.com/davygotgit/PortableWiki (README) |
| S5 | https://en.wikipedia.org/wiki/ZIM_(file_format) |
| S6 | https://www.elecrow.com/wiki/P4_IDF_08_SD_Card_Reading.html |
| S7 | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/blob/HEAD/example/V1.1/Arduino_Code/Lesson08-SD_Card_File_Reading/board_config.h |
| S8 | https://docs.espressif.com/projects/esp-idf/en/latest/esp32p4/api-reference/storage/fatfs.html |
| S9 | https://docs.espressif.com/projects/esp-idf/en/latest/esp32p4/api-reference/peripherals/sdmmc_host.html |
| S10 | https://docs.rs/embedded-sdmmc/latest/embedded_sdmmc/ (version 0.10.0) |
| S11 | https://docs.espressif.com/projects/rust/esp-hal/1.2.0/esp32p4/esp_hal/index.html and https://docs.espressif.com/projects/rust/esp-hal/1.2.0/esp32p4/esp_hal/sdmmc/index.html |
| S12 | https://github.com/wasmi-labs/wasmi (README) |
| S13 | https://components.espressif.com/components/espressif/elf_loader/ (version 2.1.0) |
| S14 | https://github.com/espressif/esp-idf/blob/master/components/soc/esp32s3/include/soc/soc_caps.h (line 317) |
| S15 | https://docs.espressif.com/projects/esp-idf/en/latest/esp32s3/api-reference/peripherals/uart.html and https://docs.espressif.com/projects/esp-idf/en/latest/esp32p4/api-guides/performance/speed.html |
| S16 | https://github.com/Elecrow-RD/CrowPanel-Advanced-7inch-ESP32-P4-HMI-AI-Display-1024x600-IPS-Touch-Screen/tree/HEAD/Eagle_SCH%26PCB/2.0 (schematic V2.0 PDF, read as extracted text and as a rendered image of the SD socket area) |
| S17 | https://www.espboards.dev/esp32/microcontroller/esp32p4/esp32-p4nrw32/ |
| S18 | https://github.com/wasm3/wasm3 (README) |
| S19 | https://github.com/bytecodealliance/wasm-micro-runtime (README) |
| S20 | https://github.com/bytecodealliance/wasm-micro-runtime/blob/main/product-mini/platforms/esp-idf/README.md |
| S21 | https://arxiv.org/html/2604.27570v1 ("treVM", arXiv 2604.27570, 2026-04-30) |
| S22 | https://github.com/explodingcamera/tinywasm (README) |
| S23 | https://github.com/rhaiscript/rhai (README) |
| S24 | https://tasmota.github.io/docs/Berry/ (search summary only) |
| S25 | https://lvgl.io/docs/open/integration/frameworks/tasmota-berry.mdx (search summary only) |
| S26 | https://www.cnx-software.com/2025/12/16/micropython-v1-27-adds-support-for-esp32-c5-esp32-p4-and-stm32u5-microcontrollers/ (search summary only) |
| S27 | https://github.com/orgs/community/discussions/188887 and https://www.elecrow.com/wiki/P4_Micropython_02_SD_Card.html (search summary only) |
| S28 | https://lvgl.io/docs/open/9.3/details/auxiliary-modules/xml/intro (LVGL 9.3 XML docs) and https://docs.pro.lvgl.io/integration/xml.html (search summary only) |
| S29 | https://github.com/Xila-Project/Core (README) |
| S30 | https://github.com/Xila-Project/platforms (README) |
| S31 | https://github.com/JorgeGBeltre/EspressoOS (README) |
| S32 | https://github.com/ByteWelder/Tactility (README; `Devices` folder listing) |
| S33 | https://docs.tactilityproject.org/v0.8.0/app-development/getting-started/ |
| S34 | https://www.cnx-software.com/2025/01/10/tactility-operating-system-for-the-esp32-microcontroller-family-supports-built-in-and-external-applications/ (search summary only) |
| S35 | https://github.com/Circuit-Digest/Offline-Wikipedia-ESP32-master (search summary only) |
| S36 | https://github.com/webbdrew20-cmd/The_Beacon (README) |
| S37 | https://github.com/openzim/libzim/blob/main/src/constants.h |
| S38 | https://github.com/KillingSpark/zstd-rs (README) |
| S39 | https://github.com/KillingSpark/zstd-rs/blob/master/ruzstd/Cargo.toml and `ruzstd/src/lib.rs` |
| S40 | https://github.com/dignifiedquire/zim/blob/master/Cargo.toml |
| S41 | https://github.com/lz4/lz4 (README benchmark table) |
| S42 | https://docs.rs/crate/exfat-slim/0.4.0 and https://docs.rs/crate/embedded-exfat/latest |
| S43 | https://docs.embeddedts.com/Filesystem_Corruption_with_SD_cards (search summary only) |
| S44 | https://community.st.com/s/question/0D50X00009Xkf3t/stm32f2-sd-card-corruption (search summary only) |
| S45 | https://hackaday.com/2019/01/24/cool-tools-a-little-filesystem-that-keeps-your-bits-on-lock (search summary only) |
| S46 | GitHub code search `"impl BlockDevice for" sdmmc` (Rust), https://github.com/search?q=%22impl+BlockDevice+for%22+sdmmc&type=code |
