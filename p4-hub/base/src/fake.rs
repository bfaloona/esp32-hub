//! A fake of the hardware for host tests. It records every call in order and
//! can fail the calls a test names.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hal::{Armed, AutoSleep, DeepKeep, LightSleep, Outcome, PanelCmd, PowerHw, SleepTimes};

pub const OK: Outcome = Outcome {
    ok: true,
    name: "OK",
};
pub const FAIL: Outcome = Outcome {
    ok: false,
    name: "FAIL",
};

/// One call to the hardware.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    Delay(u32),
    Backlight(u32),
    Panel(PanelCmd),
    TouchSleep,
    TouchWake,
    TouchRead,
    TouchRecover,
    Radio(bool),
    DsiDown,
    DsiUp,
    Dfs(bool),
    AutoSleep(AutoSleep),
    TouchStandIn(u32),
    /// The radio proof started with this window in seconds.
    RadioProof(u32),
    Redraw,
    ArmLightSleep(u32),
    LightSleep,
    ArmDeepSleep {
        secs: u32,
        keep: DeepKeep,
    },
    DisarmSleep,
    FlushConsole,
}

#[derive(Default)]
pub struct FakeHw {
    /// Every call so far, oldest first.
    pub calls: Vec<Call>,
    /// Calls that report a failure. The fake still records them.
    pub fail: Vec<Call>,
    /// The clock. `delay_ms` and `light_sleep` move it forward.
    pub now_us: i64,
    /// How long one light sleep lasts.
    pub sleep_us: i64,
    /// True: the touch controller does not answer until a recover call works.
    pub touch_absent: bool,
    /// True: the wake line cannot be armed. The timer still can.
    pub wake_line_fails: bool,
    /// True: the light sleep ends by another source than the timer.
    pub woken_by_line: bool,
    /// What the radio proof reports at the next poll.
    #[cfg(feature = "radio-test")]
    pub radio_proof: Option<crate::hal::RadioProof>,
}

impl FakeHw {
    fn call(&mut self, call: Call) -> Outcome {
        self.calls.push(call);
        if self.fail.contains(&call) { FAIL } else { OK }
    }

    /// The result of an arm call: the timer fails if a test put `call` in `fail`.
    fn arm(&mut self, call: Call) -> Armed {
        let timer = self.call(call);
        Armed {
            timer,
            others_ok: !self.wake_line_fails,
            report: format!(
                "fake timer {timer}, line {}",
                if self.wake_line_fails { FAIL } else { OK }
            ),
        }
    }
}

impl PowerHw for FakeHw {
    fn now_us(&self) -> i64 {
        self.now_us
    }

    fn wall_us(&self) -> u64 {
        self.now_us as u64
    }

    fn delay_ms(&mut self, ms: u32) {
        self.now_us += i64::from(ms) * 1000;
        self.call(Call::Delay(ms));
    }

    fn cpu_mhz(&self) -> u32 {
        0
    }

    fn mem_report(&self) -> String {
        String::from("fake memory")
    }

    fn free_kb(&self) -> (u32, u32) {
        (400, 30_000)
    }

    fn backlight(&mut self, percent: u32) -> Outcome {
        self.call(Call::Backlight(percent))
    }

    fn panel_cmd(&mut self, cmd: PanelCmd) -> Outcome {
        self.call(Call::Panel(cmd))
    }

    fn touch_sleep(&mut self) -> Outcome {
        self.call(Call::TouchSleep)
    }

    fn touch_wake(&mut self) -> Outcome {
        self.call(Call::TouchWake)
    }

    fn touch_read(&mut self) -> Outcome {
        let read = self.call(Call::TouchRead);
        if self.touch_absent { FAIL } else { read }
    }

    fn touch_present(&self) -> bool {
        !self.touch_absent
    }

    fn touch_recover(&mut self) -> Outcome {
        let recovered = self.call(Call::TouchRecover);
        self.touch_absent = !recovered.ok;
        recovered
    }

    fn radio_enable(&mut self, on: bool) {
        self.call(Call::Radio(on));
    }

    fn radio_enable_level(&self) -> Option<bool> {
        self.calls.iter().rev().find_map(|call| match call {
            Call::Radio(on) => Some(*on),
            _ => None,
        })
    }

    #[cfg(feature = "radio-test")]
    fn radio_proof_start(&mut self, window_s: u32) -> Outcome {
        self.call(Call::RadioProof(window_s))
    }

    #[cfg(feature = "radio-test")]
    fn radio_proof_poll(&mut self) -> Option<crate::hal::RadioProof> {
        self.radio_proof.take()
    }

    fn dsi_down(&mut self) {
        self.call(Call::DsiDown);
    }

    fn dsi_up(&mut self) {
        self.call(Call::DsiUp);
    }

    fn dfs(&mut self, on: bool) -> Outcome {
        self.call(Call::Dfs(on))
    }

    fn dump_clock_locks(&mut self) {}

    fn auto_sleep(&mut self, mode: AutoSleep) -> Outcome {
        self.call(Call::AutoSleep(mode))
    }

    fn sleep_times(&mut self) -> Option<SleepTimes> {
        None
    }

    fn touch_signals(&self) -> u32 {
        0
    }

    #[cfg(feature = "power-test")]
    fn touch_stand_in(&mut self, ms: u32) -> Outcome {
        self.call(Call::TouchStandIn(ms))
    }

    fn redraw(&mut self) {
        self.call(Call::Redraw);
    }

    fn arm_light_sleep(&mut self, timer_secs: u32) -> Armed {
        self.arm(Call::ArmLightSleep(timer_secs))
    }

    fn light_sleep(&mut self) -> LightSleep {
        let outcome = self.call(Call::LightSleep);
        if outcome.ok {
            self.now_us += self.sleep_us;
        }
        LightSleep {
            outcome,
            woke_at_us: self.now_us,
            wake_source: "fake",
            by_timer: !self.woken_by_line,
        }
    }

    fn arm_deep_sleep(&mut self, timer_secs: u32, keep: DeepKeep) -> Armed {
        self.arm(Call::ArmDeepSleep {
            secs: timer_secs,
            keep,
        })
    }

    fn disarm_sleep(&mut self) {
        self.call(Call::DisarmSleep);
    }

    fn deep_sleep(&mut self) -> ! {
        panic!("fake: deep sleep")
    }

    fn flush_console(&mut self) {
        self.call(Call::FlushConsole);
    }
}

/// A fake UART for the link: a test fills `rx` and reads `tx`.
#[cfg(feature = "link")]
#[derive(Default)]
pub struct FakePort {
    pub rx: alloc::collections::VecDeque<u8>,
    pub tx: Vec<u8>,
    /// How often the link waited for its reply to leave.
    pub waits: u32,
}

#[cfg(feature = "link")]
impl crate::link::LinkPort for FakePort {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let n = buf.len().min(self.rx.len());
        for (slot, byte) in buf.iter_mut().zip(self.rx.drain(..n)) {
            *slot = byte;
        }
        n
    }

    fn write(&mut self, bytes: &[u8]) {
        self.tx.extend_from_slice(bytes);
    }

    fn wait_sent(&mut self) {
        self.waits += 1;
    }
}
