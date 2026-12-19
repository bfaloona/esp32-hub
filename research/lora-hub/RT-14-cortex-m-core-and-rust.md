# RT-14: A core on a Cortex-M chip, and Rust

Status: research written 2026-12-13. No decision is made. ARD-1 to ARD-3 wait for the owner.

The owner asked two questions on 2026-12-13. How common is Rust firmware (WEB-1)? What happens if the always-on core moves to an ARM Cortex-M chip such as the nRF52 (ARM-1 to ARM-6)?

IDs in this file: WEB-1 and ARM-n (the questions), W-n (a way to put Rust beside the stock mesh code), WF-n (a way to give phones a hotspot), ARD-n (decision for the owner), CS-n (source). "Upstream" is `meshcore-dev/MeshCore` at commit `0ec9083` (2026-12-10), read from a local clone.

How each source was read: **F** the page or file in full, **P** in part, **S** a search summary only. Each web source was read on 2026-12-13. Nothing in this file was built, flashed or measured.

## Summary

- In the one survey found with a Rust figure for small devices, 7% of respondents use Rust there, against 59% for C and 42% for C++ (CS-1).
- The LoRa mesh firmware is C and C++ only. MeshCore, Meshtastic and five forks and add-ons have no Rust. Five Rust ports of MeshCore exist, and each is a separate project (CS-5).
- Espressif maintains the ESP32 Rust crate, and a part of it is stable. The Cortex-M crates come from a community project and are below version 1.0 (CS-6, CS-7).
- An nRF52 node does not listen at microamp currents. Stock MeshCore on an nRF52 draws about 5 to 8 mA while it listens. The figures of 5.8 µA and 320 µA on record are for a board that is asleep or shut down (CS-9, CS-10).
- The gain is large only against an ESP32-S3 with a radio link to phones on: about 8 mA against about 113 to 136 mA. A stock ESP32-S3 repeater with power saving draws about 10.5 mA.
- An nRF52 has no Wi-Fi. A phone with no app needs Wi-Fi: the Safari browser on an iPhone has no Bluetooth access (CS-13). So a core on an nRF52 needs a second chip for the hotspot. With one chip or two, the hotspot must be off most of the time to save power.
- "Wrap the mesh C drivers with Rust" has four forms. The form with no wrapping (a stock node, and Rust on a second chip) keeps the simulator and `just ci`. Upstream has no wired serial companion build for an nRF52, so that form needs USB, Bluetooth or one small change to stock code.

## 1. WEB-1: How common is Rust firmware?

### Surveys

| Survey | Who ran it, who answered | Figures | Read |
|---|---|---|---|
| 2025 IoT and Embedded Developer Survey, report released 2026-03-05 (CS-1) | The Eclipse Foundation with its working groups. The largest group of respondents is software developers (21.77%). The report text gives no count of respondents. | Languages on constrained devices, more than one answer allowed: C 59%, C++ 42%, Python 32%, Java 25%, JavaScript 10%, Rust 7%. On edge nodes: Python 39%, C 37%, C++ 36%, Java 26%, JavaScript 13%, Go 8%, Rust 7%. | P: page 14 of 33, as an image |
| State of Embedded Development 2025 (CS-2) | JetBrains, from its Developer Ecosystem Survey 2025. Professionals and hobbyists in 28 countries. | In "IoT and hardware" work: C++ 27%, C 23%. Professionals: C++ 37%, C 33%. Hobbyists: Python 29%, C++ 28%, C 26%. 42% use the ESP32 series. The page text has no figure for Rust. | F: the page text |
| 2025 State of Rust Survey, ran 2025-11-17 to 2025-12-17 (CS-3) | The Rust project. 7,156 responses from people who follow Rust. | Of 3,367 answers on where the respondent's organization uses Rust: embedded devices with no operating system 16.3% (14.6% in 2024), embedded devices with an operating system 21.7% (19.7% in 2024). | P: page 45 of the report |

How to read these:

- The Eclipse figure is the nearest to "share of firmware developers who use Rust". It is a share of people, not of projects or products. No source found gives a share of projects.
- The Rust survey shows growth inside the Rust community. It cannot give a share of embedded developers, because only Rust users answered.
- Search summaries only (CS-4), with no figure usable here: an earlier JetBrains survey (2022) with 14% Rust among hardware and home-automation respondents; a 2025 Black Duck survey of 785 embedded professionals that reports a move to memory-safe languages; a summary of the Eclipse 2024 survey that gives C 55% and C++ 36% and no Rust figure.

