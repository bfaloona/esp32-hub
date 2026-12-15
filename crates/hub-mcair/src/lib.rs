//! Read one MeshCore packet with `mc-air`, the protocol crate of the Rust port oxymesh, into
//! the hub's values ([`hub_logic::heard`]).
//!
//! The firmware uses this in place of the hub's own parser (`hub_logic::meshcore`), which
//! stays for the simulator and the tests. The tests below hold the two to the same results.
//! Like the hub's parser, this does not check advert signatures: a node name is a claim.

#![no_std]

use hub_logic::heard::{Heard, MessageHeard, NodeHeard};
use hub_logic::meshcore::ParseError;
use mc_air::crypto::open;
use mc_air::payload::GroupTxtPlain;
use mc_air::{AppData, ChannelSecret, Error, Packet, Payload, PayloadType};

/// The largest decrypted group payload: a whole packet is at most 255 bytes.
const MAX_PLAIN: usize = 256;

/// What the hub heard in one packet, and over how many hops.
pub fn heard(bytes: &[u8]) -> (u8, Heard) {
    let packet = match Packet::decode(bytes) {
        Ok(packet) => packet,
        Err(error) => return (0, dropped(error)),
    };
    // On a flood route the path lists the repeaters passed so far. On a direct route it
    // lists the way still to go, which says nothing about hops.
    let hops = if packet.header.route.is_flood() {
        packet.path_len.hops()
    } else {
        0
    };
    let ptype = packet.header.ptype;
    let heard = match Payload::parse(ptype, packet.payload) {
        Ok(Payload::Group {
            ptype: PayloadType::GRP_TXT,
            channel,
            sealed,
        }) => group_text(channel, sealed),
        Ok(Payload::Advert(advert)) => {
            // An advert with no data has no type and no name.
            let app = AppData::decode(advert.app_data).ok();
            Heard::Node(NodeHeard::new(
                *advert.pub_key,
                app.map_or(0, |app| app.kind),
                app.and_then(|app| app.name),
            ))
        }
        Ok(_) => Heard::Other(ptype.value()),
        Err(error) => dropped(error),
    };
    (hops, heard)
}

fn group_text(channel: u8, sealed: &[u8]) -> Heard {
    let public = ChannelSecret::PUBLIC;
    if channel != public.hash() {
        return Heard::Dropped(ParseError::OtherChannel.explain());
    }
    let mut buf = [0u8; MAX_PLAIN];
    let plain = match open(&public.0, sealed, &mut buf) {
        Ok(plain) => plain,
        Err(error) => return dropped(error),
    };
    match GroupTxtPlain::parse(plain) {
        Ok(message) => Heard::Message(MessageHeard::from_plain(message.ts, message.text)),
        Err(Error::Unsupported) => Heard::Dropped(ParseError::NotPlainText.explain()),
        Err(error) => dropped(error),
    }
}

/// The hub's words for why a packet was dropped.
fn dropped(error: Error) -> Heard {
    let reason = match error {
        Error::Truncated | Error::PathMismatch => ParseError::TooShort,
        Error::CipherLen => ParseError::BadLength,
        Error::Mac => ParseError::BadMac,
        _ => ParseError::Unsupported,
    };
    Heard::Dropped(reason.explain())
}
