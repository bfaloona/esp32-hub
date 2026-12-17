#!/bin/zsh
# Flash the built firmware to the display board. Checks first that the port
# holds an ESP32-P4. Usage: flash.sh PORT [radio]
# `radio` flashes the radio proof build, which has its own output folder.
# --min-chip-rev 0.1: the board in hand has a v1.3 chip (research/RT-3, section 7).
# --erase-parts otadata in the same call: a reset between a separate erase and
# the flash would let the bootloader pick the other app slot.
set -e
port=${1:?usage: flash.sh PORT}
export PATH="$HOME/.cargo/bin:$PATH"
out=${0:A:h:h}/firmware/target${2:+/$2}/riscv32imafc-esp-espidf/release
espflash board-info --port "$port" --non-interactive | grep esp32p4 >/dev/null || { print "not an ESP32-P4 on $port"; exit 1; }
espflash flash --port "$port" --non-interactive --chip esp32p4 -B 921600 --min-chip-rev 0.1 \
  --erase-parts otadata \
  --bootloader "$out/bootloader.bin" --partition-table "$out/partition-table.bin" "$out/p4-hub"
