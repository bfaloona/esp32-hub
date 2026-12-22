//! The captive-portal DNS: every name a phone looks up resolves to the board, so the phone's
//! check for a captive network reaches the web server, which redirects it to the start page.
//! [`ohs_core::dns::answer`] builds each answer and decides which packets get none.

use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use core::sync::atomic::{AtomicU32, Ordering};

use edge_nal::{UdpBind, UdpReceive, UdpSend};
use edge_nal_embassy::{Udp, UdpBuffers};
use embassy_net::Stack;
use embassy_time::{Duration, Timer};
use log::{info, warn};
use ohs_core::dns::{MESSAGE_BYTES, answer};

/// Answers sent since start, for a firmware's periodic log line; single queries are not logged.
pub static DNS_ANSWERS: AtomicU32 = AtomicU32::new(0);

#[embassy_executor::task]
pub(crate) async fn run(stack: Stack<'static>, address: Ipv4Addr) {
    let buffers = UdpBuffers::<1, MESSAGE_BYTES, MESSAGE_BYTES, 4>::new();
    let udp = Udp::new(stack, &buffers);
    let mut socket = udp
        .bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 53)))
        .await
        .expect("DNS port binds");
    info!("[web   ] DNS on port 53 answers every name with {address}");

    let mut request = [0u8; MESSAGE_BYTES];
    let mut reply = [0u8; MESSAGE_BYTES];
    loop {
        let (len, phone) = match socket.receive(&mut request).await {
            Ok(received) => received,
            Err(e) => {
                warn!("[web   ] DNS receive error: {e:?}");
                Timer::after(Duration::from_millis(500)).await;
                continue;
            }
        };
        // A response (QR bit set), a malformed packet, or one whose answer does not fit gets
        // no reply.
        let Some(reply_len) = answer(&request[..len], address, &mut reply) else {
            continue;
        };
        match socket.send(phone, &reply[..reply_len]).await {
            Ok(()) => {
                DNS_ANSWERS.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => warn!("[web   ] DNS send error: {e:?}"),
        }
    }
}
