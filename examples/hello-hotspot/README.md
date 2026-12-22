# hello-hotspot

A whole firmware for an ESP32-S3 board that opens a Wi-Fi hotspot and serves one page. Join it with a phone, and the page shows the last note someone left and a form to leave a new one. It is the example of the [ohs crates](../../docs/hotspot-crates/README.md).

This folder is a project of its own, with its own lock file, build settings and toolchain. `ohs-esp-hal` is a member of its workspace. To start your own firmware from it, change the app and the network name in [`src/main.rs`](src/main.rs).

## Build and flash

You need the esp toolchain 1.97 (see Setup in the [development guide](../../docs/development.md#setup)) and [espflash](https://github.com/esp-rs/espflash). Run these from this folder, with `PORT` as the board's serial port:

```sh
. ~/export-esp-1.97.sh
cargo build --release --locked
espflash flash --chip esp32s3 --port PORT target/xtensa-esp32s3-none-elf/release/hello-hotspot
```

The firmware prints a new password to the serial log at each start. Join the `ohs-hello` network with it, then open http://192.168.4.1/ if the page does not open by itself.

- The firmware stores nothing in flash and has no partition table of its own, so `espflash flash` and `cargo run` write espflash's default table over the one on the board. On a board that runs the LoRa Hub, add `--partition-table ../../firmware/partitions.csv` to keep its saved messages and password within reach.
- `cargo run` opens `espflash monitor` after the flash, and that hangs on the Heltec V4. Flash with the command above, and read the log this way:

  ```sh
  espflash reset --chip esp32s3 --port PORT --non-interactive
  stty -f PORT 115200 raw -echo
  cat PORT
  ```

  `stty -f` is the Mac's form. On Linux it is `stty -F`.

## License

MIT or Apache-2.0, at your choice: [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE).
