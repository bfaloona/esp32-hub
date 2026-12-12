//! The message store: the latest public channel messages and the nodes heard.
//! Everything is in memory. A restart clears it.

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;

use crate::meshcore::{Advert, GroupText, NodeKind};

pub const MAX_MESSAGES: usize = 50;
pub const MAX_NODES: usize = 32;

#[derive(Clone, Debug)]
pub struct Message {
    pub sender: String,
    pub text: String,
    /// Unix time from the sender's clock. Not verified.
    pub sent_unix: u32,
    /// The hub's uptime when it heard the message.
    pub heard_uptime_s: u32,
    pub hops: u8,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub public_key: [u8; 32],
    pub name: String,
    pub kind: NodeKind,
    pub heard_uptime_s: u32,
}

#[derive(Default)]
pub struct Store {
    messages: VecDeque<Message>,
    nodes: Vec<Node>,
    unread: u32,
}

impl Store {
    /// Store a message. Returns false for a copy of a stored message: a flooded packet
    /// reaches the hub once per repeater path.
    pub fn add_message(&mut self, message: GroupText, hops: u8, uptime_s: u32) -> bool {
        let duplicate = self.messages.iter().any(|m| {
            m.sent_unix == message.sent_unix && m.sender == message.sender && m.text == message.text
        });
        if duplicate {
            return false;
        }
        if self.messages.len() == MAX_MESSAGES {
            self.messages.pop_front();
        }
        self.messages.push_back(Message {
            sender: message.sender,
            text: message.text,
            sent_unix: message.sent_unix,
            heard_uptime_s: uptime_s,
            hops,
        });
        // Unread messages that were pushed out of the store can no longer be read.
        self.unread = (self.unread + 1).min(MAX_MESSAGES as u32);
        true
    }

    /// Record a node from its advert. Returns true when the node is new.
    pub fn add_node(&mut self, advert: Advert, uptime_s: u32) -> bool {
        if let Some(node) = self
            .nodes
            .iter_mut()
            .find(|n| n.public_key == advert.public_key)
        {
            node.name = advert.name;
            node.kind = advert.kind;
            node.heard_uptime_s = uptime_s;
            return false;
        }
        if self.nodes.len() == MAX_NODES {
            // Full: forget the node that has been silent the longest.
            if let Some(oldest) =
                (0..self.nodes.len()).min_by_key(|&i| self.nodes[i].heard_uptime_s)
            {
                self.nodes.swap_remove(oldest);
            }
        }
        self.nodes.push(Node {
            public_key: advert.public_key,
            name: advert.name,
            kind: advert.kind,
            heard_uptime_s: uptime_s,
        });
        true
    }

    /// Messages newest first.
    pub fn messages(&self) -> impl Iterator<Item = &Message> {
        self.messages.iter().rev()
    }

    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Messages stored since someone last opened the message page.
    pub fn unread(&self) -> u32 {
        self.unread
    }

    pub fn mark_read(&mut self) {
        self.unread = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    fn text(n: u32) -> GroupText {
        GroupText {
            sent_unix: n,
            sender: "Wren".into(),
            text: format!("message {n}"),
        }
    }

    #[test]
    fn keeps_the_newest_messages_and_drops_copies() {
        let mut store = Store::default();
        assert!(store.add_message(text(1), 0, 10));
        assert!(!store.add_message(text(1), 3, 11), "a copy is not stored");
        assert_eq!(store.unread(), 1);

        for n in 2..=(MAX_MESSAGES as u32 + 5) {
            store.add_message(text(n), 0, n);
        }
        assert_eq!(store.message_count(), MAX_MESSAGES);
        let newest = store.messages().next().unwrap();
        assert_eq!(newest.text, format!("message {}", MAX_MESSAGES + 5));
        let oldest = store.messages().last().unwrap();
        assert_eq!(oldest.text, "message 6", "the oldest five were dropped");

        assert_eq!(
            store.unread(),
            MAX_MESSAGES as u32,
            "capped at what is stored"
        );
        store.mark_read();
        assert_eq!(store.unread(), 0);
    }

    #[test]
    fn counts_each_node_once() {
        let mut store = Store::default();
        let advert = |key: u8, name: &str| Advert {
            public_key: [key; 32],
            kind: NodeKind::Repeater,
            name: name.into(),
        };
        assert!(store.add_node(advert(1, "Cedar Relay"), 5));
        assert!(!store.add_node(advert(1, "Cedar Relay 2"), 9));
        assert!(store.add_node(advert(2, "Hilltop"), 9));
        assert_eq!(store.nodes().len(), 2);
        assert_eq!(store.nodes()[0].name, "Cedar Relay 2");
        assert_eq!(store.nodes()[0].heard_uptime_s, 9);
    }
}
