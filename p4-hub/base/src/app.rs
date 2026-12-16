//! The interface between the base and one app.
//!
//! The base gives an app a `Base`; the app gives the base an `App`. This is
//! the smallest seam that lets one app run on the base. It is not a plugin
//! system: the app model of the product is still open.

use alloc::rc::Rc;
use alloc::string::String;

use crate::fonts::FontBlob;

/// What the base gives an app. The screen to build on is LVGL's active screen.
pub trait Base {
    /// The TrueType fonts of the board, if it has a font blob.
    fn fonts(&self) -> Option<&FontBlob>;
    /// Monotonic time since start, in microseconds.
    fn now_us(&self) -> i64;
    /// One line of free-memory figures.
    fn mem_report(&self) -> String;
    /// Time spent pushing pixels to the panel since the last call, then reset.
    fn flush_report(&self) -> String;

    /// The brightness the screen has when it is on, 0 to 100.
    fn brightness(&self) -> u32;
    /// Set the brightness. Returns a status word for a log line.
    fn set_brightness(&self, percent: u32) -> &'static str;
}

/// A power state change that an app can hear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerEvent {
    /// The panel no longer shows the UI. LVGL does not run until `ScreenOn`.
    ScreenOff,
    ScreenOn,
}

/// What an app gives the base.
pub trait App {
    /// Build the UI on the active screen. Called once, after the display exists.
    fn build(&mut self, base: Rc<dyn Base>);
    /// The screen went off or came back.
    fn on_power(&mut self, _event: PowerEvent) {}
}
