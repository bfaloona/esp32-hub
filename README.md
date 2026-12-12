# ESP32 hub

Firmware in Rust for a small Wi-Fi hub that works with no internet. Phones join the hub's hotspot and open its pages in a browser: public messages heard on the MeshCore radio network, survival info, and the hub's status. No app is needed.

The hub has two boards. The core board (Elecrow ThinkNode M2: ESP32-S3, SX1262 LoRa radio, small OLED) is always on. The display board (a 7 inch touchscreen) comes later.

This is a proof of concept. The pages run today in a simulator on a Mac. The firmware compiles for the core board and has not run on one yet.

## Run the simulator

```
scripts/sim.sh
```

Then open http://localhost:8080/ in a browser.

The simulator is the hub's real page logic behind a web server on the Mac, with fake radio traffic. The terminal prints one line per event. For learning the project:

- `/debug` explains what the hub is doing: state, recent events, the small-screen text, radio settings, a glossary.
- `/board` switches parts of the board on and off and shows the estimated current and battery run time.

Options: `--port 8090` for another port, `--quiet` to turn the teaching output off.

## Run the checks

```
scripts/ci.sh
```

The script runs:

- the format check
- the lints
- the tests
- the simulator build
- a build of the logic crate without `std`
- the firmware build

It skips the firmware build when the `esp` toolchain is not installed. GitHub Actions runs the same script on each pull request and on each merge to `main`, and there a skipped check fails the run.

## Fuzz the packet parser

```
scripts/fuzz.sh
```

The packet parser reads bytes from anyone in radio range. The fuzz target in `fuzz/` feeds it random bytes for 60 seconds (`scripts/fuzz.sh 600` for ten minutes) and stops on a crash, a panic or a hang. It runs by hand, not in GitHub Actions: it needs nightly Rust, and a longer run finds more.

## Setup

- Rust from [rustup](https://rustup.rs). `rust-toolchain.toml` names the Rust version; `rustup toolchain install` in this folder installs it.
- For the firmware build: `espup install --targets esp32s3` ([espup](https://github.com/esp-rs/espup)).
- For the fuzz target: `rustup toolchain install nightly` and `cargo install cargo-fuzz`.

## Crates

| Path | What it is |
|---|---|
| `crates/hub-logic` | Everything the hub decides: MeshCore packet parsing, the message store, the pages, the board state model, the small-screen text, the event log. `no_std`, no hardware code. |
| `crates/hub-sim` | The Mac simulator. Serves the logic crate's pages and feeds it scripted fake packets. |
| `fuzz` | The fuzz target for the packet parser, with the valid packets it starts from. |
| `firmware` | The core board firmware. Hardware code only; it calls the same logic crate. The parts that need the real board are stubs marked `POC-1b`. |

## More

- Design: `docs/superpowers/specs/2026-12-12-poc-1-core-board-design.md`
- Research topics and terms: `research/topics.md`

## License

MIT. See `LICENSE`.
