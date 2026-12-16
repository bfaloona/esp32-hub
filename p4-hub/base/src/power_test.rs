//! A test that steps through the power states on a timer, with no touch input
//! (cargo feature `power-test`). Every state change and every return is logged
//! under `power:`; nobody needs to watch the screen.
//!
//! Each step switches off one more part than the step before it, holds for
//! `HOLD_S`, then brings everything back and logs the time to a drawn screen.
//! The last step is deep sleep: the board resets, and the next boot logs the
//! wake and ends the test. Set `P4_POWER_TEST_FROM=N` at build time to start
//! at step N, for example after a hang.

use alloc::format;
use alloc::string::String;

use hub_link::LineReader;

use crate::board::BOARD;
use crate::hal::PowerHw;
use crate::link::{Link, LinkPort};
use crate::power::Power;

const HOLD_S: i64 = 6;
const SHOW_S: i64 = 4;
/// The first step waits for the demo's own auto-scroll check at boot (it ends
/// about 12.6 s after start), whose frame rate is the CONFIG_PM_ENABLE check.
const FIRST_SHOW_S: i64 = 12;
const SLEEP_S: u32 = 5;
const DEEP_STEP: u32 = 9;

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
        4 => format!(
            "plus {} off",
            BOARD.radio.as_ref().map_or("radio", |r| r.label)
        ),
        5 => format!("plus DSI chain down ({} off)", BOARD.panel.phy_supply.label),
        6 => format!("plus DFS (CPU {} MHz while idle)", BOARD.chip.cpu_idle_mhz),
        7 => "light sleep, DSI kept".into(),
        8 => "light sleep, DSI down".into(),
        9 => "deep sleep".into(),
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
        until: i64,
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
    ) {
        match self.phase {
            Phase::Show { until } if now >= until => self.enter(now, power, link),
            Phase::Hold { until } if now >= until => {
                power.log_state(&format!("step {} hold end", self.step));
                let woke = power.hw().now_us();
                self.finish(power, woke);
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

    fn enter<H: PowerHw, P: LinkPort>(
        &mut self,
        now: i64,
        power: &mut Power<H>,
        link: &mut Link<P>,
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
            }
            DEEP_STEP => {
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
        assert_eq!(step_name(10), "done");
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
        let mut now = 0;
        for step in 1..=6 {
            test.tick(now, &mut power, &mut link);
            assert!(
                matches!(test.phase, Phase::Hold { .. }),
                "step {step} holds"
            );
            assert_eq!(power.parts.dfs, step == 6);
            now += HOLD_S * 1_000_000;
            test.tick(now, &mut power, &mut link);
            assert!(power.screen_live(), "step {step} restores the screen");
            assert_eq!(test.step, step + 1);
            now = power.hw().now_us().max(now) + SHOW_S * 1_000_000;
            power.hw_mut().now_us = now;
        }
    }
}
