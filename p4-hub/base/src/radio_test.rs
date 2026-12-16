//! The radio proof (cargo feature `radio-test`): one run after start that
//! shows the board's radio chip answers and that both of its radios receive
//! and send. It joins no network and gives an app nothing.
//!
//! The steps: hold the board awake, turn the radio chip on with the call an
//! app has (`Power::set_radio`), let the platform run the proof on a thread of
//! its own, turn the radio chip off, and compare the state with the one from
//! before. Each step logs under `radio:`.
//!
//! Build setting: `P4_RADIO_WINDOW_S=N` keeps the test access point and the
//! test advertisement up for N seconds, so that a phone can look for them.

use crate::hal::{PowerHw, RadioProof};
use crate::idle::Idle;
use crate::power::{Parts, Power};

/// How long both radios send.
pub const WINDOW_S: u32 = match option_env!("P4_RADIO_WINDOW_S") {
    Some(s) => crate::parse_usize(s) as u32,
    None => 60,
};
/// The test starts this long after the first frame, so the boot figures of
/// this build compare with the ones of a normal build.
const START_S: i64 = 8;
/// The time the platform gets beyond the window: the bus start, two scans
/// and the stop. After it the test ends without a result.
const BEYOND_WINDOW_S: i64 = 90;
/// The enable pin is read back this long after the radio chip went off.
const SETTLE_S: i64 = 3;

const S: i64 = 1_000_000;

enum Phase {
    Wait { until: i64 },
    Running { until: i64 },
    Settle { until: i64 },
    Done,
}

pub struct RadioTest {
    phase: Phase,
    /// The parts list from before the test.
    before: Parts,
    proof: Option<RadioProof>,
}

impl RadioTest {
    pub fn new(now_us: i64) -> Self {
        RadioTest {
            phase: Phase::Wait {
                until: now_us + START_S * S,
            },
            before: Parts::default(),
            proof: None,
        }
    }

    pub fn tick<H: PowerHw>(&mut self, now_us: i64, power: &mut Power<H>, idle: &mut Idle) {
        match self.phase {
            Phase::Wait { until } if now_us >= until => {
                // The idle policy must not dim or sleep the board in a run.
                idle.keep_awake();
                self.before = power.parts();
                power.log_state("before the radio test");
                log::info!(target: "radio", "test: enable pin reads {} before the test", level(power));
                power.set_radio(true);
                let started = power.radio_proof_start(WINDOW_S);
                log::info!(target: "radio", "test: started, both radios send for {WINDOW_S} s: {started}");
                if started.ok {
                    self.phase = Phase::Running {
                        until: now_us + (i64::from(WINDOW_S) + BEYOND_WINDOW_S) * S,
                    };
                } else {
                    self.radio_off(now_us, power);
                }
            }
            Phase::Running { until } => {
                self.proof = power.radio_proof_poll();
                if self.proof.is_some() {
                    self.radio_off(now_us, power);
                } else if now_us >= until {
                    log::error!(target: "radio", "test: no result {BEYOND_WINDOW_S} s after the window");
                    self.radio_off(now_us, power);
                }
            }
            Phase::Settle { until } if now_us >= until => {
                power.log_state("after the radio test");
                let proof = self.proof.unwrap_or_default();
                log::info!(
                    target: "radio",
                    "test: done: chip answered={}, wifi scan={}, wifi sent={}, ble scan={}, ble sent={}; enable pin reads {} after the test; parts as before the test: {}",
                    proof.answered,
                    count(proof.wifi_networks),
                    proof.wifi_sent,
                    count(proof.ble_advertisers),
                    proof.ble_sent,
                    level(power),
                    power.parts() == self.before,
                );
                idle.release(now_us);
                self.phase = Phase::Done;
            }
            _ => {}
        }
    }

    fn radio_off<H: PowerHw>(&mut self, now_us: i64, power: &mut Power<H>) {
        power.set_radio(false);
        self.phase = Phase::Settle {
            until: now_us + SETTLE_S * S,
        };
    }
}

fn level<H: PowerHw>(power: &Power<H>) -> &'static str {
    match power.radio_enable_level() {
        Some(true) => "high",
        Some(false) => "low",
        None => "nothing (no such pin)",
    }
}

fn count(found: Option<u32>) -> alloc::string::String {
    found.map_or("failed".into(), |n| alloc::format!("{n} found"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{Call, FakeHw};
    use crate::idle::IdleConfig;

    fn radio_calls(power: &Power<FakeHw>) -> alloc::vec::Vec<Call> {
        power
            .hw()
            .calls
            .iter()
            .copied()
            .filter(|call| matches!(call, Call::Radio(_) | Call::RadioProof(_)))
            .collect()
    }

    #[test]
    fn the_test_turns_the_radio_on_runs_the_proof_and_leaves_the_state_as_before() {
        let mut power = Power::new(FakeHw::default());
        power.start_with_radio_off();
        let mut idle = Idle::new(IdleConfig::DEFAULT, 0);
        let mut test = RadioTest::new(0);

        test.tick(START_S * S - 1, &mut power, &mut idle);
        assert_eq!(idle.holds(), 0);
        test.tick(START_S * S, &mut power, &mut idle);
        assert_eq!(idle.holds(), 1, "no dim and no sleep in the run");
        assert_eq!(
            radio_calls(&power),
            [
                Call::Radio(false),
                Call::Radio(true),
                Call::RadioProof(WINDOW_S)
            ]
        );

        // No result yet: the radio chip stays on.
        test.tick(START_S * S + S, &mut power, &mut idle);
        assert!(!power.parts().radio_off);
        power.hw_mut().radio_proof = Some(RadioProof {
            answered: true,
            ..RadioProof::default()
        });
        let done_at = START_S * S + 2 * S;
        test.tick(done_at, &mut power, &mut idle);
        assert_eq!(radio_calls(&power).last(), Some(&Call::Radio(false)));
        assert!(!power.radio_wanted(), "a later restore keeps the radio off");
        assert_eq!(idle.holds(), 1, "held until the pin is read back");

        test.tick(done_at + SETTLE_S * S, &mut power, &mut idle);
        assert_eq!(idle.holds(), 0);
        assert_eq!(power.parts(), test.before);
    }

    #[test]
    fn a_proof_that_does_not_start_or_does_not_end_still_turns_the_radio_off() {
        let mut power = Power::new(FakeHw::default());
        power.start_with_radio_off();
        power.hw_mut().fail.push(Call::RadioProof(WINDOW_S));
        let mut idle = Idle::new(IdleConfig::DEFAULT, 0);
        let mut test = RadioTest::new(0);
        test.tick(START_S * S, &mut power, &mut idle);
        assert_eq!(radio_calls(&power).last(), Some(&Call::Radio(false)));

        let mut power = Power::new(FakeHw::default());
        power.start_with_radio_off();
        let mut test = RadioTest::new(0);
        test.tick(START_S * S, &mut power, &mut idle);
        let end = (START_S + i64::from(WINDOW_S) + BEYOND_WINDOW_S) * S;
        test.tick(end - 1, &mut power, &mut idle);
        assert!(!power.parts().radio_off);
        test.tick(end, &mut power, &mut idle);
        assert!(power.parts().radio_off);
    }
}