### Who maintains the hardware crates

Versions are from the crates.io API (CS-6, F for each crate record).

| Chip family | Crate, newest version, date | Maintainer | State |
|---|---|---|---|
| ESP32 (all) | `esp-hal` 1.3.0, 2026-12-08 | Espressif, the chip vendor | 1.0 came out in 2025-10. Stable: start-up, GPIO, UART, SPI, I2C, the time module. Each other driver is behind a feature named `unstable` (CS-7, P). This repo pins `~1.2.2` with `unstable` on. |
| ESP32 Wi-Fi and Bluetooth | `esp-radio` 1.0.0-rc.0, 2026-12-10 | Espressif | Not stable. Espressif named it the next part to make stable (CS-7). |
| nRF52, nRF53, nRF54, nRF91 | `embassy-nrf` 0.11.0, 2026-06-16; `nrf52840-hal` 0.19.0, 2025-10-11 | The Embassy project (community). No sign of Rust support from Nordic was found (S). | Below 1.0. |
| nRF Bluetooth | `nrf-softdevice` 0.1.0, 2024-01-15; `nrf-sdc` 0.4.0, 2026-08-21; `trouble-host` 0.8.0, 2026-08-25 | Community | Below 1.0. Three stacks, one of them with no release in two years. |
| STM32 | `embassy-stm32` 0.6.0, 2026-03-20 | The Embassy project | Below 1.0. |
| RP2040, RP2350 | `embassy-rp` 0.10.0, 2026-03-20; `rp2040-hal` 0.12.0, 2026-02-01 | Community | Below 1.0. |
| LoRa radio (SX126x) | `lora-phy` 3.0.1, 2024-07-11 | The `lora-rs` project (490 stars, last push 2026-12-13) | The crates.io release is 29 months old. The repository is active. |

Shipped products: no count was found. The Embassy project's own list of users is mostly hobby and open-source projects, for example keyboard firmware and the `lora-rs` examples (CS-8, P). Search summaries name Espressif's claim to the first Rust kit from an established chip vendor, and one 2026 industry overview that says most embedded teams have not shipped Rust in production. Searched: "companies shipping Rust firmware microcontroller production 2025 2026".

### The mesh firmware

Bytes of code by language, from the GitHub API (CS-5, F).

| Project | C++ | C | Rust |
|---|---|---|---|
| MeshCore (upstream) | 1,655,729 | 1,736,692 | 0 |
| Meshtastic firmware | 11,253,779 | 3,009,563 | 0 |
| RadioLib, the radio driver library | 2,170,935 | not counted | 0 |
| Five MeshCore forks and add-ons (meshcomod, EastMesh, Meck, TastyPiece source, meshcore-hub) | All C and C++ | | 0 |
| Five Rust ports of MeshCore (`meshcore-rs`, `mcrs`, `FerrixCore`, `oxymesh`, `ember-meshcore`) | 0 | 0 | 817,728 to 2,820,083 each |

The two ports in `research/lora-hub/RT-4-meshcore-rust-reuse.md:26` and `:28` list the nRF52840 with Embassy. The repo's files call them weeks old (`research/lora-hub/RT-13-poc-starting-constraints.md:59`).

### What this gives CHK-8 (the owner's reason for Rust)

The owner's judgment is that Rust is "a modern language with modern CI/CD tooling and growing support".

- It holds for growth: the embedded share inside the Rust survey rose in one year, and a chip vendor now ships a stable Rust crate for the chip in the M2.
- It holds for tooling, on the repo's own evidence: `just ci` runs tests, a fuzz build and a no-`std` check on a computer (`justfile`, recipe `no-std`).
- It does not hold for the mesh field. The stock firmware, the forks and the radio library are C and C++, and the Wi-Fi and Bluetooth parts of each Rust crate are not stable.
- It is thin for Cortex-M: the crates work on many chips, but no vendor stands behind them and each is below 1.0.

## 2. ARM-1: The gain

A node that listens all the time cannot sleep its radio. The SX1262 draws 4.6 mA in receive (`crates/hub-logic/src/board.rs:107`, a datasheet figure). That is the floor for each chip family. *(Inference.)*

Run time is capacity divided by current, with no converter loss. Each run time is an estimate.

