//! A live source of mesh packets: a stock MeshCore companion node on the network.
//!
//! The node pushes each packet its radio hears to its one TCP client. The client crate
//! decodes the packet header into fields, so `rebuild` puts the bytes back together for
//! the hub's own parser.

use std::thread;
use std::time::Duration;

use meshcore_rs::events::{EventPayload, LogData, MeshPacketHeader};
use meshcore_rs::{EventType, MeshCore, PayloadType, RouteType};
use tokio::sync::broadcast::error::RecvError;

/// The port of the stock Wi-Fi companion's TCP server.
pub const DEFAULT_NODE_PORT: u16 = 5000;

/// Split `host` or `host:port` into its two parts. An IPv6 address has colons of its
/// own: it takes a port only in the form `[address]:port`, and the host comes back in
/// brackets, as the connect call needs it.
pub fn parse_address(address: &str) -> Result<(String, u16), String> {
    let (host, port) = if let Some((inside, after)) = address
        .strip_prefix('[')
        .and_then(|rest| rest.split_once(']'))
    {
        (format!("[{inside}]"), after.strip_prefix(':'))
    } else if address.matches(':').count() > 1 {
        (format!("[{address}]"), None)
    } else {
        match address.rsplit_once(':') {
            Some((host, port)) => (host.to_string(), Some(port)),
            None => (address.to_string(), None),
        }
    };
    let port = match port {
        Some(port) => port
            .parse()
            .map_err(|_| format!("--node has a port that is not a number: {port}"))?,
        None => DEFAULT_NODE_PORT,
    };
    if host.is_empty() || host == "[]" {
        return Err("--node needs a host name or an address".to_string());
    }
    Ok((host, port))
}

/// The packet as it came off the radio, from the fields the client crate decoded.
/// `None` when the crate found no header, or a payload type it does not know.
pub fn rebuild(header: &MeshPacketHeader, payload: &[u8]) -> Option<Vec<u8>> {
    if header.payload_type == PayloadType::Unknown {
        return None;
    }
    let route = header.route_type as u8;
    let first = route | ((header.payload_type as u8) << 2) | (header.payload_version << 6);
    let mut packet = Vec::with_capacity(6 + header.path.len() + payload.len());
    packet.push(first);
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
pub fn spawn(host: String, port: u16, on_packet: impl Fn(&[u8]) + Send + 'static) {
    thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a single-thread runtime needs no system resource that can be missing");
        runtime.block_on(async {
            loop {
                match listen(&host, port, &on_packet).await {
                    Ok(()) => println!("[node  ] the node closed the connection"),
                    Err(error) => println!("[node  ] {error}"),
                }
                tokio::time::sleep(RETRY).await;
            }
        });
    });
}

const RETRY: Duration = Duration::from_secs(5);
const CONNECT_LIMIT: Duration = Duration::from_secs(5);

/// How long the node can stay silent before `serve` asks it a question. A node that
/// loses power or Wi-Fi sends no close, so only an unanswered question shows that it
/// is gone.
const QUIET_LIMIT: Duration = Duration::from_secs(30);

async fn listen(host: &str, port: u16, on_packet: &impl Fn(&[u8])) -> meshcore_rs::Result<()> {
    // Without a limit, a node with no power holds each try for the system's TCP
    // timeout, which is more than a minute.
    let node = tokio::time::timeout(CONNECT_LIMIT, MeshCore::tcp(host, port))
        .await
        .map_err(|_| meshcore_rs::Error::Timeout(format!("a connection to {host}:{port}")))??;
    let result = serve(&node, host, port, on_packet).await;
    // The crate's read task holds the socket until the peer closes it. Close it here,
    // or each failed try leaves one socket open.
    let _ = node.disconnect().await;
    result
}

async fn serve(
    node: &MeshCore,
    host: &str,
    port: u16,
    on_packet: &impl Fn(&[u8]),
) -> meshcore_rs::Result<()> {
    // A receiver, not a subscription callback: the crate runs a callback inside its
    // read task, and a panic there ends the task with the connection marked as open.
    let mut events = node.dispatcher().receiver();
    let info = node.commands().lock().await.send_appstart().await?;
    println!(
        "[node  ] connected to the MeshCore node \"{}\" at {host}:{port}",
        info.name
    );

    loop {
        let event = match tokio::time::timeout(QUIET_LIMIT, events.recv()).await {
            Ok(Ok(event)) => event,
            // The receiver fell behind and lost old events. Go on with the newest.
            Ok(Err(RecvError::Lagged(_))) => continue,
            Ok(Err(RecvError::Closed)) => return Ok(()),
            Err(_quiet) => {
                node.commands().lock().await.get_bat().await?;
                continue;
            }
        };
        match event.payload {
            EventPayload::LogData(LogData {
                header: Some(header),
                payload,
                ..
            }) => {
                if let Some(packet) = rebuild(&header, &payload) {
                    on_packet(&packet);
                }
            }
            _ if event.event_type == EventType::Disconnected => return Ok(()),
            _ => {}
        }
    }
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
    #[case::ipv6("2001:db8::7", "[2001:db8::7]", DEFAULT_NODE_PORT)]
    #[case::ipv6_in_brackets("[2001:db8::7]", "[2001:db8::7]", DEFAULT_NODE_PORT)]
    #[case::ipv6_with_a_port("[2001:db8::7]:5001", "[2001:db8::7]", 5001)]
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
    #[case::empty_brackets("[]:5000")]
    fn a_bad_address_is_an_error(#[case] address: &str) {
        assert!(parse_address(address).is_err());
    }
}
