# ohs-esp-hal

Runs an [ohs](../../docs/hotspot-crates/README.md) hotspot on an ESP32 with esp-hal and embassy-net: the Wi-Fi network, addresses for phones (DHCP), the captive DNS, and an app's pages on port 80.

Your firmware picks the chip with a cargo feature:

| Feature | Chip |
|---|---|
| `esp32s3` | ESP32-S3 |

No chip feature is on by default. A build without one stops with an error that names the chip features, from this crate or from esp-radio.

[`examples/hello-hotspot`](../../examples/hello-hotspot/README.md) is a whole firmware that uses this crate. The crate builds in that example's workspace, with its lock file and toolchain.

Do not turn on embassy-net's `dns` feature anywhere in your firmware: it takes one more socket than the network stack has room for, and the board panics at start.

## License

MIT or Apache-2.0, at your choice: [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE).