| State | Current | Source and read | 1,000 mAh | 10,000 mAh |
|---|---|---|---|---|
| nRF52 repeater, stock sleep code | About 5 mA at 3.6 V (was 6 to 7) | The author's figure in upstream pull request 1562, merged 2026-02-05 (CS-9, P) | 200 h | 2,000 h (83 days) |
| nRF52 companion with Bluetooth, idle (Heltec T114) | 8.2 mA (was 14 to 15) | A tester's comment of 2026-03-08 on upstream pull request 1682 (CS-9, P). The pull request is closed. The sleep call is in the code today (`examples/companion_radio/main.cpp:367-368`). | 122 h | 1,220 h (51 days) |
| ESP32-S3 repeater with power saving (Heltec V3) | About 10.5 mA | A third party (`research/lora-hub/RT-12-meshcore-deployment-models.md:85`) | 95 h | 952 h (40 days) |
| ESP32-S3 companion with Bluetooth, idle (Heltec V3) | About 113 mA | The same third party (`research/lora-hub/RT-12-meshcore-path-decision-brief.md:149`) | 8.8 h | 88 h |
| ThinkNode M2, screen off | 136 mA | The maker's wiki (`research/lora-hub/two-board-hub/RT-9-power-design.md:36`) | 7.4 h | 73 h |

The two figures on record for the ThinkNode M1, checked at the source:

- 5.8 µA is correct as a datasheet figure: 5.825 µA for the whole device at 4.2 V in "sleep mode, GPS switch is off" (CS-10, P). The device does not listen in that state. The same table gives 25.34 mA "when sending and receiving messages, GPS is off". The table does not name the firmware.
- 320 µA is not a current for a working node. Upstream pull request 3734 is open, not merged (created 2026-10-30). Its 320 µA is the current after a shutdown that a key press ends, on board version 1.5 (CS-9, P).

What follows *(inference)*:

- The gain for a mesh node alone is about a factor of two against an ESP32-S3 that uses its power saving (5 mA against 10.5 mA).
- The gain is about a factor of 14 against the idle ESP32-S3 companion with Bluetooth on (8.2 mA against about 113 mA). The ESP32-S3 with Wi-Fi listening draws 88 mA for the chip alone (`crates/hub-logic/src/board.rs:101`).
- So the hotspot sets the run time, not the chip family. A Cortex-M core gains only as much as the hotspot is off.

## 3. ARM-2: The Wi-Fi problem

CF-2 is a hotspot with a landing page that phones reach without an app (`research/topics.md:48`). The terms are from `research/topics.md:9-13`.

| ID | Design | What a person with a phone does and waits for | Core mode and standby |
|---|---|---|---|
| WF-1 | An nRF52 node that is always on, and an ESP32 hotspot that it switches on | The hotspot is off most of the time, and a phone cannot see or wake a hotspot that is off. One of three things starts it. A button: the person presses a button on the hub, then waits for the ESP32 to start and the network to appear (no time was found or measured). A schedule: the person waits for the next window and must know when it is. A new message: the hotspot comes up when news arrives, and only a person who is near then gets it. | "Core board" becomes two parts. Standby becomes the normal state. Core mode becomes a state that starts and ends. |
| WF-2 | Bluetooth only | No app-free path was found for an iPhone. Safari has no Web Bluetooth; Chrome on iOS uses the same engine (CS-13). Chrome on Android has it. A page that uses Bluetooth must also load from somewhere, and with no Wi-Fi and no internet it has no source. *(Inference.)* | No hotspot. Core mode has no pages. CF-2 is not met. |
| WF-3 | An nRF52 with a Wi-Fi companion chip | The same as WF-1 or WF-4 for the person: it depends on how long the Wi-Fi chip is on. | The same as WF-1 if the Wi-Fi chip is off most of the time, and no change if it stays on *(inference)*. No web search was made for this option. Upstream has no variant that names a Nordic Wi-Fi chip (a search of `variants/` for "nrf70": 0 files). |
| WF-4 | The ESP32-S3 alone, as today | The person joins the network at any time and does not wait. | No change. Standby stays "a later improvement" (`research/topics.md:19`). About 73 h on 10,000 mAh at the maker's figure. |

One worked example for WF-1 *(estimate)*: a node at 8.2 mA all day, and a hotspot at 136 mA for one hour each day and at zero for the rest. The average is 8.2 + 136 / 24 = 13.9 mA. That is about 720 hours (30 days) on 10,000 mAh, against 73 hours for WF-4.

