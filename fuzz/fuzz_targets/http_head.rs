//! Feeds arbitrary bytes to the HTTP head parser and the form parser. A crash, a panic or a
//! hang is a bug: any phone on the hotspot can send the server any bytes.

#![no_main]

use libfuzzer_sys::fuzz_target;
use ohs_core::{form, http};

fuzz_target!(|data: &[u8]| {
    let Ok(head) = http::parse_head(data) else {
        return;
    };
    // `get`, not a slice: the input may end before the body its head announces.
    let body = data
        .get(head.body_start..head.body_start + head.body_len)
        .map_or("", |body| core::str::from_utf8(body).unwrap_or(""));
    let _ = form::field(body, "text");
});
