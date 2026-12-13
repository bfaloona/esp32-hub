//! Feeds arbitrary bytes to the hub the way the radio does. A crash, a panic or a hang is a bug:
//! anyone in radio range can send the hub any bytes.

#![no_main]

use hub_logic::meshcore::{PUBLIC_CHANNEL_KEY, parse, seal_group_payload};
use hub_logic::pages::MAX_PAGE_BYTES;
use hub_logic::{Config, Hub, Request};
use libfuzzer_sys::fuzz_target;

/// Give the hub the bytes as a packet, then as the inside of a public channel message.
/// A fuzzer cannot guess the check code, and a sender can compute it, so the target
/// computes it as well.
fn feed(hub: &mut Hub, bytes: &[u8]) {
    let _ = parse(bytes, &PUBLIC_CHANNEL_KEY);
    hub.on_packet(bytes);
    hub.on_packet(&seal_group_payload(&PUBLIC_CHANNEL_KEY, bytes, &[]));
}

fuzz_target!(|data: &[u8]| {
    let mut hub = Hub::new(Config {
        simulated: false,
        teaching: true,
    });

    // 1. The whole input as one packet. The seeds are whole packets.
    feed(&mut hub, data);

    // 2. The input as a series of packets, each a length byte and then that many bytes,
    //    into the same hub. Many packets reach what one cannot: a full store that drops
    //    its oldest message, a full node list, copies of a stored message, the event ring.
    let mut rest = data;
    let mut uptime_s = 0;
    while let Some((&len, tail)) = rest.split_first() {
        let (packet, tail) = tail.split_at(usize::from(len).min(tail.len()));
        uptime_s += 1;
        hub.tick(uptime_s);
        feed(&mut hub, packet);
        rest = tail;
    }

    // 3. The pages that show mesh text must stay within the page limit, whatever was stored.
    for path in ["/messages", "/status", "/debug"] {
        let body = hub.handle(&Request::get(path)).body;
        assert!(body.len() <= MAX_PAGE_BYTES, "{path}: {} bytes", body.len());
        assert!(
            body.capacity() <= MAX_PAGE_BYTES,
            "{path}: {} capacity",
            body.capacity()
        );
    }
    let _ = hub.screen_lines();
});