Facts that weaken the case for a second chip:

- The ESP32-S3 has its own low state: 240 µA in light sleep (`crates/hub-logic/src/board.rs:117`). A hub on the M2 alone that turns the hotspot off could get near the same floor. No code found does this: the stock companion with Wi-Fi does not sleep (`examples/companion_radio/main.cpp:234`), and Rust light sleep with a radio wake is not tested on the board.
- With one chip or two, a hotspot that is off gives the same wait to the person.

## 4. ARM-3: Rust beside the stock mesh code

The owner's assumption is "I could wrap the mesh C drivers with Rust". The code is C++, not C. It is also not a set of drivers: 55 files in upstream `src/` include the Arduino header, and on the nRF52 the build sits on a fork of the Adafruit Arduino core and on Nordic's Bluetooth stack (upstream `platformio.ini:82-87`). To "wrap" it means to decide which language starts the chip, owns the main loop and owns memory.

| | W-1: C++ owns the chip, Rust is a library | W-2: Rust owns the chip, calls C++ | W-3: Rust all the way | W-4: no wrapping, two chips |
|---|---|---|---|---|
| What it is | The stock image, with `hub-logic` built as a static library and called through a C header (PCD-3-b) | A Rust image that calls the C++ mesh code and RadioLib through a C layer | A Rust radio driver and a Rust MeshCore port | A stock node on the nRF52. Rust on a second chip talks to it in the companion protocol. |
| Build tools | Two: PlatformIO and cargo. The library must match the C++ build. The nRF52 core builds with hardware floating point (CS-11), and this repo's check uses `thumbv7em-none-eabi`, the software form (`justfile`, recipe `no-std`). | Two, and the Rust side must supply or carry the Arduino core that the C++ expects | One: cargo | Two builds that do not link. The node takes a stock release. |
| Main loop, interrupts, memory | C++ owns each. Rust needs a memory allocator that maps to the C heap, and a rule for a Rust panic. No Embassy. | Two owners want each. Not resolved in any example found. | Rust owns each | Each chip has one owner |
| Debugging | One image, two languages | One image, two languages, and two run-time models | One language | Two images. The protocol frames between them can be logged. |
| Cost for each upstream release | A merge of the fork (the GAP list of RT-13) | High: the C layer follows each change inside the mesh classes | None from upstream. The port must follow the protocol by hand. | Follow the companion protocol version. It went from 8 to 14 in ten months (`research/lora-hub/RT-12-meshcore-path-decision-brief.md:106`). |
| Simulator and `just ci` | `hub-logic` and the simulator stay. The `firmware` crate goes. The C++ glue has no Rust tests. | Both stay as they are. The C layer has no tests on a computer. | Both stay as they are | Both stay as they are |
| Examples found | One prototype from 2021 for Arduino on nRF52 with PlatformIO (39 stars, last push 2021-05-24) (CS-12, F). A vendor article on a Rust library in nRF52 C firmware (S, CS-4). None with MeshCore. | None. No Rust binding for RadioLib was found in one search (CS-4). | The five ports in section 1 | TastyPiece, in C++ (`research/lora-hub/RT-13-poc-starting-constraints.md:23`) |
| Snowflake test | The mesh code is stock. The build is a one-off. | Fails: stock code in a host that no other project uses | Fails the direction as recorded ("stock", `research/lora-hub/RT-13-poc-starting-constraints.md:5`). Open if "client type" means a role. The owner decides. | The node passes with no change. The one-off part is a Rust client for the protocol with no `std`, which does not exist (`research/lora-hub/RT-12-meshcore-path-decision-brief.md:135`). |

A finding for W-4 on the nRF52. No nRF52 variant in upstream has a wired serial companion target or serial pin settings (a search of 42 variant folders; the ESP32 matches served as the control). The companion's wired serial code uses the ESP32 form (`examples/companion_radio/main.cpp:85-89`). The M1's targets are repeater, room server, Bluetooth companion, USB companion and KISS modem. So the link to a stock nRF52 node is one of these:

- USB: the second chip acts as the USB host.
- Bluetooth: the second chip acts as the phone app. On an ESP32 in Rust, that uses the crate part that is not stable.
- A wire: one small change to stock code adds serial pins for the nRF52. That is a written gap (PC-2), and it could go upstream.

"Wrap" is cheap only where the two languages do not share a chip (W-4). On one chip, the choice is which language is the guest.

