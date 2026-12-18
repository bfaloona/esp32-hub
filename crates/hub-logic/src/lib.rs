//! Everything the hub decides lives in this crate. It has no hardware code and no I/O,
//! so the Mac simulator and the core board firmware run the same logic.
//!
//! The program around a [`Hub`] feeds it packets, time and page requests, and shows what
//! comes back: page responses, small-screen lines and event log lines.

#![no_std]

extern crate alloc;

pub mod board;
pub mod clock;
pub mod events;
pub mod form;
pub mod heard;
pub mod http;
pub mod meshcore;
pub mod pages;
pub mod send_rules;
pub mod store;
pub mod text;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use board::{Board, Part};
use events::{Area, Event, EventLog};
use heard::Heard;
pub use pages::{Method, Request, Response};
use store::Store;

pub struct Config {
    /// True in the Mac simulator. Pages then label fake values as simulated.
    pub simulated: bool,
    /// True when the packets come from a generator, not from a radio. The simulator
    /// sets it to false when it takes live packets from a MeshCore node.
    pub fake_traffic: bool,
    /// The one switch for the teaching output (event lines and the /debug page).
    pub teaching: bool,
}

pub struct Hub {
    config: Config,
    uptime_s: u32,
    events: EventLog,
    store: Store,
    board: Board,
    /// `None` until something measures the battery.
    battery_percent: Option<u8>,
    /// The small-screen lines as last logged, to log only changes.
    logged_screen: Vec<String>,
    /// The last page path that was logged, so a page that reloads itself logs one line.
    last_logged_path: String,
}

impl Hub {
    pub fn new(config: Config) -> Self {
        Hub {
            config,
            uptime_s: 0,
            events: EventLog::default(),
            store: Store::default(),
            board: Board::default(),
            battery_percent: None,
            logged_screen: Vec::new(),
            last_logged_path: String::new(),
        }
    }

    /// Tell the hub how long it has been running. Call about once a second.
    pub fn tick(&mut self, uptime_s: u32) {
        self.uptime_s = uptime_s;
        self.log_screen_change();
    }

