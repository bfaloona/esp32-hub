//! The hotspot: a Wi-Fi network of the board's own (open, or WPA2 with LF-9's password), addresses for phones (DHCP), and
//! the hub's pages over HTTP on port 80.
//!
//! Built on the esp-radio access point example at tag `esp-radio-v1.0.0-beta.1`
//! (esp-rs/esp-hal, `examples/wifi/embassy_access_point`, MIT or Apache-2.0).

use core::cell::RefCell;
use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use embassy_executor::Spawner;
use embassy_net::tcp::TcpSocket;
use embassy_net::{
    IpAddress, IpListenEndpoint, Ipv4Cidr, Runner, Stack, StackResources, StaticConfigV4,
};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer, with_timeout};
use embedded_io_async::Write;
use esp_hal::peripherals::WIFI;
use esp_radio::wifi::ap::{AccessPointConfig, EventInfo};
use esp_radio::wifi::{
    AuthenticationMethodConfig, Config, ControllerConfig, Interface, WifiController,
};
use heapless::LinearMap;
use hub_logic::Request;
use hub_logic::hotspot::HotspotPassword;
use hub_logic::http::{HeadError, MAX_BODY_BYTES, MAX_HEAD_BYTES, parse_head, response_head};
use hub_logic::send_rules::PhoneKey;

use crate::SharedHub;
use log::{info, warn};
use static_cell::StaticCell;

/// The network name. Open unless the build has the `hotspot-password` feature (LF-9); PD-8
/// (hotspot password) in docs/two-board-hub/two-board-hub-roadmap.md keeps open the default.
const SSID: &str = "esp32-hub";
/// The hub's address on its own network: web server, DHCP server and DNS server.
pub(crate) const ADDRESS: Ipv4Addr = hub_logic::pages::HOTSPOT_ADDRESS;
/// Two phones can load a page at the same time; a third waits for a free task.
const WEB_TASKS: usize = 2;
/// The longest a phone may take to send one request.
const REQUEST_DEADLINE: Duration = Duration::from_secs(10);
/// The longest the board waits for a phone to take the end of a response.
const FLUSH_DEADLINE: Duration = Duration::from_secs(5);
/// Addresses the DHCP server holds at once; the lease list below has the same room.
const MAX_LEASES: usize = 16;

/// Each phone's address on the hotspot and its Wi-Fi address, from the DHCP server's
/// acknowledgements. The rate limit keys a phone by its Wi-Fi address, which a new address
/// does not change.
pub static LEASES: Mutex<
    CriticalSectionRawMutex,
    RefCell<LinearMap<Ipv4Addr, [u8; 6], MAX_LEASES>>,
> = Mutex::new(RefCell::new(LinearMap::new()));