## 5. ARM-4: Chip families

Sleep currents are for the chip alone, from the maker's document. A board adds its regulator, radio and other parts.

| Family | What it is for | Sleep current | Radios in the chip | Rust crate | Upstream variants (of 97) |
|---|---|---|---|---|---|
| nRF52840 | Low-power Bluetooth devices | 1.50 µA asleep with a timer wake and no memory kept; 3.16 µA with all memory kept; 0.40 µA off (CS-14, P; document of 2019) | Bluetooth 5, IEEE 802.15.4, an NFC tag. No Wi-Fi, no LoRa. | `embassy-nrf` 0.11.0, community | 42 |
| Newer Nordic (nRF54L15) | The same, newer | About 2.9 µA idle, the figure that a forum thread's title gives as the datasheet level; forum reports are higher (S, CS-4) | Not read | `embassy-nrf` covers nRF54 (S) | 0 (a search for "nrf54"; "nrf52" is the control) |
| STM32, STM32WL | General-purpose chips. The STM32WL has the LoRa radio in the chip: two upstream variants use a radio class named for it (`variants/lilygo_t3_stm32/platformio.ini:8`). | No datasheet figure was found. The search gave forum threads only (S, CS-4). | STM32WL: LoRa. No other radio was read. | `embassy-stm32` 0.6.0, community | 6 |
| RP2040 | Low-cost general-purpose chip | 0.18 mA dormant, 0.39 mA asleep (CS-15, P: table 658) | None | `embassy-rp` 0.10.0, `rp2040-hal` 0.12.0, community | 4 |
| RP2350 | The successor of the RP2040 | Lowest state in table 1692: 188 µW in all at 3.3 V, about 57 µA (CS-15, P) | None | `embassy-rp` | 0 (a search for "rp2350") |
| ESP32-S3 (baseline) | Wi-Fi and Bluetooth devices | 240 µA in light sleep (`crates/hub-logic/src/board.rs:117`). Deep sleep was not read. | Wi-Fi, Bluetooth | `esp-hal` 1.3.0, vendor; radio crate not stable | 45 for all ESP32 chips |

Each family sleeps far below the 4.6 mA of the radio in receive. For a node that listens all the time, the chip's sleep figure matters less than whether the firmware uses it. *(Inference.)*

## 6. ARM-5: Boards with an nRF52 and an SX1262

Upstream has 42 nRF52 variant folders. A search of each folder's build file and target header finds an SX126x radio in 35 (read in code). The table has eight of them. The other 27 are variants from GAT562, Heltec, Ikoka, Keepteen, LilyGo, Muzi, RAK, Elecrow (M6, M8) and others. Prices are from search summaries on 2026-12-13 (CS-4), from undated shop pages, in US dollars.

| Board | Upstream variant folder | Price found |
|---|---|---|
| RAK4631 (WisBlock) | `rak4631` | Starter kit from 27.99 at the maker's shop; a small kit at 31.97 at a US reseller |
| Elecrow ThinkNode M1 | `thinknode_m1` | 54.95 at a US reseller |
| LilyGo T-Echo | `lilygo_techo` | 71.95 at a US reseller, marked as a sale price |
| Heltec Mesh Node T114 | `heltec_t114` | No price for the bare board. The search gave bundles with a battery and case only. |
| Seeed XIAO nRF52840 with a Wio-SX1262 | `xiao_nrf52` | Not found |
| Pro Micro nRF52 boards | `promicro` | Not searched |
| Seeed Wio Tracker L1 | `wio-tracker-l1` | Not searched |
| SenseCAP Solar Node | `sensecap_solar` | Not searched |

Seven nRF52 variants show no SX126x match, the SenseCAP T1000-E (`t1000-e`) and the ThinkNode M3 and M4 among them. Their radios were not checked. This file recommends no purchase.

## 7. ARM-6: What this does to the platform

An always-on mesh node, a hotspot that wakes on demand and a display board are three roles. Each can be a board, and each pair talks over one link. *(Inference for each point below.)*

