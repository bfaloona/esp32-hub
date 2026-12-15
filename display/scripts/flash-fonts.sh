#!/bin/zsh
# Write the font file to the ota_1 partition (offset from ../firmware/partitions.csv).
# Usage: flash-fonts.sh PORT
set -e
port=${1:?usage: flash-fonts.sh PORT}
export PATH="$HOME/.cargo/bin:$PATH"
fonts=${0:A:h:h}/fonts/fonts.bin
espflash board-info --port "$port" --non-interactive | grep -q esp32p4 || { print "not an ESP32-P4 on $port"; exit 1; }
espflash write-bin --port "$port" --non-interactive --chip esp32p4 0x7f0000 "$fonts"
