//! Feeds arbitrary bytes to the captive-portal DNS answer. A crash, a panic or a hang is a bug:
//! any phone on the hotspot can send the DNS server any bytes.

#![no_main]

use core::net::Ipv4Addr;

use libfuzzer_sys::fuzz_target;
use ohs_core::dns::{self, MESSAGE_BYTES};

const ADDRESS: Ipv4Addr = Ipv4Addr::new(192, 168, 4, 1);

fuzz_target!(|data: &[u8]| {
    let mut out = [0u8; MESSAGE_BYTES];
    if let Some(len) = dns::answer(data, ADDRESS, &mut out) {
        // The caller sends `out[..len]`, so a longer length would panic there.
        assert!(len <= out.len(), "{len} bytes");
    }
});
