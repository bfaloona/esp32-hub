//! A test that steps through the power states on a timer, with no touch input
//! (cargo feature `power-test`). Every state change and every return is logged
//! under `power:`; nobody needs to watch the screen.
//!
//! Steps 1 to 8 each switch off one more part than the step before, hold,
//! then bring everything back and log the time to a drawn screen. Steps 9 and
//! 10 let the idle policy act by itself with short times, and end it with a
//! stand-in for a touch. Step 11 does the same while an app has the radio chip
//! on: the low state then keeps the clock and does not sleep. Step 12 shows
//! that the touch line reaches the chip's wake logic. The last step is deep
//! sleep: the board resets, and the next
//! boot logs the wake and ends the test.
//!
//! Build settings: `P4_POWER_TEST_FROM=N` starts at step N, for example after
//! a hang. `P4_POWER_HOLD_S=N` holds each state for N seconds, for a current
//! reading with a meter; each state then logs `test: state ... held for N s`.

use alloc::format;
use alloc::string::String;

use hub_link::LineReader;

use crate::board::BOARD;
use crate::hal::{AutoSleep, PowerHw};
use crate::idle::{Idle, IdleConfig, IdleState};
use crate::link::{Link, LinkPort};
use crate::power::Power;

/// A hold time for every state, if the build names one.
const HOLD_SETTING: Option<u32> = match option_env!("P4_POWER_HOLD_S") {
    Some(s) => Some(crate::parse_usize(s) as u32),
    None => None,
};
const HOLD_S: i64 = match HOLD_SETTING {
    Some(s) => s as i64,
    None => 6,
};
const SHOW_S: i64 = 4;
/// The first step waits for the demo's own auto-scroll check at boot (it ends
/// about 12.6 s after start), whose frame rate is the CONFIG_PM_ENABLE check.
const FIRST_SHOW_S: i64 = 12;
const SLEEP_S: u32 = match HOLD_SETTING {
    Some(s) => s,
    None => 5,
};
const IDLE_OFF_STEP: u32 = 9;
const IDLE_LOW_STEP: u32 = 10;
const IDLE_RADIO_STEP: u32 = 11;
const WAKE_AT_REST_STEP: u32 = 12;
const DEEP_STEP: u32 = 13;
/// The brightness the deep sleep step sets, to show that the sleep keeps it.
const DEEP_BRIGHTNESS: u32 = 40;
/// The idle times of steps 9 and 10, in seconds: dim, then off, then low.
const IDLE_DIM_S: u32 = 2;
const IDLE_OFF_S: u32 = 4;
const IDLE_LOW_S: u32 = 2;
/// The stand-in for a touch fires this long after the test asks for it, so
/// that in the low state it comes while the chip sleeps.
const STAND_IN_MS: u32 = 300;

const _: () = assert!(HOLD_S > 0, "P4_POWER_HOLD_S: a hold needs a time");

const FIRST_STEP: u32 = match option_env!("P4_POWER_TEST_FROM") {
    Some(s) => crate::parse_usize(s) as u32,
    None => 0,
};

fn step_name(step: u32) -> String {
    match step {
        0 => "link self-test".into(),
        1 => "dimmed to 10%".into(),
        2 => "backlight off, panel asleep".into(),
        3 => "plus touch asleep".into(),
        // No change against step 3 in a normal run: the radio chip is off
        // from the start. The step shows it in the parts list.
        4 => format!(
            "plus {} off",
            BOARD.radio.as_ref().map_or("radio", |r| r.label)
        ),
        5 => format!("plus DSI chain down ({} off)", BOARD.panel.phy_supply.label),
        6 => format!("plus DFS (CPU {} MHz while idle)", BOARD.chip.cpu_idle_mhz),
        7 => "light sleep, DSI kept".into(),
        8 => "light sleep, DSI down".into(),
        9 => "idle policy to screen off".into(),
        10 => "idle policy to the low state".into(),
        11 => format!(
            "idle policy to the low state with the {} on",
            BOARD.radio.as_ref().map_or("radio", |r| r.label)
        ),
        12 => "low state with the touch line's wake level at rest".into(),
        13 => "deep sleep".into(),
        _ => "done".into(),
    }
}

