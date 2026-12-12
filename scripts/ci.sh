#!/bin/sh
# All checks, in one script. The GitHub Actions workflow only calls this file.
set -eu
cd "$(dirname "$0")/.."
# rustup installs cargo here; a new terminal may not have it on PATH.
PATH="$HOME/.cargo/bin:$PATH"

step() { printf '\n== %s\n' "$1"; }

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
    echo "SKIPPED: run 'rustup target add thumbv7em-none-eabi' to turn this check on."
fi

step "Firmware build for the ESP32-S3"
if rustup toolchain list | grep -q '^esp' && [ -f "$HOME/export-esp.sh" ]; then
    . "$HOME/export-esp.sh"
    # The firmware is its own project: its folder picks the esp toolchain and the Xtensa target.
    (cd firmware && cargo fmt --check && cargo clippy --quiet -- -D warnings && cargo build --locked --quiet)
else
    echo "SKIPPED: the esp toolchain is not installed (espup install --targets esp32s3)."
fi

printf '\nAll checks passed.\n'
