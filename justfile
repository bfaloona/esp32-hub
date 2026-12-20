# The tasks of this repo. Run `just` to list them, and `just ci` before a commit.
# Install: brew install just cargo-nextest

# rustup installs cargo here; a new terminal may not have it on PATH.
export PATH := env('HOME') + "/.cargo/bin:" + env('PATH')

# List the tasks
_default:
    @{{ just_executable() }} --list --unsorted

# Run all checks, as GitHub Actions does
ci: fmt lint test sim-build no-std p4-base firmware fuzz-build
    @printf '\nAll checks passed.\n'

# Check the format of the workspace
fmt:
    @printf '\n== %s\n' "Format check"
    @cargo fmt --all --check

# Run the lints (warnings are errors)
lint:
    @printf '\n== %s\n' "Lints (warnings are errors)"
    @cargo clippy --workspace --all-targets --locked -- -D warnings

# Run the tests; arguments go to cargo nextest, for example: just test -p hub-logic
test *args:
    @printf '\n== %s\n' "Host tests"
    @cargo nextest run --locked {{ args }}

# Print a Markdown summary of the last test run
test-summary:
    @scripts/test-summary.py target/nextest/default/junit.xml

# Show which lines the tests reach; needs cargo-llvm-cov; --html writes a report to open
coverage *args:
    @cargo llvm-cov nextest --locked {{ args }}

# Build the simulator
sim-build:
    @printf '\n== %s\n' "Simulator build"
    @cargo build -p hub-sim --locked --quiet

# A check that cannot run on this machine prints SKIPPED. GitHub Actions sets
# CI_NO_SKIP, where a skip is a failure.

# Build the no_std crates for a bare-metal target
no-std:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "Logic and adapter crates build without std"
    # Host tests cannot prove no_std: the test build links std. A bare-metal target can.
    if rustup target list --installed | grep -q '^thumbv7em-none-eabi$'; then
        cargo check -p hub-link -p hub-logic -p hub-meshcore-rs -p ohs-core -p ohs-hello --target thumbv7em-none-eabi --quiet
    else
        echo "SKIPPED: run 'rustup toolchain install' to add the thumbv7em-none-eabi target."
        [ -z "${CI_NO_SKIP:-}" ] || exit 1
    fi

# Lint and test the base of the P4 hub firmware on the host
p4-base:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "P4 hub base: lints, host tests, build without std"
    # The base is its own project (p4-hub/README.md). The power-test feature
    # turns on the link too, so one run covers all the base logic.
    manifest=p4-hub/base/Cargo.toml
    cargo clippy --manifest-path $manifest --features power-test,fault-test,radio-test,frame-test,settings-test --all-targets --locked --quiet -- -D warnings
    cargo test --manifest-path $manifest --features power-test,fault-test,radio-test,frame-test,settings-test --locked --quiet
    if rustup target list --installed | grep -q '^thumbv7em-none-eabi$'; then
        cargo check --manifest-path $manifest --features power-test,fault-test,radio-test,frame-test,settings-test --target thumbv7em-none-eabi --locked --quiet
    else
        echo "SKIPPED: run 'rustup toolchain install' to add the thumbv7em-none-eabi target."
        [ -z "${CI_NO_SKIP:-}" ] || exit 1
    fi

