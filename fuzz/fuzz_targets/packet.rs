//! Feeds arbitrary bytes to the hub the way the radio does. A crash, a panic or a hang is a bug:
//! anyone in radio range can send the hub any bytes.

#![no_main]

use hub_logic::meshcore::{PUBLIC_CHANNEL_KEY, parse, seal_group_payload};
use hub_logic::{Config, Hub, Request};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // 1. The bytes as a whole packet. This covers the header, the path and the advert.
    let _ = parse(data, &PUBLIC_CHANNEL_KEY);

    // 2. The bytes as the inside of a public channel message. A fuzzer cannot guess the
    //    check code, and a sender can compute it, so the target computes it as well.
    let sealed = seal_group_payload(&PUBLIC_CHANNEL_KEY, data, &[]);
    let _ = parse(&sealed, &PUBLIC_CHANNEL_KEY);

    // 3. Both packets through the whole hub: the store, the event log and the pages
    //    that show mesh text.
    let mut hub = Hub::new(Config {
        simulated: false,
        teaching: true,
    });
    hub.on_packet(data);
    hub.on_packet(&sealed);
    for path in ["/messages", "/status", "/debug"] {
        let _ = hub.handle(&Request::get(path));
    }
    let _ = hub.screen_lines();
});
