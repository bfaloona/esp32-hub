//! A fake of the hardware for host tests. It records every call in order and
//! can fail the calls a test names.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::hal::{LightSleep, Outcome, PanelCmd, PowerHw};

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
    Redraw,
    ArmLightSleep(Option<u32>),
    LightSleep,
    ArmDeepSleep { secs: u32, tag: u32 },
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
}

impl FakeHw {
    fn call(&mut self, call: Call) -> Outcome {
        self.calls.push(call);
        if self.fail.contains(&call) { FAIL } else { OK }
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

    fn dsi_down(&mut self) {
        self.call(Call::DsiDown);
    }

    fn dsi_up(&mut self) {
        self.call(Call::DsiUp);
    }

    fn dfs(&mut self, on: bool) -> Outcome {
        self.call(Call::Dfs(on))
    }

    fn redraw(&mut self) {
        self.call(Call::Redraw);
    }

    fn arm_light_sleep(&mut self, timer_secs: Option<u32>) -> String {
        let armed = self.call(Call::ArmLightSleep(timer_secs));
        format!("fake {armed}")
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
        }
    }

    fn arm_deep_sleep(&mut self, timer_secs: u32, tag: u32) {
        self.call(Call::ArmDeepSleep {
            secs: timer_secs,
            tag,
        });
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
