//! MeshCore packet parsing: the two packet types the hub needs, read from real bytes.
//!
//! Format source: meshcore-dev/MeshCore `docs/packet_format.md` and `docs/payloads.md`.
//! See `research/RT-4-meshcore-rust-reuse.md` for the commit, the key and the test packets.

use alloc::borrow::Cow;
use alloc::string::String;
#[cfg(any(test, feature = "sim"))]
use alloc::vec::Vec;

use aes::Aes128;
use aes::cipher::{BlockCipherDecrypt, KeyInit};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::text::{Kind, neutralize};

/// The key of the MeshCore public channel. It is public by design.
pub const PUBLIC_CHANNEL_KEY: [u8; 16] = [
    0x8b, 0x33, 0x87, 0xe9, 0xc5, 0xcd, 0xea, 0x6a, 0xc9, 0xe5, 0xed, 0xba, 0xa1, 0x15, 0xcd, 0x72,
];

/// One radio setting with where the value came from. The hub shows these on /debug.
pub struct RadioSetting {
    pub name: &'static str,
    pub value: &'static str,
    pub source: &'static str,
}

const PRESET_SOURCE: &str = "MeshCore app preset \"USA\", api.meshcore.nz, read 2026-12-12";
const UPSTREAM_SOURCE: &str = "MeshCore source, CustomSX1262.h";

/// MeshCore radio settings in use in the US. POC-1b must check the preset again.
pub const US_RADIO_SETTINGS: [RadioSetting; 6] = [
    RadioSetting {
        name: "Frequency",
        value: "910.525 MHz",
        source: PRESET_SOURCE,
    },
    RadioSetting {
        name: "Spreading factor",
        value: "7",
        source: PRESET_SOURCE,
    },
    RadioSetting {
        name: "Bandwidth",
        value: "62.5 kHz",
        source: PRESET_SOURCE,
    },
    RadioSetting {
        name: "Coding rate",
        value: "4/5",
        source: PRESET_SOURCE,
    },
    RadioSetting {
        name: "Sync word",
        value: "0x12 (private)",
        source: UPSTREAM_SOURCE,
    },
    RadioSetting {
        name: "Preamble",
        value: "16 symbols",
        source: UPSTREAM_SOURCE,
    },
];

const PAYLOAD_TYPE_ADVERT: u8 = 0x04;
const PAYLOAD_TYPE_GROUP_TEXT: u8 = 0x05;
const MAC_SIZE: usize = 2;
const BLOCK_SIZE: usize = 16;
const PUBLIC_KEY_SIZE: usize = 32;
const SIGNATURE_SIZE: usize = 64;

/// The longest node or sender name the hub keeps, in bytes. Upstream holds a name in
/// `MAX_ADVERT_DATA_SIZE` (32) bytes, `src/MeshCore.h` in meshcore-dev/MeshCore.
pub const MAX_NAME_BYTES: usize = 32;
/// The longest message text the hub keeps, in bytes. Upstream's group data is at most
/// `MAX_GROUP_DATA_LENGTH` (165) bytes, 5 of them timestamp and flags.
pub const MAX_TEXT_BYTES: usize = 160;

/// Keep at most `max` bytes of `text`, cut on a character boundary, with no spare capacity.
/// The cap applies after decoding: each invalid byte from the radio becomes 3 bytes.
fn capped(text: &str, max: usize) -> String {
    String::from(&text[..text.floor_char_boundary(max)])
}

/// Text from the radio up to its first zero byte, which ends it. Invalid UTF-8 becomes U+FFFD.
fn text_before_zero(bytes: &[u8]) -> Cow<'_, str> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end])
}