# Format-check, lint and build the firmware for the ESP32-S3 (ThinkNode M2 and Heltec V4)
firmware:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "Firmware build for the ESP32-S3"
    # espup writes a file that puts the Xtensa compiler on PATH. The xtensa-toolchain action names
    # that file in ESPUP_EXPORT_FILE. A local install of version 1.97.0.0 under the name esp-1.97
    # (see firmware/rust-toolchain.toml) writes ~/export-esp-1.97.sh.
    esp_exports="${ESPUP_EXPORT_FILE:-$HOME/export-esp-1.97.sh}"
    if rustup toolchain list | grep -q '^esp' && [ -f "$esp_exports" ]; then
        . "$esp_exports"
        # The firmware is its own project: its folder picks the esp toolchain and the Xtensa target.
        cd firmware
        cargo fmt --check
        # ohs-embassy is a member of the firmware's workspace; `cargo fmt` here checks only the firmware.
        cargo fmt --check --manifest-path ../crates/ohs-embassy/Cargo.toml
        # The default features include hotspot-password (LF-9): a WPA2 password kept in flash.
        cargo clippy --quiet -- -D warnings
        cargo build --locked --quiet
        cargo clippy --quiet --features teaching -- -D warnings
        # The Heltec V4 build (board-heltec-v4) swaps the pins, the TCXO voltage and the front end.
        cargo clippy --quiet --features teaching,board-heltec-v4 -- -D warnings
        cargo build --locked --quiet --features board-heltec-v4
        cargo clippy --quiet --features teaching,board-heltec-v4,hotspot-password -- -D warnings
        # The open build: no hotspot password.
        cargo clippy --quiet --no-default-features --features teaching -- -D warnings
        # embassy-net's `dns` feature adds a permanent socket at start; the socket set has no room for it
        # and the board panics ("adding a socket to a full SocketSet"). The build passes, so check the tree.
        # A variable, not a pipe: this shell has no pipefail, and a pipe would hide a failed `cargo tree`.
        tree=$(cargo tree --locked -e features -i embassy-net --target xtensa-esp32s3-none-elf)
        case "$tree" in
            *'embassy-net v'*) ;;
            *) echo "FAILED: cargo tree did not list embassy-net; the dns check cannot run." >&2; exit 1 ;;
        esac
        case "$tree" in
            *'embassy-net feature "dns"'*)
                echo "FAILED: embassy-net's dns feature is on. It adds a socket that panics the board at start. Find the dependency that turns it on, in firmware/: cargo tree -e features -i embassy-net --target xtensa-esp32s3-none-elf" >&2
                exit 1 ;;
        esac
    else
        echo "SKIPPED: the esp toolchain is not installed (espup install --targets esp32s3)."
        [ -z "${CI_NO_SKIP:-}" ] || exit 1
    fi

# Build the fuzz targets, so a hub-logic or ohs-core change or a Dependabot update cannot break them unseen
fuzz-build:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "Fuzz targets build"
    if rustup toolchain list | grep -q '^nightly'; then
        # The fuzz project is its own project: its folder picks nightly Rust.
        cd fuzz
        cargo check --locked --quiet
    else
        echo "SKIPPED: nightly Rust is not installed (rustup toolchain install nightly)."
        [ -z "${CI_NO_SKIP:-}" ] || exit 1
    fi

# Run the simulator; arguments go to the script, for example: just sim --port 8090
sim *args:
    @scripts/sim.sh {{ args }}

# Fuzz a target for a number of seconds: packet (default) or http_head
fuzz seconds="60" target="packet":
    @scripts/fuzz.sh {{ seconds }} {{ target }}

# Tag the commit on main and create the GitHub release; --check does the checks only
release *args:
    @scripts/release.sh {{ args }}

# The rustyfarian-bench commit is tag v0.9.0, the pin of rustyfarian-network v0.10.0.
bench_tool := "uvx --from git+https://github.com/datenkollektiv/rustyfarian-bench@5173217539ca7ecdf04533473aa98a97d54c6959 rustyfarian-bench --repo ."

# Hardware checks with rustyfarian-bench (bench/README.md). Example: just bench s3-heltec-v4 --unattended --port PORT
bench target *args:
    {{ bench_tool }} run "{{ target }}" {{ args }}

# List the bench checks; loads every file, needs no board
bench-list:
    {{ bench_tool }} list

# Probe the connected boards; resets whatever is on each port
bench-detect:
    {{ bench_tool }} detect

# Build the release image of a bench example: hello-hotspot or hub-firmware (for the bench tool)
bench-build example:
    #!/bin/sh
    set -eu
    # The same toolchain file the firmware recipe uses.
    . "${ESPUP_EXPORT_FILE:-$HOME/export-esp-1.97.sh}"
    cargo +esp-1.97 build --release --locked --manifest-path firmware/Cargo.toml --config firmware/.cargo/config.toml --bin {{ example }} --features teaching,board-heltec-v4

# Flash a built bench example to a port, without a monitor (for the bench tool)
bench-flash example port:
    espflash flash --chip esp32s3 --port {{ port }} --partition-table firmware/partitions.csv firmware/target/xtensa-esp32s3-none-elf/release/{{ example }}
