//! Everything the hub decides lives in this crate. It has no hardware code and no I/O,
//! so the Mac simulator and the core board firmware run the same logic.
//!
//! The program around a [`Hub`] feeds it packets, time and page requests, and shows what
//! comes back: page responses, small-screen lines and event log lines.

#![no_std]

extern crate alloc;

pub mod events;
pub mod pages;

use alloc::string::String;
use alloc::vec::Vec;

use events::{Area, Event, EventLog};
pub use pages::{Method, Request, Response};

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
    /// The last page path that was logged, so a page that reloads itself logs one line.
    last_logged_path: String,
}

impl Hub {
    pub fn new(config: Config) -> Self {
        Hub {
            config,
            uptime_s: 0,
            events: EventLog::default(),
            last_logged_path: String::new(),
        }
    }

    /// Tell the hub how long it has been running. Call about once a second.
    pub fn tick(&mut self, uptime_s: u32) {
        self.uptime_s = uptime_s;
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
