# ESP32 hub

[![CI](https://github.com/bfaloona/esp32-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/bfaloona/esp32-hub/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Firmware in Rust for a hub on an ESP32-P4 touchscreen board (Elecrow CrowPanel Advanced 7"). The firmware is a base that apps are built on: the screen, touch, fonts, power, storage and radio. It runs on ESP-IDF, Espressif's operating system for its chips.

This P4 hub firmware is the repo's main project since 2026-12-15. Two rules shape it:

- What belongs to one board (pins, parts) sits in one board module, so that other boards can be added.
- Only one layer calls ESP-IDF, so that a later move to another Rust system rewrites that layer only.

The work is early. The board starts, draws a demo UI with three pages, recovers from the faults that were tested, and dims and sleeps by itself. A test build proved that the board's radio chip answers on Wi-Fi and BLE. Storage, an updater, and Wi-Fi and BLE as features are not built. The code is in `p4-hub/`: see [p4-hub/README.md](p4-hub/README.md). The plan and the priorities are in [docs/projects.md](docs/projects.md).

## Where things are

Work on the main project unless a task names another one. [docs/projects.md](docs/projects.md), "Priorities and where work goes", has the rules.

| Folder | Project | Priority |
|---|---|---|
| `p4-hub/`, `docs/p4-hub/p4-hub-tracker.md`, the project's files at the top of `research/` | The P4 hub firmware | Main |
| `crates/hub-link` | The link protocol, used by the P4 hub firmware and by the LoRa Hub | Main, shared |
| `firmware/`, `crates/hub-logic`, `crates/hub-sim`, `crates/hub-meshcore-rs`, `fuzz/`, `scripts/sim.sh`, `docs/lora-hub/`, `research/lora-hub/` | The LoRa Hub | Kept, not the focus |
| `docs/lora-hub/two-board-hub/`, `research/lora-hub/two-board-hub/` | The two-board offline survival hub | Kept, not the focus |
| `docs/projects.md`, `docs/development.md`, `research/topics.md` | All three projects | Shared |

## The two other projects

The repo began as a hub with two boards and a LoRa radio. Two projects from that time stay in the repo, as they are, until they move to a repo of their own. No date is set for the move.

| Project | What it is | Where |
|---|---|---|
| LoRa Hub (`lora-hub`) | Firmware for the Elecrow ThinkNode M2 (ESP32-S3, SX1262 LoRa radio, small OLED). It listens on the MeshCore radio network, opens a hotspot, and serves pages to phones. | `firmware/`, `crates/`; [LoRa Hub tracker](docs/lora-hub/lora-hub-tracker.md) |
| Two-board offline survival hub (`two-board-hub`) | The product that joins both boards: the core board always on, the display board as its large screen. | [Roadmap](docs/lora-hub/two-board-hub/two-board-hub-roadmap.md), [architecture](docs/lora-hub/two-board-hub/two-board-hub-architecture.md), [user manual](docs/lora-hub/two-board-hub/two-board-hub-user-manual.md), `research/` |

The rest of this section, the simulator below and most rows of the two tables describe those two projects.

A small Wi-Fi hub that works with no internet. Phones join the hub's hotspot and open its pages in a browser: public channel messages heard on the MeshCore radio network, survival info, and the hub's status. No app is needed.

This is a proof of concept. The pages run in a simulator on a Mac and on the core board. On the board, the firmware listens on the radio, opens its own hotspot, and shows public channel messages it heard to a phone; the screen and the battery reading are not built yet.

The mesh side follows the owner's direction of 2026-12-13: the hub does not create a new MeshCore client type. It runs an existing client type and adds its features on top. A client type is a mesh role (companion, repeater, bridge), so a Rust port of MeshCore is allowed. The packet parser in `crates/hub-logic` is older than that direction: it stays for the simulator and the tests, and its use on the device is on hold. The work on the core board follows four steps: see the [LoRa Hub path](docs/lora-hub/lora-hub-tracker.md). The number of boards and the language of the hub's own code are not decided: see the [scope analysis](docs/lora-hub/two-board-hub/two-board-hub-scope-analysis.md).

## Run the core board simulator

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

This needs [just](https://just.systems) and [cargo-nextest](https://nexte.st) (`brew install just cargo-nextest`). A successful run ends with "All checks passed." Setup, the checks, the fuzz target, the tests and how to change the code are in the [development guide](docs/development.md).

## Crates

| Path | What it is |
|---|---|
| `p4-hub` | The P4 hub firmware (Rust on ESP-IDF, LVGL 9.5 through `lv_bevy_ecs`): the base, the demo app, the board build and the Mac simulator. See [p4-hub/README.md](p4-hub/README.md). |
| `crates/hub-link` | The control commands of the link between the P4 hub and the LoRa Hub: parser, replies, line reader. `no_std`. |
| `crates/hub-logic` | Everything the core board hub decides: MeshCore packet parsing, the message store, the pages, the board state model, the small-screen text, the event log. `no_std`, no hardware code. |
| `crates/hub-sim` | The Mac simulator. Serves the logic crate's pages and feeds it scripted fake packets. |
| `fuzz` | The fuzz target for the packet parser, with the valid packets it starts from. |
| `firmware` | The core board firmware. Hardware code only; it calls the same logic crate. The radio listens only. The screen and the battery reading are stubs. |
| `crates/hub-meshcore-rs` | Reads MeshCore packets on the board with `meshcore`, the protocol crate of the Rust port meshcore-rs, into the hub's values. |

## Documents

| Document | For |
|---|---|
| [Projects](docs/projects.md) | What the repo holds, the P4 hub firmware's plan, and the two other projects |
| [P4 hub tracker](docs/p4-hub/p4-hub-tracker.md) | The P4 hub firmware: status, next steps and decisions, in four stages with no dates |
| [P4 hub firmware](p4-hub/README.md) | Its structure and call rules, how to add an app or a board, and how to build, flash, test and simulate it |
| [User manual](docs/lora-hub/two-board-hub/two-board-hub-user-manual.md) | A person with a phone who uses the two-board hub |
| [Architecture](docs/lora-hub/two-board-hub/two-board-hub-architecture.md) | The two-board hub: diagrams of the boards, the crates and the path from a radio packet to a page |
| [Development guide](docs/development.md) | Setup, checks, tests, and how to add a page or a packet type |
| [POC-1 design](docs/lora-hub/2026-12-12-poc-1-core-board-design.md) | The design decisions for the first proof of concept |
| [Research topics](research/topics.md) | The terms, the open questions and the core features |
| [Two-board hub roadmap](docs/lora-hub/two-board-hub/two-board-hub-roadmap.md) | The two-board hub: the phases, the next steps and the decisions that wait on the owner |
| [LoRa Hub tracker](docs/lora-hub/lora-hub-tracker.md) | The LoRa Hub: features and their state on each board, next steps, decisions and the board proof log |
| [Scope analysis](docs/lora-hub/two-board-hub/two-board-hub-scope-analysis.md) | The repo docs against the owner's intent, a check of the POC starting constraints, and an order for the open decisions |

## Project files

| File | What it is |
|---|---|
| [CONTRIBUTING.md](CONTRIBUTING.md) | What a change needs |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Contributor Covenant 2.1 |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability in private |
| [CHANGELOG.md](CHANGELOG.md) | The changes a user or a developer can see |

## License

MIT. See `LICENSE`.
