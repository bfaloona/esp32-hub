#!/bin/sh
# Fail when embassy-net's `dns` feature is on in the firmware project in DIR, a folder of this repo.
# Usage: scripts/check-embassy-dns.sh DIR   (for example: firmware)
#
# The feature adds a permanent socket at start; the socket set has no room for it and the
# board panics ("adding a socket to a full SocketSet"). The build passes, so check the tree.
set -eu
dir="${1:?usage: scripts/check-embassy-dns.sh DIR}"
# The folder picks the esp toolchain.
cd "$(dirname "$0")/../$dir"
# rustup installs cargo here; a new terminal may not have it on PATH.
PATH="$HOME/.cargo/bin:$PATH"

# A variable, not a pipe: this shell has no pipefail, and a pipe would hide a failed `cargo tree`.
tree=$(cargo tree --locked --workspace -e features -i embassy-net --target xtensa-esp32s3-none-elf)
case "$tree" in
    *'embassy-net v'*) ;;
    *) echo "FAILED: cargo tree did not list embassy-net; the dns check cannot run." >&2; exit 1 ;;
esac
case "$tree" in
    *'embassy-net feature "dns"'*)
        echo "FAILED: embassy-net's dns feature is on. It adds a socket that panics the board at start. Find the dependency that turns it on, in $dir/: cargo tree -e features -i embassy-net --target xtensa-esp32s3-none-elf" >&2
        exit 1 ;;
esac