    pub fn set_battery_percent(&mut self, percent: Option<u8>) {
        self.battery_percent = percent;
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// Switch one part of the board on or off, and log what the real board would do.
    pub fn switch_part(&mut self, part: Part, on: bool) {
        self.board.set(part, on);
        self.log(Area::Power, part.teach(on).into());
        self.log_screen_change();
    }

    /// The text lines for the small screen. Empty when the screen is off.
    /// Each line fits the OLED: 21 characters at most.
    pub fn screen_lines(&self) -> Vec<String> {
        if !self.board.is_on(Part::Screen) {
            return Vec::new();
        }
        let battery = match self.battery_percent {
            Some(percent) if self.config.simulated => format!("Batt {percent}% sim"),
            Some(percent) => format!("Batt {percent}%"),
            None => "Batt --".into(),
        };
        alloc::vec![
            format!("Hub {}", self.board.mode().name()),
            format!(
                "Msgs {} new {}",
                self.store.message_count(),
                self.store.unread()
            ),
            format!("Nodes {}", self.store.nodes().len()),
            battery,
        ]
    }

    fn log_screen_change(&mut self) {
        let lines = self.screen_lines();
        if lines == self.logged_screen {
            return;
        }
        let text = if lines.is_empty() {
            "blank".into()
        } else {
            lines.join(" | ")
        };
        self.log(Area::Screen, text);
        self.logged_screen = lines;
    }

    /// Hand the hub one packet as it came off the radio, read with the hub's own parser.
    pub fn on_packet(&mut self, bytes: &[u8]) {
        let (hops, heard) = meshcore::heard(bytes);
        self.on_heard(bytes.len(), hops, heard);
    }

    /// Hand the hub what a parser read from one packet of `size` bytes.
    pub fn on_heard(&mut self, size: usize, hops: u8, heard: Heard) {
        if !self.board.is_on(Part::Radio) {
            return;
        }
        self.read_heard(size, hops, heard);
        self.log_screen_change();
    }

    fn read_heard(&mut self, size: usize, hops: u8, heard: Heard) {
        match heard {
            Heard::Dropped(reason) => {
                let why = reason.explain();
                self.log(Area::Radio, format!("heard {size} bytes, dropped: {why}"));
            }
            Heard::Message(message) => {
                self.log(
                    Area::Radio,
                    format!(
                        "heard {size} bytes: public channel message, {}",
                        pages::hops(hops)
                    ),
                );
                let sender = clip(&message.sender, 24);
                if self.store.add_message(message, hops, self.uptime_s) {
                    let stored = self.store.message_count();
                    let unread = self.store.unread();
                    self.log(
                        Area::Store,
                        format!("kept message from {sender} ({stored} stored, {unread} unread)"),
                    );
                } else {
                    self.log(
                        Area::Store,
                        format!("skipped a copy of a stored message from {sender} (it came by another path)"),
                    );
                }
            }
            Heard::Node(advert) => {
                let name = clip(&advert.name, 24);
                let kind = advert.kind.label();
                self.log(
                    Area::Radio,
                    format!("heard {size} bytes: advert from {name} ({kind})"),
                );
                if self.store.add_node(advert, self.uptime_s) {
                    let count = self.store.nodes().len();
                    self.log(Area::Store, format!("new node {name}, {count} nodes heard"));
                }
            }
            Heard::Other(kind) => {
                self.log(
                    Area::Radio,
                    format!("heard {size} bytes: packet type {kind}, not used by the hub"),
                );
            }
        }
    }

    /// Answer one page request.
    pub fn handle(&mut self, request: &Request) -> Response {
        let response = pages::route(self, request);
        self.log_screen_change();
        response
    }

    /// Event lines added since the last call, oldest first. Empty when teaching is off.
    pub fn take_new_events(&mut self) -> Vec<Event> {
        let new = self.events.take_new();
        if self.config.teaching {
            new
        } else {
            Vec::new()
        }
    }

    pub fn teaching(&self) -> bool {
        self.config.teaching
    }

    fn log(&mut self, area: Area, text: String) {
        // Names and paths come from the network. A control character in one could forge a
        // log line or send escape codes to the terminal.
        let text = text::neutralize(&text, text::Kind::Line);
        self.events.push(self.uptime_s, area, text);
    }
}

/// Shorten text from the mesh for a log line.
fn clip(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

/// A simulated hub with the teaching output on, for the unit tests of every module.
#[cfg(test)]
pub(crate) fn test_hub() -> Hub {
    Hub::new(Config {
        simulated: true,
        fake_traffic: true,
        teaching: true,
    })
}

/// A hub as the board runs it, with teaching on.
#[cfg(test)]
pub(crate) fn test_board_hub() -> Hub {
    Hub::new(Config {
        simulated: false,
        fake_traffic: false,
        teaching: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use meshcore::{PUBLIC_CHANNEL_KEY, encode_advert, encode_group_text};

    /// The OLED shows 21 characters per line.
    const SCREEN_WIDTH: usize = 21;

    /// A hub with a full battery that heard one node and one message.
    fn busy_hub() -> Hub {
        let mut hub = test_hub();
        hub.set_battery_percent(Some(100));
        hub.on_packet(&encode_advert(&[0x34; 32], 1, 1, "Juniper"));
        hub.on_packet(&encode_group_text(
            &PUBLIC_CHANNEL_KEY,
            1,
            "Juniper",
            "Radio check",
            &[],
        ));
        hub
    }

    #[test]
    fn screen_lines_of_a_new_hub_show_zeros_and_no_battery() {
        assert_eq!(
            test_hub().screen_lines(),
            ["Hub core mode", "Msgs 0 new 0", "Nodes 0", "Batt --"]
        );
    }

    #[test]
    fn screen_lines_count_messages_and_nodes_and_show_the_battery() {
        assert_eq!(
            busy_hub().screen_lines(),
            ["Hub core mode", "Msgs 1 new 1", "Nodes 1", "Batt 100% sim"]
        );
    }

    #[test]
    fn screen_lines_fit_the_screen_width() {
        let lines = busy_hub().screen_lines();
        assert!(lines.iter().all(|line| line.len() <= SCREEN_WIDTH));
    }

    #[test]
    fn a_log_line_replaces_controls_and_direction_marks() {
        let mut hub = test_hub();
        hub.log(Area::Radio, String::from("a\nb\u{202e}c\u{2028}d"));
        let line = &hub.events.recent().next().unwrap().text;
        assert_eq!(line, "a\u{fffd}b\u{fffd}c\u{fffd}d");
    }

    #[test]
    fn screen_lines_are_empty_when_the_screen_is_off() {
        let mut hub = busy_hub();
        hub.switch_part(Part::Screen, false);
        assert!(hub.screen_lines().is_empty());
    }
}