#[derive(Clone, Copy)]
enum Phase {
    /// Showing the UI before the next step.
    Show {
        until: i64,
    },
    /// Holding an awake low-power state.
    Hold {
        since: i64,
        until: i64,
    },
    /// The idle policy acts. `reached`: when it got to the step's state.
    Policy {
        reached: Option<i64>,
        touched: bool,
    },
    Done,
}

pub struct PowerTest {
    step: u32,
    phase: Phase,
}

fn show_until(step: u32, now: i64, secs: i64) -> Phase {
    if step > DEEP_STEP {
        Phase::Done
    } else {
        Phase::Show {
            until: now + secs * 1_000_000,
        }
    }
}

impl PowerTest {
    /// `after_deep` is the step that went into deep sleep, if this boot is its wake.
    pub fn new(now: i64, after_deep: Option<u32>) -> Self {
        let step = after_deep.map_or(FIRST_STEP, |s| s + 1);
        if after_deep.is_some() {
            log::info!(target: "power", "test: state {} held for {SLEEP_S} s", step_name(DEEP_STEP));
        }
        log::info!(target: "power", "test: start at step {step} ({})", step_name(step));
        PowerTest {
            step,
            phase: show_until(step, now, FIRST_SHOW_S),
        }
    }

    pub fn tick<H: PowerHw, P: LinkPort>(
        &mut self,
        now: i64,
        power: &mut Power<H>,
        link: &mut Link<P>,
        idle: &mut Idle,
    ) {
        match self.phase {
            Phase::Show { until } if now >= until => self.enter(now, power, link, idle),
            Phase::Hold { since, until } if now >= until => {
                power.log_state(&format!("step {} hold end", self.step));
                let (step, woke) = (self.step, power.hw().now_us());
                self.finish(power, woke);
                // After the return: a line before it would count in its time.
                held(step, now - since);
            }
            Phase::Policy { reached, touched } => self.policy(now, power, idle, reached, touched),
            _ => {}
        }
    }

    /// Steps 9 to 11: wait until the idle policy has the board in the step's
    /// state, hold it, make a stand-in touch, and wait for the policy to bring
    /// the screen back. The shell applies the policy; this only watches.
    fn policy<H: PowerHw>(
        &mut self,
        now: i64,
        power: &mut Power<H>,
        idle: &mut Idle,
        reached: Option<i64>,
        touched: bool,
    ) {
        let target = if self.step == IDLE_OFF_STEP {
            IdleState::ScreenOff
        } else {
            IdleState::Low
        };
        match reached {
            None if idle.state() == target => {
                self.phase = Phase::Policy {
                    reached: Some(now),
                    touched,
                };
            }
            Some(at) if !touched && now - at >= HOLD_S * 1_000_000 => {
                held(self.step, now - at);
                let armed = power.touch_stand_in(STAND_IN_MS);
                if !armed.ok {
                    // Without the stand-in nothing ends the state: end it here.
                    log::error!(target: "power", "test: stand-in touch not armed ({armed}); the test ends the state");
                    idle.touch(now);
                }
                self.phase = Phase::Policy {
                    reached,
                    touched: true,
                };
            }
            // The shell has drawn the screen again.
            Some(_) if touched && idle.state() == IdleState::Active && power.screen_live() => {
                if self.step == IDLE_RADIO_STEP {
                    power.set_radio(false);
                }
                idle.ignore_holds(false, now);
                idle.set_config(IdleConfig::DEFAULT);
                power.set_low_may_sleep(!cfg!(feature = "link"));
                self.step += 1;
                self.phase = show_until(self.step, now, SHOW_S);
            }
            _ => {}
        }
    }

    /// Bring everything back, log the time to a drawn screen, go to the next step.
    fn finish<H: PowerHw>(&mut self, power: &mut Power<H>, woke_at_us: i64) {
        power.restore(&step_name(self.step), woke_at_us);
        power.log_state("full");
        self.step += 1;
        self.phase = show_until(self.step, power.hw().now_us(), SHOW_S);
        if matches!(self.phase, Phase::Done) {
            log::info!(target: "power", "test: done");
        }
    }
}

/// The line a current reading is matched to.
fn held(step: u32, us: i64) {
    log::info!(target: "power", "test: state {} held for {} s", step_name(step), (us + 500_000) / 1_000_000);
}

