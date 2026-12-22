//! Addresses for phones, and the lease list the web tasks read to tell phones apart.

use core::cell::RefCell;
use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};

use embassy_net::Stack;
use embassy_sync::blocking_mutex::Mutex;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_time::{Duration, Timer};
use log::warn;
use ohs_core::leases::{Leases, ack_lease};

/// Addresses the DHCP server holds at once; the lease list below has the same room.
const MAX_LEASES: usize = 16;

/// Each phone's address on the hotspot and its Wi-Fi address, from the DHCP server's
/// acknowledgements. An app that limits posts can key a phone by its Wi-Fi address, which a
/// new address does not change.
pub(crate) static LEASES: Mutex<CriticalSectionRawMutex, RefCell<Leases<MAX_LEASES>>> =
    Mutex::new(RefCell::new(Leases::new()));

#[embassy_executor::task]
pub(crate) async fn run(stack: Stack<'static>, address: Ipv4Addr) {
    use edge_dhcp::io::DEFAULT_SERVER_PORT;
    use edge_dhcp::server::{Server, ServerOptions};
    use edge_nal::UdpBind;
    use edge_nal_embassy::{Udp, UdpBuffers};

    let mut buf = [0u8; 1500];
    let mut gateway = [Ipv4Addr::UNSPECIFIED];
    // The board is the phones' DNS server: its answers send their captive-network checks to
    // the web server. Option 114 (RFC 8910) is left out: it must name an HTTPS API (RFC 8908).
    let mut options = ServerOptions::new(address, Some(&mut gateway));
    let dns = [address];
    options.dns = &dns;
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
    let mut server = Server::<_, MAX_LEASES>::new_with_et(address);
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
        if let Some((ip, mac)) = ack_lease(data) {
            LEASES.lock(|leases| leases.borrow_mut().record(ip, mac));
        }
        self.0.send(remote, data).await
    }
}
