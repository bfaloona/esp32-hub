//! A live source of mesh packets: a stock MeshCore companion node on the network.
//!
//! The node pushes each packet its radio hears to its one TCP client. The client crate
//! decodes the packet header into fields, so `rebuild` puts the bytes back together for
//! the hub's own parser.

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use hub_logic::Hub;
use meshcore_rs::events::{EventPayload, LogData, MeshPacketHeader};
use meshcore_rs::{EventType, MeshCore, PayloadType, RouteType};

/// The port of the stock Wi-Fi companion's TCP server.
pub const DEFAULT_NODE_PORT: u16 = 5000;

/// Split `host` or `host:port` into its two parts.
pub fn parse_address(address: &str) -> Result<(String, u16), String> {
    let (host, port) = match address.rsplit_once(':') {
        Some((host, port)) => (
            host,
            port.parse()
                .map_err(|_| format!("--node has a port that is not a number: {port}"))?,
        ),
        None => (address, DEFAULT_NODE_PORT),
    };
    if host.is_empty() {
        return Err("--node needs a host name or an address".to_string());
    }
    Ok((host.to_string(), port))
}

/// The packet as it came off the radio, from the fields the client crate decoded.
/// `None` when the crate found no header, or a payload type it does not know.
pub fn rebuild(header: &MeshPacketHeader, payload: &[u8]) -> Option<Vec<u8>> {
    if header.payload_type == PayloadType::Unknown {
        return None;
    }
    let route = header.route_type as u8;
    let first = route | ((header.payload_type as u8) << 2) | (header.payload_version << 6);
    let mut packet = vec![first];
    if matches!(
        header.route_type,
        RouteType::TransportFlood | RouteType::TransportDirect
    ) {
        packet.extend_from_slice(&header.transport_code?);
    }
    packet.push((header.path_hash_size.checked_sub(1)? << 6) | (header.path_len & 0x3f));
    packet.extend_from_slice(&header.path);
    packet.extend_from_slice(payload);
    Some(packet)
}

/// Connect to the node in a new thread and give each packet it hears to `on_packet`.
/// A lost connection is tried again, so the node can restart while the simulator runs.
pub fn spawn(host: String, port: u16, hub: Arc<Mutex<Hub>>, on_packet: fn(&Mutex<Hub>, &[u8])) {
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a single-thread runtime needs no system resource that can be missing");
        runtime.block_on(async {
            loop {
                match listen(&host, port, &hub, on_packet).await {
                    Ok(()) => println!("[node  ] the node closed the connection"),
                    Err(error) => println!("[node  ] {error}"),
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    });
}

const RETRY: Duration = Duration::from_secs(5);

/// How often `serve` asks the node a question. A node that loses power or Wi-Fi sends
/// no close, so only an unanswered question shows that it is gone.
const CHECK_EVERY: Duration = Duration::from_secs(30);

async fn listen(
    host: &str,
    port: u16,
    hub: &Arc<Mutex<Hub>>,
    on_packet: fn(&Mutex<Hub>, &[u8]),
) -> Result<(), String> {
    let node = MeshCore::tcp(host, port)
        .await
        .map_err(|error| error.to_string())?;
    let result = serve(&node, host, port, hub, on_packet).await;
    // The crate's read task holds the socket until the peer closes it. Close it here,
    // or each failed try leaves one socket open.
    let _ = node.disconnect().await;
    result
}

async fn serve(
    node: &MeshCore,
    host: &str,
    port: u16,
    hub: &Arc<Mutex<Hub>>,
    on_packet: fn(&Mutex<Hub>, &[u8]),
) -> Result<(), String> {
    let info = node
        .commands()
        .lock()
        .await
        .send_appstart()
        .await
        .map_err(|error| error.to_string())?;
    println!(
        "[node  ] connected to the MeshCore node \"{}\" at {host}:{port}",
        info.name
    );

    let hub = Arc::clone(hub);
    let handler_failed = Arc::new(AtomicBool::new(false));
    let failed = Arc::clone(&handler_failed);
    let _subscription = node
        .subscribe(EventType::LogData, HashMap::new(), move |event| {
            let EventPayload::LogData(LogData {
                header: Some(header),
                payload,
                ..
            }) = event.payload
            else {
                return;
            };
            let Some(packet) = rebuild(&header, &payload) else {
                return;
            };
            // The crate calls this inside its read task. A panic there ends the task
            // but leaves the connection marked as open, so catch it and reconnect.
            if catch_unwind(AssertUnwindSafe(|| on_packet(&hub, &packet))).is_err() {
                failed.store(true, Ordering::Relaxed);
            }
        })
        .await;

    let mut last_check = Instant::now();
    while node.is_connected().await {
        if handler_failed.load(Ordering::Relaxed) {
            return Err("the packet handler failed on a packet".to_string());
        }
        if last_check.elapsed() >= CHECK_EVERY {
            node.commands()
                .lock()
                .await
                .get_bat()
                .await
                .map_err(|error| format!("the node did not answer: {error}"))?;
            last_check = Instant::now();
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hub_logic::meshcore::{PUBLIC_CHANNEL_KEY, encode_advert, encode_group_text};
    use meshcore_rs::parsing::parse_mesh_packet_header;
    use rstest::rstest;

    fn round_trip(packet: &[u8]) -> Option<Vec<u8>> {
        let (header, payload) = parse_mesh_packet_header(packet)?;
        rebuild(&header, payload)
    }

    #[test]
    fn a_group_text_with_a_path_comes_back_byte_for_byte() {
        let packet =
            encode_group_text(&PUBLIC_CHANNEL_KEY, 1_700_000_000, "Wren", "hello", &[7, 9]);

        assert_eq!(round_trip(&packet), Some(packet));
    }

    #[test]
    fn an_advert_comes_back_byte_for_byte() {
        let packet = encode_advert(&[3; 32], 1_700_000_000, 1, "Tamsin");

        assert_eq!(round_trip(&packet), Some(packet));
    }

    #[test]
    fn a_transport_code_and_two_byte_path_hashes_come_back_byte_for_byte() {
        // Route type 0 (flood with a transport code), group text, one hop of two bytes.
        let packet = vec![0x14, 1, 2, 3, 4, 0x41, 0xaa, 0xbb, 0xc0, 0xff, 0xee];

        assert_eq!(round_trip(&packet), Some(packet));
    }

    #[rstest]
    #[case::the_default_port("hub-node.local", "hub-node.local", DEFAULT_NODE_PORT)]
    #[case::a_given_port("192.0.2.7:5001", "192.0.2.7", 5001)]
    fn an_address_gives_a_host_and_a_port(
        #[case] address: &str,
        #[case] host: &str,
        #[case] port: u16,
    ) {
        assert_eq!(parse_address(address), Ok((host.to_string(), port)));
    }

    #[rstest]
    #[case::no_host(":5000")]
    #[case::a_port_that_is_not_a_number("hub-node.local:web")]
    fn a_bad_address_is_an_error(#[case] address: &str) {
        assert!(parse_address(address).is_err());
    }
}
