//! The power state machine (research RT-17, display board power).
//!
//! Each step switches off one more part: backlight, panel, touch, the radio
//! chip, the panel's video chain, then the CPU clock, light sleep and deep
//! sleep. Every change logs a `power:` line with the CPU frequency and free
//! memory, and every return logs the time from the wake to a fully drawn
//! screen.
//!
//! The logic owns the order, the state and the log lines. It reaches the
//! hardware only through `PowerHw`, so it runs on the host with `fake::FakeHw`.

use alloc::format;
use alloc::string::{String, ToString};
use core::fmt;

use crate::board::BOARD;
use crate::hal::{
    AutoSleep, BootInfo, DeepKeep, LightSleep, Outcome, PanelCmd, PowerHw, SleepTimes,
};

/// MIPI DCS: wait 120 ms after sleep out before the next command, and 5 ms
/// after sleep in.
const SLEEP_OUT_WAIT_MS: u32 = 120;
const SLEEP_IN_WAIT_MS: u32 = 5;

/// How often the touch controller is asked whether it still answers, and how
/// soon after a wake, a failed read or a failed search.
const TOUCH_CHECK_US: i64 = 1_000_000;
const TOUCH_CHECK_AFTER_WAKE_US: i64 = 50_000;
const TOUCH_RECHECK_US: i64 = 100_000;
const TOUCH_SEARCH_US: i64 = 10_000_000;
/// Failed reads in a row before the wake signal is sent again, and before the
/// controller is reset and looked for again.
const TOUCH_FAILS_TO_WAKE: u32 = 3;
const TOUCH_FAILS_TO_RESET: u32 = 6;

/// The radio chip's short name for log lines.
fn radio_key() -> &'static str {
    BOARD.radio.as_ref().map_or("radio", |r| r.key)
}

/// A trial, off unless the build sets `P4_DEEP_HOLD_PADS`: a deep sleep holds
/// every digital pad at its level, so the radio chip's enable pin stays where
/// the base put it. The value `control` holds the pin high, as the check of
/// the trial's read. Without the setting the pin floats in deep sleep on this chip
/// revision and the radio chip's pull-up turns the radio chip on.
pub const DEEP_HOLD_PADS: Option<&str> = option_env!("P4_DEEP_HOLD_PADS");

/// Whether the low state lets the chip sleep. Not with the link: a UART loses
/// bytes while the chip sleeps.
pub const LOW_MAY_SLEEP_DEFAULT: bool = !cfg!(feature = "link");

/// The radio chip's name for log lines.
pub fn radio_label() -> &'static str {
    BOARD.radio.as_ref().map_or("radio", |r| r.label)
}

/// Which parts are off. Whether the video chain is down is `Power::dsi_is_down`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts {
    pub panel_asleep: bool,
    pub touch_asleep: bool,
    pub radio_off: bool,
    pub dfs: bool,
    /// The chip sleeps by itself while every task waits.
    pub auto_sleep: bool,
}

/// The log lines name the radio field after the board's chip.
impl fmt::Debug for Parts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parts")
            .field("panel_asleep", &self.panel_asleep)
            .field("touch_asleep", &self.touch_asleep)
            .field(&format!("{}_off", radio_key()), &self.radio_off)
            .field("dfs", &self.dfs)
            .field("auto_sleep", &self.auto_sleep)
            .finish()
    }
}

/// The longest sleep that an app or the link can ask for without naming a
/// time. A sleep with no timer does not exist: with nothing wired to the wake
/// line, the timer is what brings the board back. `P4_SLEEP_MAX_S` at build
/// time changes it, for tests.
pub const SLEEP_MAX_S: u32 = match option_env!("P4_SLEEP_MAX_S") {
    Some(s) => crate::parse_usize(s) as u32,
    None => 600,
};

const _: () = assert!(SLEEP_MAX_S > 0, "P4_SLEEP_MAX_S: a sleep needs a time");

/// The two kinds of sleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SleepKind {
    /// RAM is kept. `keep_dsi` false tears the video chain down first.
    Light { keep_dsi: bool },
    /// The wake is a reset. The next boot gets `tag` back.
    Deep { tag: u32 },
}

/// A sleep whose wake timer is armed. Only `Power::arm_sleep` makes one, so
/// `Power::sleep` cannot start a sleep that nothing ends.
#[derive(Debug)]
pub struct ArmedSleep {
    kind: SleepKind,
}

/// The sleep did not start: the wake timer could not be armed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SleepRefused;

pub struct Power<H: PowerHw> {
    hw: H,
    dsi_up: bool,
    brightness: u32,
    pub parts: Parts,
    /// When the touch controller got its sleep command.
    touch_slept_us: i64,
    /// When `poll` next asks the touch controller, and how many reads in a row
    /// have failed.
    touch_check_us: i64,
    touch_fails: u32,
    /// False: do not look for a touch controller that is absent.
    touch_search: bool,
    /// True: an app asked for the radio chip. `restore` returns to this.
    radio_wanted: bool,
    /// True: the low state may let the chip sleep by itself.
    low_may_sleep: bool,
    /// The sleep times and the time at the start of the low state.
    low_start: Option<(SleepTimes, i64)>,
    /// Runs once a deep sleep is armed and sure to start: the SD card
    /// unmounts here, on every path into a deep sleep.
    before_deep_sleep: Option<alloc::boxed::Box<dyn FnMut()>>,
}

impl<H: PowerHw> Power<H> {
    /// `hw` is a board that is fully on: panel, touch and radio chip.
    pub fn new(hw: H) -> Self {
        Power {
            hw,
            dsi_up: true,
            brightness: 100,
            parts: Parts::default(),
            touch_slept_us: 0,
            touch_check_us: 0,
            touch_fails: 0,
            touch_search: true,
            radio_wanted: true,
            // The link's UART loses bytes while the chip sleeps, so a board
            // with the link stays awake in the low state.
            low_may_sleep: LOW_MAY_SLEEP_DEFAULT,
            low_start: None,
            before_deep_sleep: None,
        }
    }

