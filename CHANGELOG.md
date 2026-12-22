# Changelog

A change goes here when a user or a developer can see it. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

Version numbers and release steps are in the [development guide](docs/development.md#release).

## [Unreleased]

### Added

- `just coverage` shows which lines the tests reach. It needs cargo-llvm-cov.
- The simulator accepts `--port 0`, picks a free port and prints it.
- The simulator accepts `--node HOST` and shows live packets from a stock MeshCore Wi-Fi companion node in place of the fake traffic.
- `just ci` checks that the fuzz target builds. It needs nightly Rust, and skips the check without it.
- A test that runs for 60 seconds fails, and a CI run stops after 30 minutes.
- The core board firmware runs on the ThinkNode M2: with the earlier oxymesh radio driver it listened on the radio, opens an open hotspot named `esp32-hub`, and serves the hub's pages at http://192.168.4.1/.
- `crates/hub-meshcore-rs` reads packets on the board with the `meshcore` crate of [meshcore-rs](https://github.com/bfaloona/meshcore-rs). Its tests hold it to the same results as the hub's own parser.
- A phone can post to the mesh from `/post`. The post goes out on the Public channel as `Hub: name: message`. Each phone may post once every 30 seconds, and the hub ten times in 10 minutes. The simulator prints each post it would send. Not yet tried on a board.
- The core board firmware runs meshcore-rs's companion loop as its mesh side. It transmits only on 902 to 928 MHz: the radio driver refuses any other frequency.
- The core board firmware has its own partition table (`firmware/partitions.csv`) with flash regions for the companion's settings and contacts.
- The core board firmware keeps the messages it shows in flash, so `/messages` still lists them after a restart or a power loss. A message from before the restart shows "heard before the restart" in place of its age. Not yet tried on a board.
- The core board's small screen shows the hub's mode, message count, node count and battery level. The Heltec V4 build reads its battery; the M2 build shows `Batt --`. Seen on the Heltec V4.
- The core board firmware puts a password on the `esp32-hub` hotspot (WPA2, build feature `hotspot-password`). The board makes the password at its first start, keeps it in flash, and shows it on its screen and its serial log. Erasing its flash sector makes a new one.
- The offline hotspot crates, working name `ohs`: `ohs-core` (the request types, the HTTP and form parsers, the captive-portal rules, the DNS answer, the hotspot password and the request exchange, with no hardware), `ohs-std` (the Mac), `ohs-esp-hal` (the ESP32-S3 with esp-hal) and `ohs-hello` (a one-page app). See [`docs/hotspot-crates/README.md`](docs/hotspot-crates/README.md).
- `hello-hotspot`, a board firmware with only a hotspot and the `ohs-hello` page, for trying the crates on any ESP32-S3 board. Seen on the Heltec V4; not yet tried on the M2.
- A fuzz target for the HTTP head and form parsers: `just fuzz 60 http_head`.
- `hello-hotspot` moved to `examples/hello-hotspot/`, as a project of its own. `just build-all-examples` checks and builds it, `just ohs-versions` holds the `ohs` crates to one version, and `just fuzz 60 dns_question` fuzzes the captive DNS answer. Not yet run on a board since the move.
- `just ci` checks the dependencies with cargo-deny (licenses, crate sources, and unmaintained or unsound crates) and cargo-audit (known advisories). Both need the network. Without the tool, a check is skipped on your machine and fails on GitHub Actions.

### Changed

- The hotspot password is on by default (owner, 2026-12-19: "secure WPA2 is the default"). Build with `--no-default-features` for an open hotspot. Seen on the Heltec V4; not yet tried on the M2.
- The simulator serves its pages through `ohs-std` in place of tiny_http, and the firmware runs its hotspot through `ohs-esp-hal`. Seen on the Heltec V4; not yet tried on the M2.
- The firmware builds with esp-hal 1.2.3 and the esp toolchain 1.97.0.0. With the esp toolchain 1.100.0.0, esp-hal 1.2.3 images did not start on the M2. Seen on the Heltec V4: the hub starts, keeps its messages, contacts and hotspot password, and serves its pages. Not yet tried on the M2.
- The core board firmware no longer shows `/debug` or prints event lines by default. Build it with `--features teaching` to turn them on.
- The checks run with `just ci`, and each check is a task of its own (`just test`, `just lint`). `scripts/ci.sh` is gone. The tasks need [just](https://just.systems).
- [cargo-nextest](https://nexte.st) runs the tests and prints one line for each test. The page of a GitHub Actions run shows a test summary.
- Each test checks one behavior, and the table tests use [rstest](https://docs.rs/rstest) cases.
- The architecture, the development guide, the user manual and `SECURITY.md` were corrected against the code and updated with the owner's decisions of 2026-12-12. A roadmap lists the phases, the next steps and the pending decisions.
- Dependabot no longer covers the firmware project. Update its crates by hand, as the development guide says.
- The fuzz target also reads each input as a series of packets into one hub, and fails when a page passes the page size limit.
- The board's radio driver comes from meshcore-rs, with the TCXO set to the M2's 3.3 V. This driver has not run on the M2 yet.
- The hub's parser drops a packet with more than 64 bytes of path or 184 bytes of payload, as MeshCore does. The drop reason reads "the packet is longer than MeshCore allows".
- The hotspot starts through rustyfarian-esp-hal-network, sets the country to `US`, sends at 8.5 dBm and is set to answer pings. `ohs_esp_hal::start` takes no seed, and `HotspotConfig` takes a `country` in place of `address`. Seen on the Heltec V4; the ping replies are not yet tried.
- `ohs-esp-hal` takes its chip from a cargo feature. Turn on `esp32s3`, the one chip so far.
- `screen_with_password` is in `hub-logic` (`hub_logic::hotspot`) and no longer in `ohs-core`, because it writes a line of the LoRa Hub's screen.

### Fixed

- The core board firmware no longer runs out of memory when it hears new nodes. The mesh companion added each one to a contact list the hub never reads, and growing that list needed one block of memory larger than any the board had free.
- Names, message text and log lines from the mesh no longer carry control characters, direction overrides or isolates. The hub shows U+FFFD in their place. Before, a name could show the rest of its line backward on `/debug`, or break out of the markup around it.
- `scripts/release.sh` stops on any argument other than `--check`. Before, a mistyped `--check` made a real release.
- The hub keeps at most 32 bytes of a name and 160 bytes of message text from the radio. Before, a stranger on the mesh could fill more memory than the firmware has.
- The message page has a size limit. When older messages do not fit, the page leaves them out and says so.
- A CI run no longer fails in the esp toolchain step when the runner hits GitHub's API rate limit.
- The simulator serves each request in its own thread. A slow client no longer holds up other pages, and a request that claims a huge body no longer stops the simulator.

## [0.1.0-alpha.1] - 2026-12-12

A dummy release that tests the release steps. The firmware has not run on a board.

### Added

- The logic crate (`hub-logic`): MeshCore packet parsing for public channel messages and adverts, the message store, the pages, the board state model, the small-screen text and the event log.
- The simulator (`hub-sim`): the hub's pages on a Mac, with scripted fake radio traffic.
- Pages: landing, messages (read-only), survival info (placeholders), status, debug, and board (simulator only).
- The core board firmware (`firmware`): compiles for the ESP32-S3. The radio, the hotspot, the OLED and the battery reading are stubs.
- The checks (`scripts/ci.sh`), the GitHub Actions workflow, and Dependabot.
- The release steps and the release script (`scripts/release.sh`).
- A fuzz target for the packet parser (`scripts/fuzz.sh`).
- The MIT license.
- Documents: user manual, architecture, development guide, and the files `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` and `SECURITY.md`.

[Unreleased]: https://github.com/bfaloona/esp32-hub/compare/v0.1.0-alpha.1...HEAD
[0.1.0-alpha.1]: https://github.com/bfaloona/esp32-hub/releases/tag/v0.1.0-alpha.1
