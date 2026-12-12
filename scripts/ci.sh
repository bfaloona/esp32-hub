#!/bin/sh
# All checks, in one script. The GitHub Actions workflow only calls this file.
set -eu
cd "$(dirname "$0")/.."
# rustup installs cargo here; a new terminal may not have it on PATH.
PATH="$HOME/.cargo/bin:$PATH"

step() { printf '\n== %s\n' "$1"; }
# A check that cannot run here. GitHub Actions sets CI_NO_SKIP, where a skip is a failure.
skip() {
    echo "SKIPPED: $1"
    if [ -n "${CI_NO_SKIP:-}" ]; then exit 1; fi
}

step "Format check"
cargo fmt --all --check

step "Lints (warnings are errors)"
cargo clippy --workspace --all-targets --locked -- -D warnings

step "Host tests"
cargo test --workspace --locked --quiet

step "Simulator build"
cargo build -p hub-sim --locked --quiet

# Host tests cannot prove no_std: the test build links std. A bare-metal target can.
step "Logic crate builds without std"
if rustup target list --installed | grep -q '^thumbv7em-none-eabi$'; then
    cargo check -p hub-logic --target thumbv7em-none-eabi --quiet
else
    skip "run 'rustup toolchain install' to add the thumbv7em-none-eabi target."
fi

step "Firmware build for the ESP32-S3"
# espup writes a file that puts the Xtensa compiler on PATH. The GitHub action names
# that file in ESPUP_EXPORT_FILE; a local install writes ~/export-esp.sh.
esp_exports="${ESPUP_EXPORT_FILE:-$HOME/export-esp.sh}"
if rustup toolchain list | grep -q '^esp' && [ -f "$esp_exports" ]; then
    . "$esp_exports"
    # The firmware is its own project: its folder picks the esp toolchain and the Xtensa target.
    (cd firmware && cargo fmt --check && cargo clippy --quiet -- -D warnings && cargo build --locked --quiet)
else
    skip "the esp toolchain is not installed (espup install --targets esp32s3)."
fi

printf '\nAll checks passed.\n'
