# POC-1: core board design

Date: 2026-12-12. Covers POC-1a (simulator, shared logic, CI, firmware that compiles). POC-1b (the real board) fills in the hardware code.

## Goal

Show the hub's core features in a browser on the Mac before the core board arrives. Keep one copy of the hub's decisions, and use that copy in the simulator and in the firmware.

Terms and core features (CF-1 to CF-7) are in `research/topics.md`.

## Workspace layout

```
Cargo.toml              workspace: hub-logic and hub-sim
crates/hub-logic/       no_std logic crate (no hardware, no I/O)
crates/hub-sim/         Mac simulator binary
firmware/               core board firmware (ESP32-S3), its own Cargo project
scripts/sim.sh          runs the simulator
scripts/ci.sh           runs all checks
.github/workflows/ci.yml  calls scripts/ci.sh
```

The firmware is not a workspace member. It needs the `esp` toolchain and the `xtensa-esp32s3-none-elf` target. The other two crates use stable Rust. A separate project keeps `cargo test` and `cargo clippy` at the root free of the Xtensa toolchain.

## How the simulator and the firmware share code

The logic crate has one main type, `Hub`. It holds all state and makes all decisions. The two programs around it only move bytes and time:

| Input or output | `Hub` method | Simulator | Firmware (POC-1b) |
|---|---|---|---|
| A LoRa packet arrives | `on_packet(bytes)` | Scripted fake traffic on a timer | SX1262 receive loop |
| Time passes | `tick(uptime_seconds)` | Mac clock | Embassy timer |
| A phone asks for a page | `handle(request)` returns a response | `tiny_http` server on localhost | TCP server on the hotspot |
| Small-screen text | `screen_lines()` | Printed in the terminal | Drawn on the OLED |
| Teaching output | `take_new_events()` | Printed in the terminal | Written to the serial port |

The request has a method, a path and a form body. The response has a status code, a content type, an optional redirect location and a body. The `/board` page needs the form body and the redirect.

The logic crate uses `alloc` (`String`, `Vec`). The firmware supplies a heap with `esp-alloc`. CI checks the logic crate against a bare-metal target (`thumbv7em-none-eabi`) so that a `std` dependency cannot slip in.

## What the logic crate holds

| Module | Content |
|---|---|
| `meshcore` | Packet parsing for group text and advert packets, the public channel key, the US radio settings and their sources |
| `store` | The last 50 public messages and the nodes heard (from adverts) |
| `events` | The event log: area label, uptime, one line of text. Feeds the terminal, the serial port and `/debug`. |
| `board` | The board state model: parts, on or off, estimated current with a source, total, run time |
| `screen` | The small-screen model: the text lines the OLED shows |
| `pages` | The page router and the HTML for each page, the stylesheet, and the survival info files |

The parser reads real MeshCore bytes. The format, the key and the test packets are recorded in `research/lora-hub/RT-4-meshcore-rust-reuse.md`. The hub does not check advert signatures in POC-1; a node count from unchecked adverts is good enough for a status page.

An encoder for group text and advert packets is in the logic crate behind the `sim` cargo feature. Only the simulator turns it on. The firmware has no transmit path.

## Pages

| Path | Page | Core feature |
|---|---|---|
| `/` | Landing page | CF-2 |
| `/messages` | Public channel messages, newest first, read-only | CF-1, CF-3 |
| `/info`, `/info/{name}` | Survival info index and placeholder pages | CF-4 |
| `/status` | Battery, nodes heard, last message, uptime | CF-5 |
| `/board` | Board state panel with on/off forms (simulator only) | Learning tool |
| `/debug` | State, recent events, small-screen lines, radio settings, glossary | Teaching output |
| `/style.css` | The one stylesheet | |

Plain HTML, no JavaScript. Pages that change (`/messages`, `/status`, `/debug`) reload themselves with a `meta refresh` tag. All text from the mesh is HTML-escaped.

## Crates chosen

Versions looked up on 2026-12-12.

| Crate | Version | Used by | Why |
|---|---|---|---|
| `aes`, `hmac`, `sha2` | 0.9, 0.13, 0.11 | hub-logic | `no_std` RustCrypto crates for the group message cipher |
| `tiny_http` | 0.12 | hub-sim | A small, standard HTTP server. No async runtime needed. |
| `esp-hal` | ~1.2.2 | firmware | Version set taken from `esp-generate` 2.0.0 |
| `esp-rtos`, `embassy-executor`, `embassy-time` | 0.4.0, 0.10.0, 0.5.0 | firmware | Same set |
| `esp-alloc`, `esp-println`, `esp-backtrace`, `esp-bootloader-esp-idf` | 0.11.0, 0.18.0, 0.20.0, 0.6.0 | firmware | Same set |

For POC-1b, not yet in the firmware's manifest:

| Crate | Version | Note |
|---|---|---|
| `esp-radio` | 1.0.0-beta.1 | Wi-Fi hotspot. A throwaway project with this crate compiled for the ESP32-S3 on 2026-12-12. |
| `embassy-net` | 0.9.1 | TCP for the web server |
| `lora-phy` | 3.0.1 | SX1262 driver. mcrs uses it from a pinned git revision. |

The toolchain: stable Rust 1.100.1 from rustup, and the `esp` toolchain from espup 0.19.0. Firmware builds need `~/export-esp.sh` sourced first; the scripts do that.

## Firmware in POC-1a

The firmware boots, makes a `Hub`, asks its router for five pages, and prints the event log and the small-screen lines to the serial port. Each hardware part that needs the board is a stub with a comment that says what POC-1b must fill in: the SX1262 receive loop, the Wi-Fi hotspot and web server, the OLED, and the battery reading. It is not flashed in POC-1a.

## Board state panel

The logic crate holds a list of parts: hotspot, LoRa radio, small screen, processor (awake or light sleep), display board. Each part is on or off and has an estimated current with its source, or "unknown". The total leaves unknown parts out and says so.

Elecrow's whole-board figure (136 mA, screen off) is shown beside the total as a cross-check. It is not added to the per-part figures, because it already contains them.

The three modes come from the part switches: expanded mode (display board on), core mode (display board off, hotspot on), standby (hotspot off).

This model is the starting point for the firmware's power logic. POC-1a has no real sleep or power control.

## Teaching output

One short line per event, with the area first: `radio`, `store`, `web`, `screen`, `power`. Each area has a one-sentence explanation, shown at startup and on `/debug`. One switch (`--quiet` in the simulator) turns the teaching output off.

## Tests and CI

Tests, with `cargo test` only:

- packet parsing against a real public channel packet
- the message store
- the board state total
- one router test that asks for every page and checks the status code and a heading

`scripts/ci.sh` runs:

- the format check
- clippy with warnings as errors
- the tests
- the simulator build
- the bare-metal check of the logic crate
- the firmware build, when the `esp` toolchain is installed

## Deliverables

The list and its order are in the goal prompt for POC-1a. The proofs are in the handoff note, under "Deliverable proofs". Both are local files that are not tracked.

## Left for POC-1b

Recorded in the handoff note:

- board pins
- the radio receive loop
- the hotspot and captive portal
- the OLED driver
- the battery reading
- a clock source
- measured current for each part
