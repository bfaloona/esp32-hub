//! An ohs hotspot on an ESP32-S3: a Wi-Fi network of the board's own (WPA2 with a password, or
//! open), addresses for phones (DHCP), a captive-portal DNS, and an [`App`](ohs_core::App)'s
//! pages over HTTP on port 80.
//!
//! Built on the esp-radio access point example at tag `esp-radio-v1.0.0-beta.1`
//! (esp-rs/esp-hal, `examples/wifi/embassy_access_point`, MIT or Apache-2.0).

#![no_std]

mod dhcp;
mod dns;
mod web;

use core::net::Ipv4Addr;

use embassy_executor::Spawner;
use embassy_net::{Ipv4Cidr, Runner, Stack, StackResources, StaticConfigV4};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use esp_hal::peripherals::WIFI;
use esp_radio::wifi::ap::{AccessPointConfig, EventInfo};
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config, ControllerConfig, Interface, WifiController,
};
use log::{info, warn};
use ohs_core::Security;
use static_cell::StaticCell;

pub use dns::DNS_ANSWERS;
pub use web::serve;

/// Two phones can load a page at the same time; a third waits for a free task.
pub const WEB_TASKS: usize = 2;

/// The app, shared by the firmware's own loop and the web tasks. Each holds the lock only for
/// one call into the app. The lock is async: interrupts stay on while a page renders. `None`
/// until the firmware puts the app in; the web tasks answer 503 until then.
pub type SharedApp<A> = embassy_sync::mutex::Mutex<CriticalSectionRawMutex, Option<A>>;

/// What the hotspot is called, how it is secured, and the board's address on it.
pub struct HotspotConfig<'a> {
    pub ssid: &'a str,
    pub security: Security<'a>,
    /// The board's address on its own network: web server, DHCP server and DNS server.
    /// The 0.1 apps (`ohs-hello` and the LoRa Hub) assume
    /// [`DEFAULT_ADDRESS`](ohs_core::captive::DEFAULT_ADDRESS): with another address, they
    /// class every page request as another host and redirect it to 192.168.4.1.
    pub address: Ipv4Addr,
}

/// Open the hotspot, with WPA2 Personal when there is a password, and start the network,
/// DHCP and DNS tasks. The web tasks are the caller's: see [`serve`].
///
/// # Panics
///
/// - The SSID is longer than 32 bytes.
/// - Wi-Fi does not start.
/// - It is called a second time: its network resources and tasks exist once.
pub fn start(
    spawner: &Spawner,
    wifi: WIFI<'static>,
    seed: u64,
    config: &HotspotConfig,
) -> Stack<'static> {
    let ssid = config.ssid;
    let address = config.address;
    let (authentication, security, password) = match config.security {
        Security::Wpa2(password) => (
            AuthenticationMethodConfig::Wpa2Personal(
                password.reveal().try_into().expect("13 characters fit"),
            ),
            "with a password (WPA2)",
            Some(password),
        ),
        Security::Open => (AuthenticationMethodConfig::Open, "open", None),
    };
    let wifi_config = Config::AccessPoint(
        AccessPointConfig::default()
            .with_ssid(ssid.try_into().expect("SSID fits"))
            .with_authentication(authentication),
    );
    let controller = WifiController::new(
        wifi,
        ControllerConfig::default().with_initial_config(wifi_config),
    )
    .expect("Wi-Fi starts");
    info!("[web   ] hotspot \"{ssid}\" {security}; pages at http://{address}/");
    if let Some(password) = password {
        // The one place the password is written out, besides the screen.
        info!("[web   ] hotspot password: {}", password.reveal());
    }

    let net = embassy_net::Config::ipv4_static(StaticConfigV4 {
        address: Ipv4Cidr::new(address, 24),
        gateway: Some(address),
        dns_servers: Default::default(),
    });
    // One socket per web task, one for DHCP, one for DNS, and one for embassy-net's own DNS
    // client: edge-nal-embassy's default features turn on embassy-net's `dns` feature, which
    // adds that socket at start. Without it counted the board panicked ("adding a socket to a
    // full SocketSet"). No spare.
    static RESOURCES: StaticCell<StackResources<{ WEB_TASKS + 3 }>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        Interface::access_point(),
        net,
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(watch_phones(controller).expect("task slot"));
    spawner.spawn(run_net(runner).expect("task slot"));
    spawner.spawn(dhcp::run(stack, address).expect("task slot"));
    spawner.spawn(dns::run(stack, address).expect("task slot"));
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
