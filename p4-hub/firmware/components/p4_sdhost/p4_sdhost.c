#include "p4_sdhost.h"

void p4_sdhost_default(sdmmc_host_t *out)
{
    sdmmc_host_t host = SDMMC_HOST_DEFAULT();
    *out = host;
}

void p4_sdslot_default(sdmmc_slot_config_t *out)
{
    sdmmc_slot_config_t slot = SDMMC_SLOT_CONFIG_DEFAULT();
    *out = slot;
}
