//! The interface between the base and one app.
//!
//! The base gives an app a `Base`; the app gives the base an `App`. This is
//! the smallest seam that lets one app run on the base. It is not a plugin
//! system: the app model of the product is still open.

use alloc::rc::Rc;
use alloc::string::String;

use crate::fonts::FontBlob;
use crate::idle::{IdleConfig, IdleState};
use crate::settings::SettingsApi;
use crate::storage::Storage;

/// What the base gives an app. The screen to build on is LVGL's active screen.
pub trait Base {
    /// The TrueType fonts of the board, if it has a font file.
    fn fonts(&self) -> Option<&FontBlob>;
    /// Monotonic time since start, in microseconds.
    fn now_us(&self) -> i64;
    /// One line of free-memory figures.
    fn mem_report(&self) -> String;
    /// Time spent pushing pixels to the panel since the last call, then reset.
    fn flush_report(&self) -> String;

    /// Set the brightness the screen has when it is on, 0 to 100. Returns a
    /// status word for a log line. The settings store keeps it (10 or more)
    /// for the next start.
    fn set_brightness(&self, percent: u32) -> &'static str;

    /// Hold the board awake: the screen stays on and bright while the app
    /// shows something that takes time to read. Each call needs one
    /// `release_awake`.
    fn keep_awake(&self);
    /// Give back one `keep_awake`. The idle times start again now.
    fn release_awake(&self);
    /// The times after which the board dims, turns its screen off and enters
    /// its low state.
    fn idle_config(&self) -> IdleConfig;
    /// The settings store keeps the new times for the next start.
    fn set_idle_config(&self, config: IdleConfig);

    /// Let the radio chip run, or hold it off. It is off after start. The
    /// base makes the change in its main loop, after the app's code returns.
    fn set_radio(&self, on: bool);

    /// Deep sleep for `secs` (0: the longest time the base allows). The wake
    /// is a restart: the app builds its UI again, the brightness and the radio
    /// request are kept, and `deep_wake` hands `word` back. The base starts
    /// the sleep in its main loop, after the app's code returns.
    fn deep_sleep(&self, secs: u32, word: u32);
    /// The `word` of the deep sleep that this run woke from, if it did.
    fn deep_wake(&self) -> Option<u32>;

    /// The SD card service. No call waits.
    fn storage(&self) -> &dyn Storage;

    /// The settings that survive a reset. No call waits.
    fn settings(&self) -> &dyn SettingsApi;
}

/// What an app gives the base.
pub trait App {
    /// Build the UI on the active screen. Called once, after the display exists.
    fn build(&mut self, base: Rc<dyn Base>);

    /// The idle policy changed the board's state: the screen dimmed, went
    /// off, or came back. Called from the main loop, not from LVGL.
    fn power_changed(&mut self, _state: IdleState) {}
}