impl PowerTest {
    fn enter<H: PowerHw, P: LinkPort>(
        &mut self,
        now: i64,
        power: &mut Power<H>,
        link: &mut Link<P>,
        idle: &mut Idle,
    ) {
        let step = self.step;
        log::info!(target: "power", "test: step {step} ({})", step_name(step));
        match step {
            0 => {
                self_test_link(power, link);
                let woke = power.hw().now_us();
                self.finish(power, woke);
            }
            7 | 8 => {
                // A refused sleep changes nothing: the step ends at once.
                let woke = match power.light_sleep(SLEEP_S, step == 7) {
                    Ok(wake) => wake.woke_at_us,
                    Err(_) => power.hw().now_us(),
                };
                self.finish(power, woke);
                held(step, woke - now);
            }
            IDLE_OFF_STEP | IDLE_LOW_STEP | IDLE_RADIO_STEP => {
                if step == IDLE_RADIO_STEP {
                    // What an app does that wants Wi-Fi or BLE.
                    power.set_radio(true);
                }
                // The test lets go of the board: the policy runs as in a
                // normal build, with short times.
                idle.set_config(IdleConfig {
                    dim_after_s: IDLE_DIM_S,
                    off_after_s: IDLE_OFF_S,
                    // Step 9 must stay in screen off for its whole hold.
                    low_after_s: if step == IDLE_OFF_STEP {
                        HOLD_S as u32 + 600
                    } else {
                        IDLE_LOW_S
                    },
                    ..IdleConfig::DEFAULT
                });
                power.set_low_may_sleep(true);
                idle.ignore_holds(true, now);
                self.phase = Phase::Policy {
                    reached: None,
                    touched: false,
                };
            }
            WAKE_AT_REST_STEP => {
                power.low_enter_as(Some(AutoSleep::OnWakeAtRest));
                self.phase = Phase::Hold {
                    since: now,
                    until: now + HOLD_S * 1_000_000,
                };
            }
            DEEP_STEP => {
                power.set_brightness(DEEP_BRIGHTNESS);
                // Returns only when the sleep is refused.
                power.deep_sleep(SLEEP_S, step);
                let woke = power.hw().now_us();
                self.finish(power, woke);
            }
            _ => {
                // Steps 1 to 6: each one switches off one more part.
                if step == 1 {
                    power.dim(10);
                }
                if step >= 2 {
                    power.panel_sleep();
                }
                if step >= 3 {
                    power.touch_sleep();
                }
                if step >= 4 {
                    power.radio_off();
                }
                if step >= 5 {
                    power.dsi_down();
                }
                if step == 6 {
                    power.dfs(true);
                }
                power.log_state(&step_name(step));
                self.phase = Phase::Hold {
                    since: now,
                    until: now + HOLD_S * 1_000_000,
                };
            }
        }
    }
}