    pub fn set_before_deep_sleep(&mut self, f: alloc::boxed::Box<dyn FnMut()>) {
        self.before_deep_sleep = Some(f);
    }

    /// Hold the radio chip off from the start of a run, with no log line: the
    /// first frame is still to come, and the console is slow.
    pub fn start_with_radio_off(&mut self) {
        self.hw.radio_enable(false);
        self.parts.radio_off = true;
        self.radio_wanted = false;
    }

    pub fn hw(&self) -> &H {
        &self.hw
    }

    #[cfg(test)]
    pub(crate) fn hw_mut(&mut self) -> &mut H {
        &mut self.hw
    }

    /// Which parts are off.
    pub fn parts(&self) -> Parts {
        self.parts
    }

    pub fn radio_enable_level(&self) -> Option<bool> {
        self.hw.radio_enable_level()
    }

    /// A test: start the radio proof. The radio chip must run.
    #[cfg(feature = "radio-test")]
    pub fn radio_proof_start(&mut self, window_s: u32) -> Outcome {
        self.hw.radio_proof_start(window_s)
    }

    #[cfg(feature = "radio-test")]
    pub fn radio_proof_poll(&mut self) -> Option<crate::hal::RadioProof> {
        self.hw.radio_proof_poll()
    }

    /// A test: make the touch interrupt line signal after `ms`.
    #[cfg(feature = "power-test")]
    pub fn touch_stand_in(&mut self, ms: u32) -> Outcome {
        self.hw.touch_stand_in(ms)
    }

    /// Whether `poll` looks for a touch controller that is absent. A safe boot
    /// starts without touch and turns the search off until the run is healthy.
    pub fn set_touch_search(&mut self, on: bool) {
        self.touch_search = on;
    }

    /// True while the panel shows the UI, so LVGL may run.
    pub fn screen_live(&self) -> bool {
        self.dsi_up && !self.parts.panel_asleep
    }

    pub fn dsi_is_down(&self) -> bool {
        !self.dsi_up
    }

    /// The brightness the screen has when it is on, kept while it is off.
    pub fn brightness(&self) -> u32 {
        self.brightness
    }

    /// Set the brightness the screen has when it is on. Returns the backlight's
    /// result, or None while the screen is off: the value is kept for the return.
    pub fn set_brightness(&mut self, percent: u32) -> Option<Outcome> {
        self.brightness = percent;
        self.screen_live().then(|| self.hw.backlight(percent))
    }

    /// Change the backlight only, leaving the kept brightness alone.
    pub fn dim(&mut self, percent: u32) {
        if self.screen_live() {
            self.hw.backlight(percent);
        }
    }

    /// The backlight back at the kept brightness, after `dim`.
    pub fn undim(&mut self) {
        self.dim(self.brightness);
    }

    pub fn log_state(&self, name: &str) {
        log::info!(
            target: "power",
            "state={name} cpu_mhz_running={} screen_live={} parts={:?} dsi_down={} touch_signals={} {}",
            self.hw.cpu_mhz(),
            self.screen_live(),
            self.parts,
            self.dsi_is_down(),
            self.hw.touch_signals(),
            self.hw.mem_report()
        );
    }

    /// Backlight off, then the panel to display off and sleep in. The video
    /// stream keeps running.
    pub fn panel_sleep(&mut self) {
        if !self.screen_live() {
            return;
        }
        self.hw.backlight(0);
        let off = self.hw.panel_cmd(PanelCmd::DisplayOff);
        let sleep = self.hw.panel_cmd(PanelCmd::SleepIn);
        self.hw.delay_ms(SLEEP_IN_WAIT_MS);
        self.parts.panel_asleep = true;
        log::info!(target: "power", "panel sleep: display_off={off} sleep_in={sleep}");
    }

    fn panel_wake(&mut self) {
        if !self.parts.panel_asleep {
            return;
        }
        let out = self.hw.panel_cmd(PanelCmd::SleepOut);
        self.hw.delay_ms(SLEEP_OUT_WAIT_MS);
        let on = self.hw.panel_cmd(PanelCmd::DisplayOn);
        self.parts.panel_asleep = false;
        log::info!(target: "power", "panel wake: sleep_out={out} display_on={on}");
    }

    pub fn touch_sleep(&mut self) {
        if self.parts.touch_asleep {
            return;
        }
        let err = self.hw.touch_sleep();
        // Also after a failed command: the controller's state is then not
        // known, and the wake signal and the checks after it put it right.
        self.parts.touch_asleep = true;
        self.touch_slept_us = self.hw.now_us();
        log::info!(target: "power", "touch sleep: {err}");
    }

    pub(crate) fn touch_wake(&mut self) {
        if !self.parts.touch_asleep {
            return;
        }
        let min_asleep_us = i64::from(BOARD.touch.min_asleep_ms) * 1000;
        let asleep_us = self.hw.now_us() - self.touch_slept_us;
        if asleep_us < min_asleep_us {
            self.hw
                .delay_ms(((min_asleep_us - asleep_us + 999) / 1000) as u32);
        }
        let err = self.hw.touch_wake();
        let read = self.hw.touch_read();
        self.parts.touch_asleep = false;
        // One good read is not proof: `poll` asks again over the next second.
        self.touch_fails = 0;
        self.touch_check_us = self.hw.now_us() + TOUCH_CHECK_AFTER_WAKE_US;
        log::info!(target: "power", "touch wake: {err}, first read {read}");
    }

    /// Call from the main loop. While the touch controller should be awake,
    /// ask it now and then whether it answers. If it stops: send the wake
    /// signal again, then reset it and look for it again. A board that started
    /// without its touch controller looks for it again here too. Touch is how
    /// a user wakes the screen, so it must not stay lost.
    pub fn poll(&mut self, now_us: i64) {
        if self.parts.touch_asleep || now_us < self.touch_check_us {
            return;
        }
        if !self.hw.touch_present() {
            if !self.touch_search {
                return;
            }
            let found = self.hw.touch_recover();
            if found.ok {
                log::info!(target: "power", "touch: found");
            }
            self.touch_check_us = now_us
                + if found.ok {
                    TOUCH_CHECK_US
                } else {
                    TOUCH_SEARCH_US
                };
            return;
        }
        let ok = self.hw.touch_read().ok;
        self.touch_result(ok, now_us);
    }

