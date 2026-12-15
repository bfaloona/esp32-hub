//! The hotspot: an open Wi-Fi network of the board's own, addresses for phones (DHCP), and
//! the hub's pages over HTTP on port 80.
//!
//! Built on the esp-radio access point example at tag `esp-radio-v1.0.0-beta.1`
//! (esp-rs/esp-hal, `examples/wifi/embassy_access_point`, MIT or Apache-2.0).

use core::cell::RefCell;
use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use embassy_executor::Spawner;
use embassy_net::tcp::TcpSocket;
use embassy_net::{IpListenEndpoint, Ipv4Cidr, Runner, Stack, StackResources, StaticConfigV4};
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer};
use embedded_io_async::Write;
use esp_hal::peripherals::WIFI;
use esp_radio::wifi::ap::{AccessPointConfig, EventInfo};
use esp_radio::wifi::{Config, ControllerConfig, Interface, WifiController};
use hub_logic::http::{HeadError, MAX_BODY_BYTES, MAX_HEAD_BYTES, parse_head};
use hub_logic::{Hub, Request};
use log::{info, warn};
use static_cell::StaticCell;

pub type SharedHub = Mutex<CriticalSectionRawMutex, RefCell<Option<Hub>>>;

/// The network name. Open, no password (PD-8 in docs/roadmap.md keeps that the default).
const SSID: &str = "esp32-hub";
const ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);
/// Two phones can load a page at the same time; a third waits for a free task.
const WEB_TASKS: usize = 2;

/// Open the hotspot and start the network, DHCP and web tasks.
pub fn start(spawner: &Spawner, wifi: WIFI<'static>, seed: u64, hub: &'static SharedHub) {
    let config = Config::AccessPoint(
        AccessPointConfig::default().with_ssid(SSID.try_into().expect("SSID fits")),
    );
    let controller = WifiController::new(
        wifi,
        ControllerConfig::default().with_initial_config(config),
    )
    .expect("Wi-Fi starts");
    info!("[web   ] hotspot \"{SSID}\" open; pages at http://{ADDRESS}/");

    let net = embassy_net::Config::ipv4_static(StaticConfigV4 {
        address: Ipv4Cidr::new(ADDRESS, 24),
        gateway: Some(ADDRESS),
        dns_servers: Default::default(),
    });
    // One socket per web task, one for DHCP, one spare.
    static RESOURCES: StaticCell<StackResources<{ WEB_TASKS + 2 }>> = StaticCell::new();
    let (stack, runner) = embassy_net::new(
        Interface::access_point(),
        net,
        RESOURCES.init(StackResources::new()),
        seed,
    );

    spawner.spawn(watch_phones(controller).expect("task slot"));
    spawner.spawn(run_net(runner).expect("task slot"));
    spawner.spawn(run_dhcp(stack).expect("task slot"));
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
    use edge_dhcp::io::{self, DEFAULT_SERVER_PORT};
    use edge_dhcp::server::{Server, ServerOptions};
    use edge_nal::UdpBind;
    use edge_nal_embassy::{Udp, UdpBuffers};

    let mut buf = [0u8; 1500];
    let mut gateway = [Ipv4Addr::UNSPECIFIED];
    let buffers = UdpBuffers::<1, 1024, 1024, 10>::new();
    let udp = Udp::new(stack, &buffers);
    let mut socket = udp
        .bind(SocketAddr::V4(SocketAddrV4::new(
            Ipv4Addr::UNSPECIFIED,
            DEFAULT_SERVER_PORT,
        )))
        .await
        .expect("DHCP port binds");
    loop {
        if let Err(e) = io::server::run(
            &mut Server::<_, 16>::new_with_et(ADDRESS),
            &ServerOptions::new(ADDRESS, Some(&mut gateway)),
            &mut socket,
            &mut buf,
        )
        .await
        {
            warn!("[web   ] DHCP error: {e:?}");
        }
        Timer::after(Duration::from_millis(500)).await;
    }
}

/// Answer one request per connection, then close it.
#[embassy_executor::task(pool_size = WEB_TASKS)]
async fn serve(stack: Stack<'static>, hub: &'static SharedHub) {
    let mut rx = [0u8; 1536];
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
        if let Err(e) = answer(&mut socket, &mut request, hub).await {
            warn!("[web   ] connection error: {e:?}");
        }
        let _ = socket.flush().await;
        socket.close();
        Timer::after(Duration::from_millis(50)).await;
        socket.abort();
    }
}

async fn answer(
    socket: &mut TcpSocket<'_>,
    buf: &mut [u8],
    hub: &SharedHub,
) -> Result<(), embassy_net::tcp::Error> {
    let mut len = 0;
    let head = loop {
        let n = socket.read(&mut buf[len..]).await?;
        if n == 0 {
            return Ok(());
        }
        len += n;
        match parse_head(&buf[..len]) {
            Err(HeadError::Incomplete) if len < buf.len() => continue,
            Err(HeadError::Incomplete) | Err(HeadError::TooLarge) => {
                return status_only(socket, "413 Content Too Large").await;
            }
            Err(HeadError::Method) => return status_only(socket, "405 Method Not Allowed").await,
            Err(HeadError::Bad) => return status_only(socket, "400 Bad Request").await,
            Ok(head) => break (head.method, head.body_start, head.body_len),
        }
    };
    let (method, body_start, body_len) = head;
    while len < body_start + body_len {
        let n = socket.read(&mut buf[len..body_start + body_len]).await?;
        if n == 0 {
            return Ok(());
        }
        len += n;
    }
    // Parse again on the full buffer: the first parse borrowed it while it was still filling.
    let Ok(head) = parse_head(&buf[..len]) else {
        return Ok(());
    };
    let body = core::str::from_utf8(&buf[body_start..body_start + body_len]).unwrap_or("");
    let response = hub.lock(|cell| {
        cell.borrow_mut().as_mut().map(|hub| {
            hub.handle(&Request {
                method,
                path: head.path,
                body,
            })
        })
    });
    let Some(response) = response else {
        return status_only(socket, "503 Service Unavailable").await;
    };

    let mut header = alloc::format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        response.status,
        reason(response.status),
        response.content_type,
        response.body.len()
    );
    if let Some(location) = response.location {
        header.push_str("Location: ");
        header.push_str(location);
        header.push_str("\r\n");
    }
    header.push_str("\r\n");
    socket.write_all(header.as_bytes()).await?;
    socket.write_all(response.body.as_bytes()).await
}

async fn status_only(
    socket: &mut TcpSocket<'_>,
    status: &str,
) -> Result<(), embassy_net::tcp::Error> {
    let header =
        alloc::format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    socket.write_all(header.as_bytes()).await
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        303 => "See Other",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "",
    }
}
