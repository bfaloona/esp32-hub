//! The captive-portal DNS: every name a phone looks up resolves to the hub, so the phone's
//! check for a captive network reaches the hub's web server and the phone shows its sign-in
//! sheet with the hub's start page.
//!
//! `edge_captive::reply` builds each answer: an A question gets the hub's address, any other
//! type gets no records, and a packet that is not DNS gets no answer.

use core::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use core::sync::atomic::{AtomicU32, Ordering};
use core::time::Duration as CoreDuration;

use edge_nal::{UdpBind, UdpReceive, UdpSend};
use edge_nal_embassy::{Udp, UdpBuffers};
use embassy_net::Stack;
use embassy_time::{Duration, Timer};
use log::{info, warn};

use crate::web::ADDRESS;

/// Answers sent since start. The 60 s heap log line prints it; single queries are not logged.
pub static ANSWERS: AtomicU32 = AtomicU32::new(0);

/// A short time to live: a phone that leaves the hotspot should not keep the hub's address
/// for real names for long.
const TTL: CoreDuration = CoreDuration::from_secs(30);
/// A plain DNS message over UDP is at most 512 bytes (RFC 1035 § 4.2.1).
const MESSAGE_BYTES: usize = 512;

#[embassy_executor::task]
pub async fn run(stack: Stack<'static>) {
    let buffers = UdpBuffers::<1, MESSAGE_BYTES, MESSAGE_BYTES, 4>::new();
    let udp = Udp::new(stack, &buffers);
    let mut socket = udp
        .bind(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 53)))
        .await
        .expect("DNS port binds");
    info!("[web   ] DNS on port 53 answers every name with {ADDRESS}");

    let mut request = [0u8; MESSAGE_BYTES];
    let mut answer = [0u8; MESSAGE_BYTES];
    loop {
        let (len, phone) = match socket.receive(&mut request).await {
            Ok(received) => received,
            Err(e) => {
                warn!("[web   ] DNS receive error: {e:?}");
                Timer::after(Duration::from_millis(500)).await;
                continue;
            }
        };
        // `reply` does not check the QR bit (RFC 1035 § 4.1.1, the top bit of byte 2). Answering
        // a response could start a loop with another DNS server, so only questions get a reply.
        if request[..len].get(2).is_none_or(|flags| flags & 0x80 != 0) {
            continue;
        }
        // A malformed packet, or one whose answer does not fit, gets no reply.
        let Ok(answer_len) =
            edge_captive::reply(&request[..len], &ADDRESS.octets(), TTL, &mut answer)
        else {
            continue;
        };
        match socket.send(phone, &answer[..answer_len]).await {
            Ok(()) => {
                ANSWERS.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => warn!("[web   ] DNS send error: {e:?}"),
        }
    }
}
