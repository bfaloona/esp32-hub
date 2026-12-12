//! The event log. One short line per event, labeled with the area it came from.
//! The simulator prints these lines in the terminal, the firmware writes them to the
//! serial port, and the /debug page lists the most recent ones.

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;

/// How many events the log keeps for the /debug page.
const CAPACITY: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Radio,
    Store,
    Web,
    Screen,
    Power,
}

impl Area {
    pub const ALL: [Area; 5] = [
        Area::Radio,
        Area::Store,
        Area::Web,
        Area::Screen,
        Area::Power,
    ];

    /// The fixed label that starts each line.
    pub fn label(self) -> &'static str {
        match self {
            Area::Radio => "radio",
            Area::Store => "store",
            Area::Web => "web",
            Area::Screen => "screen",
            Area::Power => "power",
        }
    }

    /// One sentence for a developer who is new to the project.
    pub fn explain(self) -> &'static str {
        match self {
            Area::Radio => "The LoRa radio listens for MeshCore packets from other nodes.",
            Area::Store => {
                "The store keeps the latest public channel messages and the nodes heard, in memory."
            }
            Area::Web => "The web server answers phones that join the hub's hotspot.",
            Area::Screen => "The small screen shows a few lines of status without a phone.",
            Area::Power => "The power area switches parts of the board on and off to save battery.",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Event {
    pub seq: u32,
    pub uptime_s: u32,
    pub area: Area,
    pub text: String,
}

#[derive(Default)]
pub struct EventLog {
    events: VecDeque<Event>,
    next_seq: u32,
    /// Sequence number of the first event that `take_new` has not returned yet.
    next_to_take: u32,
}

impl EventLog {
    pub(crate) fn push(&mut self, uptime_s: u32, area: Area, text: String) {
        if self.events.len() == CAPACITY {
            self.events.pop_front();
        }
        self.events.push_back(Event {
            seq: self.next_seq,
            uptime_s,
            area,
            text,
        });
        self.next_seq += 1;
    }

    /// Events newest first, for the /debug page.
    pub fn recent(&self) -> impl Iterator<Item = &Event> {
        self.events.iter().rev()
    }

    /// Events added since the last call, oldest first. The caller prints them.
    pub fn take_new(&mut self) -> Vec<Event> {
        let from = self.next_to_take;
        self.next_to_take = self.next_seq;
        self.events
            .iter()
            .filter(|e| e.seq >= from)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn keeps_the_newest_events_and_hands_each_one_out_once() {
        let mut log = EventLog::default();
        for n in 0..CAPACITY as u32 + 5 {
            log.push(n, Area::Radio, format!("event {n}"));
        }
        assert_eq!(log.recent().count(), CAPACITY);
        assert_eq!(log.recent().next().unwrap().text, "event 44");

        // The five oldest events fell off the ring before anything took them.
        let new = log.take_new();
        assert_eq!(new.len(), CAPACITY);
        assert_eq!(new[0].text, "event 5");
        assert!(log.take_new().is_empty());

        log.push(99, Area::Web, "one more".into());
        let new = log.take_new();
        assert_eq!(new.len(), 1);
        assert_eq!((new[0].area, new[0].text.as_str()), (Area::Web, "one more"));
    }
}
