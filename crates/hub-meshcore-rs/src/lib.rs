//! Read one MeshCore packet with `meshcore`, the protocol crate of the Rust port meshcore-rs,
//! into the hub's values ([`hub_logic::heard`]).
//!
//! The firmware uses this in place of the hub's own parser (`hub_logic::meshcore`), which
//! stays for the simulator and the tests. The tests below hold the two to the same results.
//! Like the hub's parser, this does not check advert signatures: a node name is a claim.
//!
//! `meshcore` returns `Option` where the hub wants a reason, so the length checks before each
//! call give the reason.

#![no_std]

extern crate alloc;

pub mod companion;

use hub_logic::heard::{DropReason, Heard, MessageHeard, NodeHeard};
use hub_logic::meshcore::PUBLIC_CHANNEL_KEY;
use meshcore::advert::AdvertData;
use meshcore::crypto::{Secret, mac_then_decrypt, sha256};
use meshcore::packet::{PAYLOAD_TYPE_ADVERT, PAYLOAD_TYPE_GRP_TXT, Packet};
use meshcore::{
    CIPHER_BLOCK_SIZE, CIPHER_MAC_SIZE, MAX_ADVERT_DATA_SIZE, MAX_PACKET_PAYLOAD, MAX_PATH_SIZE,
    PUB_KEY_SIZE, SIGNATURE_SIZE,
};

/// What the hub heard in one packet, and over how many hops.
pub fn heard(bytes: &[u8]) -> (u8, Heard) {
    let Some(packet) = Packet::parse(bytes) else {
        return (0, Heard::Dropped(parse_reason(bytes)));
    };
    // On a flood route the path lists the repeaters passed so far. On a direct route it
    // lists the way still to go, which says nothing about hops.
    let hops = if packet.is_route_flood() {
        packet.path_hash_count() as u8
    } else {
        0
    };
    let heard = match packet.payload_type() {
        PAYLOAD_TYPE_GRP_TXT => group_text(packet.payload()),
        PAYLOAD_TYPE_ADVERT => advert(packet.payload()),
        other => Heard::Other(other),
    };
    (hops, heard)
}

/// Why `Packet::parse` said no, checked in its order.
fn parse_reason(bytes: &[u8]) -> DropReason {
    let Some((&header, rest)) = bytes.split_first() else {
        return DropReason::TooShort;
    };
    if header >> 6 != 0 {
        return DropReason::Unsupported;
    }
    // Route types 0 and 3 carry 4 bytes of transport codes before the path.
    let rest = if matches!(header & 0x03, 0 | 3) {
        rest.get(4..)
    } else {
        Some(rest)
    };
    let Some((&path_len, rest)) = rest.and_then(<[u8]>::split_first) else {
        return DropReason::TooShort;
    };
    if path_len >> 6 == 3 {
        return DropReason::Unsupported;
    }
    let path_bytes = usize::from(path_len & 0x3f) * (usize::from(path_len >> 6) + 1);
    if path_bytes > MAX_PATH_SIZE {
        return DropReason::TooLong;
    }
    match rest.len().checked_sub(path_bytes) {
        Some(payload) if payload > MAX_PACKET_PAYLOAD => DropReason::TooLong,
        _ => DropReason::TooShort,
    }
}

fn group_text(payload: &[u8]) -> Heard {
    let Some((&hash, sealed)) = payload.split_first() else {
        return Heard::Dropped(DropReason::TooShort);
    };
    let mut digest = [0u8; 32];
    sha256(&mut digest, &[&PUBLIC_CHANNEL_KEY]);
    if hash != digest[0] {
        return Heard::Dropped(DropReason::OtherChannel);
    }
    if sealed.len() < CIPHER_MAC_SIZE {
        return Heard::Dropped(DropReason::TooShort);
    }
    let cipher_len = sealed.len() - CIPHER_MAC_SIZE;
    if cipher_len == 0 || !cipher_len.is_multiple_of(CIPHER_BLOCK_SIZE) {
        return Heard::Dropped(DropReason::BadLength);
    }
    // MeshCore keeps channel keys in a 32-byte field: a 16-byte key is followed by zeros.
    let mut secret: Secret = [0; 32];
    secret[..16].copy_from_slice(&PUBLIC_CHANNEL_KEY);
    // The plaintext is no longer than the sealed payload.
    let mut plain = [0u8; MAX_PACKET_PAYLOAD];
    let Some(len) = mac_then_decrypt(&secret, &mut plain, sealed) else {
        return Heard::Dropped(DropReason::BadMac);
    };
    // Plaintext: timestamp (4 bytes, little endian), flags (1 byte), text, zero padding.
    let Some((head, text)) = plain[..len].split_at_checked(5) else {
        return Heard::Dropped(DropReason::TooShort);
    };
    if head[4] >> 2 != 0 {
        return Heard::Dropped(DropReason::NotPlainText);
    }
    let ts = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    Heard::Message(MessageHeard::from_plain(ts, text))
}

fn advert(payload: &[u8]) -> Heard {
    let Some((key, rest)) = payload.split_first_chunk::<PUB_KEY_SIZE>() else {
        return Heard::Dropped(DropReason::TooShort);
    };
    let Some(app) = rest.get(4 + SIGNATURE_SIZE..) else {
        return Heard::Dropped(DropReason::TooShort);
    };
    // MeshCore reads at most MAX_ADVERT_DATA_SIZE bytes of advert data.
    let app = &app[..app.len().min(MAX_ADVERT_DATA_SIZE)];
    // An advert with no data has no type and no name.
    if app.is_empty() {
        return Heard::Node(NodeHeard::new(*key, 0, None));
    }
    match AdvertData::parse(app) {
        Some(data) => Heard::Node(NodeHeard::new(
            *key,
            data.adv_type,
            data.name.as_deref().map(str::as_bytes),
        )),
        None => Heard::Dropped(DropReason::TooShort),
    }
}
