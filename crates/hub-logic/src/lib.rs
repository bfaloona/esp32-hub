//! Everything the hub decides lives in this crate. It has no hardware code and no I/O,
//! so the Mac simulator and the core board firmware run the same logic.
//!
//! The program around a [`Hub`] feeds it packets, time and page requests, and shows what
//! comes back: page responses, small-screen lines and event log lines.

#![no_std]

extern crate alloc;

pub mod battery;
pub mod board;
pub mod clock;
pub mod events;
pub mod heard;
pub mod meshcore;
pub mod message_log;
pub mod pages;
pub mod send_rules;
pub mod store;
pub mod text;

use alloc::collections::VecDeque;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use board::{Board, Part};
use clock::WallClock;
use events::{Area, Event, EventLog};
use heard::{Heard, MessageHeard};
use message_log::SavedMessage;
pub use ohs_core::password as hotspot;
pub use ohs_core::{form, http};
pub use pages::{Method, Request, Response};
use send_rules::{HUB_NODE_NAME, PhoneKey, Post, RateLimit, Refusal};
use store::Store;

/// The most posts waiting for the companion. A post that finds the queue full is refused.
pub const MAX_OUTGOING: usize = 10;

/// A post for the companion to send on the Public channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    pub id: u32,
    /// `TypedName: text`. The companion adds the hub's node name in front.
    pub text: String,
    pub sent_unix: u32,
}

