# ESP32 hub

[![CI](https://github.com/bfaloona/esp32-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/bfaloona/esp32-hub/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Firmware in Rust for two hubs that work with no internet, and an idea that joins them. The two projects have equal priority. The repo will split into two repos, `panel-hub` and `lora-hub`, with no date set: see [docs/projects.md](docs/projects.md), "The split".

## Where things are

Work on the project that the task names. [docs/projects.md](docs/projects.md), "Priorities and where work goes", has the rules.

| Project | What it is | Folders |
|---|---|---|
| P4 hub firmware | A base firmware for the Elecrow CrowPanel Advanced 7" touchscreen board (ESP32-P4) | `p4-hub/`, `crates/hub-link`, `docs/p4-hub/`, the RT files at the top of `research/` |
| LoRa Hub | Firmware for a LoRa board (Heltec V4 or Elecrow ThinkNode M2, both ESP32-S3) that shows MeshCore radio messages to phones over its own hotspot | `firmware/`, `crates/hub-logic`, `crates/hub-sim`, `crates/hub-meshcore-rs`, `fuzz/`, `scripts/sim.sh`, `docs/lora-hub/`, `research/lora-hub/` |
| Two-board hub (an idea) | Both boards in one product: the LoRa board always on, the touchscreen board as its large screen | `docs/lora-hub/two-board-hub/`, `research/lora-hub/two-board-hub/` |
| Offline hotspot crates (working name `ohs`) | Crates that give an ESP32 firmware its own Wi-Fi hotspot and pages; the LoRa Hub uses them | `crates/ohs-*`, `examples/`, `docs/hotspot-crates/` |
| Shared | | `docs/projects.md`, `docs/development.md`, `research/topics.md` |

## P4 hub firmware

The firmware is a base that apps are built on: the screen, touch, fonts, power, storage and radio. It runs on ESP-IDF, Espressif's operating system for its chips. Two rules shape it:

- What belongs to one board (pins, parts) sits in one board module, so that other boards can be added.
- Only one layer calls ESP-IDF, so that a later move to another Rust system rewrites that layer only.

The board starts, draws a demo UI with three pages, recovers from the faults that were tested, and dims and sleeps by itself. It reads and writes the SD card and keeps its settings across a reset. A test build proved that the board's radio chip answers on Wi-Fi and BLE. An updater, and Wi-Fi and BLE as features, are not built. See [p4-hub/README.md](p4-hub/README.md) and the [P4 hub tracker](docs/p4-hub/p4-hub-tracker.md).

## LoRa Hub

A small Wi-Fi hub that works with no internet. Phones join the hub's hotspot and open its pages in a browser to read the public channel messages it heard on the MeshCore radio network. No app is needed.

On the Heltec V4, the firmware receives on the US radio preset, keeps the messages it heard across a restart, opens its hotspot (WPA2 with a password by default, or open as a build option) and serves its pages to a phone. The screen and the battery reading run too. Posts from a phone are built and tested on the Mac, but no board has sent one yet. The current firmware has not run on the M2; an older firmware received messages and served pages on it on 2026-12-15. The [LoRa Hub tracker](docs/lora-hub/lora-hub-tracker.md) has the state of each feature on each board.

The hub does not create a new MeshCore client type (owner, 2026-12-13): it runs an existing role, a companion, and adds its features on top. On the board it reads packets with `meshcore`, the protocol crate of the Rust port meshcore-rs. The packet parser in `crates/hub-logic` serves the simulator and the tests.

## Run the LoRa Hub simulator

```
scripts/sim.sh
```

Then open http://localhost:8080/ in a browser. The script needs Rust: see Setup in the [development guide](docs/development.md).

The simulator is the hub's real page logic behind a web server on the Mac, with fake radio traffic. The terminal prints one line per event. For learning the project:

- `/debug` explains what the hub is doing: state, recent events, the small-screen text, radio settings, a glossary.
- `/board` switches parts of the board on and off and shows the estimated current and battery run time.

Options: `--port 8090` for another port, `--quiet` to turn the teaching output off.

## Run the checks

```
just ci
```

This needs [just](https://just.systems), [cargo-nextest](https://nexte.st), cargo-deny and cargo-audit (`brew install just cargo-nextest cargo-deny cargo-audit`). A successful run ends with "All checks passed." Setup, the checks, the fuzz targets, the tests and how to change the code are in the [development guide](docs/development.md).

## Crates

| Path | What it is |
|---|---|
| `p4-hub` | The P4 hub firmware (Rust on ESP-IDF, LVGL 9.5 through `lv_bevy_ecs`): the base, the demo app, the board build and the Mac simulator. See [p4-hub/README.md](p4-hub/README.md). |
| `crates/hub-link` | The control commands of the P4 hub's serial link to another board: parser, replies, line reader. `no_std`. Only the P4 hub firmware uses it. |
| `crates/hub-logic` | Everything the LoRa Hub decides: MeshCore packet parsing, the message store, the pages, the board state model, the small-screen text, the event log. `no_std`, no hardware code. |
| `crates/hub-sim` | The LoRa Hub's Mac simulator. Serves the logic crate's pages and feeds it scripted fake packets. |
| `fuzz` | The fuzz targets for the packet parser, the HTTP head and form parsers and the captive DNS answer, with the valid inputs each one starts from. |
| `firmware` | The LoRa Hub firmware, for the ThinkNode M2 or, with the cargo feature `board-heltec-v4`, the Heltec V4. Hardware code only; it calls the same logic crate. |
| `crates/hub-meshcore-rs` | Reads MeshCore packets on the board with `meshcore`, the protocol crate of the Rust port meshcore-rs, into the hub's values. |
| `crates/ohs-core` | The shared part of the offline hotspot crates: the HTTP head and form parsers, the captive-portal rules, the DNS answer, the lease list, the hotspot password and the request exchange. `no_std`, no hardware code. The guide to these crates: [docs/hotspot-crates/README.md](docs/hotspot-crates/README.md). |
| `crates/ohs-std` | Serves an `ohs` app on the Mac over tokio. The LoRa Hub simulator runs on it. |
| `crates/ohs-esp-hal` | Runs the hotspot on an ESP32 with esp-hal: the Wi-Fi network, DHCP, the captive DNS and the web tasks. The LoRa Hub firmware and `hello-hotspot` use it. The one chip feature today is `esp32s3`. |
| `crates/ohs-hello` | A one-page app for trying the hotspot crates on the Mac or a board. |
| `examples/hello-hotspot` | The example firmware of the hotspot crates: a hotspot with the `ohs-hello` page. A project of its own. See [its README](examples/hello-hotspot/README.md). |

## Documents

| Document | For |
|---|---|
| [Projects](docs/projects.md) | The map of the repo: the projects, the split and the rules for where work goes |
| [Development guide](docs/development.md) | Setup, checks, tests, and how to add a page or a packet type |
| [Research topics](research/topics.md) | The research files and their numbers, the two-board hub's terms and core features |
| [P4 hub tracker](docs/p4-hub/p4-hub-tracker.md) | The P4 hub firmware: status, next steps and decisions, in four stages with no dates |
| [P4 hub firmware](p4-hub/README.md) | Its goal, structure and call rules, how to add an app or a board, and how to build, flash, test and simulate it |
| [Offline hotspot crates](docs/hotspot-crates/README.md) | The crates, how to start a hotspot, what is supported, and the release proof |
| [LoRa Hub tracker](docs/lora-hub/lora-hub-tracker.md) | The LoRa Hub: features and their state on each board, next steps, decisions and the board proof log |
| [POC-1 design](docs/lora-hub/2026-12-12-poc-1-core-board-design.md) | The design decisions for the LoRa Hub's first proof of concept |
| [Two-board hub roadmap](docs/lora-hub/two-board-hub/two-board-hub-roadmap.md) | The two-board hub: the phases, the next steps and the decisions that wait on the owner |
| [Architecture](docs/lora-hub/two-board-hub/two-board-hub-architecture.md) | The two-board hub: diagrams of the boards, the crates and the path from a radio packet to a page |
| [User manual](docs/lora-hub/two-board-hub/two-board-hub-user-manual.md) | A person with a phone who uses the two-board hub |
| [Scope analysis](docs/lora-hub/two-board-hub/two-board-hub-scope-analysis.md) | The repo docs against the owner's intent, a check of the POC starting constraints, and an order for the open decisions |

## Project files

| File | What it is |
|---|---|
| [CONTRIBUTING.md](CONTRIBUTING.md) | What a change needs |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Contributor Covenant 2.1 |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability in private |
| [CHANGELOG.md](CHANGELOG.md) | The changes a user or a developer can see |

## License

MIT. See `LICENSE`. The `ohs` crates and `examples/hello-hotspot` are MIT or Apache-2.0, at your choice.