/// Feed command lines through the same reader and handler the UART uses, and
/// check each reply. A mismatch is logged as a failure.
fn self_test_link<H: PowerHw, P: LinkPort>(power: &mut Power<H>, link: &mut Link<P>) {
    let script: &[(&[u8], &str)] = &[
        (b"PING\n", "OK PING"),
        (b"BRIGHT 40\r\n", "OK BRIGHT"),
        (b"SCREEN OFF\n", "OK SCREEN"),
        (b"STATUS\n", "STATUS screen=off bright=40"),
        (b"BRIGHT 0\n", "ERR arg"),
        (b"REBOOT\n", "ERR unknown"),
        (b"WAKE\n", "OK WAKE"),
        (b"BRIGHT 100\n", "OK BRIGHT"),
        (b"STATUS\n", "STATUS screen=on bright=100"),
    ];
    let mut reader = LineReader::default();
    let mut failures = 0;
    for (input, want) in script {
        for b in *input {
            if let Some(result) = reader.push(*b) {
                let reply = link.handle_line(result, power);
                let got = reply.as_str();
                let ok = got.starts_with(want);
                failures += usize::from(!ok);
                log::info!(
                    target: "link",
                    "self-test {:?} -> {:?} {}",
                    core::str::from_utf8(input).unwrap_or("?").trim_end(),
                    got.trim_end(),
                    if ok { "pass" } else { "FAIL" }
                );
            }
        }
    }
    log::info!(target: "link", "self-test: {} of {} passed", script.len() - failures, script.len());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Call, FakeHw, FakePort};

    #[test]
    fn the_step_names_carry_the_board_s_labels() {
        assert!(step_name(4).starts_with("plus ") && step_name(4).ends_with(" off"));
        assert!(step_name(5).starts_with("plus DSI chain down ("));
        assert_eq!(step_name(DEEP_STEP + 1), "done");
    }

    #[test]
    fn the_link_self_test_ends_with_the_screen_on_at_full_brightness() {
        let mut power = Power::new(FakeHw::default());
        let mut link = Link::new(FakePort::default());
        self_test_link(&mut power, &mut link);
        assert!(power.screen_live());
        assert_eq!(power.brightness(), 100);
        let replies = alloc::string::String::from_utf8(link.port().tx.clone()).unwrap();
        assert_eq!(replies.lines().count(), 9);
        assert_eq!(power.hw().calls.last(), Some(&Call::Backlight(100)));
    }

    #[test]
    fn a_run_from_step_1_walks_every_awake_step_and_restores_after_each() {
        let mut power = Power::new(FakeHw::default());
        let mut link = Link::new(FakePort::default());
        let mut test = PowerTest {
            step: 1,
            phase: Phase::Show { until: 0 },
        };
        let mut idle = Idle::new(IdleConfig::DEFAULT, 0);
        let mut now = 0;
        for step in 1..=6 {
            test.tick(now, &mut power, &mut link, &mut idle);
            assert!(
                matches!(test.phase, Phase::Hold { .. }),
                "step {step} holds"
            );
            assert_eq!(power.parts.dfs, step == 6);
            now += HOLD_S * 1_000_000;
            test.tick(now, &mut power, &mut link, &mut idle);
            assert!(power.screen_live(), "step {step} restores the screen");
            assert_eq!(test.step, step + 1);
            now = power.hw().now_us().max(now) + SHOW_S * 1_000_000;
            power.hw_mut().now_us = now;
        }
    }

    /// The idle policy steps hand the board to the policy, make a stand-in
    /// touch after the hold, and take the board back when the screen is on.
    #[test]
    fn the_idle_steps_release_the_hold_make_a_stand_in_touch_and_take_the_hold_back() {
        const S: i64 = 1_000_000;
        let mut power = Power::new(FakeHw::default());
        let mut link = Link::new(FakePort::default());
        let mut idle = Idle::new(IdleConfig::DEFAULT, 0);
        idle.keep_awake();
        let mut test = PowerTest {
            step: IDLE_OFF_STEP,
            phase: Phase::Show { until: 0 },
        };
        test.tick(0, &mut power, &mut link, &mut idle);
        assert_eq!(idle.holds(), 1, "the hold of an app stays");
        assert_eq!(idle.config().off_after_s, IDLE_OFF_S);

        // The shell's part: the policy turns the screen off.
        let off_at = i64::from(IDLE_OFF_S) * S;
        assert_eq!(idle.tick(off_at), Some(IdleState::ScreenOff));
        assert_eq!(idle.tick(off_at), None);
        power.panel_sleep();
        test.tick(off_at, &mut power, &mut link, &mut idle);
        test.tick(off_at + HOLD_S * S - 1, &mut power, &mut link, &mut idle);
        assert!(!power.hw().calls.contains(&Call::TouchStandIn(STAND_IN_MS)));
        test.tick(off_at + HOLD_S * S, &mut power, &mut link, &mut idle);
        assert_eq!(
            power.hw().calls.last(),
            Some(&Call::TouchStandIn(STAND_IN_MS))
        );
        assert_eq!(
            idle.tick(off_at + HOLD_S * S),
            None,
            "step 9 stays in screen off"
        );

        // The shell's part: the stand-in touch brings the screen back.
        let back_at = off_at + HOLD_S * S + S;
        idle.touch(back_at);
        test.tick(back_at, &mut power, &mut link, &mut idle);
        assert_eq!(test.step, IDLE_OFF_STEP, "not before the screen is drawn");
        power.restore("test", back_at);
        test.tick(back_at, &mut power, &mut link, &mut idle);
        assert_eq!(test.step, IDLE_LOW_STEP);
        assert_eq!(idle.tick(back_at + 1000 * S), None, "the hold counts again");
        assert_eq!(idle.config(), IdleConfig::DEFAULT);
    }
}
