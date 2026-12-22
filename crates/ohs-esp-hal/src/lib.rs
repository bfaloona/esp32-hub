//! An ohs hotspot on an ESP32 with esp-hal: a Wi-Fi network of the board's own (WPA2 with a
//! password, or open), addresses for phones (DHCP), a captive-portal DNS, and an
//! [`App`](ohs_core::App)'s pages over HTTP on port 80. The ESP32-S3 is the one chip feature
//! today.
//!
//! Built on the esp-radio access point example at tag `esp-radio-v1.0.0-beta.1`
//! (esp-rs/esp-hal, `examples/wifi/embassy_access_point`, MIT or Apache-2.0), and on
//! rustyfarian-esp-hal-network 0.10.0 (MIT or Apache-2.0), which starts the access point.

#![no_std]

#[cfg(not(feature = "esp32s3"))]
compile_error!("ohs-esp-hal needs a chip feature: turn on `esp32s3`");

mod dhcp;
mod dns;
mod web;

use embassy_executor::Spawner;
use embassy_net::{Runner, Stack};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use esp_hal::peripherals::WIFI;
use esp_radio::wifi::ap::EventInfo;
use esp_radio::wifi::{Interface, WifiController};
use log::{info, warn};
use ohs_core::Security;
use rustyfarian_esp_hal_network::wifi::{
    AP_IP, ApConfig, ApConfigExt, SUBSTRATE_SOCKET_COUNT, SoftApHandle, TxPowerLevel, WiFiManager,
};

pub use rustyfarian_esp_hal_network::wifi::Country;

pub use dns::DNS_ANSWERS;
pub use web::serve;

/// Two phones can load a page at the same time; a third waits for a free task.
pub const WEB_TASKS: usize = 2;

/// The sockets of this crate's own tasks: DHCP and DNS.
const SERVICE_SOCKETS: usize = 2;

// The sockets here are the web tasks, DHCP and DNS. embassy-net's `dns` feature would add one more
// at start, and the board would panic ("adding a socket to a full SocketSet").
const _: () = assert!(
    WEB_TASKS + SERVICE_SOCKETS <= SUBSTRATE_SOCKET_COUNT,
    "the web tasks, DHCP and DNS need more sockets than rustyfarian's stack has"
);
// The apps classify a request to any other address as another host and redirect it.
const _: () = assert!(
    AP_IP.to_bits() == ohs_core::captive::DEFAULT_ADDRESS.to_bits(),
    "rustyfarian's access point address is not the address the apps expect"
);

/// The app, shared by the firmware's own loop and the web tasks. Each holds the lock only for
/// one call into the app. The lock is async: interrupts stay on while a page renders. `None`
/// until the firmware puts the app in; the web tasks answer 503 until then.
pub type SharedApp<A> = embassy_sync::mutex::Mutex<CriticalSectionRawMutex, Option<A>>;

/// What the hotspot is called, how it is secured, and the country whose channels it may use.
pub struct HotspotConfig<'a> {
    pub ssid: &'a str,
    pub security: Security<'a>,
    /// The regulatory country. Its channel list must include channel 1, the hotspot's channel.
    pub country: Country,
}

/// Open the hotspot, with WPA2 Personal when there is a password, and start the network,
/// DHCP and DNS tasks. The web tasks are the caller's: see [`serve`].
///
/// # Panics
///
/// - The SSID is empty or longer than 32 bytes.
/// - A WPA2 password is shorter than 8 or longer than 64 bytes.
/// - The country does not allow channel 1.
/// - Wi-Fi does not start, or the radio refuses the country.
/// - It is called a second time: its network resources and tasks exist once.
pub fn start(spawner: &Spawner, wifi: WIFI<'static>, config: &HotspotConfig) -> Stack<'static> {
    let ssid = config.ssid;
    let (ap, security, password) = match config.security {
        Security::Wpa2(password) => (
            ApConfig::wpa2(ssid, password.reveal()),
            "with a password (WPA2)",
            Some(password),
        ),
        Security::Open => (ApConfig::open(ssid), "open", None),
    };
    // 10 is the most stations esp-radio can hold with ESP-NOW's key slots reserved. `Low` is
    // 8.5 dBm, the level rustyfarian validated for its station default.
    let SoftApHandle {
        controller,
        stack,
        runner,
    } = WiFiManager::init_softap_async(
        ap.with_max_connections(10)
            .with_tx_power(TxPowerLevel::Low)
            .with_country(config.country)
            .with_ap_wifi_scheduler_running(wifi),
    )
    .expect("Wi-Fi starts");
    // The country line rustyfarian prints comes before the radio restarts as an access point,
    // so read the country back from the radio now.
    match rustyfarian_esp_hal_network::wifi::regulatory() {
        Some(r) => info!("[web   ] radio country after start: {r}"),
        None => warn!("[web   ] the radio did not report its country after start"),
    }
    info!("[web   ] hotspot \"{ssid}\" {security}; pages at http://{AP_IP}/");
    if let Some(password) = password {
        // The one place the password is written out, besides the screen.
        info!("[web   ] hotspot password: {}", password.reveal());
    }

    spawner.spawn(watch_phones(controller).expect("task slot"));
    spawner.spawn(run_net(runner).expect("task slot"));
    spawner.spawn(dhcp::run(stack, AP_IP).expect("task slot"));
    spawner.spawn(dns::run(stack, AP_IP).expect("task slot"));
    stack
}

#[embassy_executor::task]
async fn run_net(mut runner: Runner<'static, Interface>) {
    runner.run().await
}

/// Log phones that join and leave. The controller must stay alive for the hotspot to stay up.
#[embassy_executor::task]
async fn watch_phones(controller: WifiController<'static>) {
    loop {
        match controller
            .wait_for_access_point_connected_event_async()
            .await
        {
            Ok(EventInfo::Connected(_)) => info!("[web   ] a phone joined the hotspot"),
            Ok(EventInfo::Disconnected(_)) => info!("[web   ] a phone left the hotspot"),
            Err(e) => warn!("[web   ] hotspot event error: {e:?}"),
        }
    }
}