    /// Another part of the base has read the touch controller: `ok` false
    /// means it did not answer. Such a read counts as the check that `poll`
    /// makes, so `poll` reads by itself only when nobody else does. A second
    /// read would also take a touch away from the first reader.
    pub fn touch_seen(&mut self, ok: bool, now_us: i64) {
        if !self.parts.touch_asleep && self.hw.touch_present() {
            self.touch_result(ok, now_us);
        }
    }

    fn touch_result(&mut self, ok: bool, now_us: i64) {
        if ok {
            if self.touch_fails > 0 {
                log::info!(target: "power", "touch: answers again after {} failed reads", self.touch_fails);
            }
            self.touch_fails = 0;
            self.touch_check_us = now_us + TOUCH_CHECK_US;
            return;
        }
        self.touch_fails += 1;
        self.touch_check_us = now_us + TOUCH_RECHECK_US;
        if self.touch_fails == TOUCH_FAILS_TO_WAKE {
            let err = self.hw.touch_wake();
            log::warn!(target: "power", "touch: {TOUCH_FAILS_TO_WAKE} reads failed, wake signal sent again: {err}");
        } else if self.touch_fails >= TOUCH_FAILS_TO_RESET {
            let err = self.hw.touch_recover();
            log::warn!(target: "power", "touch: {} reads failed, reset and looked for again: {err}", self.touch_fails);
            self.touch_fails = 0;
        }
    }

    /// One sleep and wake of the touch controller for the touch cycle test:
    /// asleep for `gap_ms`, then `reads` reads `read_gap_ms` apart. Returns how
    /// many reads failed.
    #[cfg(feature = "fault-test")]
    pub fn touch_cycle(&mut self, gap_ms: u32, reads: u32, read_gap_ms: u32) -> u32 {
        self.touch_sleep();
        self.hw.delay_ms(gap_ms);
        self.touch_wake();
        let mut failed = 0;
        for _ in 0..reads {
            self.hw.delay_ms(read_gap_ms);
            failed += u32::from(!self.hw.touch_read().ok);
        }
        failed
    }

    /// Hold the radio chip off.
    pub fn radio_off(&mut self) {
        self.hw.radio_enable(false);
        self.parts.radio_off = true;
        log::info!(target: "power", "{} enable low", radio_key());
    }

    fn radio_on(&mut self) {
        if !self.parts.radio_off {
            return;
        }
        self.hw.radio_enable(true);
        self.parts.radio_off = false;
        log::info!(target: "power", "{} enable high", radio_key());
    }

    /// An app's request: let the radio chip run, or hold it off. Every return
    /// to the full state keeps the last request. While the radio chip runs,
    /// the low state does not lower the CPU clock and does not sleep: nobody
    /// has shown that the bus to the radio chip survives either.
    pub fn set_radio(&mut self, on: bool) {
        self.radio_wanted = on;
        if on {
            if let Some(report) = self.leave_auto_sleep() {
                log::info!(target: "power", "{report}");
            }
            if self.parts.dfs {
                self.dfs(false);
            }
            self.radio_on();
        } else {
            self.radio_off();
        }
    }

    /// True: an app asked for the radio chip.
    pub fn radio_wanted(&self) -> bool {
        self.radio_wanted
    }

    /// Let the low state put the chip to sleep, or not. For tests.
    pub fn set_low_may_sleep(&mut self, on: bool) {
        self.low_may_sleep = on;
    }

    /// The low state of a board that stands alone: the screen is off, the
    /// video chain is down, the CPU clock drops while idle and the chip sleeps
    /// while every task waits. The touch controller stays awake, because its
    /// interrupt line is what ends the state. `restore` leaves it.
    pub fn low_enter(&mut self) {
        let mode = if !self.parts.radio_off {
            None
        } else if self.low_may_sleep {
            Some(AutoSleep::On)
        } else {
            Some(AutoSleep::Off)
        };
        self.low_enter_as(mode);
    }

    /// `low_enter` with the choice made: None keeps the CPU clock up,
    /// `Some(AutoSleep::Off)` lets it drop, the others also let the chip sleep.
    pub fn low_enter_as(&mut self, mode: Option<AutoSleep>) {
        self.dsi_down();
        let name = match mode {
            None => "low (clock kept, no sleep)",
            Some(AutoSleep::Off) => "low (clock drops, no sleep)",
            Some(AutoSleep::On) => "low (clock drops, chip sleeps)",
            Some(AutoSleep::OnWakeAtRest) => "low (test: wake level at rest)",
        };
        // The console stops in the sleeps, so every line comes before them.
        self.log_state(name);
        match mode {
            None => {}
            Some(AutoSleep::Off) => {
                self.parts.dfs = self.hw.dfs(true).ok;
            }
            Some(mode) => {
                self.hw.flush_console();
                let err = self.hw.auto_sleep(mode);
                self.parts.auto_sleep = err.ok;
                // After the switch: the platform reports the sleep time and
                // the sleep counts, which run from boot, only while the
                // sleeps are on.
                self.low_start = self.hw.sleep_times().map(|t| (t, self.hw.now_us()));
                if !err.ok {
                    log::error!(target: "power", "low state: no automatic sleep: {err}");
                }
            }
        }
    }

    /// End the chip's own sleeps. Returns a line for the log with what the
    /// chip did in the low state; the caller logs it when the screen is back.
    fn leave_auto_sleep(&mut self) -> Option<String> {
        if !self.parts.auto_sleep {
            return None;
        }
        // Read the counters first: the platform stops counting sleeps with
        // the sleep itself.
        let end = self.hw.sleep_times();
        let now = self.hw.now_us();
        let err = self.hw.auto_sleep(AutoSleep::Off);
        self.parts.auto_sleep = false;
        Some(match (self.low_start.take(), end) {
            (Some((start, since)), Some(end)) => {
                format!("{}; sleep off: {err}", low_report(start, end, now - since))
            }
            _ => {
                format!("low state: the time asleep is not counted in this build; sleep off: {err}")
            }
        })
    }

