//! The idle policy: what the board does when nobody touches it.
//!
//! The board stands alone, so it lowers its own power: after a time with no
//! touch the screen dims, then it goes off, then the board enters its low
//! state. A touch brings it back. This module decides; it changes no hardware.
//! The shell reads each new state and tells the power state machine.
//!
//! An app can hold the board awake (a reader shows one page for minutes), and
//! can change the times.

use crate::hal::TouchSignal;

/// The times of the idle policy. An app can change them at run time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleConfig {
    /// Seconds without a touch before the screen dims. 0: it never dims.
    pub dim_after_s: u32,
    /// Seconds without a touch before the screen goes off. 0: it never goes
    /// off, and the board never enters the low state.
    pub off_after_s: u32,
    /// Seconds with the screen off before the board enters the low state.
    pub low_after_s: u32,
    /// The backlight while dimmed, 1 to 100. The screen never gets brighter
    /// by dimming.
    pub dim_percent: u32,
}

impl IdleConfig {
    /// Dim after 30 s, off after 2 minutes (owner, 2026-12-15).
    pub const DEFAULT: Self = IdleConfig {
        dim_after_s: 30,
        off_after_s: 120,
        low_after_s: 10,
        dim_percent: 10,
    };
}

/// Where the idle policy has the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleState {
    /// The screen is on at the brightness the app set.
    Active,
    /// The screen is on at the dim brightness.
    Dimmed,
    /// The screen is off. A touch brings it back fast.
    ScreenOff,
    /// The screen is off and the board draws as little as it can while a
    /// touch can still wake it.
    Low,
}

impl IdleState {
    /// The name in log lines.
    pub fn name(self) -> &'static str {
        match self {
            IdleState::Active => "active",
            IdleState::Dimmed => "dimmed",
            IdleState::ScreenOff => "screen off",
            IdleState::Low => "low",
        }
    }

    /// True in the states that show nothing.
    pub fn screen_is_off(self) -> bool {
        matches!(self, IdleState::ScreenOff | IdleState::Low)
    }
}

pub struct Idle {
    config: IdleConfig,
    state: IdleState,
    /// The last touch, or the last other event that counts as one.
    active_us: i64,
    /// When the screen went off.
    off_us: i64,
    /// How many keep-awake requests are held.
    holds: u32,
    /// True from a touch that woke the screen until the finger lifts.
    swallow: bool,
    /// A test: the policy acts as if no hold were held.
    holds_ignored: bool,
    /// False: nothing can end a screen-off state, so the screen stays on.
    wake_works: bool,
}

impl Idle {
    pub fn new(config: IdleConfig, now_us: i64) -> Self {
        Idle {
            config,
            state: IdleState::Active,
            active_us: now_us,
            off_us: now_us,
            holds: 0,
            swallow: false,
            holds_ignored: false,
            wake_works: true,
        }
    }

    pub fn state(&self) -> IdleState {
        self.state
    }

    pub fn config(&self) -> IdleConfig {
        self.config
    }

    /// New times. They count from the last touch, as the old ones did.
    pub fn set_config(&mut self, config: IdleConfig) {
        self.config = config;
    }

    /// Whether a touch can end a screen-off state. False on a board whose
    /// touch controller does not answer: the policy then stops at the dimmed
    /// state, because a dark screen would stay dark until a power cycle.
    pub fn set_wake_works(&mut self, works: bool) {
        self.wake_works = works;
    }

    /// How many keep-awake requests are held.
    pub fn holds(&self) -> u32 {
        self.holds
    }

    /// Hold the board awake: the policy keeps the screen on and bright until
    /// every hold is released. Each call needs one `release`.
    pub fn keep_awake(&mut self) {
        self.holds += 1;
    }

    /// A test: act as if no hold were held (`on`), counting the idle times
    /// from now. The power test runs the policy this way while the demo's
    /// Read page holds the board awake.
    pub fn ignore_holds(&mut self, on: bool, now_us: i64) {
        self.holds_ignored = on;
        self.active_us = now_us;
    }

    /// Give back one hold. The idle times start again at the last release.
    pub fn release(&mut self, now_us: i64) {
        if self.holds == 0 {
            return;
        }
        self.holds -= 1;
        if self.holds == 0 {
            self.active_us = now_us;
        }
    }

