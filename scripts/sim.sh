#!/bin/sh
# Run the hub simulator on this Mac. Options are passed on, for example: scripts/sim.sh --port 8090
set -eu
cd "$(dirname "$0")/.."
# rustup installs cargo here; a new terminal may not have it on PATH.
PATH="$HOME/.cargo/bin:$PATH"
exec cargo run --quiet -p hub-sim -- "$@"