#[derive(Debug, PartialEq, Eq)]
pub enum Payload {
    GroupText(GroupText),
    Advert(Advert),
    /// A packet type the hub does not read. The value is the MeshCore payload type.
    Other(u8),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Packet {
    /// How many repeaters passed the packet on before the hub heard it.
    pub hops: u8,
    pub payload: Payload,
}

#[derive(Debug, PartialEq, Eq)]
pub struct GroupText {
    /// Unix time from the sender's clock. Not verified.
    pub sent_unix: u32,
    /// The name the sender typed. Not verified: group messages carry no signature.
    pub sender: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Chat,
    Repeater,
    RoomServer,
    Sensor,
    Unknown,
}

impl NodeKind {
    pub fn label(self) -> &'static str {
        match self {
            NodeKind::Chat => "chat node",
            NodeKind::Repeater => "repeater",
            NodeKind::RoomServer => "room server",
            NodeKind::Sensor => "sensor",
            NodeKind::Unknown => "unknown type",
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Advert {
    pub public_key: [u8; PUBLIC_KEY_SIZE],
    pub kind: NodeKind,
    /// Empty when the advert has no name.
    pub name: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ParseError {
    /// The packet ends before a field that must be there.
    TooShort,
    /// A group text for a channel other than the public channel.
    OtherChannel,
    /// The check code does not match: wrong key or damaged packet.
    BadMac,
    /// The encrypted part is not a whole number of cipher blocks.
    BadLength,
    /// A group message that is not plain text.
    NotPlainText,
    /// A payload version or path hash size the hub does not know.
    Unsupported,
}

impl ParseError {
    pub fn explain(&self) -> &'static str {
        match self {
            ParseError::TooShort => "the packet is cut short",
            ParseError::OtherChannel => "it is for a channel the hub has no key for",
            ParseError::BadMac => "its check code does not match the public channel key",
            ParseError::BadLength => "its encrypted part has the wrong length",
            ParseError::NotPlainText => "it is not a plain text message",
            ParseError::Unsupported => "it uses a packet format the hub does not know",
        }
    }
}

/// Read one packet as it comes off the radio.
pub fn parse(bytes: &[u8], channel_key: &[u8; 16]) -> Result<Packet, ParseError> {
    let (&header, rest) = bytes.split_first().ok_or(ParseError::TooShort)?;
    let route_type = header & 0x03;
    let payload_type = (header >> 2) & 0x0f;
    // Only payload version 0 is defined. A later version has a different layout.
    if header >> 6 != 0 {
        return Err(ParseError::Unsupported);
    }

    // Route types 0 and 3 carry 4 bytes of transport codes before the path.
    let rest = if route_type == 0 || route_type == 3 {
        rest.get(4..).ok_or(ParseError::TooShort)?
    } else {
        rest
    };

    let (&path_len, rest) = rest.split_first().ok_or(ParseError::TooShort)?;
    let path_entries = path_len & 0x3f;
    let hash_size = usize::from(path_len >> 6) + 1;
    if hash_size == 4 {
        return Err(ParseError::Unsupported);
    }
    let payload = rest
        .get(usize::from(path_entries) * hash_size..)
        .ok_or(ParseError::TooShort)?;
    // On a flood route (types 0 and 1) the path lists the repeaters passed so far. On a
    // direct route it lists the way still to go, which says nothing about hops.
    let hops = if route_type <= 1 { path_entries } else { 0 };

    let payload = match payload_type {
        PAYLOAD_TYPE_GROUP_TEXT => Payload::GroupText(parse_group_text(payload, channel_key)?),
        PAYLOAD_TYPE_ADVERT => Payload::Advert(parse_advert(payload)?),
        other => Payload::Other(other),
    };
    Ok(Packet { hops, payload })
}

/// The first byte of SHA-256 of the key. It tells receivers which channel a message is for.
fn channel_hash(channel_key: &[u8; 16]) -> u8 {
    Sha256::digest(channel_key)[0]
}

/// The first two bytes of HMAC-SHA256 over the ciphertext.
fn mac(channel_key: &[u8; 16], ciphertext: &[u8]) -> [u8; MAC_SIZE] {
    // MeshCore keeps channel keys in a 32-byte field and uses all of it as the HMAC key,
    // so a 16-byte key is followed by 16 zero bytes.
    let mut hmac_key = [0u8; 32];
    hmac_key[..16].copy_from_slice(channel_key);
    let mut hmac =
        Hmac::<Sha256>::new_from_slice(&hmac_key).expect("HMAC accepts a key of any length");
    hmac.update(ciphertext);
    let digest = hmac.finalize().into_bytes();
    [digest[0], digest[1]]
}

fn parse_group_text(payload: &[u8], channel_key: &[u8; 16]) -> Result<GroupText, ParseError> {
    let (&hash, rest) = payload.split_first().ok_or(ParseError::TooShort)?;
    if hash != channel_hash(channel_key) {
        return Err(ParseError::OtherChannel);
    }
    let (packet_mac, ciphertext) = rest
        .split_at_checked(MAC_SIZE)
        .ok_or(ParseError::TooShort)?;
    if ciphertext.is_empty() || ciphertext.len() % BLOCK_SIZE != 0 {
        return Err(ParseError::BadLength);
    }
    if packet_mac != mac(channel_key, ciphertext) {
        return Err(ParseError::BadMac);
    }

    // AES-128 in ECB mode: each 16-byte block is decrypted on its own.
    let cipher = Aes128::new(channel_key.into());
    let mut plain = ciphertext.to_vec();
    for block in plain.as_chunks_mut::<BLOCK_SIZE>().0 {
        cipher.decrypt_block(block.into());
    }

    // Plaintext: timestamp (4 bytes, little endian), flags (1 byte), text, zero padding.
    let (timestamp, rest) = plain.split_at_checked(4).ok_or(ParseError::TooShort)?;
    let (&flags, text) = rest.split_first().ok_or(ParseError::TooShort)?;
    if flags >> 2 != 0 {
        return Err(ParseError::NotPlainText);
    }
    let text = text_before_zero(text);
    let (sender, text) = text.split_once(": ").unwrap_or(("", &text));
    let sender = neutralize(sender, Kind::Line);
    let text = neutralize(text, Kind::Message);
    let (sender, text) = (
        capped(&sender, MAX_NAME_BYTES),
        capped(&text, MAX_TEXT_BYTES),
    );
    Ok(GroupText {
        sent_unix: u32::from_le_bytes(timestamp.try_into().expect("4 bytes")),
        sender,
        text,
    })
}

/// Read an advert. The signature is not checked in POC-1, so a node name is a claim, not a fact.
fn parse_advert(payload: &[u8]) -> Result<Advert, ParseError> {
    let (public_key, rest) = payload
        .split_at_checked(PUBLIC_KEY_SIZE)
        .ok_or(ParseError::TooShort)?;
    let app_data = rest.get(4 + SIGNATURE_SIZE..).ok_or(ParseError::TooShort)?;

    let mut name = String::new();
    let mut kind = NodeKind::Unknown;
    if let Some((&flags, mut rest)) = app_data.split_first() {
        kind = match flags & 0x0f {
            1 => NodeKind::Chat,
            2 => NodeKind::Repeater,
            3 => NodeKind::RoomServer,
            4 => NodeKind::Sensor,
            _ => NodeKind::Unknown,
        };
        // Optional fields before the name: location (8 bytes), two reserved fields (2 bytes each).
        for (flag, size) in [(0x10, 8), (0x20, 2), (0x40, 2)] {
            if flags & flag != 0 {
                rest = rest.get(size..).ok_or(ParseError::TooShort)?;
            }
        }
        if flags & 0x80 != 0 {
            name = capped(
                &neutralize(&text_before_zero(rest), Kind::Line),
                MAX_NAME_BYTES,
            );
        }
    }
    Ok(Advert {
        public_key: public_key.try_into().expect("32 bytes"),
        kind,
        name,
    })
}

/// Build a group text packet. Only the simulator and the tests use this: the hub has no
/// transmit path in POC-1.
#[cfg(any(test, feature = "sim"))]
pub fn encode_group_text(
    channel_key: &[u8; 16],
    sent_unix: u32,
    sender: &str,
    text: &str,
    path: &[u8],
) -> Vec<u8> {
    let mut plain = Vec::new();
    plain.extend_from_slice(&sent_unix.to_le_bytes());
    plain.push(0); // flags: plain text
    plain.extend_from_slice(sender.as_bytes());
    plain.extend_from_slice(b": ");
    plain.extend_from_slice(text.as_bytes());
    seal_group_payload(channel_key, &plain, path)
}

/// Encrypt any bytes as a group packet with a valid check code. The fuzz target uses this:
/// the public channel key is public, so anyone can make the hub decrypt bytes of their choice.
#[cfg(any(test, feature = "sim"))]
pub fn seal_group_payload(channel_key: &[u8; 16], plain: &[u8], path: &[u8]) -> Vec<u8> {
    use aes::cipher::BlockCipherEncrypt;

    let mut plain = plain.to_vec();
    plain.resize(plain.len().next_multiple_of(BLOCK_SIZE), 0);

    let cipher = Aes128::new(channel_key.into());
    for block in plain.as_chunks_mut::<BLOCK_SIZE>().0 {
        cipher.encrypt_block(block.into());
    }

    // Header: flood route (1), group text payload type, payload version 0.
    let mut packet = alloc::vec![(PAYLOAD_TYPE_GROUP_TEXT << 2) | 0x01, path.len() as u8];
    packet.extend_from_slice(path);
    packet.push(channel_hash(channel_key));
    packet.extend_from_slice(&mac(channel_key, &plain));
    packet.extend_from_slice(&plain);
    packet
}

/// Build an advert packet with an all-zero signature. Simulator and tests only.
#[cfg(any(test, feature = "sim"))]
pub fn encode_advert(public_key: &[u8; 32], sent_unix: u32, kind: u8, name: &str) -> Vec<u8> {
    let mut packet = alloc::vec![(PAYLOAD_TYPE_ADVERT << 2) | 0x01, 0];
    packet.extend_from_slice(public_key);
    packet.extend_from_slice(&sent_unix.to_le_bytes());
    packet.extend_from_slice(&[0; SIGNATURE_SIZE]);
    packet.push(0x80 | kind);
    packet.extend_from_slice(name.as_bytes());
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
            .collect()
    }

    // A real capture published in the README of michaelhart/meshcore-decoder (MIT).
    // It was not made by this crate's encoder.
    const REAL_GROUP_TEXT: &str =
        "150011C3C1354D619BAE9590E4D177DB7EEAF982F5BDCF78005D75157D9535FA90178F785D";

    #[test]
    fn parses_a_real_public_channel_message() {
        let packet = parse(&hex(REAL_GROUP_TEXT), &PUBLIC_CHANNEL_KEY).unwrap();
        assert_eq!(packet.hops, 0);
        let Payload::GroupText(message) = packet.payload else {
            panic!("not a group text");
        };
        assert_eq!(message.sent_unix, 1_758_484_279);
        assert_eq!(message.sender, "🌲 Tree");
        assert_eq!(message.text, "☁️");
    }

    // Synthetic: a real advert carries its owner's name and key, which stay out of this
    // repo. The parser was checked once by hand against the real advert in the same README.
    #[test]
    fn parses_an_advert_with_a_location() {
        let mut packet = encode_advert(&[0xab; 32], 1, 2, "");
        packet.pop(); // drop the flags byte, then write one with a location and a name
        packet.push(0x80 | 0x10 | 2);
        packet.extend_from_slice(&[0; 8]);
        packet.extend_from_slice("Cedar Relay".as_bytes());

        let Payload::Advert(advert) = parse(&packet, &PUBLIC_CHANNEL_KEY).unwrap().payload else {
            panic!("not an advert");
        };
        assert_eq!(advert.public_key, [0xab; 32]);
        assert_eq!(advert.kind, NodeKind::Repeater);
        assert_eq!(advert.name, "Cedar Relay");
    }

    #[test]
    fn rejects_a_packet_with_a_damaged_check_code() {
        let mut damaged = hex(REAL_GROUP_TEXT);
        *damaged.last_mut().unwrap() ^= 1;
        assert_eq!(
            parse(&damaged, &PUBLIC_CHANNEL_KEY),
            Err(ParseError::BadMac)
        );
    }

    #[test]
    fn rejects_a_message_for_another_channel() {
        let other_key = [7u8; 16];
        let foreign = encode_group_text(&other_key, 1, "Wren", "hello", &[]);
        assert_eq!(
            parse(&foreign, &PUBLIC_CHANNEL_KEY),
            Err(ParseError::OtherChannel)
        );
    }

    #[test]
    fn rejects_a_packet_cut_short_at_any_length() {
        let whole = hex(REAL_GROUP_TEXT);
        for cut in 0..whole.len() {
            assert!(
                parse(&whole[..cut], &PUBLIC_CHANNEL_KEY).is_err(),
                "the first {cut} bytes parsed"
            );
        }
    }

    /// A public channel message that three repeaters passed on.
    fn flood_packet() -> Vec<u8> {
        encode_group_text(&PUBLIC_CHANNEL_KEY, 1, "Wren", "hello", &[1, 2, 3])
    }

    #[test]
    fn a_flood_route_gives_its_hop_count() {
        assert_eq!(parse(&flood_packet(), &PUBLIC_CHANNEL_KEY).unwrap().hops, 3);
    }

    #[test]
    fn a_direct_route_has_no_hop_count() {
        let mut direct = flood_packet();
        direct[0] = (direct[0] & !0x03) | 0x02;
        assert_eq!(parse(&direct, &PUBLIC_CHANNEL_KEY).unwrap().hops, 0);
    }

    #[test]
    fn rejects_a_later_format_version() {
        let mut later_version = flood_packet();
        later_version[0] |= 0x40;
        assert_eq!(
            parse(&later_version, &PUBLIC_CHANNEL_KEY),
            Err(ParseError::Unsupported)
        );
    }

    fn group_text_of(plain_text: &[u8]) -> GroupText {
        let mut plain = alloc::vec![1, 0, 0, 0, 0];
        plain.extend_from_slice(plain_text);
        let packet = seal_group_payload(&PUBLIC_CHANNEL_KEY, &plain, &[]);
        let Payload::GroupText(message) = parse(&packet, &PUBLIC_CHANNEL_KEY).unwrap().payload
        else {
            panic!("not a group text");
        };
        message
    }

    #[test]
    fn invalid_text_bytes_are_kept_within_the_text_cap() {
        // Each invalid byte decodes to a 3-byte replacement character.
        let message = group_text_of(&[0xff; 230]);
        assert!(
            message.text.len() <= MAX_TEXT_BYTES,
            "{} bytes",
            message.text.len()
        );
        assert!(message.text.capacity() <= MAX_TEXT_BYTES);
    }

    #[test]
    fn a_long_sender_name_is_cut_to_the_name_cap() {
        let mut plain = [b'n'; 100].to_vec();
        plain.extend_from_slice(b": hello");
        let message = group_text_of(&plain);
        assert_eq!(message.sender.len(), MAX_NAME_BYTES);
        assert_eq!(message.text, "hello");
    }

    #[test]
    fn a_cut_never_splits_a_character() {
        // 'é' is 2 bytes, so the cap falls inside a character and the cut moves back.
        let message = group_text_of("é".repeat(MAX_TEXT_BYTES).as_bytes());
        assert_eq!(message.text, "é".repeat(MAX_TEXT_BYTES / 2));
    }

    #[test]
    fn direction_controls_in_a_message_become_replacement_characters() {
        // U+202E would show the rest of the name backward on a page; U+2069 would close an
        // isolate early and let the name spill into the text around it.
        let message = group_text_of("Ann\u{202e}3): hi\u{2069} there".as_bytes());
        assert_eq!(message.sender, "Ann\u{fffd}3)");
        assert_eq!(message.text, "hi\u{fffd} there");
    }

    #[test]
    fn message_text_keeps_line_breaks_and_tabs_but_not_other_controls() {
        let message = group_text_of("Wren: one\ntwo\tthree\u{7}\u{9b}".as_bytes());
        assert_eq!(message.text, "one\ntwo\tthree\u{fffd}\u{fffd}");
    }

    #[test]
    fn an_advert_name_loses_line_breaks_and_direction_controls() {
        assert_eq!(
            advert_name("Cedar\n\u{2066}Relay\u{fdd0}".as_bytes()),
            "Cedar\u{fffd}\u{fffd}Relay\u{fffd}"
        );
    }

    #[test]
    fn replaced_characters_still_fit_the_name_cap() {
        // Each 1-byte control becomes a 3-byte replacement character before the cap.
        assert!(advert_name(&[0x01; 31]).len() <= MAX_NAME_BYTES);
    }

    fn advert_name(name_bytes: &[u8]) -> String {
        let mut packet = encode_advert(&[1; 32], 1, 1, "");
        packet.extend_from_slice(name_bytes);
        let Payload::Advert(advert) = parse(&packet, &PUBLIC_CHANNEL_KEY).unwrap().payload else {
            panic!("not an advert");
        };
        advert.name
    }

    #[test]
    fn a_long_advert_name_is_kept_within_the_name_cap() {
        assert!(advert_name(&[0xff; 150]).len() <= MAX_NAME_BYTES);
    }

    #[test]
    fn an_advert_name_ends_at_the_first_zero_byte() {
        assert_eq!(advert_name(b"Cedar\0\0\0"), "Cedar");
    }

    #[test]
    fn simulator_packets_parse_back() {
        let packet = encode_group_text(&PUBLIC_CHANNEL_KEY, 42, "Juniper", "Radio check", &[9, 8]);
        assert_eq!(
            parse(&packet, &PUBLIC_CHANNEL_KEY).unwrap(),
            Packet {
                hops: 2,
                payload: Payload::GroupText(GroupText {
                    sent_unix: 42,
                    sender: "Juniper".into(),
                    text: "Radio check".into(),
                }),
            }
        );
    }
}
