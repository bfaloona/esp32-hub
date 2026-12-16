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

/// What a deep sleep keeps for the boot that wakes from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeepKeep {
    /// The tag the caller gave to `Power::deep_sleep`.
    pub tag: u32,
    /// The brightness the screen had when it was on, 0 to 100.
    pub brightness: u32,
    /// True: an app had asked for the radio chip.
    pub radio_on: bool,
}

/// A deep sleep that this boot woke from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeepWake {
    pub keep: DeepKeep,
    /// Wall time at which the wake timer fired, in microseconds. 0: no timer.
    pub wake_at_us: u64,
}

/// What the touch controller's interrupt line has said since the last question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchSignal {
    /// The board has no working interrupt line: ask the controller itself.
    NoLine,
    /// The line did not move.
    Quiet,
    /// The line moved at this `now_us` reading.
    At(i64),
}

/// Whether the chip may sleep by itself while every task waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoSleep {
    Off,
    /// Light sleep between the timeouts of the tasks. A timer and the touch
    /// controller's interrupt line end each sleep.
    On,
    /// A test: the touch line's wake level is the level the line rests at. The
    /// chip must then refuse every sleep, which shows that the line reaches
    /// the wake logic.
    OnWakeAtRest,
}

/// How long the chip has spent in each clock mode since start, in
/// microseconds, and how often it slept by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModeTimes {
    /// Time in the sleep mode. It includes the attempts the chip refused, so
    /// it proves a sleep only beside `sleeps`.
    pub light_sleep_us: i64,
    /// Awake with the CPU clock at its idle value.
    pub slow_us: i64,
    /// Awake with the CPU clock at its maximum.
    pub fast_us: i64,
    pub sleeps: u32,
    /// Sleeps the chip refused, because a wake source was already active.
    pub refused: u32,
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

/// What the radio proof found (cargo feature `radio-test`). A count of None:
/// that scan did not run or failed.
#[cfg(feature = "radio-test")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RadioProof {
    /// The radio chip answered on its bus.
    pub answered: bool,
    /// Networks in one Wi-Fi scan.
    pub wifi_networks: Option<u32>,
    /// The access point was up for the whole window.
    pub wifi_sent: bool,
    /// Advertisers in one BLE scan.
    pub ble_advertisers: Option<u32>,
    /// The advertisement was up for the whole window.
    pub ble_sent: bool,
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
    /// The level on the radio chip's enable pin, read back from the pad.
    /// None: the board has no such pin.
    fn radio_enable_level(&self) -> Option<bool>;
    /// Start the radio proof on a thread of its own: reach the radio chip,
    /// scan once with each radio, then send with both for `window_s`. The
    /// radio chip must run already.
    #[cfg(feature = "radio-test")]
    fn radio_proof_start(&mut self, window_s: u32) -> Outcome;
    /// The result, once: None while the proof runs.
    #[cfg(feature = "radio-test")]
    fn radio_proof_poll(&mut self) -> Option<RadioProof>;
    /// Tear down the panel's video chain and release its supply.
    fn dsi_down(&mut self);
    fn dsi_up(&mut self);
    /// Let the CPU clock drop while idle, or keep it at the maximum.
    fn dfs(&mut self, on: bool) -> Outcome;
    /// Print every lock that holds the CPU clock up, for the log.
    fn dump_clock_locks(&mut self);
    /// Let the chip sleep by itself while every task waits, with the CPU clock
    /// at its idle value between the sleeps. `Off` also puts the clock back to
    /// the maximum. Needs the panel's video chain down.
    fn auto_sleep(&mut self, mode: AutoSleep) -> Outcome;
    /// The time in each clock mode. None: this build does not count it.
    fn mode_times(&mut self) -> Option<ModeTimes>;
    /// How often the touch interrupt line has signaled since start.
    fn touch_signals(&self) -> u32;
    /// A test: make the touch interrupt line signal after `ms`, as a touch
    /// would, and let the next touch read report a finger.
    #[cfg(feature = "power-test")]
    fn touch_stand_in(&mut self, ms: u32) -> Outcome;
    /// Draw the whole screen now. Returns when every pixel is on the panel.
    fn redraw(&mut self);

    /// Arm the wake sources for a light sleep: a timer of `timer_secs`, and
    /// the board's other sources.
    fn arm_light_sleep(&mut self, timer_secs: u32) -> Armed;
    /// Sleep until a wake source fires, then disarm the wake sources.
    fn light_sleep(&mut self) -> LightSleep;
    /// Arm the wake sources for a deep sleep, a timer of `timer_secs` among
    /// them, and record `keep` for the next boot.
    fn arm_deep_sleep(&mut self, timer_secs: u32, keep: DeepKeep) -> Armed;
    /// Take back what an arm call did, after a sleep that does not start.
    fn disarm_sleep(&mut self);
    /// Does not return: the wake is a reset.
    fn deep_sleep(&mut self) -> !;
    /// Wait until the console has sent every log line.
    fn flush_console(&mut self);
}