    /// Tear down the panel's video chain and release its supply. Frees the
    /// frame buffer and the locks that keep the CPU at full speed, which DFS
    /// and automatic light sleep need.
    pub fn dsi_down(&mut self) {
        self.panel_sleep();
        if !self.dsi_up {
            return;
        }
        self.hw.dsi_down();
        self.dsi_up = false;
        // A rebuilt panel starts awake (its init sends sleep out and display on).
        self.parts.panel_asleep = false;
        log::info!(target: "power", "dsi down: panel, bus and {} released", BOARD.panel.phy_supply.label);
    }

    fn dsi_up(&mut self) {
        if self.dsi_up {
            return;
        }
        let t0 = self.hw.now_us();
        self.hw.dsi_up();
        self.dsi_up = true;
        log::info!(target: "power", "dsi up in {} ms", (self.hw.now_us() - t0) / 1000);
    }

    /// Let the CPU clock drop while idle. A running task holds the CPU at full
    /// speed, so any log line reads the maximum; the drop shows in the
    /// platform's own log lines.
    pub fn dfs(&mut self, on: bool) {
        let err = self.hw.dfs(on);
        if on {
            self.hw.dump_clock_locks();
        }
        self.parts.dfs = on && err.ok;
        log::info!(target: "power", "dfs {}: {err} cpu_mhz={}", if on { "on" } else { "off" }, self.hw.cpu_mhz());
    }

    /// Invalidate the whole screen and draw it now. Returns the time it took in µs.
    pub fn draw_now(&mut self) -> i64 {
        let t0 = self.hw.now_us();
        self.hw.redraw();
        self.hw.now_us() - t0
    }

    /// Everything back on, then a full redraw. Logs the time from `woke_at_us`
    /// (a `now_us` reading) to the end of the redraw.
    pub fn restore(&mut self, label: &str, woke_at_us: i64) {
        let slept = self.leave_auto_sleep();
        if self.parts.dfs {
            self.dfs(false);
        }
        if self.radio_wanted {
            self.radio_on();
        }
        self.dsi_up();
        self.touch_wake();
        self.panel_wake();
        let drawn = self.draw_now();
        self.hw.backlight(self.brightness);
        log::info!(
            target: "power",
            "returned from {label}: screen drawn {} ms after wake (redraw {} ms)",
            (self.hw.now_us() - woke_at_us) / 1000,
            drawn / 1000
        );
        if let Some(report) = slept {
            log::info!(target: "power", "{report}");
        }
    }

    /// Arm the wake sources of a sleep that lasts `secs` at most (0 means
    /// `SLEEP_MAX_S`). Nothing else changes yet: the screen stays as it is.
    /// The sleep is refused when the wake timer cannot be armed, because
    /// nothing else is sure to wake a board that stands alone.
    pub fn arm_sleep(&mut self, kind: SleepKind, secs: u32) -> Result<ArmedSleep, SleepRefused> {
        // Before the wake sources: the end of the chip's own sleeps takes the
        // touch line's wake source away, and this sleep needs it armed.
        if let Some(report) = self.leave_auto_sleep() {
            log::info!(target: "power", "{report}");
        }
        let secs = if secs == 0 { SLEEP_MAX_S } else { secs };
        let (name, armed) = match kind {
            SleepKind::Light { .. } => ("light", self.hw.arm_light_sleep(secs)),
            SleepKind::Deep { tag } => {
                let keep = DeepKeep {
                    tag,
                    brightness: self.brightness,
                    radio_on: self.radio_wanted,
                };
                ("deep", self.hw.arm_deep_sleep(secs, keep))
            }
        };
        log::info!(target: "power", "{name} sleep wake sources: {}", armed.report);
        if !armed.timer.ok {
            self.hw.disarm_sleep();
            log::error!(target: "power", "{name} sleep refused: the wake timer could not be armed ({})", armed.timer);
            return Err(SleepRefused);
        }
        if !armed.others_ok {
            log::warn!(target: "power", "{name} sleep: a wake source could not be armed; the timer wakes the board after {secs} s");
        }
        Ok(ArmedSleep { kind })
    }

    /// Turn the parts off and sleep. A light sleep returns at the wake; the
    /// caller restores the screen. A deep sleep does not return: its wake is a
    /// reset, and the next boot's `BootInfo` hands back the tag.
    pub fn sleep(&mut self, armed: ArmedSleep) -> LightSleep {
        self.panel_sleep();
        self.touch_sleep();
        let keep_dsi = match armed.kind {
            SleepKind::Deep { .. } => {
                if let Some(f) = self.before_deep_sleep.as_mut() {
                    f();
                }
                self.radio_off();
                self.log_state("deep-sleep-entry");
                self.hw.flush_console();
                self.hw.deep_sleep()
            }
            SleepKind::Light { keep_dsi } => keep_dsi,
        };
        if !keep_dsi {
            self.dsi_down();
        }
        self.log_state(if keep_dsi {
            "light-sleep-entry (dsi kept)"
        } else {
            "light-sleep-entry (dsi down)"
        });
        self.hw.flush_console();
        let t0 = self.hw.now_us();
        let sleep = self.hw.light_sleep();
        log::info!(
            target: "power",
            "light sleep: {} slept {} ms, wake source {}",
            sleep.outcome,
            (sleep.woke_at_us - t0) / 1000,
            sleep.wake_source
        );
        sleep
    }

    /// Light sleep until a wake source fires, `secs` at most (0 means
    /// `SLEEP_MAX_S`). `keep_dsi` false tears the video chain down first.
    pub fn light_sleep(&mut self, secs: u32, keep_dsi: bool) -> Result<LightSleep, SleepRefused> {
        let armed = self.arm_sleep(SleepKind::Light { keep_dsi }, secs)?;
        Ok(self.sleep(armed))
    }

