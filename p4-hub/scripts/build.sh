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
if [[ " $* " == *radio-test* ]]; then
  # The radio proof adds C components and settings that a normal build must
  # not have (esp-hosted starts itself before main). It gets its own output
  # folder, so a change of build does not compile ESP-IDF again, and its own
  # copy of the component lock file, which ESP-IDF writes beside Cargo.toml.
  export CARGO_TARGET_DIR="$fw/target/radio"
  mkdir -p "$CARGO_TARGET_DIR"
  sed "s|@FW@|$fw|g" "$fw/radio/components.toml" > "$CARGO_TARGET_DIR/components.toml"
  export ESP_IDF_SYS_EXTRA_COMPONENTS_FILE="$CARGO_TARGET_DIR/components.toml"
  export ESP_IDF_SDKCONFIG_DEFAULTS="$ESP_IDF_SDKCONFIG_DEFAULTS;$fw/radio/sdkconfig.radio"
  lock="$fw/components_esp32p4.lock"
  cp "$lock" "$CARGO_TARGET_DIR/normal.lock"
  [[ -f "$fw/radio/components_esp32p4.lock" ]] && cp "$fw/radio/components_esp32p4.lock" "$lock"
  # zsh runs the EXIT trap at a normal end only, so a Ctrl-C needs its own.
  restore_lock() {
    cp "$lock" "$fw/radio/components_esp32p4.lock"
    cp "$CARGO_TARGET_DIR/normal.lock" "$lock"
  }
  trap restore_lock EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM
fi
# --locked: the build fails when Cargo.lock does not fit, where it would change it unseen.
cargo +esp -Z unstable-options -C "$fw" build --release --locked "$@"
