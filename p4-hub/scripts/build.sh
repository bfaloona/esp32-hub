#!/bin/zsh
# Build the display board firmware (release). Extra arguments go to cargo.
# Needs the esp Rust toolchain from espup (~/export-esp.sh) and ESP-IDF v5.5.2
# (IDF_PATH, default ~/esp/esp-idf-v5.5.2).
set -e
export PATH="$HOME/.cargo/bin:$PATH"
fw=${0:A:h:h}/firmware
idf=${IDF_PATH:-$HOME/esp/esp-idf-v5.5.2}
. "$HOME/export-esp.sh"
. "$idf/export.sh" >/dev/null
# bindgen in lightvgl-sys needs the RISC-V newlib headers; it reads this path with option_env!.
export LV_SYSROOT=$(riscv32-esp-elf-gcc -print-sysroot)
# ESP-IDF needs the partition table as an absolute path, so write it to a generated file.
gen="$fw/target/sdkconfig.paths"
mkdir -p "${gen:h}"
print -r -- "CONFIG_PARTITION_TABLE_CUSTOM_FILENAME=\"$fw/partitions.csv\"" > "$gen"
export ESP_IDF_SDKCONFIG_DEFAULTS="$fw/sdkconfig.defaults;$gen"
# --locked: the build fails when Cargo.lock does not fit, where it would change it unseen.
cargo +esp -Z unstable-options -C "$fw" build --release --locked "$@"
