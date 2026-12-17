//! TST-4 in research/lora-hub/RT-12-meshcore-path-decision-brief.md: mc-air, read through this crate,
//! gives the same values as the hub's own parser for the hub's test packets.

use hub_logic::heard::Heard;
use hub_logic::meshcore::{
    PUBLIC_CHANNEL_KEY, encode_advert, encode_group_text, seal_group_payload,
};
use rstest::rstest;

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

/// Both parsers, on the same bytes.
fn both(bytes: &[u8]) -> ((u8, Heard), (u8, Heard)) {
    (hub_mcair::heard(bytes), hub_logic::meshcore::heard(bytes))
}

fn group(sender: &str, text: &str, hops: usize) -> Vec<u8> {
    encode_group_text(
        &PUBLIC_CHANNEL_KEY,
        1_765_000_000,
        sender,
        text,
        &vec![0x11; hops],
    )
}

fn plain(text: &[u8], flags: u8) -> Vec<u8> {
    let mut plain = 1_765_000_000u32.to_le_bytes().to_vec();
    plain.push(flags);
    plain.extend_from_slice(text);
    seal_group_payload(&PUBLIC_CHANNEL_KEY, &plain, &[])
}

/// An advert with the given app data (flags, then the optional fields).
fn advert_with(app: &[u8]) -> Vec<u8> {
    let mut bytes = encode_advert(&[0x37; 32], 1_765_000_000, 1, "x");
    // encode_advert ends with the flags byte and the one-byte name.
    bytes.truncate(bytes.len() - 2);
    bytes.extend_from_slice(app);
    bytes
}

fn long_name() -> Vec<u8> {
    let mut app = vec![0x81];
    app.extend_from_slice(&[b'n'; 40]);
    app
}

#[rstest]
// A real capture from the README of michaelhart/meshcore-decoder (MIT), not this crate's encoder.
#[case::a_real_capture(hex(
    "150011C3C1354D619BAE9590E4D177DB7EEAF982F5BDCF78005D75157D9535FA90178F785D"
))]
#[case::a_message(group("Juniper", "Water at the north trailhead", 0))]
#[case::three_hops(group("Cedar", "Road open", 3))]
#[case::emoji(group("🌲 Tree", "☁️ later", 1))]
#[case::the_longest_text(group("Marlow", &"x".repeat(150), 0))]
#[case::markup_in_the_text(group("<b>", "<script>alert(1)</script>", 0))]
#[case::no_sender(plain(b"just text", 0))]
#[case::invalid_utf8(plain(b"Ridge: \xff\xfe ok", 0))]
#[case::not_plain_text(plain(b"Ridge: signed", 1 << 2))]
#[case::other_channel(encode_group_text(&[7; 16], 1, "a", "b", &[]))]
#[case::an_advert(encode_advert(&[0x21; 32], 1_765_000_000, 2, "Hilltop Repeater"))]
#[case::a_chat_node(encode_advert(&[0x34; 32], 1_765_000_000, 1, "Juniper"))]
#[case::an_unknown_type(encode_advert(&[0x35; 32], 1_765_000_000, 9, "Odd"))]
#[case::a_name_with_markup(encode_advert(&[0x36; 32], 1_765_000_000, 1, "<i>x</i>"))]
// MeshCore reads at most 32 bytes of advert data, so both cut this name to 31 bytes.
#[case::a_name_past_32_bytes(advert_with(&long_name()))]
#[case::no_advert_data(advert_with(&[]))]
// The location flag is set but only 3 of its 8 bytes are there.
#[case::a_cut_location(advert_with(&[0x91, 1, 2, 3]))]
fn same_values(#[case] bytes: Vec<u8>) {
    let (ours, theirs) = both(&bytes);
    assert_eq!(ours, theirs);
}

#[test]
fn a_damaged_check_code_is_dropped_by_both() {
    let mut bytes = group("Juniper", "hello", 0);
    let mac = 2 + 1; // header, path length, channel hash
    bytes[mac] ^= 0xff;
    let (ours, theirs) = both(&bytes);
    assert_eq!(ours, theirs);
    assert!(matches!(ours.1, Heard::Dropped(_)));
}

#[test]
fn a_cut_packet_is_dropped_by_both() {
    let whole = group("Juniper", "hello", 2);
    for len in 0..whole.len() {
        let (ours, theirs) = both(&whole[..len]);
        assert!(
            matches!(ours.1, Heard::Dropped(_)) && matches!(theirs.1, Heard::Dropped(_)),
            "cut to {len} bytes: {ours:?} and {theirs:?}"
        );
    }
}

#[test]
fn a_packet_type_the_hub_does_not_read() {
    // An ACK (type 3) on a flood route: four bytes of checksum.
    let bytes = [(3 << 2) | 1, 0, 1, 2, 3, 4];
    let (ours, theirs) = both(&bytes);
    assert_eq!(ours, theirs);
    assert_eq!(ours.1, Heard::Other(3));
}

#[test]
fn a_cut_advert_is_dropped_by_both() {
    let (ours, theirs) = both(&advert_with(&[0x91, 1, 2, 3]));
    assert!(matches!(ours.1, Heard::Dropped(_)), "{ours:?}");
    assert!(matches!(theirs.1, Heard::Dropped(_)), "{theirs:?}");
}
