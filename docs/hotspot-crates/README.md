# ohs: offline hotspot crates

These crates let an ESP32 firmware open its own Wi-Fi network and serve its own pages to the phones that join it, with no internet anywhere. Version 0.1 runs on the ESP32-S3 with esp-hal, and on a Mac for a look at the pages without a board. `ohs` is a working name: the crates get a name of their own before any release.

What comes later is in the [vision](VISION.md).

## The crates

| Crate | What it holds |
|---|---|
| [`ohs-core`](../../crates/ohs-core/README.md) | The part with no hardware and no sockets, `no_std` with `alloc`: the request types, the HTTP head and form parsers, the captive-portal rules, the DNS answer, the lease list, the hotspot password and its flash record, and the request exchange over `embedded-io-async`. |
| [`ohs-esp-hal`](../../crates/ohs-esp-hal/README.md) | Runs the hotspot on an ESP32 with esp-hal and embassy-net. The Wi-Fi network and its country setting come from rustyfarian-esp-hal-network. This crate adds DHCP, the captive DNS and the web tasks' accept loop. |
| [`ohs-std`](../../crates/ohs-std/README.md) | Serves an app on the Mac over tokio, through the same request exchange a board runs. |
| [`ohs-hello`](../../crates/ohs-hello/README.md) | A small app to try a runtime with: one page that shows the last note, and a form that posts a new one. |

The four crates and the example firmware carry one version. `just ohs-versions` fails when they differ.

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

[`examples/hello-hotspot`](../../examples/hello-hotspot/README.md) is a whole firmware with nothing but a hotspot and the `ohs-hello` page. Its README has the steps to build and flash it. Its [`main.rs`](../../examples/hello-hotspot/src/main.rs) does these things:

1. Put the app in a `static` `SharedApp`, so the web tasks can share it.
2. Make a password from 16 random bytes with `ohs_core::password::generate`. Read the bytes while a `TrngSource` runs ([lines 70-78](../../examples/hello-hotspot/src/main.rs#L70-L78)): before Wi-Fi is up, `Rng` alone does not give true random numbers.
3. Build a `HotspotConfig` with the network's name, `Security::Wpa2(&password)` and a `Country`. The hotspot's address is always 192.168.4.1.
4. Call `ohs_esp_hal::start` with the spawner, the Wi-Fi peripheral and the config. It opens the network, starts DHCP and the captive DNS (it answers every name with the hotspot's address), and returns the network stack.
5. Spawn `WEB_TASKS` web tasks. Each one calls `ohs_esp_hal::serve(stack, &APP)`. An embassy task cannot be generic, so each firmware writes this small task for its own app.

An open network is available too: put `Security::Open` in the config. `Security` has no default.

Turn on the chip feature of `ohs-esp-hal` in your firmware's manifest:

```toml
ohs-esp-hal = { path = "../../crates/ohs-esp-hal", features = ["esp32s3"] }
```

### On a Mac

[`crates/ohs-std/examples/hello.rs`](../../crates/ohs-std/examples/hello.rs) serves the same app. Run it from the repo root:

```sh
cargo run -p ohs-std --example hello
```

Then open http://127.0.0.1:8091/ in a browser. The Mac has no hotspot, so there is no network to join and no password.

## Support

The words follow Rust's [target tier policy](https://doc.rust-lang.org/rustc/target-tier-policy.html).

| Target | Crates | Support |
|---|---|---|
| Linux on x86-64 | `ohs-core`, `ohs-std`, `ohs-hello` | Guaranteed to work: the host tests run on each push |
| ESP32-S3 with esp-hal | `ohs-esp-hal`, `hello-hotspot` | Guaranteed to build: CI links the example on each push |
| macOS | `ohs-core`, `ohs-std`, `ohs-hello` | The same tests, run by hand before a commit |
| Other ESP32 chips, ESP-IDF | | Not supported yet |

### Board record

| Board | Runtime | Date | Commit | Result |
|---|---|---|---|---|
| Heltec V4 (ESP32-S3) | esp-hal | 2026-12-20 | `b219402` | Pass, for `hello-hotspot` and the LoRa Hub firmware. Each opened its WPA2 network with no resets or panics, and the radio reported country US after start. On the LoRa Hub firmware, a phone joined, the join page opened by itself, and `/messages` showed the kept messages; two devices then joined and left at once. It kept its password, messages and contacts, and its heap stayed within 1,024 bytes of the earlier build. |
| Heltec V4 (ESP32-S3) | esp-hal | 2026-12-21 | `374a676` | Pass, for `hello-hotspot` from `examples/` and the LoRa Hub firmware, with the same checks except two devices at once, which was not run. The LoRa Hub firmware's heap was within 1,708 bytes of the image it replaced. A note posted on the `hello-hotspot` page showed there. |

The run on the ThinkNode M2 is on hold.

## Run the checks

`just ci` at the repo root runs every check except the fuzz runs. The [development guide](../development.md#the-checks) lists them and what each one needs. These cover the ohs crates:

| Command | What it checks |
|---|---|
| `just test -p ohs-core -p ohs-std -p ohs-hello` | The host tests |
| `just no-std` | `ohs-core`, `ohs-hello` and the hub's logic crates build for a bare-metal target |
| `just build-all-examples` | The format, the lints and the build of `ohs-esp-hal` and `hello-hotspot` for the ESP32-S3 |
| `just ohs-versions` | One version for the family, and the same dependency versions in the example as in the LoRa Hub firmware |
| `just fuzz 60 http_head` | Random bytes into the HTTP head and form parsers for 60 seconds. Run by hand. |
| `just fuzz 60 dns_question` | Random bytes into the captive DNS answer for 60 seconds. Run by hand. |

## Release proof

Each release passes the checks that need no board, and runs on a board for each runtime it supports.

| Check | Command | Result | Date |
|---|---|---|---|
| Format | `just fmt` | Pass | 2026-12-21 |
| Lints | `just lint` | Pass | 2026-12-21 |
| One version for the family | `just ohs-versions` | Pass | 2026-12-21 |
| Host tests | `just test` | Pass: 296 passed, 0 skipped | 2026-12-21 |
| Simulator build | `just sim-build` | Pass | 2026-12-21 |
| Build without std | `just no-std` | Pass | 2026-12-21 |
| P4 hub base | `just p4-base` | Pass: 199 passed | 2026-12-21 |
| Example build | `just build-all-examples` | Pass | 2026-12-21 |
| Firmware build | `just firmware` | Pass | 2026-12-21 |
| Fuzz targets build | `just fuzz-build` | Pass | 2026-12-21 |
| Dependencies | `just deny` | Pass | 2026-12-21 |
| Advisories | `just audit` | Pass | 2026-12-21 |
| Board, esp-hal | See the board record above | Pass | 2026-12-21 |
| Board, ESP-IDF | | Not in 0.1 | |

## License

MIT or Apache-2.0, at your choice. Each crate's folder and the example's folder hold both license files.
