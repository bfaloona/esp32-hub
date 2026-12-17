#pragma once
// ESP-IDF's SD host and slot defaults are C macros, which Rust cannot read.
// These two functions copy them, so the firmware never builds the structs
// field by field.
#include "driver/sdmmc_host.h"

void p4_sdhost_default(sdmmc_host_t *out);
void p4_sdslot_default(sdmmc_slot_config_t *out);
