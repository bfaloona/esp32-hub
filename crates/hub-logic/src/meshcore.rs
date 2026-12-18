//! MeshCore packet parsing: the two packet types the hub needs, read from real bytes.
//!
//! Format source: meshcore-dev/MeshCore `docs/packet_format.md` and `docs/payloads.md`.
//! See `research/lora-hub/RT-4-meshcore-rust-reuse.md` for the commit, the key and the test packets.

use alloc::format;
use alloc::string::String;
#[cfg(any(test, feature = "sim"))]
use alloc::vec::Vec;

use aes::Aes128;
use aes::cipher::{BlockCipherDecrypt, KeyInit};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

use crate::heard::{DropReason, Heard, MessageHeard, NodeHeard};

/// The key of the MeshCore public channel. It is public by design.
pub const PUBLIC_CHANNEL_KEY: [u8; 16] = [
    0x8b, 0x33, 0x87, 0xe9, 0xc5, 0xcd, 0xea, 0x6a, 0xc9, 0xe5, 0xed, 0xba, 0xa1, 0x15, 0xcd, 0x72,
];

/// LoRa settings as the radio takes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RadioPreset {
    pub freq_hz: u32,
    pub bw_hz: u32,
    pub spreading_factor: u8,
    /// The coding rate 4/n, as n (5 to 8).
    pub coding_rate: u8,
    pub sync_word: u8,
    pub preamble_symbols: u16,
}

/// The MeshCore radio settings in use in the US. The firmware sets the radio to these, and
/// /debug shows them.
pub const US_PRESET: RadioPreset = RadioPreset {
    freq_hz: 910_525_000,
    bw_hz: 62_500,
    spreading_factor: 7,
    coding_rate: 5,
    // The private LoRa sync word.
    sync_word: 0x12,
    // `preambleLengthForSF`: 32 symbols up to SF 8, 16 above.
    preamble_symbols: 32,
};

/// True inside the US 902 to 928 MHz band. The radio driver uses it to refuse other
/// frequencies, so a wrong stored setting cannot make the hub transmit outside the band.
pub fn in_us_band(freq_hz: u32) -> bool {
    (902_000_000..=928_000_000).contains(&freq_hz)
}

/// True when the companion's radio runs [`US_PRESET`]. The frequency may differ by up to 1 kHz:
/// the driver turns MHz into the chip's frequency word through an `f32`.
pub fn matches_us_preset(freq_hz: u32, bw_hz: u32, sf: u8, cr: u8) -> bool {
    freq_hz.abs_diff(US_PRESET.freq_hz) <= 1_000
        && bw_hz == US_PRESET.bw_hz
        && sf == US_PRESET.spreading_factor
        && cr == US_PRESET.coding_rate
}

const PRESET_SOURCE: &str = "MeshCore app preset \"USA\", api.meshcore.nz, read 2026-12-12";
const SYNC_WORD_SOURCE: &str = "MeshCore source, CustomSX1262.h";
const PREAMBLE_SOURCE: &str = "MeshCore source, RadioLibWrappers.h, companion-v1.19.0";

/// One radio setting of [`US_PRESET`] in words, with where the value came from.
pub struct RadioSetting {
    pub name: &'static str,
    pub value: String,
    pub source: &'static str,
}

/// [`US_PRESET`] in words, for /debug.
pub fn us_radio_settings() -> [RadioSetting; 6] {
    let p = US_PRESET;
    let setting = |name, value, source| RadioSetting {
        name,
        value,
        source,
    };
    [
        setting(
            "Frequency",
            format!(
                "{}.{:03} MHz",
                p.freq_hz / 1_000_000,
                p.freq_hz % 1_000_000 / 1000
            ),
            PRESET_SOURCE,
        ),
        setting(
            "Spreading factor",
            format!("{}", p.spreading_factor),
            PRESET_SOURCE,
        ),
        setting(
            "Bandwidth",
            format!("{}.{} kHz", p.bw_hz / 1000, p.bw_hz % 1000 / 100),
            PRESET_SOURCE,
        ),
        setting("Coding rate", format!("4/{}", p.coding_rate), PRESET_SOURCE),
        setting(
            "Sync word",
            format!("{:#04x} (private)", p.sync_word),
            SYNC_WORD_SOURCE,
        ),
        setting(
            "Preamble",
            format!("{} symbols", p.preamble_symbols),
            PREAMBLE_SOURCE,
        ),
    ]
}

const PAYLOAD_TYPE_ADVERT: u8 = 0x04;
const PAYLOAD_TYPE_GROUP_TEXT: u8 = 0x05;
const MAC_SIZE: usize = 2;
const BLOCK_SIZE: usize = 16;
const PUBLIC_KEY_SIZE: usize = 32;
const SIGNATURE_SIZE: usize = 64;
const MAX_ADVERT_DATA_BYTES: usize = 32;
// MeshCore drops a packet with a longer path or payload (MAX_PATH_SIZE and MAX_PACKET_PAYLOAD in
// `src/MeshCore.h`), so the hub does too.
const MAX_PATH_BYTES: usize = 64;
const MAX_PAYLOAD_BYTES: usize = 184;

