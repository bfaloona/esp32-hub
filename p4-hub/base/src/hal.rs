//! The platform interface: how the base logic reaches the chip.
//!
//! The platform layer (`p4-hub/firmware/src/platform`) implements these traits
//! with ESP-IDF calls. `fake` implements them for host tests. A move to another
//! system writes a new implementation; the base logic stays as it is.

use alloc::string::String;
use core::fmt;

use crate::boot::BootRecord;

/// The result of one hardware call, with the platform's name for it. The name
/// goes into log lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub ok: bool,
    pub name: &'static str,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// The panel commands the power logic sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelCmd {
    DisplayOff,
    SleepIn,
    SleepOut,
    DisplayOn,
}

/// What arming the wake sources of a sleep gave.
#[derive(Clone, Debug)]
pub struct Armed {
    /// The wake timer. A sleep does not start unless this is ok: the timer is
    /// the one wake source that needs nothing outside the board.
    pub timer: Outcome,
    /// False: a wake source other than the timer could not be armed.
    pub others_ok: bool,
    /// Each source's name and result, for the log.
    pub report: String,
}

/// What one light sleep did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightSleep {
    /// Not ok: the chip refused to sleep and returned at once, awake.
    /// Not ok: the chip refused to sleep and returned at once, awake.
    pub outcome: Outcome,
    /// The `now_us` reading at wake.
    pub woke_at_us: i64,
    pub wake_source: &'static str,
    /// True: the wake timer ended the sleep.
    pub by_timer: bool,
}

/// A deep sleep that this boot woke from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeepWake {
    /// The tag the caller gave to `Power::deep_sleep`.
    pub tag: u32,
    /// Wall time at which the wake timer fired, in microseconds. 0: no timer.
    pub wake_at_us: u64,
}

/// Why the chip started, as the recovery logic needs it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetClass {
    /// Power came on, or the reset pin was pulled.
    PowerOn,
    /// The firmware asked for a restart.
    Asked,
    /// The wake from a deep sleep. The firmware went to sleep in good order.
    Woke,
    /// A panic, a watchdog, a brownout or an unknown cause.
    Abnormal,
}

/// What the chip reports at start.
#[derive(Clone, Copy, Debug)]
pub struct BootInfo {
    /// The platform's number for the reset reason.
    pub reset_reason: u32,
    /// The reset reason in words, for the log.
    pub reset_name: &'static str,
    pub reset_class: ResetClass,
    /// The boot record as the last boot left it, not yet checked.
    pub prior_record: BootRecord,
    pub wake_source: &'static str,
    pub deep_wake: Option<DeepWake>,
}

/// The hardware under the power state machine. Each method does one thing and
/// keeps no policy: order, state and log lines belong to `power::Power`.
pub trait PowerHw {
    /// Monotonic time since start, in microseconds.
    fn now_us(&self) -> i64;
    /// Wall time in microseconds, from a clock that keeps running in deep sleep.
    fn wall_us(&self) -> u64;
    fn delay_ms(&mut self, ms: u32);
    /// The CPU clock right now.
    fn cpu_mhz(&self) -> u32;
    /// One line of free-memory figures.
    fn mem_report(&self) -> String;
    /// Free memory in KB: fast internal RAM, then external RAM.
    fn free_kb(&self) -> (u32, u32);

    /// Backlight brightness, 0 to 100. 0 is off.
    fn backlight(&mut self, percent: u32) -> Outcome;
    fn panel_cmd(&mut self, cmd: PanelCmd) -> Outcome;
    fn touch_sleep(&mut self) -> Outcome;
    fn touch_wake(&mut self) -> Outcome;
    /// One touch read, to check that the controller answers.
    fn touch_read(&mut self) -> Outcome;
    /// False: the board runs without its touch controller.
    fn touch_present(&self) -> bool;
    /// Reset the touch controller and look for it again. Ok: it answers.
    fn touch_recover(&mut self) -> Outcome;
    /// Let the radio chip run, or hold it off.
    fn radio_enable(&mut self, on: bool);
    /// Tear down the panel's video chain and release its supply.
    fn dsi_down(&mut self);
    fn dsi_up(&mut self);
    /// Let the CPU clock drop while idle, or keep it at the maximum.
    fn dfs(&mut self, on: bool) -> Outcome;
    /// Draw the whole screen now. Returns when every pixel is on the panel.
    fn redraw(&mut self);

    /// Arm the wake sources for a light sleep: a timer of `timer_secs`, and
    /// the board's other sources.
    fn arm_light_sleep(&mut self, timer_secs: u32) -> Armed;
    /// Sleep until a wake source fires, then disarm the wake sources.
    fn light_sleep(&mut self) -> LightSleep;
    /// Arm the wake sources for a deep sleep, a timer of `timer_secs` among
    /// them, and record `tag` for the next boot.
    fn arm_deep_sleep(&mut self, timer_secs: u32, tag: u32) -> Armed;
    /// Take back what an arm call did, after a sleep that does not start.
    fn disarm_sleep(&mut self);
    /// Does not return: the wake is a reset.
    fn deep_sleep(&mut self) -> !;
    /// Wait until the console has sent every log line.
    fn flush_console(&mut self);
}
