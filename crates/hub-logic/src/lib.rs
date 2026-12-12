//! Everything the hub decides lives in this crate. It has no hardware code and no I/O,
//! so the Mac simulator and the core board firmware run the same logic.
//!
//! The program around a [`Hub`] feeds it packets, time and page requests, and shows what
//! comes back: page responses, small-screen lines and event log lines.

#![no_std]

extern crate alloc;

pub mod events;
pub mod meshcore;
pub mod pages;
pub mod store;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use events::{Area, Event, EventLog};
use meshcore::Payload;
pub use pages::{Method, Request, Response};
use store::Store;

pub struct Config {
    /// True in the Mac simulator. Pages then label fake values as simulated.
    pub simulated: bool,
    /// The one switch for the teaching output (event lines and the /debug page).
    pub teaching: bool,
}

pub struct Hub {
    config: Config,
    uptime_s: u32,
    events: EventLog,
    store: Store,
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
            last_logged_path: String::new(),
        }
    }

    /// Tell the hub how long it has been running. Call about once a second.
    pub fn tick(&mut self, uptime_s: u32) {
        self.uptime_s = uptime_s;
    }

    /// Hand the hub one packet as it came off the radio.
    pub fn on_packet(&mut self, bytes: &[u8]) {
        let size = bytes.len();
        let packet = match meshcore::parse(bytes, &meshcore::PUBLIC_CHANNEL_KEY) {
            Ok(packet) => packet,
            Err(error) => {
                let why = error.explain();
                self.log(Area::Radio, format!("heard {size} bytes, dropped: {why}"));
                return;
            }
        };
        let hops = packet.hops;
        match packet.payload {
            Payload::GroupText(message) => {
                self.log(
                    Area::Radio,
                    format!("heard {size} bytes: public channel message, {hops} hops"),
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
            Payload::Advert(advert) => {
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
            Payload::Other(kind) => {
                self.log(
                    Area::Radio,
                    format!("heard {size} bytes: packet type {kind}, not used by the hub"),
                );
            }
        }
    }

    /// Answer one page request.
    pub fn handle(&mut self, request: &Request) -> Response {
        pages::route(self, request)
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
        self.events.push(self.uptime_s, area, text);
    }
}

/// Shorten text from the mesh for a log line.
fn clip(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}
