# Research topics

Each topic is a question and the decision it feeds. Findings go in one file per topic in this folder.

## Terms

| Term | Meaning |
|---|---|
| Core board | The small always-on board (Elecrow ThinkNode M2 for now) |
| Display board | The 7" touchscreen board (Elecrow CrowPanel Advanced 7", ESP32-P4) |
| Core mode | Only the core board runs. The display board is powered off. |
| Expanded mode | Both boards run. The display board adds the touchscreen, apps and large content. |
| Standby | Core mode with the hotspot off. LoRa still listens and stores messages. |

## Topics

| ID | Question | Decides | State |
|---|---|---|---|
| RT-1 | Which board hosts the Wi-Fi hotspot, and does it stay up in core mode? | The core board chip | Decided: the core board hosts it. Standby is a later improvement. |
| RT-2 | How do the two boards talk, and how does the core board cut power to the display board? | Wiring, protocol, wake time | Pattern chosen (serial link and a load switch). Proof in POC-2. |
| RT-3 | Does Rust work on the ESP32-P4 for display, touch, SD and Wi-Fi through the ESP32-C6? | Rust stack for the display board | Open. Proof in POC-2. |
| RT-4 | Which MeshCore Rust code can be reused, and can one node be client and repeater? | Build on an existing port or write new | Open. First check in POC-1. |
| RT-5 | What are the hub services and the offline content format? | Storage and web server design | Core features set (CF-1 to CF-7). Content source open. |
| RT-6 | Which GUI toolkit for the display board? | UI code, memory budget | Open |
| RT-7 | How do apps load from the SD card? | The app model | Open |
| RT-8 | E-paper or small screen for core board status? | Core board choice | Open. The M2 has an OLED. |
| RT-10 | Which settings are essential, and which control changes each one: buttons on the core board, or a page over Wi-Fi? | Core board buttons, the settings pages | Open. Requirements from 2026-12-12: buttons are only for the settings that are required. A page over Wi-Fi does not switch the hotspot off, unless that path is agreed (for example, the user knows that a restart brings the hotspot back). |
| RT-9 | How does the hub store energy, take charge from several sources, and feed both boards? | Battery and charger hardware | Requirements recorded in `RT-9-power-design.md` |

## Core features

| ID | Feature |
|---|---|
| CF-1 | MeshCore node that receives and stores public channel messages |
| CF-2 | Hotspot with a landing page that phones reach without an app |
| CF-3 | Shared message page: any phone reads stored public messages and posts. Read-only in POC-1; posting identity is open. |
| CF-4 | Survival info as static text pages stored on the core board |
| CF-5 | Status page: battery, mesh neighbors, last message heard, clock |
| CF-6 | Small-screen status: unread count and battery |
| CF-7 | Wake the display board (switch to expanded mode) |