    /// Deep sleep until the wake line or the timer fires, `secs` at most (0
    /// means `SLEEP_MAX_S`). Returns only when the sleep is refused.
    pub fn deep_sleep(&mut self, secs: u32, tag: u32) -> SleepRefused {
        match self.arm_sleep(SleepKind::Deep { tag }, secs) {
            Ok(armed) => {
                self.sleep(armed);
                unreachable!("a deep sleep ends in a reset")
            }
            Err(refused) => refused,
        }
    }

    /// Log the deep sleep wake time, from the timer firing to a drawn screen. The
    /// boot (ROM, bootloader, app start, board and UI init) is inside this figure.
    pub fn report_deep_wake(&self, wake_at_us: u64) {
        let now = self.hw.wall_us();
        let since_timer = if wake_at_us > 0 && now > wake_at_us {
            ((now - wake_at_us) / 1000).to_string()
        } else {
            "?".into()
        };
        log::info!(target: "power", "returned from deep sleep: screen drawn {since_timer} ms after the timer fired");
    }
}

/// Log what the chip reported at start.
pub fn log_boot(boot: &BootInfo) {
    log::info!(
        target: "power",
        "boot: reset reason {} ({}), wake source {}",
        boot.reset_reason,
        boot.reset_name,
        boot.wake_source
    );
}

