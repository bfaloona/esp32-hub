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
use alloc::string::ToString;
use core::fmt;

use crate::board::BOARD;
use crate::hal::{BootInfo, Outcome, PanelCmd, PowerHw};

/// MIPI DCS: wait 120 ms after sleep out before the next command, and 5 ms
/// after sleep in.
const SLEEP_OUT_WAIT_MS: u32 = 120;
const SLEEP_IN_WAIT_MS: u32 = 5;

/// The touch controller ignores a wake that comes too soon after its sleep
/// command, and then stays asleep: on the board every wake up to 15 ms after
/// the command failed, and every wake from 20 ms on worked (research RT-18,
/// display firmware fault recovery, item PW-5).
const TOUCH_MIN_ASLEEP_US: i64 = 50_000;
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

/// Which parts are off. Whether the video chain is down is `Power::dsi_is_down`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts {
    pub panel_asleep: bool,
    pub touch_asleep: bool,
    pub radio_off: bool,
    pub dfs: bool,
}

/// The log lines name the radio field after the board's chip.
impl fmt::Debug for Parts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parts")
            .field("panel_asleep", &self.panel_asleep)
            .field("touch_asleep", &self.touch_asleep)
            .field(&format!("{}_off", radio_key()), &self.radio_off)
            .field("dfs", &self.dfs)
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

/// How a light sleep ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightWake {
    /// The `now_us` reading at wake.
    pub woke_at_us: i64,
    /// True: the wake timer ended the sleep, not the wake line or the link.
    pub by_timer: bool,
    /// False: the chip refused to sleep and returned at once, awake.
    pub slept: bool,
}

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
        }
    }

    pub fn hw(&self) -> &H {
        &self.hw
    }

    #[cfg(test)]
    pub(crate) fn hw_mut(&mut self) -> &mut H {
        &mut self.hw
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

    pub fn log_state(&self, name: &str) {
        log::info!(
            target: "power",
            "state={name} cpu_mhz_running={} screen_live={} parts={:?} dsi_down={} {}",
            self.hw.cpu_mhz(),
            self.screen_live(),
            self.parts,
            self.dsi_is_down(),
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

    fn touch_wake(&mut self) {
        if !self.parts.touch_asleep {
            return;
        }
        let asleep_us = self.hw.now_us() - self.touch_slept_us;
        if asleep_us < TOUCH_MIN_ASLEEP_US {
            self.hw
                .delay_ms(((TOUCH_MIN_ASLEEP_US - asleep_us + 999) / 1000) as u32);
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
        if self.hw.touch_read().ok {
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

    /// The wake of the touch controller alone, for the fault test.
    #[cfg(feature = "fault-test")]
    pub fn touch_wake_now(&mut self) {
        self.touch_wake();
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
        if self.parts.dfs {
            self.dfs(false);
        }
        self.radio_on();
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
    }

    /// Arm the wake sources of a sleep that lasts `secs` at most (0 means
    /// `SLEEP_MAX_S`). Nothing else changes yet: the screen stays as it is.
    /// The sleep is refused when the wake timer cannot be armed, because
    /// nothing else is sure to wake a board that stands alone.
    pub fn arm_sleep(&mut self, kind: SleepKind, secs: u32) -> Result<ArmedSleep, SleepRefused> {
        let secs = if secs == 0 { SLEEP_MAX_S } else { secs };
        let (name, armed) = match kind {
            SleepKind::Light { .. } => ("light", self.hw.arm_light_sleep(secs)),
            SleepKind::Deep { tag } => ("deep", self.hw.arm_deep_sleep(secs, tag)),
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
    pub fn sleep(&mut self, armed: ArmedSleep) -> LightWake {
        self.panel_sleep();
        self.touch_sleep();
        let keep_dsi = match armed.kind {
            SleepKind::Deep { .. } => {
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
        LightWake {
            woke_at_us: sleep.woke_at_us,
            by_timer: sleep.by_timer,
            slept: sleep.outcome.ok,
        }
    }

    /// Light sleep until a wake source fires, `secs` at most (0 means
    /// `SLEEP_MAX_S`). `keep_dsi` false tears the video chain down first.
    pub fn light_sleep(&mut self, secs: u32, keep_dsi: bool) -> Result<LightWake, SleepRefused> {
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

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;
    use crate::fake::{Call, FakeHw};

    fn power() -> Power<FakeHw> {
        Power::new(FakeHw::default())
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
                Call::Delay(50),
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
                dfs: false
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
                dfs: false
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
                dfs: true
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
                Call::Delay(50),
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
        assert_eq!(
            wake,
            LightWake {
                woke_at_us: p.hw().now_us(),
                by_timer: true,
                slept: true
            }
        );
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
        assert!(!wake.slept);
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
                Call::ArmDeepSleep { secs: 5, tag: 9 },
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
                tag: 0
            }
        );
    }

    #[test]
    fn a_deep_sleep_is_refused_when_the_timer_does_not_arm_and_the_board_stays_up() {
        let mut p = power();
        p.hw_mut().fail.push(Call::ArmDeepSleep { secs: 5, tag: 9 });
        assert_eq!(p.deep_sleep(5, 9), SleepRefused);
        assert_eq!(
            take(&mut p),
            vec![Call::ArmDeepSleep { secs: 5, tag: 9 }, Call::DisarmSleep]
        );
        assert!(p.screen_live());
    }

    #[test]
    fn the_radio_field_in_log_lines_carries_the_chip_name() {
        let text = format!("{:?}", Parts::default());
        assert_eq!(
            text,
            format!(
                "Parts {{ panel_asleep: false, touch_asleep: false, {}_off: false, dfs: false }}",
                radio_key()
            )
        );
    }
}
