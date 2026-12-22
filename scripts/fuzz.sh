#!/bin/sh
# Fuzz a target: feed it random bytes and look for a crash, a panic or a hang.
# Runs by hand, not in CI. Usage: scripts/fuzz.sh [seconds] [target]   (default 60 packet)
# Targets: packet (the radio packet parser), http_head (the HTTP head and form parsers),
# dns_question (the captive-portal DNS answer).
#
# One-time setup: rustup toolchain install nightly && cargo install cargo-fuzz
set -eu
cd "$(dirname "$0")/../fuzz"
# rustup installs cargo here; a new terminal may not have it on PATH.
PATH="$HOME/.cargo/bin:$PATH"

seconds="${1:-60}"
target="${2:-packet}"
case "$target" in
    # One input is a series of packets, so it can be longer than one packet (255 bytes).
    # 8192 bytes holds enough adverts to fill the node list.
    packet) max_len=8192 ;;
    # A head and a body at their limits (1024 bytes each) fill 2048 bytes.
    http_head) max_len=2048 ;;
    # A plain DNS message over UDP is at most 512 bytes.
    dns_question) max_len=512 ;;
    *) echo "unknown fuzz target: $target (packet, http_head or dns_question)" >&2; exit 2 ;;
esac
# The fuzzer saves the inputs it learns from in corpus/ (not in git). seeds/ holds
# the valid inputs it starts from.
mkdir -p "corpus/$target"
exec cargo fuzz run "$target" "corpus/$target" "seeds/$target" -- \
    -max_total_time="$seconds" -max_len="$max_len"
