// The C calls of the radio proof (cargo feature `radio-test`): esp-hosted and
// the NimBLE host. esp-idf-sys leaves both out on a chip with no radio.
#include "sdkconfig.h"
#if defined(CONFIG_ESP_HOSTED_ENABLED)
#include "esp_hosted.h"
#include "esp_hosted_transport_config.h"
#if defined(CONFIG_BT_NIMBLE_ENABLED)
#include "nimble/nimble_port.h"
#include "nimble/nimble_port_freertos.h"
#include "host/ble_hs.h"
#endif
#endif
