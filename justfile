# The tasks of this repo. Run `just` to list them, and `just ci` before a commit.
# Install: brew install just cargo-nextest cargo-deny cargo-audit

# rustup installs cargo here; a new terminal may not have it on PATH.
export PATH := env('HOME') + "/.cargo/bin:" + env('PATH')

# List the tasks
_default:
    @{{ just_executable() }} --list --unsorted

# Run all checks, as GitHub Actions does
ci: fmt lint ohs-versions test sim-build no-std p4-base build-all-examples firmware fuzz-build deny audit
    @printf '\nAll checks passed.\n'

# Check the format of the workspace
fmt:
    @printf '\n== %s\n' "Format check"
    @cargo fmt --all --check

# Run the lints (warnings are errors)
lint:
    @printf '\n== %s\n' "Lints (warnings are errors)"
    @cargo clippy --workspace --all-targets --locked -- -D warnings

# Check that the ohs crates and the examples have one version, and that hello-hotspot locks no other version of a crate it shares with the firmware
ohs-versions:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "One version for the ohs crates, and the firmware's versions in the example"
    first=
    count=0
    differ=
    for manifest in crates/ohs-*/Cargo.toml examples/*/Cargo.toml; do
        # A pattern that matches nothing stays as it is, and is no file.
        [ -f "$manifest" ] || { echo "FAILED: no file matches $manifest"; exit 1; }
        version=$(awk -F'"' '/^\[/ { package = $0 == "[package]" } package && /^version = "/ { print $2; exit }' "$manifest")
        [ -n "$version" ] || { echo "FAILED: $manifest has no line that starts with: version = \""; exit 1; }
        echo "$manifest $version"
        first=${first:-$version}
        [ "$version" = "$first" ] || differ="$differ $manifest"
        count=$((count + 1))
    done
    [ "$count" -ge 5 ] || { echo "FAILED: $count manifests found, expected 5 or more"; exit 1; }
    [ -z "$differ" ] || { echo "FAILED: the version is not $first in:$differ"; exit 1; }
    # Each project resolves its own lock file, so the example can move to another version unseen.
    # A crate can be in a lock file more than once, each time with another version.
    awk -F'"' '
        /^name = "/ { name = $2 }
        /^version = "/ {
            if (FILENAME == ARGV[1]) { in_firmware[name] = 1; pinned[name, $2] = 1 }
            else if (name in in_firmware) {
                shared++
                if (!((name, $2) in pinned)) { print "FAILED: " ARGV[2] " has " name " " $2 ", and " ARGV[1] " does not"; bad = 1 }
            }
        }
        END {
            if (!shared) { print "FAILED: " ARGV[1] " and " ARGV[2] " share no crate"; bad = 1 }
            exit bad
        }
    ' firmware/Cargo.lock examples/hello-hotspot/Cargo.lock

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

# espup writes a file that puts the Xtensa compiler on PATH. The xtensa-toolchain action names
# that file in ESPUP_EXPORT_FILE. A local install of version 1.97.0.0 under the name esp-1.97
# (see firmware/rust-toolchain.toml) writes ~/export-esp-1.97.sh.
esp_exports := if env("ESPUP_EXPORT_FILE", "") == "" { home_directory() / "export-esp-1.97.sh" } else { env("ESPUP_EXPORT_FILE") }

# Format-check, lint and build the example firmware and ohs-esp-hal for the ESP32-S3; the one check of ohs-esp-hal's lints and format
build-all-examples:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "Example firmware build for the ESP32-S3"
    if rustup toolchain list | grep -q '^esp' && [ -f "{{ esp_exports }}" ]; then
        . "{{ esp_exports }}"
        # The example is its own project: its folder picks the esp toolchain and the Xtensa target.
        cd examples/hello-hotspot
        # `cargo fmt` here checks only the example, so ohs-esp-hal needs its own line.
        cargo fmt --check
        cargo fmt --check --manifest-path ../../crates/ohs-esp-hal/Cargo.toml
        # --workspace: without it, cargo skips a member that the example does not use.
        cargo clippy --locked --quiet --workspace -- -D warnings
        cargo build --locked --quiet --workspace
        ../../scripts/check-embassy-dns.sh examples/hello-hotspot
    else
        echo "SKIPPED: the esp toolchain is not installed (espup install --targets esp32s3)."
        [ -z "${CI_NO_SKIP:-}" ] || exit 1
    fi

# Format-check, lint and build the firmware for the ESP32-S3 (ThinkNode M2 and Heltec V4)
firmware:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "Firmware build for the ESP32-S3"
    if rustup toolchain list | grep -q '^esp' && [ -f "{{ esp_exports }}" ]; then
        . "{{ esp_exports }}"
        # The firmware is its own project: its folder picks the esp toolchain and the Xtensa target.
        cd firmware
        cargo fmt --check
        # The default features include hotspot-password (LF-9): a WPA2 password kept in flash.
        cargo clippy --locked --quiet -- -D warnings
        cargo build --locked --quiet
        cargo clippy --locked --quiet --features teaching -- -D warnings
        # The Heltec V4 build (board-heltec-v4) swaps the pins, the TCXO voltage and the front end.
        cargo clippy --locked --quiet --features teaching,board-heltec-v4 -- -D warnings
        cargo build --locked --quiet --features board-heltec-v4
        cargo clippy --locked --quiet --features teaching,board-heltec-v4,hotspot-password -- -D warnings
        # The open build: no hotspot password.
        cargo clippy --locked --quiet --no-default-features --features teaching -- -D warnings
        ../scripts/check-embassy-dns.sh firmware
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

# Check licenses, sources and advisories of the root, firmware and example workspaces (needs the network for the advisory database)
deny:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "Dependency check (cargo-deny)"
    if command -v cargo-deny >/dev/null 2>&1; then
        for manifest in Cargo.toml firmware/Cargo.toml examples/hello-hotspot/Cargo.toml; do
            cargo deny --locked --manifest-path "$manifest" --config deny.toml check --hide-inclusion-graph
        done
    else
        echo "SKIPPED: cargo-deny is not installed (brew install cargo-deny)."
        [ -z "${CI_NO_SKIP:-}" ] || exit 1
    fi

# Check every Cargo.lock against the RustSec advisory database (needs the network)
audit:
    #!/bin/sh
    set -eu
    printf '\n== %s\n' "Advisory check (cargo-audit)"
    if command -v cargo-audit >/dev/null 2>&1; then
        # deny.toml's `ignore` list is the one list of ignored advisories, with the reason for each.
        ignores=$(sed -n 's/^ *"\(RUSTSEC-[0-9]*-[0-9]*\)",*$/--ignore \1/p' deny.toml)
        [ -n "$ignores" ] || { echo "no advisory IDs read from deny.toml"; exit 1; }
        # A second count catches IDs the sed above drops (trailing comment, tab indent, two per line).
        want=$(grep -v '^ *#' deny.toml | grep -o 'RUSTSEC-[0-9]*-[0-9]*' | wc -l)
        have=$(printf '%s\n' "$ignores" | wc -l)
        [ "$want" -eq "$have" ] || { echo "FAILED: deny.toml has $want advisory IDs outside comments, but $have were read"; exit 1; }
        out=$(mktemp)
        trap 'rm -f "$out"' EXIT
        # No --no-fetch: it also skips the crates.io index update, so every lock after the first
        # fails its yank check for crates the first lock did not have.
        for lock in Cargo.lock firmware/Cargo.lock examples/hello-hotspot/Cargo.lock fuzz/Cargo.lock p4-hub/base/Cargo.lock p4-hub/firmware/Cargo.lock p4-hub/sim/Cargo.lock; do
            # $ignores is split into words on purpose: one --ignore and one ID each.
            cargo audit --deny warnings -f "$lock" $ignores >"$out" 2>&1 || { cat "$out"; exit 1; }
            cat "$out"
            # Without the crates.io index, cargo-audit warns and exits 0, so the yank check is skipped.
            if grep -q -e "couldn't open crates.io index" -e "couldn't check if the package is yanked" -e "couldn't update crates.io index" -e "Failed to download crates.io index" "$out"; then
                echo "FAILED: cargo-audit could not read the crates.io index for $lock, so it skipped the yank check."
                exit 1
            fi
        done
    else
        echo "SKIPPED: cargo-audit is not installed (brew install cargo-audit)."
        [ -z "${CI_NO_SKIP:-}" ] || exit 1
    fi

# Run the simulator; arguments go to the script, for example: just sim --port 8090
sim *args:
    @scripts/sim.sh {{ args }}

# Fuzz a target for a number of seconds: packet (default), http_head or dns_question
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

# Print the project folder of a bench example
_bench-dir example:
    #!/bin/sh
    case "{{ example }}" in
        hello-hotspot) echo examples/hello-hotspot ;;
        hub-firmware) echo firmware ;;
        *) echo "unknown bench example: {{ example }} (hello-hotspot or hub-firmware)" >&2; exit 2 ;;
    esac

# Build the release image of a bench example: hello-hotspot or hub-firmware (for the bench tool)
bench-build example:
    #!/bin/sh
    set -eu
    dir=$("{{ just_executable() }}" --justfile "{{ justfile() }}" _bench-dir "{{ example }}")
    features=
    [ "{{ example }}" != hub-firmware ] || features=teaching,board-heltec-v4
    . "{{ esp_exports }}"
    cargo +esp-1.97 build --release --locked --manifest-path "$dir/Cargo.toml" --config "$dir/.cargo/config.toml" --bin {{ example }} --features "$features"

# Flash a built bench example to a port, without a monitor (for the bench tool)
bench-flash example port:
    #!/bin/sh
    set -eu
    dir=$("{{ just_executable() }}" --justfile "{{ justfile() }}" _bench-dir "{{ example }}")
    # The LoRa Hub's partition table for both, so the saved data on the bench board stays reachable.
    espflash flash --chip esp32s3 --port {{ port }} --partition-table firmware/partitions.csv "$dir/target/xtensa-esp32s3-none-elf/release/{{ example }}"