    /// Start again in `Active`, as after a touch. For a screen that something
    /// else than the policy turned off and on (a command over the link).
    pub fn reset(&mut self, now_us: i64) {
        self.state = IdleState::Active;
        self.active_us = now_us;
        self.swallow = false;
    }

    /// A finger is on the screen. Returns the new state if it changed.
    ///
    /// A touch that finds the screen off wakes it and is swallowed: the user
    /// could not see what was under the finger. A touch on a dimmed screen
    /// counts as a normal touch, because the screen was readable.
    pub fn touch(&mut self, now_us: i64) -> Option<IdleState> {
        self.active_us = now_us;
        if self.state == IdleState::Active {
            return None;
        }
        if self.state.screen_is_off() {
            self.swallow = true;
        }
        self.state = IdleState::Active;
        Some(self.state)
    }

    /// Filter one sample of the touch input for the UI. `pressed`: a finger is
    /// on the screen. True: hide this sample from the UI, because it belongs to
    /// the touch that woke the screen. The filter ends when the finger lifts.
    pub fn swallows(&mut self, pressed: bool) -> bool {
        if !pressed {
            self.swallow = false;
        }
        self.swallow
    }

    /// Call from the main loop. Returns the new state if it changed.
    pub fn tick(&mut self, now_us: i64) -> Option<IdleState> {
        let before = self.state;
        self.state = self.wanted(now_us);
        if self.state.screen_is_off() && !before.screen_is_off() {
            self.off_us = now_us;
        }
        (self.state != before).then_some(self.state)
    }

    fn wanted(&self, now_us: i64) -> IdleState {
        if self.holds > 0 && !self.holds_ignored {
            return IdleState::Active;
        }
        let idle_us = now_us - self.active_us;
        let after = |secs: u32| secs > 0 && idle_us >= i64::from(secs) * 1_000_000;
        if after(self.config.off_after_s) && (self.wake_works || self.state.screen_is_off()) {
            // The time in the off state counts from the change, so the low
            // state never comes at the same tick as the screen-off.
            let low_us = i64::from(self.config.low_after_s) * 1_000_000;
            match self.state {
                IdleState::Low => IdleState::Low,
                IdleState::ScreenOff if now_us - self.off_us >= low_us => IdleState::Low,
                _ => IdleState::ScreenOff,
            }
        } else if after(self.config.dim_after_s) {
            IdleState::Dimmed
        } else {
            IdleState::Active
        }
    }
}

/// Decides when the input glue asks the touch controller, with the screen on.
///
/// The controller pulls its interrupt line when it has a touch to report. A
/// read with no signal and no finger down is two bus transfers for nothing,
/// about 30 times a second. The gate skips those. It still reads now and then
/// without a signal, and if such a read finds a finger, the interrupt path
/// does not work: the gate then reads every time, as before.
#[derive(Default)]
pub struct TouchGate {
    /// A finger was down at the last read.
    pressed: bool,
    last_read_us: i64,
    /// Reads without a signal that found a finger.
    missed: u32,
}

/// With no signal, read this often anyway.
const GATE_POLL_US: i64 = 500_000;
/// After this many touches that the interrupt did not announce, stop
/// trusting it.
const GATE_MISSES: u32 = 2;

impl TouchGate {
    /// True: read the controller now. `signal`: what the interrupt line said
    /// since the last call.
    pub fn should_read(&mut self, signal: TouchSignal, now_us: i64) -> bool {
        match signal {
            TouchSignal::NoLine | TouchSignal::At(_) => true,
            TouchSignal::Quiet => {
                self.poll_only() || self.pressed || now_us - self.last_read_us >= GATE_POLL_US
            }
        }
    }

    /// Tell the gate what a read found. `signal` as given to `should_read`.
    /// Returns true once, when the gate stops trusting the interrupt.
    pub fn read_done(&mut self, signal: TouchSignal, pressed: bool, now_us: i64) -> bool {
        let unannounced = pressed && !self.pressed && signal == TouchSignal::Quiet;
        self.pressed = pressed;
        self.last_read_us = now_us;
        if unannounced && !self.poll_only() {
            self.missed += 1;
            return self.poll_only();
        }
        false
    }