/// Why [`Hub::queue_post`] did not queue a post.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum QueueRefusal {
    /// The radio is not checked, the clock is unknown or the queue is full.
    NotReady,
    Limited(Refusal),
}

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
    /// A reading from the board was logged, so later ones log only a change of level.
    battery_logged: bool,
    /// The small-screen lines as last logged, to log only changes.
    logged_screen: Vec<String>,
    /// The last page path that was logged, so a page that reloads itself logs one line.
    last_logged_path: String,
    /// False until the companion's radio is known to be the US preset at the board's power.
    mesh_ready: bool,
    clock: WallClock,
    rate_limit: RateLimit,
    outgoing: VecDeque<Outgoing>,
    /// Posts handed to the companion and not answered yet, kept to store them on success.
    sending: VecDeque<Outgoing>,
    next_post_id: u32,
    /// True when channel messages come from the companion, so heard packets carry none.
    companion_messages: bool,
    /// Kept messages not yet handed to the firmware for saving to flash.
    unsaved: VecDeque<SavedMessage>,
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
            battery_logged: false,
            logged_screen: Vec::new(),
            last_logged_path: String::new(),
            mesh_ready: false,
            clock: WallClock::default(),
            rate_limit: RateLimit::default(),
            outgoing: VecDeque::new(),
            sending: VecDeque::new(),
            next_post_id: 0,
            companion_messages: false,
            unsaved: VecDeque::new(),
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

    /// Take a battery reading from the board, and log it when its level changed. A one-point
    /// move keeps the old level: ADC noise is about 1% on the curve, and each change of level
    /// costs a power and a screen event.
    pub fn set_battery(&mut self, reading: &battery::Reading) {
        let same = match (self.battery_percent, reading.percent) {
            (Some(old), Some(new)) => old.abs_diff(new) < 2,
            (old, new) => old == new,
        };
        if self.battery_logged && same {
            return;
        }
        self.battery_logged = true;
        self.battery_percent = reading.percent;
        let battery::Reading {
            mean_mv,
            min_mv,
            max_mv,
            percent,
        } = *reading;
        let text = match percent {
            Some(percent) => {
                format!("battery {mean_mv} mV (min {min_mv}, max {max_mv}), {percent}%")
            }
            None => format!("no battery: {mean_mv} mV (min {min_mv}, max {max_mv})"),
        };
        self.log(Area::Power, text);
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

    /// Posting stays off until the companion's radio settings have been checked.
    pub fn set_mesh_ready(&mut self, ready: bool) {
        self.mesh_ready = ready;
    }

    /// The companion's clock, read at start.
    pub fn on_companion_clock(&mut self, unix: u32) {
        self.clock.set_from_companion(unix, self.uptime_s);
    }

    /// Queue a checked post for the companion, or say why not. `phone_time` is the phone's
    /// clock from the form, if it sent one.
    pub(crate) fn queue_post(
        &mut self,
        post: Post,
        phone: PhoneKey,
        phone_time: Option<u32>,
    ) -> Result<(), QueueRefusal> {
        // Every NotReady comes before the rate limit, which counts a post as soon as it passes.
        let ready = self.mesh_ready
            && self.clock.now(self.uptime_s).is_some()
            && self.outgoing.len() < MAX_OUTGOING;
        if !ready {
            return Err(QueueRefusal::NotReady);
        }
        self.rate_limit
            .check(phone, self.uptime_s)
            .map_err(QueueRefusal::Limited)?;
        if let Some(unix) = phone_time
            && self.clock.offer_phone_time(unix, self.uptime_s)
        {
            self.log(Area::Mesh, format!("a phone set the clock to {unix}"));
        }
        let Some(sent_unix) = self.clock.now(self.uptime_s) else {
            return Err(QueueRefusal::NotReady);
        };
        let id = self.next_post_id;
        self.next_post_id = id.wrapping_add(1);
        let text = post.on_air_text();
        self.log(
            Area::Mesh,
            format!("queued post {id}: {} bytes", text.len()),
        );
        self.outgoing.push_back(Outgoing {
            id,
            text,
            sent_unix,
        });
        Ok(())
    }

    /// The oldest post waiting for the companion.
    pub fn take_outgoing(&mut self) -> Option<Outgoing> {
        let post = self.outgoing.pop_front()?;
        if self.sending.len() == MAX_OUTGOING {
            self.sending.pop_front();
        }
        self.sending.push_back(post.clone());
        Some(post)
    }

    /// The companion's answer to a post from [`Hub::take_outgoing`].
    pub fn on_post_result(&mut self, id: u32, ok: bool) {
        let at = self.sending.iter().position(|post| post.id == id);
        let Some(post) = at.and_then(|at| self.sending.remove(at)) else {
            self.log(Area::Mesh, format!("an answer for unknown post {id}"));
            return;
        };
        if !ok {
            self.log(Area::Mesh, format!("post {id} was not sent"));
            return;
        }
        // The companion does not hear its own packet. Stored as the mesh shows it, a
        // repeater's copy matches and is skipped.
        let plain = format!("{HUB_NODE_NAME}: {}", post.text);
        let message = MessageHeard::from_plain(post.sent_unix, plain.as_bytes());
        if self.store.add_own_message(message, self.uptime_s) {
            self.queue_newest_for_saving();
        }
        let stored = self.store.message_count();
        self.log(
            Area::Store,
            format!("kept our own post {id} ({stored} stored)"),
        );
        self.log_screen_change();
    }

    /// A Public channel message the companion decrypted: `sender: text`.
    pub fn on_channel_message(&mut self, hops: u8, sent_unix: u32, plain_text: &[u8]) {
        let message = MessageHeard::from_plain(sent_unix, plain_text);
        self.store_message(message, hops, true);
        self.log_screen_change();
    }

    /// Store a channel message and log whether it was new or a copy.
    fn store_message(&mut self, message: MessageHeard, hops: u8, from_companion: bool) {
        let sender = clip(&message.sender, 24);
        if !self.store.add_message(message, hops, self.uptime_s) {
            self.log(
                Area::Store,
                format!(
                    "skipped a copy of a stored message from {sender} (it came by another path)"
                ),
            );
            return;
        }
        self.queue_newest_for_saving();
        let detail = if from_companion {
            "from the companion".into()
        } else {
            let stored = self.store.message_count();
            let unread = self.store.unread();
            format!("{stored} stored, {unread} unread")
        };
        self.log(
            Area::Store,
            format!("kept message from {sender} ({detail})"),
        );
    }

    /// Put back the messages saved to flash before this start, oldest first. They are not
    /// unread and are not saved again.
    pub fn restore_messages(&mut self, saved: Vec<SavedMessage>) {
        let count = saved.len();
        for message in saved {
            self.store.restore(message);
        }
        self.log(Area::Store, format!("restored {count} messages from flash"));
        self.log_screen_change();
    }

    /// Messages kept since the last call, oldest first, for the firmware to save to flash.
    pub fn take_unsaved(&mut self) -> Vec<SavedMessage> {
        self.unsaved.drain(..).collect()
    }

    /// Queue the message the store just kept. The simulator never takes the queue, so it
    /// keeps only what the store holds.
    fn queue_newest_for_saving(&mut self) {
        let Some(newest) = self.store.messages().next() else {
            return;
        };
        let saved = SavedMessage::from(newest);
        if self.unsaved.len() == store::MAX_MESSAGES {
            self.unsaved.pop_front();
        }
        self.unsaved.push_back(saved);
    }

    /// With this on, heard packets still count and name nodes, but their channel text is
    /// not stored: the companion hands over each message, and storing both would show it twice.
    pub fn set_companion_messages(&mut self, on: bool) {
        self.companion_messages = on;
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
                if self.companion_messages {
                    return;
                }
                self.store_message(message, hops, false);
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

impl ohs_core::App for Hub {
    fn handle(&mut self, request: &Request) -> Response {
        Hub::handle(self, request)
    }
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
    fn a_battery_change_is_logged_once_with_its_millivolts() {
        let mut hub = test_hub();
        let reading = battery::Reading::from_samples(&[3800; 8]);
        hub.set_battery(&reading);
        hub.set_battery(&reading);
        let events = hub.take_new_events();
        let power: Vec<_> = events.iter().filter(|e| e.area == Area::Power).collect();
        assert_eq!(power.len(), 1);
        assert_eq!(power[0].text, "battery 3800 mV (min 3800, max 3800), 60%");
        assert!(hub.screen_lines()[3].starts_with("Batt 60%"));
    }

    #[test]
    fn a_one_point_wobble_keeps_the_level_and_logs_nothing() {
        let mut hub = test_hub();
        hub.set_battery(&battery::Reading::from_samples(&[3800; 8]));
        hub.take_new_events();
        // 3809 mV is 61%, one point above the 60% of 3800 mV.
        hub.set_battery(&battery::Reading::from_samples(&[3809; 8]));
        assert!(hub.take_new_events().iter().all(|e| e.area != Area::Power));
        assert!(hub.screen_lines()[3].starts_with("Batt 60%"));
    }

    #[test]
    fn a_two_point_change_is_logged() {
        let mut hub = test_hub();
        hub.set_battery(&battery::Reading::from_samples(&[3800; 8]));
        hub.take_new_events();
        // 3818 mV is 62%.
        hub.set_battery(&battery::Reading::from_samples(&[3818; 8]));
        assert!(hub.take_new_events().iter().any(|e| e.area == Area::Power));
        assert!(hub.screen_lines()[3].starts_with("Batt 62%"));
    }

    #[test]
    fn no_battery_is_logged_with_its_millivolts() {
        let mut hub = test_hub();
        hub.set_battery(&battery::Reading::from_samples(&[1000, 2800]));
        let events = hub.take_new_events();
        assert!(
            events
                .iter()
                .any(|e| e.text == "no battery: 1900 mV (min 1000, max 2800)")
        );
        assert_eq!(hub.screen_lines()[3], "Batt --");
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
    fn no_page_or_event_holds_the_hotspot_password() {
        // Invented random bytes, not a board's password.
        let password = hotspot::generate([42; 16]);
        let mut hub = busy_hub();
        // The board's loop: the hub's lines, then the password line for the screen only.
        let shown = hotspot::screen_with_password(hub.screen_lines(), &password);
        assert!(shown[0].contains(password.reveal()));
        hub.tick(5);
        let mut texts: Vec<String> = [
            "/",
            "/messages",
            "/post",
            "/info",
            "/status",
            "/debug",
            "/generate_204",
            "/hotspot-detect.html",
        ]
        .iter()
        .map(|path| hub.handle(&Request::get(path)).body)
        .collect();
        texts.extend(hub.take_new_events().into_iter().map(|event| event.text));
        assert!(texts.iter().all(|text| !text.contains(password.reveal())));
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
    fn with_companion_messages_on_heard_stores_no_channel_text() {
        let mut hub = test_board_hub();
        hub.set_mesh_ready(true);
        hub.on_companion_clock(clock::EARLIEST_UNIX);
        hub.set_companion_messages(true);
        let packet = encode_group_text(
            &PUBLIC_CHANNEL_KEY,
            clock::EARLIEST_UNIX,
            "Robin",
            "hi",
            &[],
        );
        let (hops, heard) = meshcore::heard(&packet);
        hub.on_heard(packet.len(), hops, heard);
        assert!(
            !hub.handle(&Request::get("/messages"))
                .body
                .contains("Robin")
        );
    }

    #[test]
    fn screen_lines_are_empty_when_the_screen_is_off() {
        let mut hub = busy_hub();
        hub.switch_part(Part::Screen, false);
        assert!(hub.screen_lines().is_empty());
    }
}
