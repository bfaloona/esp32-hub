//! What the hub heard on the radio, in the hub's own values: a public channel message, a
//! node, or a packet it does not use.
//!
//! A parser produces these values and the store keeps them, so the store does not depend on
//! a parser. Two parsers do: the hub's own in [`crate::meshcore`] (the simulator and the
//! tests) and a MeshCore port's crate (the firmware). Both build the values with the
//! constructors here, so the cleanup of names and texts is the same for both.

use alloc::borrow::Cow;
use alloc::string::String;

use crate::text::{Kind, neutralize};

/// The longest node or sender name the hub keeps, in bytes. Upstream holds a name in
/// `MAX_ADVERT_DATA_SIZE` (32) bytes, `src/MeshCore.h` in meshcore-dev/MeshCore.
pub const MAX_NAME_BYTES: usize = 32;
/// The longest message text the hub keeps, in bytes. Upstream's group data is at most
/// `MAX_GROUP_DATA_LENGTH` (165) bytes, 5 of them timestamp and flags.
pub const MAX_TEXT_BYTES: usize = 160;

#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// A message on the public channel.
    Message(MessageHeard),
    /// An advert: a node announced itself.
    Node(NodeHeard),
    /// A packet type the hub does not read. The value is the MeshCore payload type.
    Other(u8),
    /// A packet the hub could not read, and why.
    Dropped(DropReason),
}

#[derive(Debug, PartialEq, Eq)]
pub struct MessageHeard {
    /// Unix time from the sender's clock. Not verified.
    pub sent_unix: u32,
    /// The name the sender typed. Not verified: group messages carry no signature.
    pub sender: String,
    pub text: String,
}

impl MessageHeard {
    /// From the decrypted text of a group message: `sender: text`, ended by a zero byte or
    /// the end of the bytes.
    pub fn from_plain(sent_unix: u32, text: &[u8]) -> Self {
        let text = text_before_zero(text);
        let (sender, text) = text.split_once(": ").unwrap_or(("", &text));
        MessageHeard {
            sent_unix,
            sender: capped(&neutralize(sender, Kind::Line), MAX_NAME_BYTES),
            text: capped(&neutralize(text, Kind::Message), MAX_TEXT_BYTES),
        }
    }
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
pub struct NodeHeard {
    pub public_key: [u8; 32],
    pub kind: NodeKind,
    /// Empty when the advert has no name.
    pub name: String,
}

impl NodeHeard {
    /// From an advert's public key, the low four bits of its flags (the node type), and
    /// its name bytes when it has a name.
    pub fn new(public_key: [u8; 32], kind: u8, name: Option<&[u8]>) -> Self {
        let kind = match kind {
            1 => NodeKind::Chat,
            2 => NodeKind::Repeater,
            3 => NodeKind::RoomServer,
            4 => NodeKind::Sensor,
            _ => NodeKind::Unknown,
        };
        let name = name.map_or_else(String::new, |name| {
            capped(
                &neutralize(&text_before_zero(name), Kind::Line),
                MAX_NAME_BYTES,
            )
        });
        NodeHeard {
            public_key,
            kind,
            name,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DropReason {
    /// The packet ends before a field that must be there.
    TooShort,
    /// The path or the payload is longer than MeshCore allows.
    TooLong,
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

impl DropReason {
    pub fn explain(&self) -> &'static str {
        match self {
            DropReason::TooShort => "the packet is cut short",
            DropReason::TooLong => "the packet is longer than MeshCore allows",
            DropReason::OtherChannel => "it is for a channel the hub has no key for",
            DropReason::BadMac => "its check code does not match the public channel key",
            DropReason::BadLength => "its encrypted part has the wrong length",
            DropReason::NotPlainText => "it is not a plain text message",
            DropReason::Unsupported => "it uses a packet format the hub does not know",
        }
    }
}

/// Text from the radio up to its first zero byte, which ends it. Invalid UTF-8 becomes U+FFFD.
fn text_before_zero(bytes: &[u8]) -> Cow<'_, str> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end])
}

/// Keep at most `max` bytes of `text`, cut on a character boundary, with no spare capacity.
/// The cap applies after decoding: each invalid byte from the radio becomes 3 bytes.
fn capped(text: &str, max: usize) -> String {
    String::from(&text[..text.floor_char_boundary(max)])
}
