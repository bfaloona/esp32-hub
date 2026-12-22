# Development guide

This guide covers four Cargo projects (the repo root, `firmware/`, `examples/hello-hotspot/` and `fuzz/`): setup, the checks, CI and the release. Its sections on the simulator and on changing the code are for the LoRa Hub (`lora-hub`). The P4 hub firmware has its own guide: [`p4-hub/README.md`](../p4-hub/README.md). So do the offline hotspot crates (the `ohs` crates): [`docs/hotspot-crates/README.md`](hotspot-crates/README.md).

For the parts of the hub and how they connect, see [`docs/lora-hub/two-board-hub/two-board-hub-architecture.md`](lora-hub/two-board-hub/two-board-hub-architecture.md).

These markers show where this guide is not complete:

- `TBD (Brandon to fill)`: a decision or a fact that has no source yet.
- `Needs the core board (POC-1b)`: a fact that only the hardware can give.

## Setup

The project is developed on a Mac. GitHub Actions runs the checks on Linux.

1. Install Rust with [rustup](https://rustup.rs).
2. Run `rustup toolchain install` at the repo root. The `rust-toolchain.toml` file names the Rust version, the `rustfmt` and `clippy` components, and the `thumbv7em-none-eabi` target.
3. For the firmware build, install [espup](https://github.com/esp-rs/espup). Then run `espup install --targets esp32s3 --toolchain-version 1.97.0.0 --name esp-1.97 --export-file ~/export-esp-1.97.sh`, the version CI uses. This installs the `esp-1.97` toolchain that `rust-toolchain.toml` names in `firmware/` and in `examples/hello-hotspot/`. Firmware built with version 1.100.0.0 did not start on the ThinkNode M2.
4. For the fuzz targets, run `rustup toolchain install nightly`. Then run `cargo install cargo-fuzz`.
5. Install [just](https://just.systems) (the command runner for the tasks of this repo), [cargo-nextest](https://nexte.st) (the test runner), and the dependency checkers [cargo-deny](https://embarkstudios.github.io/cargo-deny/) and [cargo-audit](https://github.com/rustsec/rustsec/tree/main/cargo-audit). One command installs all four: `brew install just cargo-nextest cargo-deny cargo-audit`.
6. For the coverage report, run `brew install cargo-llvm-cov`.

Steps 3, 4 and 6 are optional. Without step 3, `just ci` skips the firmware and example builds on your machine, and without step 4 it skips the fuzz build. Without cargo-deny or cargo-audit from step 5, `just ci` skips `deny` or `audit`.

The tasks add `~/.cargo/bin` to `PATH` and read `~/export-esp-1.97.sh` themselves. To run `cargo` by hand in `firmware/` or `examples/hello-hotspot/`, run `. ~/export-esp-1.97.sh` first. The firmware turns the teaching output (event lines and `/debug`) on only with `--features teaching`, for example `cargo run --release --features teaching`.

## The four Cargo projects

| Folder | Toolchain | What it is |
|---|---|---|
| Repo root | Stable Rust, the version in `rust-toolchain.toml` | A workspace with the crates that need no board: the LoRa Hub's logic and simulator (`crates/hub-*`) and the hotspot crates `ohs-core`, `ohs-std` and `ohs-hello`. |
| `firmware/` | `esp` (Espressif's Rust fork) | The LoRa Hub firmware for the ESP32-S3. Hardware code only. |
| `examples/hello-hotspot/` | `esp` | The example firmware of the hotspot crates. Its workspace also holds `crates/ohs-esp-hal`. |
| `fuzz/` | Nightly Rust | The fuzz targets for the packet parser, the HTTP head and form parsers and the captive DNS answer. |

The firmware, the example and the fuzz project are not members of the root workspace. They need other toolchains, and each folder has a `rust-toolchain.toml` file that selects one. So `cargo test` and `cargo clippy` at the repo root need only stable Rust.

Each project has its own `Cargo.lock`. All four are in git.

## Tasks

The `justfile` at the repo root holds the tasks. Run `just` to list them.

| Task | What it does |
|---|---|
| `just sim` | Runs the simulator (`scripts/sim.sh`). Open http://localhost:8080/ in a browser. |
| `just ci` | Runs all checks. A successful run ends with "All checks passed." |
| `just fmt`, `just lint`, `just ohs-versions`, `just test`, `just sim-build`, `just no-std`, `just p4-base`, `just build-all-examples`, `just firmware`, `just fuzz-build`, `just deny`, `just audit` | Runs one check. See [The checks](#the-checks). |
| `just test-summary` | Prints a Markdown summary of the last test run. |
| `just coverage` | Runs the tests and shows which lines they reach. See [Tests](#tests). |
| `just fuzz` | Fuzzes the packet parser for 60 seconds (`scripts/fuzz.sh`). |
| `just release` | Tags the commit on `main` and creates the GitHub release (`scripts/release.sh`). See [Release](#release). |

`just sim` and `just release` pass their arguments to the script, for example `just sim --port 8090`. `just fuzz` takes the number of seconds and the target, for example `just fuzz 600` or `just fuzz 60 dns_question`. The three scripts also run without `just`.

### The simulator

The simulator is the hub's real page logic behind a web server on the Mac, with fake radio traffic. The terminal prints one line for each event. The simulator listens on this Mac only (127.0.0.1), so a phone on the same network cannot reach it.

| Option | Effect |
|---|---|
| `--port 8090` | Listens on another port. The `HUB_PORT` environment variable does the same; the option wins. |
| `--port 0` | Picks a free port and prints it. |
| `--quiet` | Turns the teaching output off: no event lines, and `/debug` says that it is off. |
| `--node HOST` | Takes live packets from a stock MeshCore Wi-Fi companion node at that address, in place of the fake traffic. `HOST:PORT` gives another port than 5000. See [Live packets from a stock node](#live-packets-from-a-stock-node). |
| `--help` | Prints the options. |

#### Live packets from a stock node

The stock MeshCore node pushes each packet that its radio hears to its client. With `--node`, the simulator is that client: it connects over TCP with the [`meshcore-rs`](https://crates.io/crates/meshcore-rs) client crate and gives each packet to `Hub::on_packet`. The pages then show real mesh traffic.

- The node serves one client. A phone app that is connected to the node loses it while the simulator runs.
- The client crate decodes the packet header into fields and does not give the raw bytes. `node::rebuild` in `crates/hub-sim/src/node.rs` puts the packet back together.
- The pages then hold real names and messages. Keep screenshots and captures of them out of git.

These pages are for developers:

- `/debug` explains what the hub is doing: state, recent events, the small-screen text, radio settings, a glossary.
- `/board` switches parts of the board on and off, and shows the estimated current and battery run time. This page is in the simulator only.

### The checks

`just ci` runs these checks in order and stops at the first failure. Each check is also a task of its own:

1. `just fmt`: the format check (`cargo fmt`).
2. `just lint`: the lints (`cargo clippy`, warnings are errors).
3. `just ohs-versions`: one version for the `ohs` crates and the example, and the firmware's version for each crate that the example shares with it.
4. `just test`: the tests (`cargo nextest run`). Arguments go to `cargo nextest`, for example `just test -p hub-logic`.
5. `just sim-build`: the simulator build.
6. `just no-std`: a build of the `no_std` crates for `thumbv7em-none-eabi`. The tests link `std`, so only a bare-metal target can show that a crate is `no_std`.
7. `just p4-base`: the lints, the tests and a build without std of the P4 hub's base.
8. `just build-all-examples`: the format check, the lints and the build of `examples/hello-hotspot` and `crates/ohs-esp-hal`. No other check covers `ohs-esp-hal`'s format and lints.
9. `just firmware`: the firmware format check, lints and build.
10. `just fuzz-build`: a build check of the fuzz targets with nightly Rust. It fails when a change to `hub-logic` or `ohs-core`, or a Dependabot update of the fuzz project, breaks a target.
11. `just deny`: the license, source and unmaintained-crate check (cargo-deny). See [Dependency checks](#dependency-checks).
12. `just audit`: the check of every `Cargo.lock` against the RustSec advisory database (cargo-audit). See [Dependency checks](#dependency-checks).

A task prints "SKIPPED" for a check that cannot run on your machine, for example the firmware build without the `esp` toolchain. On GitHub Actions a skipped check fails the run.

### The fuzz targets

Two targets cover what a phone on the hotspot can send: `http_head` (the HTTP head and form parsers) and `dns_question` (the captive DNS answer). The third, `packet`, is the default.

The packet parser reads bytes from anyone in radio range. The fuzz target in `fuzz/fuzz_targets/packet.rs` feeds it random bytes and stops on a crash, a panic or a hang. `scripts/fuzz.sh 600` runs it for ten minutes.

The fuzz target uses each input in these ways:

- As a whole packet.
- As the inside of a public channel message with a valid check code.
- As a series of packets into one `Hub`: a length byte, then that many bytes, again and again. Each packet also goes in as the inside of a message.

At the end, the message, status and debug pages must each fit in `MAX_PAGE_BYTES` (`crates/hub-logic/src/pages.rs`). An input can be up to 8,192 bytes, so one input can fill the store.

`fuzz/seeds/packet/` holds the valid packets it starts from. The seed `full-store` is a series that fills the message store and the node list. cargo-fuzz saves the inputs it learns from in `fuzz/corpus/`, which is not in git. When the fuzzer finds a crash, cargo-fuzz likely saves the input in `fuzz/artifacts/packet/` (its default; not in git). To repeat it, run `cargo fuzz run packet` with that file in `fuzz/`.

The fuzz targets run by hand only. `just ci` only checks that they build.

## Tests

Each place that needs tests has one example test or more. Add your test beside the example.

`just test` runs the tests with cargo-nextest. It prints one line for each test and a summary at the end. After a failure it runs the remaining tests. The summary lists every failed test. Settings for cargo-nextest are in `.config/nextest.toml`. cargo-nextest does not run doc tests, and the workspace has none.

`just coverage` runs the tests with cargo-llvm-cov and prints a table: for each file, the share of lines that the tests reach. `just coverage --html` writes a page for each file to `target/llvm-cov/html/`, with the lines that no test reaches marked. Coverage runs by hand only, not in `just ci`. The figure for `crates/hub-sim/src/main.rs` is low: the end-to-end tests stop the simulator before it can save its counts.

Rules for a test:

- A test checks one behavior, and its name says the behavior. A failed run then lists each broken behavior.
- For one check with many inputs, write an [rstest](https://docs.rs/rstest) test with one `#[case]` line for each input. Name the case (`#[case::one_minute(60, "1 min")]`). Each case shows as a test of its own. `duration_picks_the_unit_that_fits` in `crates/hub-logic/src/pages.rs` is an example.
- Put shared setup in a function in the test module, for example `overfull_store` in `crates/hub-logic/src/store.rs`.

| Place | What its tests cover |
|---|---|
| `crates/hub-logic/src/meshcore.rs` | Packet parsing against real MeshCore bytes, damaged packets, packets for other channels |
| `crates/hub-logic/src/store.rs` | The message limit, copies of a message, the node count |
| `crates/hub-logic/src/board.rs` | The current total and the part switches |
| `crates/hub-logic/src/events.rs` | The event log |
| `crates/hub-logic/src/pages.rs` | The text helpers (`escape`, `ago`, `duration`, `milliamps`, `run_time`), markup from the mesh shown as text, the page size limit |
| `crates/hub-logic/src/lib.rs` | The small-screen text |
| `crates/hub-logic/tests/router.rs` | Every page: status code and heading. The `/board` form. Log lines with text from the network. |
| `crates/hub-sim/src/main.rs` | The command line options |
| `crates/hub-sim/src/traffic.rs` | The timing of the fake packets |
| `crates/hub-sim/src/node.rs` | A packet from the client crate's fields comes back byte for byte; the `--node` address |
| `crates/hub-sim/tests/end_to_end.rs` | Starts the simulator binary and requests the landing page, also after a request with a huge body and beside a slow client |

The firmware has no tests. Its logic is in `hub-logic`, where the tests run on the Mac.

Rules for test data:

- Use invented names for senders and nodes.
- A real packet from the mesh can carry a call sign or a public key of its owner. Do not add one unless its source published it as an example. `research/lora-hub/RT-4-meshcore-rust-reuse.md` records the packets in use and their sources.

## Continuous integration

`.github/workflows/ci.yml` runs `just ci` on each push to any branch. You can also start a run by hand from the Actions tab. The workflow installs the stable, nightly and `esp` toolchains, `just`, cargo-nextest, cargo-deny and cargo-audit, and skips no check. A test that runs for 60 seconds fails (`.config/nextest.toml`), and the run stops after 30 minutes. A new push to a branch cancels the older run on that branch that is still going.

The page of a run shows a test summary: the counts for each test program, and each failed test with its output. Each test run writes `target/nextest/default/junit.xml`. `just test-summary` prints the summary from that file (`scripts/test-summary.py`), and the workflow adds it to the page of the run. When a check fails before the tests run, the summary says that there is no test report.

A pull request from a fork does not start a run.

Dependabot (`.github/dependabot.yml`) opens one grouped pull request each month for the workspace, for the fuzz project and for the GitHub Actions versions.

Dependabot does not cover the firmware and example projects, because it has no esp toolchain. Update their crates by hand. The example takes the firmware's versions: copy the lock file, and `cargo metadata` drops the crates that the example does not use.

```sh
cargo update --manifest-path firmware/Cargo.toml
cp firmware/Cargo.lock examples/hello-hotspot/Cargo.lock
cargo metadata --manifest-path examples/hello-hotspot/Cargo.toml --format-version 1 > /dev/null
just ci
```

An update of the firmware alone fails at `just ohs-versions`.

### Dependency checks

`just ci` runs two supply-chain checks. Install both with `brew install cargo-deny cargo-audit`. Without them, a check prints SKIPPED, and on GitHub Actions a skipped check fails the run.

- `just deny` runs cargo-deny on the root, firmware and example workspaces. `deny.toml` sets the rules. It names the allowed licenses and the allowed crate sources (crates.io and the meshcore-rs repository). It fails on an unmaintained or unsound crate and on a vulnerability advisory in the dependency tree. The `ignore` list in `deny.toml` names the advisories it skips.
- `just audit` runs cargo-audit on all seven lock files (root, `firmware`, `examples/hello-hotspot`, `fuzz`, `p4-hub/base`, `p4-hub/firmware`, `p4-hub/sim`). It fails on a known advisory, an unmaintained or unsound crate, and a yanked crate.

Both checks need the network, for the RustSec advisory database. Offline, `just ci` fails at `deny`.

A new advisory, or a yank in a dependency, can fail `just ci` with no change to the code. Update the crate if a fixed version exists within the pins. If none exists, add the advisory ID to the `ignore` list in `deny.toml`. Record the dependency chain that reaches it and a point to review it again. `just audit` reads its ignored IDs from the same list.

This repo follows these rules of the rustyfarian-ci conventions:

- Every workflow sets `permissions: contents: read` and a canceling `concurrency` group.
- Every job sets `timeout-minutes`.
- No `curl | sh` installs. `taiki-e/install-action` installs the tools.
- An advisory is ignored only with its chain and a review point.

It does not follow these rules:

- The reusable `host-checks.yml` workflows and the moving `@v1` tag. Actions here stay pinned by commit hash.
- The four-workflow split and the weekly audit schedule. Each costs Actions minutes, so one `just ci` run per push stays.
- Weekly Dependabot. Dependabot stays monthly.

## How to change the code

Put a decision in `hub-logic`, not in `hub-sim` or `firmware`. Those two programs only move bytes and time. `hub-logic` must stay `no_std`: use `alloc` (`String`, `Vec`), not `std`.

### Add a page

1. Write a function in `crates/hub-logic/src/pages.rs` that returns the page content. Pass fixed content through `layout`. For a page that reloads itself or shows text from the mesh, call `open_page` with `reload` set and a capacity, write the content, then call `close_page`.
2. Add a match arm for the path in `route`.
3. Add the page to the `nav` list in `open_page` if it needs a link at the top of each page.
4. Pass all text that comes from the mesh or from a request through `escape`, or write it onto the page with `escape_into`.
5. For a page that shows text from the mesh, add its path to `MESH_TEXT_PAGES` in `pages.rs`. The tests and the fuzz target then check that it fits in `MAX_PAGE_BYTES`.
6. Add a row for the page to `every_page_answers_with_its_heading` in `crates/hub-logic/tests/router.rs`.
7. Add a row for the page to the page table in `docs/lora-hub/two-board-hub/two-board-hub-architecture.md`.

Pages are plain HTML with one stylesheet (`crates/hub-logic/src/style.css`) and no JavaScript.

### Add a survival info page

1. Add a text file to `crates/hub-logic/content/`. Line 1 is the title. Line 2 is a one-line summary for the index. Paragraphs follow, with a blank line between them.
2. Add the name and the file to `INFO_PAGES` in `crates/hub-logic/src/pages.rs`. Set the new array length.
3. Add a row for `/info/{name}` to the router test.

### Add a packet type

1. Read the format in the MeshCore documents that `crates/hub-logic/src/meshcore.rs` names at its top. Record the source in `research/lora-hub/RT-4-meshcore-rust-reuse.md`.
2. Add a constant for the payload type and a variant to `Payload`.
3. Write a parse function for the payload. Return a `ParseError` for bytes that do not fit. Do not panic or index past the end. Cap each text field with `capped` and `MAX_NAME_BYTES` or `MAX_TEXT_BYTES`, so a stranger cannot fill the heap.
4. Add a match arm in `parse`.
5. Handle the new variant in `Hub::read_packet` in `crates/hub-logic/src/lib.rs`: log a `radio` line, and store what the pages need.
6. Add a test with real bytes, and a test with damaged bytes.
7. Add a valid packet to `fuzz/seeds/packet/`. Then run `scripts/fuzz.sh`.

### Add a board part or change a current figure

The parts, their estimated currents and the source of each figure are in `crates/hub-logic/src/board.rs`. Each figure must have a source. A part with no sourced figure is `None`: the page shows "unknown" and the total leaves it out.

### Work on the firmware

`firmware/src/radio.rs` listens on the SX1262 (receive only). `crates/ohs-esp-hal` runs the hotspot (Wi-Fi, DHCP, the captive DNS) and the web server, and `firmware/src/web.rs` holds the web task that serves the firmware's pages through it. `firmware/src/bin/main.rs` has two stubs: `draw_screen` and `battery_percent`. Each stub has a comment that says what it needs. Build with `--features teaching` to see the event lines, such as `[store ] kept message from`, on the serial port.

| Topic | State |
|---|---|
| Pin numbers for the radio, the OLED, the battery sense, the button and the LED | The radio pins work on the M2 (`firmware/src/bin/main.rs`). The rest need the core board. Desk research with a confidence level for each pin: [`research/lora-hub/POC-1b-m2-pins-and-radio-preset.md`](../research/lora-hub/POC-1b-m2-pins-and-radio-preset.md). |
| How to flash and how to read the serial port | Needs the core board (POC-1b). The runner in `firmware/.cargo/config.toml` is `espflash flash --monitor --chip esp32s3`, so `cargo run` in `firmware/` flashes the board and opens the serial port. Used on the M2: `espflash flash` and `espflash monitor` with `--port`. |
| Heap use of the pages on the board | About 90 KB of heap free with the hotspot up, and about 89 KB while a phone loads pages (serial log, 2026-12-14). |
| Measured current for each part | Needs the core board (POC-1b) |

## Release

### Version numbers

The hub uses [Semantic Versioning](https://semver.org/) with pre-release versions. The tag for a version is `v` and the version, for example `v0.1.0-alpha.1`.

| Version | Meaning |
|---|---|
| `0.1.0-alpha.N` | An early build. `0.1.0-alpha.1` is a dummy release that tests these steps. |
| `0.1.0-beta.N` | A build that another person can try. `0.1.0-beta.1` is the first build that installs and runs on the core board. |
| `0.1.0-rc.N` | A release candidate. Use it only if a release needs one. |
| `0.1.0` | The first release. |

A version with a hyphen is a pre-release. `scripts/release.sh` marks it as a pre-release on GitHub.

The version is in two files: the root `Cargo.toml` (`[workspace.package]`) and `firmware/Cargo.toml`. The two must agree. The fuzz project is not released and stays at `0.0.0`. The `ohs` crates and their example carry a version of their own, which `just ohs-versions` checks.

### Release steps

The script needs the GitHub CLI (`gh`), signed in to an account that can push tags.

1. Set the version in the root `Cargo.toml` and in `firmware/Cargo.toml`.
2. Update the five lock files. Each command changes only the hub's own entries. The last two are for the P4 hub crates, which use `hub-link` at the workspace's version:

   ```sh
   cargo update --workspace --offline
   cargo update --manifest-path firmware/Cargo.toml -p hub-firmware -p hub-logic --offline
   cargo +nightly update --manifest-path fuzz/Cargo.toml -p hub-logic --offline
   cargo update --manifest-path p4-hub/base/Cargo.toml -p hub-link --offline
   cargo update --manifest-path p4-hub/firmware/Cargo.toml -p hub-link --offline
   ```

3. In `CHANGELOG.md`, rename "Unreleased" to the version and the date, for example `## [0.1.0-beta.1] - 2027-01-15`. Add an empty `## [Unreleased]` section above it. Change the `[Unreleased]` link at the end of the file, and add a link for the version.
4. Run `just ci`. It must end with "All checks passed."
5. Commit with the subject `chore: release` and the version.
6. Merge the commit to `main`. Push `main`.
7. Wait until the CI run for that commit on `main` passes.
8. Run `scripts/release.sh --check`. It stops in these cases:

   - The two `Cargo.toml` files do not have the same version.
   - The tree has changes.
   - HEAD is not the commit on `origin/main`.
   - The tag exists.
   - The changelog has no section for the version.
   - The CI run did not pass.
9. Run `scripts/release.sh`. It makes an annotated tag, pushes the tag, and creates the GitHub release with the changelog section as its notes.

The push of the tag starts one more CI run.

### Not built

| Topic | State |
|---|---|
| Firmware binary as a release file | Needs the core board (POC-1b) |
| A GitHub Actions workflow that makes the release from a tag | TBD (Brandon to fill) |
| Signed tags | TBD (Brandon to fill) |

## Conventions

- Commit messages use the conventional commit format: `feat:`, `fix:`, `docs:`, `test:`, `ci:`, `chore:`.
- A code comment says why, not what.
- For the two-board hub, use the terms in [`research/topics.md`](../research/topics.md): core board, display board, core mode, expanded mode, standby.
- Example data uses invented names.

| Topic | State |
|---|---|
| Branch and merge rules | Branch names: see [projects.md](projects.md), "Priorities and where work goes". Merge rules: TBD (Brandon to fill) |
| Supported development platforms other than macOS | TBD (Brandon to fill) |
