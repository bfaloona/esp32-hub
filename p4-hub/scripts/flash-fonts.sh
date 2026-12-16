#!/bin/zsh
# Write one font set's file to the board's font partition.
# Usage: flash-fonts.sh PORT [SET]     (SET: a set of ../fonts/font-sets.toml, default "default")
# The place and the size of the partition come from the partition table of the
# last firmware build, so build the firmware first. Stops unless the font file
# is there, starts with the magic, and fits the partition.
set -eu
port=${1:?usage: flash-fonts.sh PORT [SET]}
set_name=${2:-default}
export PATH="$HOME/.cargo/bin:$PATH"
root=${0:A:h:h}
fonts=$root/fonts/fonts-$set_name.bin
table=$root/firmware/target/riscv32imafc-esp-espidf/release/partition-table.bin
label=fonts

[[ -f $table ]] || { print "no partition table at $table: build the firmware first (scripts/build.sh)"; exit 1; }
[[ -f $fonts ]] || { print "no font file $fonts: run python3 fonts/build_fonts.py --set $set_name"; exit 1; }
row=$(espflash partition-table --to-csv "$table" | grep "^$label,") || { print "the built partition table has no partition named $label"; exit 1; }
offset=$(print -r -- "$row" | cut -d, -f4)
size=$(print -r -- "$row" | cut -d, -f5)
[[ $(head -c 4 "$fonts") == P4FT ]] || { print "$fonts does not start with the magic P4FT"; exit 1; }
bytes=$(stat -f %z "$fonts")
(( bytes <= size )) || { print "$fonts is $bytes bytes, the partition $label holds $(( size ))"; exit 1; }

espflash board-info --port "$port" --non-interactive | grep -q esp32p4 || { print "not an ESP32-P4 on $port"; exit 1; }
print "font set $set_name: $bytes bytes to $label at $offset (partition size $(( size )))"
espflash write-bin --port "$port" --non-interactive --chip esp32p4 "$offset" "$fonts"