- **The structure options.** The companion protocol is already the proposed line between the mesh node and the hub layer (PC-3). With a Cortex-M node, that line is also a line between two chips. A repo for the hub layer then never holds mesh firmware, and another project can take the node (stock), the hub layer, or both.
- **PCD-1 (one board or two).** RT-13 recommends one board, with two as the fallback. If the owner chooses an nRF52 node, that reverses: two chips are the design. If the M2 alone turns its hotspot off (WF-4 with standby), PCD-1 does not change.
- **RT-1.** The decision that the core board hosts the hotspot, with standby as a later improvement (`research/topics.md:19`), reopens. So does the owner's decision of 2026-12-12 to rule the M1 out as the core (the owner's statement; no tracked file holds it).
- **The power design.** PR-1 asks for multiple days on about 10,000 mAh (`research/lora-hub/two-board-hub/RT-9-power-design.md:15`). At 136 mA the estimate is 3 days. At 14 mA it is 30 days. PR-6 asks for fewer parts (`research/lora-hub/two-board-hub/RT-9-power-design.md:20`), and this design adds a chip and a switch for its power.
- **The power manager.** The chip in the chosen power manager turns its output off when the load stays under about 60 mA for 32 seconds (`research/lora-hub/two-board-hub/RT-9-battery-options.md:20`, `:160`). A core at 5 to 14 mA is under that. PWR-3 (the choice of that solar power manager) needs a check against this before a low-power core is built on it.

## 8. Decisions for the owner

This file recommends no chip and no option.

### ARD-1: Is very low power a core offering?

- **What the change does:** the hub listens to the mesh on a few milliamps all day, and the hotspot runs only at times.
- **One example:** a hub on 10,000 mAh with the hotspot on for one hour each day.
- **Result:** about 30 days in place of about 3 (estimates; nothing is measured).
- **Cost:** a person who arrives at a random time finds no network and must press a button or wait. That gives up "every phone can reach the hub at any time".
- **Options:** (a) yes, and the hotspot runs on demand; (b) no, the hotspot stays on, as decided in RT-1; (c) decide after the M2 arrives and TST-1 gives one measured current.

### ARD-2: If yes, one chip or two?

- **What the change does:** it picks where the always-on node runs.
- **One example:** an nRF52 board runs the stock companion, and the M2 runs the hub layer and sleeps or is off between uses.
- **Result:** the node takes stock releases with no change, on a chip family that has 42 upstream variants.
- **Cost:** a second board, a link between the two (USB, Bluetooth, or a wire with one change to stock code), and a power manager that may switch off under a small load.
- **Options:** (a) two chips, nRF52 node and ESP32 hotspot (WF-1); (b) the M2 alone, with the hotspot off between uses, which needs sleep code that no project found has (WF-4 with standby); (c) defer until ARD-1 is decided.

### ARD-3: Where does Rust run?