    /// True: the interrupt path failed, and the gate reads every time.
    pub fn poll_only(&self) -> bool {
        self.missed >= GATE_MISSES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: i64 = 1_000_000;

    fn idle() -> Idle {
        Idle::new(IdleConfig::DEFAULT, 0)
    }

    #[test]
    fn the_screen_dims_goes_off_and_the_board_enters_the_low_state_at_the_times() {
        let mut i = idle();
        assert_eq!(i.tick(29 * S), None);
        assert_eq!(i.tick(30 * S), Some(IdleState::Dimmed));
        assert_eq!(i.tick(119 * S), None);
        assert_eq!(i.tick(120 * S), Some(IdleState::ScreenOff));
        assert_eq!(i.tick(129 * S), None);
        assert_eq!(i.tick(130 * S), Some(IdleState::Low));
        assert_eq!(i.tick(100_000 * S), None, "the low state is the end state");
    }

    #[test]
    fn a_board_whose_touch_does_not_answer_stops_at_the_dimmed_state() {
        let mut i = idle();
        i.set_wake_works(false);
        assert_eq!(i.tick(30 * S), Some(IdleState::Dimmed));
        assert_eq!(i.tick(500 * S), None, "a dark screen would stay dark");
        i.set_wake_works(true);
        assert_eq!(i.tick(501 * S), Some(IdleState::ScreenOff));
        i.set_wake_works(false);
        assert_eq!(i.tick(600 * S), Some(IdleState::Low), "off already: go on");
    }

    #[test]
    fn a_late_tick_goes_to_screen_off_first_and_to_low_after_its_own_time() {
        let mut i = idle();
        assert_eq!(i.tick(500 * S), Some(IdleState::ScreenOff));
        assert_eq!(i.tick(509 * S), None);
        assert_eq!(i.tick(510 * S), Some(IdleState::Low));
    }

    #[test]
    fn a_touch_starts_the_times_again() {
        let mut i = idle();
        assert_eq!(i.touch(20 * S), None);
        assert_eq!(i.tick(49 * S), None);
        assert_eq!(i.tick(50 * S), Some(IdleState::Dimmed));
    }

    #[test]
    fn a_touch_on_a_dimmed_screen_returns_to_active_and_reaches_the_ui() {
        let mut i = idle();
        i.tick(30 * S);
        assert_eq!(i.touch(31 * S), Some(IdleState::Active));
        assert!(!i.swallows(true));
        assert_eq!(i.tick(32 * S), None);
    }

    #[test]
    fn the_touch_that_wakes_the_screen_is_swallowed_until_the_finger_lifts() {
        for off_state_at in [120, 130] {
            let mut i = idle();
            i.tick(120 * S);
            i.tick(off_state_at * S);
            assert!(i.state().screen_is_off());
            assert_eq!(i.touch(200 * S), Some(IdleState::Active));
            assert!(i.swallows(true), "the press that woke the screen");
            assert!(i.swallows(true), "the same finger, still down");
            assert_eq!(i.touch(201 * S), None);
            assert!(i.swallows(true), "a drag of the same finger");
            assert!(!i.swallows(false), "the finger lifts");
            assert!(!i.swallows(true), "the next touch reaches the UI");
        }
    }

    #[test]
    fn a_hold_keeps_the_board_active_and_a_release_starts_the_times_again() {
        let mut i = idle();
        i.keep_awake();
        assert_eq!(i.tick(1000 * S), None);
        assert_eq!(i.state(), IdleState::Active);
        i.release(1000 * S);
        assert_eq!(i.tick(1029 * S), None);
        assert_eq!(i.tick(1030 * S), Some(IdleState::Dimmed));
    }

    #[test]
    fn a_hold_wakes_a_screen_that_is_off_without_a_swallowed_touch() {
        let mut i = idle();
        i.tick(120 * S);
        i.keep_awake();
        assert_eq!(i.tick(121 * S), Some(IdleState::Active));
        assert!(!i.swallows(true));
    }

    #[test]
    fn two_holds_need_two_releases_and_a_spare_release_does_nothing() {
        let mut i = idle();
        i.keep_awake();
        i.keep_awake();
        i.release(10 * S);
        assert_eq!(i.holds(), 1);
        assert_eq!(i.tick(500 * S), None);
        i.release(500 * S);
        i.release(600 * S);
        assert_eq!(i.holds(), 0);
        assert_eq!(i.tick(530 * S), Some(IdleState::Dimmed));
    }

    #[test]
    fn new_times_apply_from_the_last_touch() {
        let mut i = idle();
        i.set_config(IdleConfig {
            dim_after_s: 5,
            off_after_s: 8,
            low_after_s: 2,
            dim_percent: 20,
        });
        assert_eq!(i.tick(5 * S), Some(IdleState::Dimmed));
        assert_eq!(i.tick(8 * S), Some(IdleState::ScreenOff));
        assert_eq!(i.tick(10 * S), Some(IdleState::Low));
        assert_eq!(i.config().dim_percent, 20);
    }

    #[test]
    fn a_time_of_zero_turns_that_step_off() {
        let mut i = idle();
        i.set_config(IdleConfig {
            dim_after_s: 0,
            ..IdleConfig::DEFAULT
        });
        assert_eq!(i.tick(119 * S), None);
        assert_eq!(i.tick(120 * S), Some(IdleState::ScreenOff));

        let mut i = idle();
        i.set_config(IdleConfig {
            off_after_s: 0,
            ..IdleConfig::DEFAULT
        });
        assert_eq!(i.tick(30 * S), Some(IdleState::Dimmed));
        assert_eq!(i.tick(100_000 * S), None, "never off, never low");
    }

    #[test]
    fn a_reset_starts_again_in_active() {
        let mut i = idle();
        i.tick(120 * S);
        i.reset(300 * S);
        assert_eq!(i.state(), IdleState::Active);
        assert_eq!(i.tick(329 * S), None);
        assert_eq!(i.tick(330 * S), Some(IdleState::Dimmed));
    }

    #[test]
    fn the_gate_reads_on_a_signal_while_pressed_and_at_the_slow_poll() {
        let mut g = TouchGate::default();
        assert!(
            !g.should_read(TouchSignal::Quiet, 100_000),
            "no signal, no finger"
        );
        assert!(
            g.should_read(TouchSignal::At(0), 133_000),
            "the line signaled"
        );
        g.read_done(TouchSignal::At(0), true, 133_000);
        assert!(
            g.should_read(TouchSignal::Quiet, 166_000),
            "the finger is down"
        );
        g.read_done(TouchSignal::Quiet, false, 166_000);
        assert!(!g.should_read(TouchSignal::Quiet, 200_000));
        assert!(
            g.should_read(TouchSignal::Quiet, 166_000 + GATE_POLL_US),
            "slow poll"
        );
        assert!(!g.poll_only());
    }

    #[test]
    fn the_gate_reads_every_time_on_a_board_with_no_interrupt_line() {
        let mut g = TouchGate::default();
        for t in 0..5 {
            assert!(g.should_read(TouchSignal::NoLine, t * 33_000));
            assert!(!g.read_done(TouchSignal::NoLine, t % 2 == 0, t * 33_000));
        }
    }

    #[test]
    fn the_gate_stops_trusting_an_interrupt_that_misses_two_touches() {
        let mut g = TouchGate::default();
        let mut now = GATE_POLL_US;
        // A slow poll finds a finger that no signal announced.
        assert!(g.should_read(TouchSignal::Quiet, now));
        assert!(
            !g.read_done(TouchSignal::Quiet, true, now),
            "one miss is not proof"
        );
        now += 33_000;
        g.read_done(TouchSignal::Quiet, false, now);
        now += GATE_POLL_US;
        assert!(g.should_read(TouchSignal::Quiet, now));
        assert!(
            g.read_done(TouchSignal::Quiet, true, now),
            "the second miss"
        );
        assert!(g.poll_only());
        g.read_done(TouchSignal::Quiet, false, now + 33_000);
        assert!(
            g.should_read(TouchSignal::Quiet, now + 66_000),
            "every time now"
        );
        assert!(
            !g.read_done(TouchSignal::Quiet, true, now + 66_000),
            "told once"
        );
    }
}