/// What the chip did in a low state of `elapsed_us`, from the sleep times at
/// its start and its end. The awake time is the rest of the elapsed time, and
/// is left out once a sleep was refused: a refused sleep adds its call time.
fn low_report(start: SleepTimes, end: SleepTimes, elapsed_us: i64) -> String {
    let asleep_us = end.asleep_us - start.asleep_us;
    let sleeps = end.sleeps.wrapping_sub(start.sleeps);
    let refused = end.refused.wrapping_sub(start.refused);
    let (elapsed, asleep) = (elapsed_us / 1000, asleep_us / 1000);
    if refused == 0 {
        format!(
            "low state for {elapsed} ms: asleep {asleep} ms ({sleeps} sleeps, 0 refused), awake {} ms",
            (elapsed_us - asleep_us) / 1000,
        )
    } else {
        format!(
            "low state for {elapsed} ms: {asleep} ms in the sleep call, refused attempts included ({sleeps} sleeps, {refused} refused)"
        )
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;
    use crate::fake::{Call, FakeHw};

    const KEEP_9: DeepKeep = DeepKeep {
        tag: 9,
        brightness: 100,
        radio_on: true,
    };

    fn power() -> Power<FakeHw> {
        Power::new(FakeHw::default())
    }

    #[test]
    fn low_report_counts_from_the_start_of_the_low_state() {
        let start = SleepTimes {
            asleep_us: 5_000_000,
            sleeps: 40,
            refused: 2,
        };
        let end = SleepTimes {
            asleep_us: 16_920_000,
            sleeps: 170,
            refused: 2,
        };
        assert_eq!(
            low_report(start, end, 12_070_000),
            "low state for 12070 ms: asleep 11920 ms (130 sleeps, 0 refused), awake 150 ms"
        );
    }

    #[test]
    fn low_report_gives_no_awake_time_after_a_refused_sleep() {
        let end = SleepTimes {
            asleep_us: 3_911_000,
            sleeps: 0,
            refused: 1872,
        };
        assert_eq!(
            low_report(SleepTimes::default(), end, 5_982_000),
            "low state for 5982 ms: 3911 ms in the sleep call, refused attempts included (0 sleeps, 1872 refused)"
        );
    }

    /// The calls since the last `take`.
    fn take(power: &mut Power<FakeHw>) -> alloc::vec::Vec<Call> {
        core::mem::take(&mut power.hw_mut().calls)
    }

    #[test]
    fn starts_fully_on() {
        let p = power();
        assert!(p.screen_live());
        assert!(!p.dsi_is_down());
        assert_eq!(p.brightness(), 100);
        assert_eq!(p.parts, Parts::default());
        assert!(p.hw().calls.is_empty());
    }

    #[test]
    fn screen_off_sleeps_the_panel_then_the_touch() {
        let mut p = power();
        p.panel_sleep();
        p.touch_sleep();
        assert_eq!(
            take(&mut p),
            vec![
                Call::Backlight(0),
                Call::Panel(PanelCmd::DisplayOff),
                Call::Panel(PanelCmd::SleepIn),
                Call::Delay(SLEEP_IN_WAIT_MS),
                Call::TouchSleep,
            ]
        );
        assert!(!p.screen_live());
        assert_eq!(
            p.parts,
            Parts {
                panel_asleep: true,
                touch_asleep: true,
                ..Parts::default()
            }
        );
    }

    #[test]
    fn a_part_that_is_already_off_is_left_alone() {
        let mut p = power();
        p.panel_sleep();
        p.touch_sleep();
        take(&mut p);
        p.panel_sleep();
        p.touch_sleep();
        assert_eq!(take(&mut p), vec![]);
    }

    #[test]
    fn screen_on_wakes_touch_then_panel_then_draws_then_lights() {
        let mut p = power();
        p.panel_sleep();
        p.touch_sleep();
        take(&mut p);
        p.restore("test", 0);
        assert_eq!(
            take(&mut p),
            vec![
                Call::Delay(BOARD.touch.min_asleep_ms),
                Call::TouchWake,
                Call::TouchRead,
                Call::Panel(PanelCmd::SleepOut),
                Call::Delay(SLEEP_OUT_WAIT_MS),
                Call::Panel(PanelCmd::DisplayOn),
                Call::Redraw,
                Call::Backlight(100),
            ]
        );
        assert!(p.screen_live());
        assert_eq!(p.parts, Parts::default());
    }

    #[test]
    fn a_wake_waits_until_the_touch_controller_has_been_asleep_long_enough() {
        let mut p = power();
        p.touch_sleep();
        p.hw_mut().now_us += 20_000;
        take(&mut p);
        p.restore("test", 0);
        assert_eq!(take(&mut p)[..2], [Call::Delay(30), Call::TouchWake]);

        p.touch_sleep();
        p.hw_mut().now_us += 50_000;
        take(&mut p);
        p.restore("test", 0);
        assert_eq!(take(&mut p)[0], Call::TouchWake, "no wait after 50 ms");
    }

    /// Run `poll` every 10 ms for `ms`, and return the hardware calls.
    fn poll_for(p: &mut Power<FakeHw>, ms: i64) -> alloc::vec::Vec<Call> {
        for _ in 0..ms / 10 {
            p.hw_mut().now_us += 10_000;
            let now = p.hw().now_us();
            p.poll(now);
        }
        take(p)
    }

    #[test]
    fn poll_asks_the_touch_controller_once_a_second_and_soon_after_a_wake() {
        let mut p = power();
        assert_eq!(
            poll_for(&mut p, 2000),
            vec![Call::TouchRead, Call::TouchRead]
        );
        p.touch_sleep();
        take(&mut p);
        assert_eq!(poll_for(&mut p, 3000), vec![], "asleep: not asked");
        p.restore("test", 0);
        take(&mut p);
        assert_eq!(
            poll_for(&mut p, 60),
            vec![Call::TouchRead],
            "50 ms after the wake"
        );
    }

    #[test]
    fn three_failed_reads_send_the_wake_signal_again() {
        let mut p = power();
        p.hw_mut().fail.push(Call::TouchRead);
        let calls = poll_for(&mut p, 250);
        assert_eq!(
            calls,
            vec![
                Call::TouchRead,
                Call::TouchRead,
                Call::TouchRead,
                Call::TouchWake
            ]
        );
        p.hw_mut().fail.clear();
        assert_eq!(poll_for(&mut p, 100), vec![Call::TouchRead]);
        assert_eq!(
            poll_for(&mut p, 1000),
            vec![Call::TouchRead],
            "back to once a second"
        );
    }

    #[test]
    fn six_failed_reads_reset_the_touch_controller() {
        let mut p = power();
        p.hw_mut().fail.push(Call::TouchRead);
        let calls = poll_for(&mut p, 550);
        assert_eq!(calls.iter().filter(|c| **c == Call::TouchRead).count(), 6);
        assert_eq!(calls.last(), Some(&Call::TouchRecover));
        assert_eq!(
            calls.iter().filter(|c| **c == Call::TouchWake).count(),
            1,
            "the wake signal came first"
        );
    }

    #[test]
    fn a_board_without_touch_looks_for_it_every_ten_seconds_and_goes_on_when_it_is_found() {
        let mut p = power();
        p.hw_mut().touch_absent = true;
        p.hw_mut().fail.push(Call::TouchRecover);
        assert_eq!(
            poll_for(&mut p, 25_000),
            vec![Call::TouchRecover, Call::TouchRecover, Call::TouchRecover]
        );
        p.hw_mut().fail.clear();
        assert_eq!(
            poll_for(&mut p, 10_000)[..2],
            [Call::TouchRecover, Call::TouchRead]
        );
        assert!(p.hw().touch_present());
    }

    #[test]
    fn sleep_and_wake_on_a_board_without_touch_do_not_stop_the_screen() {
        let mut p = power();
        p.hw_mut().touch_absent = true;
        p.hw_mut().fail.extend([Call::TouchSleep, Call::TouchWake]);
        p.panel_sleep();
        p.touch_sleep();
        p.restore("test", 0);
        assert!(p.screen_live());
        assert_eq!(take(&mut p).last(), Some(&Call::Backlight(100)));
    }

    #[test]
    fn brightness_set_while_the_screen_is_off_is_kept_for_the_return() {
        let mut p = power();
        p.set_brightness(70);
        assert_eq!(take(&mut p), vec![Call::Backlight(70)]);
        p.panel_sleep();
        take(&mut p);
        p.set_brightness(40);
        assert_eq!(take(&mut p), vec![], "no light while the panel sleeps");
        assert_eq!(p.brightness(), 40);
        p.restore("test", 0);
        assert_eq!(take(&mut p).last(), Some(&Call::Backlight(40)));
    }

    #[test]
    fn dim_leaves_the_kept_brightness_alone() {
        let mut p = power();
        p.dim(10);
        assert_eq!(take(&mut p), vec![Call::Backlight(10)]);
        assert_eq!(p.brightness(), 100);
        p.restore("test", 0);
        assert_eq!(take(&mut p), vec![Call::Redraw, Call::Backlight(100)]);
    }

    #[test]
    fn each_step_of_the_ladder_adds_one_part() {
        let mut p = power();
        p.panel_sleep();
        assert_eq!(
            p.parts,
            Parts {
                panel_asleep: true,
                ..Parts::default()
            }
        );
        p.touch_sleep();
        assert_eq!(
            p.parts,
            Parts {
                panel_asleep: true,
                touch_asleep: true,
                ..Parts::default()
            }
        );
        p.radio_off();
        assert_eq!(
            p.parts,
            Parts {
                panel_asleep: true,
                touch_asleep: true,
                radio_off: true,
                dfs: false,
                ..Parts::default()
            }
        );
        p.dsi_down();
        // The video chain is down, so the panel is gone, not asleep.
        assert_eq!(
            p.parts,
            Parts {
                panel_asleep: false,
                touch_asleep: true,
                radio_off: true,
                dfs: false,
                ..Parts::default()
            }
        );
        assert!(p.dsi_is_down());
        assert!(!p.screen_live());
        p.dfs(true);
        assert_eq!(
            p.parts,
            Parts {
                panel_asleep: false,
                touch_asleep: true,
                radio_off: true,
                dfs: true,
                ..Parts::default()
            }
        );
    }

    #[test]
    fn restore_from_the_lowest_awake_state_runs_in_order() {
        let mut p = power();
        p.panel_sleep();
        p.touch_sleep();
        p.radio_off();
        p.dsi_down();
        p.dfs(true);
        take(&mut p);
        p.restore("test", 0);
        assert_eq!(
            take(&mut p),
            vec![
                Call::Dfs(false),
                Call::Radio(true),
                Call::DsiUp,
                Call::Delay(BOARD.touch.min_asleep_ms),
                Call::TouchWake,
                Call::TouchRead,
                // No panel command: the rebuilt panel starts awake.
                Call::Redraw,
                Call::Backlight(100),
            ]
        );
        assert!(p.screen_live());
        assert_eq!(p.parts, Parts::default());
    }

    #[test]
    fn dsi_down_sleeps_the_panel_first() {
        let mut p = power();
        p.dsi_down();
        assert_eq!(
            take(&mut p),
            vec![
                Call::Backlight(0),
                Call::Panel(PanelCmd::DisplayOff),
                Call::Panel(PanelCmd::SleepIn),
                Call::Delay(SLEEP_IN_WAIT_MS),
                Call::DsiDown,
            ]
        );
        p.dsi_down();
        assert_eq!(take(&mut p), vec![], "a second call does nothing");
    }

    #[test]
    fn light_sleep_arms_the_wake_first_then_turns_the_screen_off_and_sleeps() {
        let mut p = power();
        let wake = p.light_sleep(5, true).unwrap();
        assert_eq!(
            take(&mut p),
            vec![
                Call::ArmLightSleep(5),
                Call::Backlight(0),
                Call::Panel(PanelCmd::DisplayOff),
                Call::Panel(PanelCmd::SleepIn),
                Call::Delay(SLEEP_IN_WAIT_MS),
                Call::TouchSleep,
                Call::FlushConsole,
                Call::LightSleep,
            ]
        );
        assert!(wake.outcome.ok && wake.by_timer);
        assert_eq!(wake.woke_at_us, p.hw().now_us());
        assert!(!p.screen_live(), "the caller restores the screen");
    }

    #[test]
    fn light_sleep_without_the_video_chain_takes_it_down() {
        let mut p = power();
        p.light_sleep(5, false).unwrap();
        assert!(take(&mut p).contains(&Call::DsiDown));
        assert!(p.dsi_is_down());
    }

    #[test]
    fn a_sleep_with_no_time_gets_the_longest_time() {
        let mut p = power();
        p.light_sleep(0, true).unwrap();
        assert_eq!(take(&mut p)[0], Call::ArmLightSleep(SLEEP_MAX_S));
    }

    #[test]
    fn a_light_sleep_is_refused_when_the_timer_does_not_arm_and_the_screen_stays_on() {
        let mut p = power();
        p.hw_mut().fail.push(Call::ArmLightSleep(5));
        assert_eq!(p.light_sleep(5, true), Err(SleepRefused));
        assert_eq!(
            take(&mut p),
            vec![Call::ArmLightSleep(5), Call::DisarmSleep],
            "no part is turned off and the chip does not sleep"
        );
        assert!(p.screen_live());
        assert_eq!(p.parts, Parts::default());
    }

    #[test]
    fn a_wake_line_that_does_not_arm_does_not_stop_a_sleep_with_a_timer() {
        let mut p = power();
        p.hw_mut().wake_line_fails = true;
        assert!(p.light_sleep(5, true).is_ok());
        assert!(take(&mut p).contains(&Call::LightSleep));
    }

    #[test]
    fn a_light_sleep_that_the_chip_refuses_reports_it() {
        let mut p = power();
        p.hw_mut().fail.push(Call::LightSleep);
        let wake = p.light_sleep(5, true).unwrap();
        assert!(!wake.outcome.ok);
    }

    #[test]
    fn deep_sleep_arms_the_wake_turns_everything_off_and_does_not_return() {
        extern crate std;
        use std::panic::{AssertUnwindSafe, catch_unwind};

        let mut p = power();
        let slept = catch_unwind(AssertUnwindSafe(|| p.deep_sleep(5, 9)));
        assert!(
            slept.is_err(),
            "the fake's deep sleep panics in place of the reset"
        );
        assert_eq!(
            take(&mut p),
            vec![
                Call::ArmDeepSleep {
                    secs: 5,
                    keep: KEEP_9
                },
                Call::Backlight(0),
                Call::Panel(PanelCmd::DisplayOff),
                Call::Panel(PanelCmd::SleepIn),
                Call::Delay(SLEEP_IN_WAIT_MS),
                Call::TouchSleep,
                Call::Radio(false),
                Call::FlushConsole,
            ]
        );
    }

    #[test]
    fn a_deep_sleep_with_no_time_gets_the_longest_time() {
        extern crate std;
        use std::panic::{AssertUnwindSafe, catch_unwind};

        let mut p = power();
        let _ = catch_unwind(AssertUnwindSafe(|| p.deep_sleep(0, 0)));
        assert_eq!(
            take(&mut p)[0],
            Call::ArmDeepSleep {
                secs: SLEEP_MAX_S,
                keep: DeepKeep { tag: 0, ..KEEP_9 }
            }
        );
    }

    #[test]
    fn a_deep_sleep_is_refused_when_the_timer_does_not_arm_and_the_board_stays_up() {
        let mut p = power();
        p.hw_mut().fail.push(Call::ArmDeepSleep {
            secs: 5,
            keep: KEEP_9,
        });
        assert_eq!(p.deep_sleep(5, 9), SleepRefused);
        assert_eq!(
            take(&mut p),
            vec![
                Call::ArmDeepSleep {
                    secs: 5,
                    keep: KEEP_9
                },
                Call::DisarmSleep
            ]
        );
        assert!(p.screen_live());
    }

    #[test]
    fn with_the_search_off_an_absent_touch_controller_is_left_alone() {
        let mut p = power();
        p.hw_mut().touch_absent = true;
        p.set_touch_search(false);
        p.poll(60_000_000);
        assert_eq!(take(&mut p), vec![]);
        p.set_touch_search(true);
        p.poll(60_000_000);
        assert_eq!(take(&mut p), vec![Call::TouchRecover]);
    }

    #[test]
    fn the_radio_field_in_log_lines_carries_the_chip_name() {
        let text = format!("{:?}", Parts::default());
        assert_eq!(
            text,
            format!(
                "Parts {{ panel_asleep: false, touch_asleep: false, {}_off: false, dfs: false, auto_sleep: false }}",
                radio_key()
            )
        );
    }

    #[test]
    fn a_board_that_starts_with_the_radio_off_keeps_it_off_over_a_restore() {
        let mut p = power();
        p.start_with_radio_off();
        assert_eq!(take(&mut p), vec![Call::Radio(false)]);
        assert!(p.parts.radio_off && !p.radio_wanted());
        p.panel_sleep();
        p.restore("test", 0);
        assert!(!take(&mut p).contains(&Call::Radio(true)));
        assert!(p.parts.radio_off);
    }

    #[test]
    fn a_radio_that_an_app_asked_for_comes_back_after_a_state_that_held_it_off() {
        let mut p = power();
        p.start_with_radio_off();
        p.set_radio(true);
        assert!(!p.parts.radio_off && p.radio_wanted());
        p.radio_off();
        take(&mut p);
        p.restore("test", 0);
        assert!(take(&mut p).contains(&Call::Radio(true)));
        p.set_radio(false);
        p.restore("test", 0);
        assert!(p.parts.radio_off);
    }

    #[test]
    fn the_low_state_takes_the_video_chain_down_and_lets_the_chip_sleep_with_touch_awake() {
        let mut p = power();
        p.start_with_radio_off();
        p.set_low_may_sleep(true);
        p.panel_sleep();
        take(&mut p);
        p.low_enter();
        assert_eq!(
            take(&mut p),
            vec![
                Call::DsiDown,
                Call::FlushConsole,
                Call::AutoSleep(AutoSleep::On)
            ]
        );
        assert!(p.parts.auto_sleep && !p.parts.touch_asleep);

        p.restore("test", 0);
        let calls = take(&mut p);
        assert_eq!(
            calls[0],
            Call::AutoSleep(AutoSleep::Off),
            "awake before anything else"
        );
        assert!(calls.contains(&Call::DsiUp) && !calls.contains(&Call::TouchWake));
        assert!(!p.parts.auto_sleep && p.screen_live());
    }

    #[test]
    fn a_commanded_sleep_from_the_low_state_ends_the_chips_own_sleeps_before_it_arms() {
        let mut p = power();
        p.start_with_radio_off();
        p.set_low_may_sleep(true);
        p.panel_sleep();
        p.low_enter();
        take(&mut p);
        p.light_sleep(5, false).unwrap();
        let calls = take(&mut p);
        let off = calls
            .iter()
            .position(|c| *c == Call::AutoSleep(AutoSleep::Off));
        let arm = calls.iter().position(|c| *c == Call::ArmLightSleep(5));
        assert!(off.is_some() && off < arm, "{calls:?}");
    }

    #[test]
    fn the_low_state_does_not_sleep_when_it_may_not_and_keeps_the_clock_up_with_the_radio_on() {
        let mut p = power();
        p.start_with_radio_off();
        p.set_low_may_sleep(false);
        p.low_enter();
        assert!(p.hw().calls.contains(&Call::Dfs(true)));
        assert!(p.parts.dfs && !p.parts.auto_sleep);
        p.restore("test", 0);
        assert!(!p.parts.dfs);

        p.set_low_may_sleep(true);
        p.set_radio(true);
        take(&mut p);
        p.low_enter();
        let calls = take(&mut p);
        assert!(calls.contains(&Call::DsiDown));
        assert!(
            !calls
                .iter()
                .any(|c| matches!(c, Call::Dfs(_) | Call::AutoSleep(_)))
        );
    }

    #[test]
    fn a_radio_request_in_the_low_state_ends_the_sleep_first() {
        let mut p = power();
        p.start_with_radio_off();
        p.set_low_may_sleep(true);
        p.low_enter();
        take(&mut p);
        p.set_radio(true);
        assert_eq!(
            take(&mut p),
            vec![Call::AutoSleep(AutoSleep::Off), Call::Radio(true)]
        );
    }

    #[test]
    fn a_commanded_sleep_from_the_low_state_ends_the_chip_s_own_sleep_first() {
        let mut p = power();
        p.start_with_radio_off();
        p.set_low_may_sleep(true);
        p.low_enter();
        take(&mut p);
        p.light_sleep(5, false).unwrap();
        let calls = take(&mut p);
        let off = calls
            .iter()
            .position(|c| *c == Call::AutoSleep(AutoSleep::Off));
        let sleep = calls.iter().position(|c| *c == Call::LightSleep);
        assert!(off.is_some() && off < sleep);
    }

    #[test]
    fn a_read_by_the_input_glue_counts_as_the_check_so_poll_does_not_read_too() {
        let mut p = power();
        p.touch_seen(true, 0);
        assert!(poll_for(&mut p, 900).is_empty());
        p.touch_seen(true, 900_000);
        assert!(
            poll_for(&mut p, 900).is_empty(),
            "each read moves the check"
        );
        assert_eq!(poll_for(&mut p, 500), vec![Call::TouchRead]);
    }

    #[test]
    fn a_failed_read_by_the_input_glue_starts_the_recovery() {
        let mut p = power();
        p.hw_mut().fail.push(Call::TouchRead);
        p.touch_seen(false, 0);
        let calls = poll_for(&mut p, 1000);
        assert!(calls.contains(&Call::TouchWake), "{calls:?}");
        assert!(calls.contains(&Call::TouchRecover), "{calls:?}");
    }

    #[test]
    fn a_deep_sleep_keeps_the_brightness_and_the_radio_request() {
        extern crate std;
        use std::panic::{AssertUnwindSafe, catch_unwind};
        let mut p = power();
        p.start_with_radio_off();
        p.set_brightness(40);
        take(&mut p);
        let _ = catch_unwind(AssertUnwindSafe(|| p.deep_sleep(5, 7)));
        assert_eq!(
            p.hw().calls[0],
            Call::ArmDeepSleep {
                secs: 5,
                keep: DeepKeep {
                    tag: 7,
                    brightness: 40,
                    radio_on: false
                }
            }
        );
    }
}
