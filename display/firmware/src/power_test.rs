//! A test that steps through the power states on a timer, with no touch input
//! (build with `--features power-test`). Every state change and every return
//! is logged under `power:`; nobody needs to watch the screen.
//!
//! Each step switches off one more part than the step before it, holds for
//! `HOLD_S`, then brings everything back and logs the time to a drawn screen.
//! The last step is deep sleep: the board resets, and the next boot logs the
//! wake and ends the test. Set `P4_POWER_TEST_FROM=N` at build time to start
//! at step N, for example after a hang.

use crate::link::{LineReader, LinkState};
use crate::power::Power;

const HOLD_S: i64 = 6;
const SHOW_S: i64 = 4;
/// The first step waits for the UI's own auto-scroll check at boot (it ends
/// about 12.6 s after start), whose frame rate is the CONFIG_PM_ENABLE check.
const FIRST_SHOW_S: i64 = 12;
const SLEEP_S: u32 = 5;
pub const DEEP_STEP: u32 = 9;

const FIRST_STEP: u32 = match option_env!("P4_POWER_TEST_FROM") {
    Some(s) => crate::parse_usize(s) as u32,
    None => 0,
};

fn step_name(step: u32) -> &'static str {
    match step {
        0 => "link self-test",
        1 => "dimmed to 10%",
        2 => "backlight off, panel asleep",
        3 => "plus touch asleep",
        4 => "plus C6 off",
        5 => "plus DSI chain down (LDO3 off)",
        6 => "plus DFS (CPU 40 MHz while idle)",
        7 => "light sleep, DSI kept",
        8 => "light sleep, DSI down",
        9 => "deep sleep",
        _ => "done",
    }
}

#[derive(Clone, Copy)]
enum Phase {
    /// Showing the UI before the next step.
    Show { until: i64 },
    /// Holding an awake low-power state.
    Hold { until: i64 },
    Done,
}

pub struct PowerTest {
    step: u32,
    phase: Phase,
}

impl PowerTest {
    /// `after_deep` is the step that went into deep sleep, if this boot is its wake.
    pub fn new(now: i64, after_deep: Option<u32>) -> Self {
        let step = match after_deep {
            Some(s) => s + 1,
            None => FIRST_STEP,
        };
        log::info!(target: "power", "test: start at step {step} ({})", step_name(step));
        let phase = if step > DEEP_STEP { Phase::Done } else { Phase::Show { until: now + FIRST_SHOW_S * 1_000_000 } };
        PowerTest { step, phase }
    }

    pub fn tick(&mut self, now: i64, power: &mut Power, state: &mut LinkState) {
        match self.phase {
            Phase::Done => {}
            Phase::Show { until } if now >= until => self.enter(now, power, state),
            Phase::Hold { until } if now >= until => {
                power.log_state(&format!("step {} hold end", self.step));
                if self.step == 1 {
                    power.set_brightness(100);
                } else {
                    power.restore(step_name(self.step), crate::now_us());
                }
                power.log_state("full");
                self.next(crate::now_us());
            }
            _ => {}
        }
    }

    fn next(&mut self, now: i64) {
        self.step += 1;
        self.phase = if self.step > DEEP_STEP { Phase::Done } else { Phase::Show { until: now + SHOW_S * 1_000_000 } };
        if matches!(self.phase, Phase::Done) {
            log::info!(target: "power", "test: done");
        }
    }

    fn enter(&mut self, now: i64, power: &mut Power, state: &mut LinkState) {
        let step = self.step;
        log::info!(target: "power", "test: step {step} ({})", step_name(step));
        match step {
            0 => {
                self_test_link(power, state);
                self.next(crate::now_us());
                return;
            }
            1 => power.set_brightness(10),
            2 => power.panel_sleep(),
            3 => {
                power.panel_sleep();
                power.touch_sleep();
            }
            4 | 5 | 6 => {
                power.panel_sleep();
                power.touch_sleep();
                power.c6_off();
                if step >= 5 {
                    power.dsi_down();
                }
                if step == 6 {
                    power.dfs(true);
                }
            }
            7 | 8 => {
                let woke = power.light_sleep(Some(SLEEP_S), step == 7);
                power.restore(step_name(step), woke);
                power.log_state("full");
                self.next(crate::now_us());
                return;
            }
            DEEP_STEP => power.deep_sleep(SLEEP_S, step),
            _ => {}
        }
        power.log_state(step_name(step));
        self.phase = Phase::Hold { until: now + HOLD_S * 1_000_000 };
    }
}

/// Feed command lines through the same reader and handler the UART uses, and
/// check each reply. A mismatch is logged as a failure.
fn self_test_link(power: &mut Power, state: &mut LinkState) {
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
                let got = crate::handle_link_line(result, state, power);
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
