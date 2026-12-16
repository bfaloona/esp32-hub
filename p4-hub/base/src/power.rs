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

pub struct Power<H: PowerHw> {
    hw: H,
    dsi_up: bool,
    brightness: u32,
    pub parts: Parts,
}

impl<H: PowerHw> Power<H> {
    /// `hw` is a board that is fully on: panel, touch and radio chip.
    pub fn new(hw: H) -> Self {
        Power {
            hw,
            dsi_up: true,
            brightness: 100,
            parts: Parts::default(),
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
        self.parts.touch_asleep = true;
        log::info!(target: "power", "touch sleep: {err}");
    }

    fn touch_wake(&mut self) {
        if !self.parts.touch_asleep {
            return;
        }
        let err = self.hw.touch_wake();
        let read = self.hw.touch_read();
        self.parts.touch_asleep = false;
        log::info!(target: "power", "touch wake: {err}, first read {read}");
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

    /// Light sleep until a wake source fires (the timer only if `secs` is
    /// given). `keep_dsi` false tears the video chain down first. Returns the
    /// `now_us` reading at wake.
    pub fn light_sleep(&mut self, secs: Option<u32>, keep_dsi: bool) -> i64 {
        self.panel_sleep();
        self.touch_sleep();
        if !keep_dsi {
            self.dsi_down();
        }
        let sources = self.hw.arm_light_sleep(secs);
        log::info!(target: "power", "light sleep wake sources: {sources}");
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
        sleep.woke_at_us
    }

    /// Deep sleep with a timer wake (if `secs` > 0) and the wake line. Does not
    /// return: the wake is a reset, and the next boot's `BootInfo` hands back `tag`.
    pub fn deep_sleep(&mut self, secs: u32, tag: u32) -> ! {
        self.panel_sleep();
        self.touch_sleep();
        self.radio_off();
        self.hw.arm_deep_sleep(secs, tag);
        self.log_state("deep-sleep-entry");
        self.hw.flush_console();
        self.hw.deep_sleep()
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
    fn light_sleep_turns_the_screen_off_arms_the_wake_and_returns_the_wake_time() {
        let mut p = power();
        let woke = p.light_sleep(Some(5), true);
        assert_eq!(
            take(&mut p),
            vec![
                Call::Backlight(0),
                Call::Panel(PanelCmd::DisplayOff),
                Call::Panel(PanelCmd::SleepIn),
                Call::Delay(SLEEP_IN_WAIT_MS),
                Call::TouchSleep,
                Call::ArmLightSleep(Some(5)),
                Call::FlushConsole,
                Call::LightSleep,
            ]
        );
        assert_eq!(woke, p.hw().now_us());
        assert!(!p.screen_live(), "the caller restores the screen");
    }

    #[test]
    fn light_sleep_without_the_video_chain_takes_it_down_before_the_wake_is_armed() {
        let mut p = power();
        p.light_sleep(None, false);
        let calls = take(&mut p);
        let at = |c: &Call| calls.iter().position(|x| x == c).unwrap();
        assert!(at(&Call::DsiDown) < at(&Call::ArmLightSleep(None)));
        assert!(p.dsi_is_down());
    }

    #[test]
    fn deep_sleep_turns_everything_off_arms_the_wake_and_does_not_return() {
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
                Call::Backlight(0),
                Call::Panel(PanelCmd::DisplayOff),
                Call::Panel(PanelCmd::SleepIn),
                Call::Delay(SLEEP_IN_WAIT_MS),
                Call::TouchSleep,
                Call::Radio(false),
                Call::ArmDeepSleep { secs: 5, tag: 9 },
                Call::FlushConsole,
            ]
        );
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
