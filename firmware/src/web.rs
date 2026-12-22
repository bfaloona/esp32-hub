//! The hotspot's web tasks. The hotspot itself (Wi-Fi, DHCP, DNS and the accept loop) is
//! `ohs-esp-hal`; a task cannot be generic, so the task that serves the hub stays here.

use embassy_net::Stack;
use ohs_esp_hal::Country;

use crate::SharedHub;

/// The network name. WPA2 with LF-9's password unless the build turns off the default
/// `hotspot-password` feature; PD-8 (hotspot password) in
/// docs/lora-hub/two-board-hub/two-board-hub-roadmap.md makes the password the default.
pub const SSID: &str = "esp32-hub";

/// The regulatory country of the hotspot's radio: the owner's region. US allows channels 1-11.
pub const COUNTRY: Country = match Country::parse("US") {
    Ok(country) => country,
    Err(_) => panic!("COUNTRY is not a supported country code"),
};

#[embassy_executor::task(pool_size = ohs_esp_hal::WEB_TASKS)]
pub async fn web_task(stack: Stack<'static>, hub: &'static SharedHub) {
    ohs_esp_hal::serve(stack, hub).await
}