- **What the change does:** it sets which language starts each chip.
- **One example:** in W-4 the node is stock C++, and the hub layer on the second chip is Rust and reuses `hub-logic`.
- **Result:** the simulator and `just ci` stay as they are in W-4, and in part in W-1.
- **Cost:** W-4 needs a Rust client for the companion protocol and Rust Wi-Fi on a crate part that is not stable. W-1 needs two toolchains in one image. W-3 needs the owner to read his own direction on client types.
- **Options:** W-1, W-3, W-4, or no Rust on the device (RT-13's PCD-3-a). W-2 has no example and fails the snowflake test.

ARD-3 is the same question as PCD-3 and touches MC-1 (the record of the owner's direction).

## Not verified

- Nothing was built or measured. Each current from a pull request is its author's or a tester's figure. One tester used a power profiler, and that result is an image that was not read.
- The count of respondents of the Eclipse survey, and each chart other than page 14.
- That the JetBrains survey has no Rust figure anywhere: only the static text of one page was read.
- The Eclipse 2024, JetBrains 2022 and Black Duck figures (search summaries).
- The nRF54 sleep current, the STM32WL sleep current (none found), the radios in each, and each price (search summaries).
- That the ESP32-S3 can act as a USB host for a stock USB companion, and that a Rust Bluetooth client on an ESP32 can hold a link to a stock Bluetooth companion.
- What the KISS modem target is for. It has serial pin code for each chip family (`examples/kiss_modem/main.cpp:108-126`). It was not read as a way to link a hub layer.
- How long an ESP32 hotspot takes to start and for a phone to join.
- Wi-Fi companion chips for the nRF52 (WF-3).
- Shipped products with Rust firmware. One search gave no list.
- The firmware behind the M1 datasheet's 25.34 mA.

## Sources

| ID | Source | Date | Read |
|---|---|---|---|
| CS-1 | https://outreach.eclipse.foundation/hubfs/Eclipse%20IoT%20White%20Papers%20and%20Case%20Studies/2025%20IoT%20and%20Embedded%20Survey%20Report.pdf ; release note at https://newsroom.eclipse.org/node/43632 | 2026-03-05 | P |
| CS-2 | https://lp.jetbrains.com/the-state-of-embedded-2025 | 2025 | F (static text) |
| CS-3 | https://blog.rust-lang.org/2026/03/02/2025-State-Of-Rust-Survey-results/ ; report at https://raw.githubusercontent.com/rust-lang/surveys/main/surveys/2025/annual-survey/report/annual-survey-2025-report.pdf | 2026-03-02 | P |
| CS-4 | Web searches whose summaries are marked S. Each was one search, on: the Eclipse and JetBrains embedded surveys and the language shares of C, C++ and Rust; sleep currents of the nRF52840, nRF54L15, STM32WL, RP2040 and RP2350; a Rust static library linked into PlatformIO Arduino firmware, and Rust bindings for RadioLib; Rust support from Nordic; firmware in Rust in production; prices of six board names (the five in section 6 with a search result, and the SenseCAP T1000-E). Pages behind the figures used: https://jetbrains.com/lp/devecosystem-2022/embedded ; https://www.blackduck.com/blog/embedded-software-quality-safety-challenges.html ; https://www.i-programmer.info/news/91-hardware/17663-eclipse-iot-developer-survey-2024.html ; https://devzone.nordicsemi.com/f/nordic-q-a/128246/how-to-reach-datasheet-level-2-9-a-system-on-idle-current-on-nrf54l15-dk-with-ncs-matter-sample ; https://community.st.com/stm32-mcus-wireless-35/stop2-mode-current-in-stm32wl55-166545 ; https://store.rakwireless.com/products/wisblock-meshtastic-starter-kit ; https://store.rokland.com/collections/vendors/products/rakwireless-mini-meshtastic-starter-kit-us915-rak19003-4631-sku-115093 ; https://ameridroid.com/products/thinknode-m1-meshtastic-radio ; https://ameridroid.com/collections/meshtastic?page=2 (T-Echo) | 2026-12-13 | S |
| CS-5 | GitHub API, `repos/OWNER/REPO/languages`, for each project in the table | 2026-12-13 | F |
| CS-6 | https://crates.io/api/v1/crates/NAME for each crate in the table; GitHub API for `lora-rs/lora-rs` | 2026-12-13 | F |
| CS-7 | https://developer.espressif.com/blog/2025/10/esp-hal-1/ | 2025-10 | P |
| CS-8 | The "Embassy in the wild" list in the `embassy-rs/embassy` repository | 2026-12-13 | P |
| CS-9 | https://github.com/meshcore-dev/MeshCore/pull/1562 , https://github.com/meshcore-dev/MeshCore/pull/1682 , https://github.com/meshcore-dev/MeshCore/pull/3734 | 2026-02-05, 2026-03-08, 2026-10-30 | P |
| CS-10 | https://www.elecrow.com/download/product/CIL12901M/ThinkNode%20M1_LoRa_Meshtastic_Transceiver_DataSheet.pdf , section 8 | 2025-09-08 (file date) | P |
| CS-11 | `platform.txt` of https://github.com/meshcore-dev/Adafruit_nRF52_Arduino at the commit that upstream pins, line 57 (`-mfloat-abi=hard`) | 2026-12-13 | P |
| CS-12 | https://github.com/dzervas/platformio-arduino-rust (repository record) | 2021-05-24 | F |
| CS-13 | https://caniuse.com/web-bluetooth (S); https://github.com/WebBluetoothCG/web-bluetooth/blob/main/implementation-status.md (P) | 2026-12-13 | S, P |
| CS-14 | https://cdn-learn.adafruit.com/assets/assets/000/092/427/original/nRF52840_PS_v1.1.pdf (a copy of Nordic's product specification v1.1) | 2019-04 | P |
| CS-15 | https://datasheets.raspberrypi.com/rp2040/rp2040-datasheet.pdf , https://datasheets.raspberrypi.com/rp2350/rp2350-datasheet.pdf | 2026-11-19 (file dates) | P |
| Upstream | A local clone of https://github.com/meshcore-dev/MeshCore at `0ec9083`: `variants/`, `platformio.ini`, `examples/companion_radio/main.cpp`, `examples/simple_repeater/main.cpp`, `src/helpers/NRF52Board.cpp` | 2026-12-10 | P |