#[derive(Debug, PartialEq, Eq)]
pub struct Packet {
    /// How many repeaters passed the packet on before the hub heard it.
    pub hops: u8,
    pub payload: Heard,
}

/// What the hub heard in one packet, and over how many hops, with the hub's own parser.
pub fn heard(bytes: &[u8]) -> (u8, Heard) {
    match parse(bytes, &PUBLIC_CHANNEL_KEY) {
        Ok(packet) => (packet.hops, packet.payload),
        Err(reason) => (0, Heard::Dropped(reason)),
    }
}

/// Read one packet as it comes off the radio.
pub fn parse(bytes: &[u8], channel_key: &[u8; 16]) -> Result<Packet, DropReason> {
    let (&header, rest) = bytes.split_first().ok_or(DropReason::TooShort)?;
    let route_type = header & 0x03;
    let payload_type = (header >> 2) & 0x0f;
    // Only payload version 0 is defined. A later version has a different layout.
    if header >> 6 != 0 {
        return Err(DropReason::Unsupported);
    }

    // Route types 0 and 3 carry 4 bytes of transport codes before the path.
    let rest = if route_type == 0 || route_type == 3 {
        rest.get(4..).ok_or(DropReason::TooShort)?
    } else {
        rest
    };

    let (&path_len, rest) = rest.split_first().ok_or(DropReason::TooShort)?;
    let path_entries = path_len & 0x3f;
    let hash_size = usize::from(path_len >> 6) + 1;
    if hash_size == 4 {
        return Err(DropReason::Unsupported);
    }
    let path_bytes = usize::from(path_entries) * hash_size;
    if path_bytes > MAX_PATH_BYTES {
        return Err(DropReason::TooLong);
    }
    let payload = rest.get(path_bytes..).ok_or(DropReason::TooShort)?;
    if payload.len() > MAX_PAYLOAD_BYTES {
        return Err(DropReason::TooLong);
    }
    // On a flood route (types 0 and 1) the path lists the repeaters passed so far. On a
    // direct route it lists the way still to go, which says nothing about hops.
    let hops = if route_type <= 1 { path_entries } else { 0 };

    let payload = match payload_type {
        PAYLOAD_TYPE_GROUP_TEXT => Heard::Message(parse_group_text(payload, channel_key)?),
        PAYLOAD_TYPE_ADVERT => Heard::Node(parse_advert(payload)?),
        other => Heard::Other(other),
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

fn parse_group_text(payload: &[u8], channel_key: &[u8; 16]) -> Result<MessageHeard, DropReason> {
    let (&hash, rest) = payload.split_first().ok_or(DropReason::TooShort)?;
    if hash != channel_hash(channel_key) {
        return Err(DropReason::OtherChannel);
    }
    let (packet_mac, ciphertext) = rest
        .split_at_checked(MAC_SIZE)
        .ok_or(DropReason::TooShort)?;
    if ciphertext.is_empty() || ciphertext.len() % BLOCK_SIZE != 0 {
        return Err(DropReason::BadLength);
    }
    if packet_mac != mac(channel_key, ciphertext) {
        return Err(DropReason::BadMac);
    }

    // AES-128 in ECB mode: each 16-byte block is decrypted on its own.
    let cipher = Aes128::new(channel_key.into());
    let mut plain = ciphertext.to_vec();
    for block in plain.as_chunks_mut::<BLOCK_SIZE>().0 {
        cipher.decrypt_block(block.into());
    }

    // Plaintext: timestamp (4 bytes, little endian), flags (1 byte), text, zero padding.
    let (timestamp, rest) = plain.split_at_checked(4).ok_or(DropReason::TooShort)?;
    let (&flags, text) = rest.split_first().ok_or(DropReason::TooShort)?;
    if flags >> 2 != 0 {
        return Err(DropReason::NotPlainText);
    }
    Ok(MessageHeard::from_plain(
        u32::from_le_bytes(timestamp.try_into().expect("4 bytes")),
        text,
    ))
}

/// Read an advert. The signature is not checked in POC-1, so a node name is a claim, not a fact.
fn parse_advert(payload: &[u8]) -> Result<NodeHeard, DropReason> {
    let (public_key, rest) = payload
        .split_at_checked(PUBLIC_KEY_SIZE)
        .ok_or(DropReason::TooShort)?;
    let app_data = rest.get(4 + SIGNATURE_SIZE..).ok_or(DropReason::TooShort)?;
    // MeshCore reads at most MAX_ADVERT_DATA_SIZE (32) bytes of advert data (`src/Mesh.cpp`).
    let app_data = &app_data[..app_data.len().min(MAX_ADVERT_DATA_BYTES)];

    let mut kind = 0;
    let mut name = None;
    if let Some((&flags, mut rest)) = app_data.split_first() {
        kind = flags & 0x0f;
        // Optional fields before the name: location (8 bytes), two reserved fields (2 bytes each).
        for (flag, size) in [(0x10, 8), (0x20, 2), (0x40, 2)] {
            if flags & flag != 0 {
                rest = rest.get(size..).ok_or(DropReason::TooShort)?;
            }
        }
        if flags & 0x80 != 0 {
            name = Some(rest);
        }
    }
    Ok(NodeHeard::new(
        public_key.try_into().expect("32 bytes"),
        kind,
        name,
    ))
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
    use crate::heard::{MAX_NAME_BYTES, MAX_TEXT_BYTES, NodeKind};
    use alloc::string::String;

    #[test]
    fn the_us_band_edges_are_inside() {
        assert!(in_us_band(902_000_000));
        assert!(in_us_band(928_000_000));
        assert!(!in_us_band(901_999_999));
        assert!(!in_us_band(869_618_000));
    }

    #[test]
    fn only_the_us_preset_matches() {
        assert!(matches_us_preset(910_525_000, 62_500, 7, 5));
        assert!(matches_us_preset(910_524_964, 62_500, 7, 5));
        assert!(!matches_us_preset(869_618_000, 62_500, 8, 8));
        assert!(!matches_us_preset(910_525_000, 250_000, 7, 5));
    }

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
    fn the_us_preset_in_words() {
        let values: Vec<String> = us_radio_settings().into_iter().map(|s| s.value).collect();
        assert_eq!(
            values,
            [
                "910.525 MHz",
                "7",
                "62.5 kHz",
                "4/5",
                "0x12 (private)",
                "32 symbols"
            ]
        );
    }

    #[test]
    fn parses_a_real_public_channel_message() {
        let packet = parse(&hex(REAL_GROUP_TEXT), &PUBLIC_CHANNEL_KEY).unwrap();
        assert_eq!(packet.hops, 0);
        let Heard::Message(message) = packet.payload else {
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

        let Heard::Node(advert) = parse(&packet, &PUBLIC_CHANNEL_KEY).unwrap().payload else {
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
            Err(DropReason::BadMac)
        );
    }

    #[test]
    fn rejects_a_message_for_another_channel() {
        let other_key = [7u8; 16];
        let foreign = encode_group_text(&other_key, 1, "Wren", "hello", &[]);
        assert_eq!(
            parse(&foreign, &PUBLIC_CHANNEL_KEY),
            Err(DropReason::OtherChannel)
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
            Err(DropReason::Unsupported)
        );
    }

    #[test]
    fn rejects_a_payload_longer_than_meshcore_allows() {
        let mut packet = alloc::vec![(PAYLOAD_TYPE_ADVERT << 2) | 0x01, 0];
        packet.resize(2 + MAX_PAYLOAD_BYTES, 7);
        assert!(parse(&packet, &PUBLIC_CHANNEL_KEY).is_ok());
        packet.push(7);
        assert_eq!(
            parse(&packet, &PUBLIC_CHANNEL_KEY),
            Err(DropReason::TooLong)
        );
    }

    #[test]
    fn rejects_a_path_longer_than_meshcore_allows() {
        // 33 two-byte hashes: 66 bytes of path.
        let mut packet = alloc::vec![(PAYLOAD_TYPE_ADVERT << 2) | 0x01, 0x40 | 33];
        packet.resize(2 + 66 + 120, 7);
        assert_eq!(
            parse(&packet, &PUBLIC_CHANNEL_KEY),
            Err(DropReason::TooLong)
        );
    }

    fn group_text_of(plain_text: &[u8]) -> MessageHeard {
        let mut plain = alloc::vec![1, 0, 0, 0, 0];
        plain.extend_from_slice(plain_text);
        let packet = seal_group_payload(&PUBLIC_CHANNEL_KEY, &plain, &[]);
        let Heard::Message(message) = parse(&packet, &PUBLIC_CHANNEL_KEY).unwrap().payload else {
            panic!("not a group text");
        };
        message
    }

    #[test]
    fn invalid_text_bytes_are_kept_within_the_text_cap() {
        // Each invalid byte decodes to a 3-byte replacement character.
        let message = group_text_of(&[0xff; 160]);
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
        // 'é' is 2 bytes. After one 'a', the cap falls inside a character and the cut moves back.
        let long = String::from("a") + &"é".repeat(MAX_TEXT_BYTES / 2);
        let message = group_text_of(long.as_bytes());
        assert_eq!(
            message.text,
            String::from("a") + &"é".repeat(MAX_TEXT_BYTES / 2 - 1)
        );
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
        let Heard::Node(advert) = parse(&packet, &PUBLIC_CHANNEL_KEY).unwrap().payload else {
            panic!("not an advert");
        };
        advert.name
    }

    #[test]
    fn a_long_advert_name_is_kept_within_the_name_cap() {
        assert!(advert_name(&[0xff; 50]).len() <= MAX_NAME_BYTES);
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
                payload: Heard::Message(MessageHeard {
                    sent_unix: 42,
                    sender: "Juniper".into(),
                    text: "Radio check".into(),
                }),
            }
        );
    }
}