/// Open the hotspot, with WPA2 Personal when there is a password, and start the network,
/// DHCP and web tasks.
pub fn start(
    spawner: &Spawner,
    wifi: WIFI<'static>,
    seed: u64,
    password: Option<&HotspotPassword>,
    hub: &'static SharedHub,
) {
    let authentication = match password {
        Some(password) => AuthenticationMethodConfig::Wpa2Personal(
            password.reveal().try_into().expect("13 characters fit"),
        ),
        None => AuthenticationMethodConfig::Open,
    };
    let config = Config::AccessPoint(
        AccessPointConfig::default()
            .with_ssid(SSID.try_into().expect("SSID fits"))
            .with_authentication(authentication),
    );
    let controller = WifiController::new(
        wifi,
        ControllerConfig::default().with_initial_config(config),
    )
    .expect("Wi-Fi starts");
    let security = if password.is_some() {
        "with a password (WPA2)"
    } else {
        "open"
    };
    info!("[web   ] hotspot \"{SSID}\" {security}; pages at http://{ADDRESS}/");
    if let Some(password) = password {
        // The one place the password is written out, besides the screen.
        info!("[web   ] hotspot password: {}", password.reveal());
    }

    let net = embassy_net::Config::ipv4_static(StaticConfigV4 {
        address: Ipv4Cidr::new(ADDRESS, 24),
        gateway: Some(ADDRESS),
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
    spawner.spawn(run_dhcp(stack).expect("task slot"));
    spawner.spawn(crate::dns::run(stack).expect("task slot"));
    for _ in 0..WEB_TASKS {
        spawner.spawn(serve(stack, hub).expect("task slot"));
    }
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

#[embassy_executor::task]
async fn run_dhcp(stack: Stack<'static>) {
    use edge_dhcp::io::DEFAULT_SERVER_PORT;
    use edge_dhcp::server::{Server, ServerOptions};
    use edge_nal::UdpBind;
    use edge_nal_embassy::{Udp, UdpBuffers};

    let mut buf = [0u8; 1500];
    let mut gateway = [Ipv4Addr::UNSPECIFIED];
    // The hub is the phones' DNS server: its answers send their captive-network checks to
    // the web server. Option 114 (RFC 8910) is left out: it must name an HTTPS API (RFC 8908).
    let mut options = ServerOptions::new(ADDRESS, Some(&mut gateway));
    options.dns = &[ADDRESS];
    let buffers = UdpBuffers::<1, 1024, 1024, 10>::new();
    let udp = Udp::new(stack, &buffers);
    let socket = udp
        .bind(SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::UNSPECIFIED,
            DEFAULT_SERVER_PORT,
        )))
        .await
        .expect("DHCP port binds");
    // Outside the loop: an error must not forget the leases, or phones would get new
    // addresses (and the lease list would lose them).
    let mut server = Server::<_, MAX_LEASES>::new_with_et(ADDRESS);
    let mut socket = LeaseTap(socket);
    loop {
        if let Err(e) =
            edge_dhcp::io::server::run(&mut server, &options, &mut socket, &mut buf).await
        {
            warn!("[web   ] DHCP error: {e:?}");
        }
        Timer::after(Duration::from_millis(500)).await;
    }
}

/// The DHCP socket, with each ACK it sends copied to the lease list: the server's own leases
/// keep the Wi-Fi address private.
struct LeaseTap<T>(T);

impl<T: embedded_io_async::ErrorType> embedded_io_async::ErrorType for LeaseTap<T> {
    type Error = T::Error;
}

impl<T: edge_nal::UdpReceive> edge_nal::UdpReceive for LeaseTap<T> {
    async fn receive(&mut self, buffer: &mut [u8]) -> Result<(usize, SocketAddr), T::Error> {
        self.0.receive(buffer).await
    }
}

impl<T: edge_nal::UdpSend> edge_nal::UdpSend for LeaseTap<T> {
    async fn send(&mut self, remote: SocketAddr, data: &[u8]) -> Result<(), T::Error> {
        use edge_dhcp::{DhcpOption, MessageType, Packet};

        if let Ok(reply) = Packet::decode(data) {
            let acked = reply
                .options
                .iter()
                .any(|option| matches!(option, DhcpOption::MessageType(MessageType::Ack)));
            if acked {
                let mut mac = [0u8; 6];
                mac.copy_from_slice(&reply.chaddr[..6]);
                record_lease(reply.yiaddr, mac);
            }
        }
        self.0.send(remote, data).await
    }
}

/// One entry per phone. `run` holds the server for as long as it runs, so the list cannot be
/// checked against the server's live leases: an address freed by a phone that left stays here
/// until a phone gets it again. A full list drops its first entry, so a new phone always gets in.
fn record_lease(ip: Ipv4Addr, mac: [u8; 6]) {
    LEASES.lock(|leases| {
        let mut leases = leases.borrow_mut();
        leases.retain(|_, other_mac| *other_mac != mac);
        let full = leases.len() == leases.capacity() && !leases.contains_key(&ip);
        let first = leases.keys().next().copied();
        if let (true, Some(first)) = (full, first) {
            leases.remove(&first);
        }
        let _ = leases.insert(ip, mac);
    });
}

/// Answer one request per connection, then close it.
#[embassy_executor::task(pool_size = WEB_TASKS)]
async fn serve(stack: Stack<'static>, hub: &'static SharedHub) {
    // `answer` copies a request out at once, so the receive ring can be small.
    let mut rx = [0u8; 512];
    let mut tx = [0u8; 1536];
    let mut request = [0u8; MAX_HEAD_BYTES + MAX_BODY_BYTES];
    loop {
        let mut socket = TcpSocket::new(stack, &mut rx, &mut tx);
        socket.set_timeout(Some(Duration::from_secs(10)));
        if socket
            .accept(IpListenEndpoint {
                addr: None,
                port: 80,
            })
            .await
            .is_err()
        {
            continue;
        }
        // A deadline for the whole request: a client that sends a byte now and then cannot
        // hold a task.
        match with_timeout(REQUEST_DEADLINE, answer(&mut socket, &mut request, hub)).await {
            Ok(Ok(())) => {
                // A client that stops reading would hold the task in `flush` for good.
                let _ = with_timeout(FLUSH_DEADLINE, socket.flush()).await;
                socket.close();
                Timer::after(Duration::from_millis(50)).await;
            }
            Ok(Err(e)) => warn!("[web   ] connection error: {e:?}"),
            Err(_) => warn!("[web   ] a request took too long and was dropped"),
        }
        socket.abort();
    }
}

async fn answer(
    socket: &mut TcpSocket<'_>,
    buf: &mut [u8],
    hub: &SharedHub,
) -> Result<(), embassy_net::tcp::Error> {
    // Read until the head ends, then until the body is in.
    let mut len = 0;
    let total = loop {
        let n = socket.read(&mut buf[len..]).await?;
        if n == 0 {
            return Ok(());
        }
        len += n;
        match parse_head(&buf[..len]) {
            Ok(head) => break head.body_start + head.body_len,
            Err(HeadError::Incomplete) => {}
            Err(error) => return status_only(socket, error.status()).await,
        }
    };
    // parse_head bounds the head and the body, so `total` fits the buffer; check anyway.
    if total > buf.len() {
        return status_only(socket, 413).await;
    }
    while len < total {
        let n = socket.read(&mut buf[len..total]).await?;
        if n == 0 {
            return Ok(());
        }
        len += n;
    }
    // The head parsed above; this parse borrows the whole buffer for the path and the body.
    let Ok(head) = parse_head(&buf[..len]) else {
        return Ok(());
    };
    let body = core::str::from_utf8(&buf[head.body_start..total]).unwrap_or("");
    // The rate limit's key for this phone: its Wi-Fi address, or its address on the hotspot
    // when it has no lease (a phone set to a fixed address).
    let phone = match socket.remote_endpoint().map(|end| end.addr) {
        Some(IpAddress::Ipv4(addr)) => LEASES
            .lock(|leases| leases.borrow().get(&addr).copied())
            .map_or(PhoneKey::Ip(addr.octets()), PhoneKey::Mac),
        _ => PhoneKey::Ip([0, 0, 0, 0]),
    };
    let response = hub.lock().await.as_mut().map(|hub| {
        hub.handle(&Request {
            method: head.method,
            path: head.path,
            body,
            host: head.host,
            phone,
        })
    });
    let Some(response) = response else {
        return status_only(socket, 503).await;
    };
    let head = response_head(
        response.status,
        response.content_type,
        response.location,
        response.body.len(),
    );
    socket.write_all(head.as_bytes()).await?;
    socket.write_all(response.body.as_bytes()).await
}

async fn status_only(
    socket: &mut TcpSocket<'_>,
    status: u16,
) -> Result<(), embassy_net::tcp::Error> {
    socket
        .write_all(response_head(status, "", None, 0).as_bytes())
        .await
}
