#!/bin/sh
# Fuzz the packet parser: feed it random bytes and look for a crash, a panic or a hang.
# Runs by hand, not in CI. Usage: scripts/fuzz.sh [seconds]   (default 60)
#
# One-time setup: rustup toolchain install nightly && cargo install cargo-fuzz
set -eu
cd "$(dirname "$0")/../fuzz"
# rustup installs cargo here; a new terminal may not have it on PATH.
PATH="$HOME/.cargo/bin:$PATH"

seconds="${1:-60}"
# The fuzzer saves the inputs it learns from in corpus/ (not in git). seeds/ holds
# the valid packets it starts from.
mkdir -p corpus/packet
# A MeshCore packet is 255 bytes at most.
exec cargo fuzz run packet corpus/packet seeds/packet -- \
    -max_total_time="$seconds" -max_len=255
