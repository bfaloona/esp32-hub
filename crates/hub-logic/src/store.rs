//! The message store: the latest public channel messages and the nodes heard.
//! The store is in memory. The firmware also saves each kept message to flash
//! ([`crate::message_log`]) and restores them at start; nodes are not saved.

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;

use crate::heard::{MessageHeard, NodeHeard, NodeKind};
use crate::message_log::SavedMessage;

pub const MAX_MESSAGES: usize = 50;
pub const MAX_NODES: usize = 32;

#[derive(Clone, Debug)]
pub struct Message {
    pub sender: String,
    pub text: String,
    /// Unix time from the sender's clock. Not verified.
    pub sent_unix: u32,
    /// The hub's uptime when it heard the message; `None` for a message restored from
    /// flash, heard before this start.
    pub heard_uptime_s: Option<u32>,
    pub hops: u8,
}

impl From<&Message> for SavedMessage {
    fn from(message: &Message) -> Self {
        SavedMessage {
            sender: message.sender.clone(),
            text: message.text.clone(),
            sent_unix: message.sent_unix,
            hops: message.hops,
        }
    }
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
    pub fn add_message(&mut self, message: MessageHeard, hops: u8, uptime_s: u32) -> bool {
        let added = self.insert(message, hops, uptime_s);
        if added {
            // Unread messages that were pushed out of the store can no longer be read.
            self.unread = (self.unread + 1).min(MAX_MESSAGES as u32);
        }
        added
    }

    /// Store a post the hub sent itself. Its writer has read it, so it is not unread.
    pub fn add_own_message(&mut self, message: MessageHeard, uptime_s: u32) -> bool {
        let added = self.insert(message, 0, uptime_s);
        // With every stored message unread, the one pushed out to make room was unread too.
        if added && self.unread as usize >= MAX_MESSAGES {
            self.unread -= 1;
        }
        added
    }

    /// Put back a message saved before a restart. It is not unread: nobody can tell
    /// whether it was read before.
    pub fn restore(&mut self, saved: SavedMessage) -> bool {
        self.push(Message {
            sender: saved.sender,
            text: saved.text,
            sent_unix: saved.sent_unix,
            heard_uptime_s: None,
            hops: saved.hops,
        })
    }

    fn insert(&mut self, message: MessageHeard, hops: u8, uptime_s: u32) -> bool {
        self.push(Message {
            sender: message.sender,
            text: message.text,
            sent_unix: message.sent_unix,
            heard_uptime_s: Some(uptime_s),
            hops,
        })
    }

    fn push(&mut self, message: Message) -> bool {
        let duplicate = self.messages.iter().any(|m| {
            m.sent_unix == message.sent_unix && m.sender == message.sender && m.text == message.text
        });
        if duplicate {
            return false;
        }
        if self.messages.len() == MAX_MESSAGES {
            self.messages.pop_front();
        }
        self.messages.push_back(message);
        true
    }

    /// Record a node from its advert. Returns true when the node is new.
    pub fn add_node(&mut self, advert: NodeHeard, uptime_s: u32) -> bool {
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

    fn text(n: u32) -> MessageHeard {
        MessageHeard {
            sent_unix: n,
            sender: "Wren".into(),
            text: format!("message {n}"),
        }
    }

    /// A store that got five messages more than it holds, so messages 1 to 5 were dropped.
    fn overfull_store() -> Store {
        let mut store = Store::default();
        for n in 1..=(MAX_MESSAGES as u32 + 5) {
            store.add_message(text(n), 0, n);
        }
        store
    }

    fn advert(key: u8, name: &str) -> NodeHeard {
        NodeHeard {
            public_key: [key; 32],
            kind: NodeKind::Repeater,
            name: name.into(),
        }
    }

    #[test]
    fn a_copy_of_a_message_is_not_stored() {
        let mut store = Store::default();
        assert!(store.add_message(text(1), 0, 10));
        assert!(!store.add_message(text(1), 3, 11));
        assert_eq!(store.message_count(), 1);
        assert_eq!(store.unread(), 1);
    }

    #[test]
    fn an_own_message_is_stored_but_not_unread() {
        let mut store = Store::default();
        assert!(store.add_own_message(text(1), 10));
        assert_eq!((store.message_count(), store.unread()), (1, 0));
        assert!(!store.add_message(text(1), 2, 11), "a repeater's copy");
    }

    #[test]
    fn keeps_the_newest_messages_and_drops_the_oldest() {
        let store = overfull_store();
        assert_eq!(store.message_count(), MAX_MESSAGES);
        let newest = store.messages().next().unwrap();
        assert_eq!(newest.text, format!("message {}", MAX_MESSAGES + 5));
        let oldest = store.messages().last().unwrap();
        assert_eq!(oldest.text, "message 6", "the oldest five were dropped");
    }

    #[test]
    fn unread_is_capped_at_what_is_stored() {
        assert_eq!(overfull_store().unread(), MAX_MESSAGES as u32);
    }

    #[test]
    fn mark_read_clears_the_unread_count() {
        let mut store = overfull_store();
        store.mark_read();
        assert_eq!(store.unread(), 0);
    }

    fn saved(n: u32) -> SavedMessage {
        SavedMessage {
            sender: "Wren".into(),
            text: format!("message {n}"),
            sent_unix: n,
            hops: 1,
        }
    }

    #[test]
    fn a_restored_message_is_not_unread() {
        let mut store = Store::default();
        assert!(store.restore(saved(1)));
        assert_eq!((store.message_count(), store.unread()), (1, 0));
        assert_eq!(store.messages().next().unwrap().heard_uptime_s, None);
    }

    #[test]
    fn a_copy_of_a_restored_message_is_skipped() {
        let mut store = Store::default();
        store.restore(saved(1));
        assert!(!store.add_message(text(1), 2, 30));
        assert_eq!(store.message_count(), 1);
    }

    #[test]
    fn message_51_pushes_out_message_1_after_a_restore() {
        let mut store = Store::default();
        for n in 1..=MAX_MESSAGES as u32 {
            store.restore(saved(n));
        }
        assert!(store.add_message(text(100), 0, 5));
        assert_eq!(store.message_count(), MAX_MESSAGES);
        assert_eq!(store.messages().last().unwrap().text, "message 2");
        assert_eq!(store.messages().next().unwrap().text, "message 100");
    }

    #[test]
    fn counts_each_node_once() {
        let mut store = Store::default();
        assert!(store.add_node(advert(1, "Cedar Relay"), 5));
        assert!(!store.add_node(advert(1, "Cedar Relay 2"), 9));
        assert!(store.add_node(advert(2, "Hilltop"), 9));
        assert_eq!(store.nodes().len(), 2);
    }

    #[test]
    fn a_later_advert_updates_the_name_and_the_time_heard() {
        let mut store = Store::default();
        store.add_node(advert(1, "Cedar Relay"), 5);
        store.add_node(advert(1, "Cedar Relay 2"), 9);
        assert_eq!(store.nodes()[0].name, "Cedar Relay 2");
        assert_eq!(store.nodes()[0].heard_uptime_s, 9);
    }
}
