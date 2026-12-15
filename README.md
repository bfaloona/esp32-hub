# ESP32 hub

[![CI](https://github.com/bfaloona/esp32-hub/actions/workflows/ci.yml/badge.svg)](https://github.com/bfaloona/esp32-hub/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Firmware in Rust for a small Wi-Fi hub that works with no internet. Phones join the hub's hotspot and open its pages in a browser: public channel messages heard on the MeshCore radio network, survival info, and the hub's status. No app is needed.

The hub has two boards. The core board (Elecrow ThinkNode M2: ESP32-S3, SX1262 LoRa radio, small OLED) is always on. The display board (a 7 inch touchscreen) comes later.

This is a proof of concept. The pages run in a simulator on a Mac and on the core board. On the board, the firmware listens on the radio, opens its own hotspot, and shows public channel messages it heard to a phone; the screen and the battery reading are not built yet.

The mesh side follows the owner's direction of 2026-12-13: the hub does not create a new MeshCore client type. It runs an existing client type and adds its features on top. A client type is a mesh role (companion, repeater, bridge), so a Rust port of MeshCore is allowed. The packet parser in `crates/hub-logic` is older than that direction: it stays for the simulator and the tests, and its use on the device is on hold. The work on the core board follows four steps: see the [M2 path](docs/plan-m2-path.md). The number of boards and the language of the hub's own code are not decided: see the [scope analysis](docs/scope-analysis.md).

## Run the simulator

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
| `crates/hub-logic` | Everything the hub decides: MeshCore packet parsing, the message store, the pages, the board state model, the small-screen text, the event log. `no_std`, no hardware code. |
| `crates/hub-sim` | The Mac simulator. Serves the logic crate's pages and feeds it scripted fake packets. |
| `fuzz` | The fuzz target for the packet parser, with the valid packets it starts from. |
| `firmware` | The core board firmware. Hardware code only; it calls the same logic crate. The radio listens only. The screen and the battery reading are stubs. |
| `crates/hub-mcair` | Reads MeshCore packets on the board with `mc-air`, the protocol crate of the Rust port oxymesh, into the hub's values. |
| `display` | The display board firmware (Rust on ESP-IDF, LVGL 9.5 through `lv_bevy_ecs`) and its Mac simulator. A test screen for now. See [display/README.md](display/README.md). |

## Documents

| Document | For |
|---|---|
| [User manual](docs/user-manual.md) | A person with a phone who uses the hub |
| [Architecture](docs/architecture.md) | Diagrams of the boards, the crates and the path from a radio packet to a page |
| [Development guide](docs/development.md) | Setup, checks, tests, and how to add a page or a packet type |
| [POC-1 design](docs/superpowers/specs/2026-12-12-poc-1-core-board-design.md) | The design decisions for the first proof of concept |
| [Research topics](research/topics.md) | The terms, the open questions and the core features |
| [Roadmap](docs/roadmap.md) | The phases, the next steps and the decisions that wait on the owner |
| [M2 path](docs/plan-m2-path.md) | The four steps of the current work on the core board, across several repositories |
| [Scope analysis](docs/scope-analysis.md) | The repo docs against the owner's intent, a check of the POC starting constraints, and an order for the open decisions |

## Project files

| File | What it is |
|---|---|
| [CONTRIBUTING.md](CONTRIBUTING.md) | What a change needs |
| [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | Contributor Covenant 2.1 |
| [SECURITY.md](SECURITY.md) | How to report a vulnerability in private |
| [CHANGELOG.md](CHANGELOG.md) | The changes a user or a developer can see |

## License

MIT. See `LICENSE`.
