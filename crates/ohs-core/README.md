# ohs: offline hotspot crates

`ohs` is a working name, and these crates will get a name of their own before any release. They let an ESP32 firmware open its own Wi-Fi network and serve its own pages to the phones that join it, with no internet anywhere. Version 0.1 runs on the ESP32-S3 with esp-hal, and on a Mac for a look at the pages without a board.

The vision, with what comes later: [`docs/hotspot-crates/VISION.md`](../../docs/hotspot-crates/VISION.md).

## The crates

| Crate | What it holds |
|---|---|
| `ohs-core` | The part with no hardware and no sockets, `no_std` with `alloc`: the request types, the HTTP head and form parsers, the captive-portal rules, the DNS answer, the lease list, the hotspot password and its flash record, and the request exchange over `embedded-io-async`. |
| `ohs-std` | Serves an app on the Mac over tokio (`serve`, `ServeConfig`, `phone_key`), through the same request exchange a board runs. |
| `ohs-embassy` | Runs the hotspot on an ESP32-S3 with esp-hal and embassy-net. The Wi-Fi network and its country setting come from rustyfarian-esp-hal-network; this crate adds DHCP, the captive DNS and the web tasks' accept loop (`start`, `serve`, `HotspotConfig`, `SharedApp`, `WEB_TASKS`). |
| `ohs-hello` | A small app to try a runtime with: one page that shows the last note, and a form that posts a new one. |

Your pages, and anything else your firmware does, stay in your own code. `ohs-core` has no page router of its own.

## The `App` trait

An app gives one answer for each request:

```rust
use ohs_core::{Request, Response};

pub trait App {
    fn handle(&mut self, request: &Request) -> Response;
}
```

## Start a hotspot

### On a board

[`examples/hello-hotspot/src/main.rs`](../../examples/hello-hotspot/src/main.rs) is a whole firmware with nothing but a hotspot and the `ohs-hello` page. [`examples/hello-hotspot/`](../../examples/hello-hotspot/) is a project of its own, with its own lock file and build settings. The steps it takes:

1. Put the app in a `static` `SharedApp`, so the web tasks can share it.
2. Make a password from 16 random bytes with `ohs_core::password::generate`. Read the bytes while a `TrngSource` runs ([lines 70-78](../../examples/hello-hotspot/src/main.rs#L70-L78)): before Wi-Fi is up, `Rng` alone does not give true random numbers.
3. Build a `HotspotConfig` with the network's name, `Security::Wpa2(&password)` and a `Country`. The hotspot's address is always 192.168.4.1.
4. Call `ohs_embassy::start` with the spawner, the Wi-Fi peripheral and the config. It opens the network, starts DHCP and the captive DNS, and returns the network stack.
5. Spawn `WEB_TASKS` web tasks. Each one calls `ohs_embassy::serve(stack, &APP)`. An embassy task cannot be generic, so each firmware writes this small task for its own app.

An open network is available too: put `Security::Open` in the config. `Security` has no default, so each firmware makes that choice in its own code.

Build it from the `examples/hello-hotspot/` folder, which picks the esp toolchain (1.97) and the ESP32-S3 target:

```sh
cargo build --release --locked
```

Then flash it with espflash, with `PORT` as the board's serial port:

```sh
espflash flash --chip esp32s3 --port PORT --partition-table ../../firmware/partitions.csv target/xtensa-esp32s3-none-elf/release/hello-hotspot
```

The password is new at each start, and the board prints it to the serial log. Join the `ohs-hello` network with it, then open http://192.168.4.1/.

### On a Mac

[`crates/ohs-std/examples/hello.rs`](../ohs-std/examples/hello.rs) serves the same app with `ohs_std::serve`:

```sh
cargo run -p ohs-std --example hello
```

Then open http://127.0.0.1:8091/ in a browser. The Mac has no hotspot, so there is no network to join and no password.

## Run the checks

Run these from the repo root. They need [just](https://just.systems) and [cargo-nextest](https://nexte.st). `just ci` also runs `just deny` and `just audit`, which need cargo-deny and cargo-audit. A check that needs cargo-deny, cargo-audit, a Rust target or a toolchain this machine lacks prints SKIPPED and goes on.

| Command | What it checks | Needs |
|---|---|---|
| `just ci` | All the checks below, in order | All of the below |
| `just fmt` | The format of the workspace | |
| `just lint` | Clippy, with warnings as errors | |
| `just test` | The host tests; `just test -p ohs-core` runs one crate | cargo-nextest |
| `just sim-build` | The simulator builds | |
| `just no-std` | `ohs-core`, `ohs-hello` and the hub's logic crates build for a bare-metal target | The `thumbv7em-none-eabi` target |
| `just p4-base` | The P4 hub base: lints, host tests and a build without std | The `thumbv7em-none-eabi` target |
| `just firmware` | `ohs-embassy`, the LoRa Hub firmware and `hello-hotspot` build for the ESP32-S3 | The esp toolchain 1.97 (espup) |
| `just fuzz-build` | The fuzz targets build | Nightly Rust |
| `just deny` | The licenses, the sources and the unmaintained or unsound crates in the root and firmware dependencies (cargo-deny) | cargo-deny and the network |
| `just audit` | Every `Cargo.lock` against the RustSec advisory database (cargo-audit) | cargo-audit and the network |
| `just fuzz 60 http_head` | Feeds random bytes to the HTTP head and form parsers for 60 seconds. Not part of `just ci`. | Nightly Rust and cargo-fuzz |

## Release proof

Each release passes the checks that need no board, and runs on a board for each runtime it supports.

| Check | Command | Result | Date |
|---|---|---|---|
| Format | `just fmt` | Pass | 2026-12-19 |
| Lints | `just lint` | Pass | 2026-12-19 |
| Host tests | `just test` | Pass: 296 passed, 0 skipped | 2026-12-19 |
| Simulator build | `just sim-build` | Pass | 2026-12-19 |
| Build without std | `just no-std` | Pass | 2026-12-19 |
| P4 hub base | `just p4-base` | Pass: 199 passed | 2026-12-19 |
| Firmware build | `just firmware` | Pass | 2026-12-19 |
| Fuzz targets build | `just fuzz-build` | Pass | 2026-12-19 |
| Board, esp-hal (Heltec V4) | `hello-hotspot` and the LoRa Hub firmware on the board | Pass, with rustyfarian-esp-hal-network starting the access point: each opened its WPA2 network with no resets or panics, and the radio reported country US after start. On the LoRa Hub firmware, a phone joined, the join page opened by itself, and `/messages` showed the kept messages; two devices then joined and left at once. It kept its password, messages and contacts, and its heap stayed within 1,024 bytes of the earlier build. The ThinkNode M2 is on hold. | 2026-12-20 |
| Board, ESP-IDF | | Not in 0.1 | |

## License

MIT or Apache-2.0, at your choice: [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE).
