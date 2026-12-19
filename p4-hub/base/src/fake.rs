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

/// A value in `MemStore`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemValue {
    U32(u32),
    Str(String),
    Blob(Vec<u8>),
    /// A type the settings never write (the board's i8, for example).
    I8(i8),
}

impl MemValue {
    /// NVS entries the value takes, with its key's own entry.
    pub fn entries(&self) -> usize {
        match self {
            MemValue::U32(_) | MemValue::I8(_) => 1,
            MemValue::Str(s) => 1 + (s.len() + 1).div_ceil(32),
            MemValue::Blob(b) => 2 + b.len().div_ceil(32),
        }
    }
}

/// One namespace of a key-value store in memory, as the board's behaves: a
/// raw read of another type gives Ok(None).
#[derive(Default)]
pub struct MemStore {
    pub map: alloc::collections::BTreeMap<String, MemValue>,
    /// Every write reports `Full`.
    pub full: bool,
    /// Every read fails.
    pub unreadable: bool,
    /// The most entries the namespace holds; a write past it reports `Full`.
    pub size_limit: Option<usize>,
    /// Writes that reached the store (sets, removes, erases).
    pub writes: u32,
}

impl MemStore {
    pub fn entries(&self) -> usize {
        self.map.values().map(MemValue::entries).sum()
    }

    fn put(&mut self, key: &str, value: MemValue) -> Result<(), crate::settings::KvError> {
        use crate::settings::KvError;
        if self.full {
            return Err(KvError::Full);
        }
        if let Some(limit) = self.size_limit {
            let old = self.map.get(key).map_or(0, MemValue::entries);
            if self.entries() - old + value.entries() > limit {
                return Err(KvError::Full);
            }
        }
        self.writes += 1;
        self.map.insert(String::from(key), value);
        Ok(())
    }

    fn read(&self) -> Result<(), crate::settings::KvError> {
        if self.unreadable {
            Err(crate::settings::KvError::Other(-1))
        } else {
            Ok(())
        }
    }
}

impl crate::settings::KvStore for MemStore {
    fn kind(&self, key: &str) -> Result<Option<crate::settings::Kind>, crate::settings::KvError> {
        use crate::settings::Kind;
        self.read()?;
        Ok(self.map.get(key).map(|value| match value {
            MemValue::U32(_) => Kind::U32,
            MemValue::Str(_) => Kind::Str,
            MemValue::Blob(_) => Kind::Blob,
            MemValue::I8(_) => Kind::Other,
        }))
    }

    fn raw_u32(&self, key: &str) -> Result<Option<u32>, crate::settings::KvError> {
        self.read()?;
        Ok(match self.map.get(key) {
            Some(MemValue::U32(v)) => Some(*v),
            _ => None,
        })
    }

    fn raw_str(&self, key: &str) -> Result<Option<String>, crate::settings::KvError> {
        self.read()?;
        Ok(match self.map.get(key) {
            Some(MemValue::Str(v)) => Some(v.clone()),
            _ => None,
        })
    }

    fn raw_blob(&self, key: &str) -> Result<Option<Vec<u8>>, crate::settings::KvError> {
        self.read()?;
        Ok(match self.map.get(key) {
            Some(MemValue::Blob(v)) => Some(v.clone()),
            _ => None,
        })
    }

    fn set_u32(&mut self, key: &str, value: u32) -> Result<(), crate::settings::KvError> {
        self.put(key, MemValue::U32(value))
    }

    fn set_str(&mut self, key: &str, value: &str) -> Result<(), crate::settings::KvError> {
        self.put(key, MemValue::Str(String::from(value)))
    }

    fn set_blob(&mut self, key: &str, value: &[u8]) -> Result<(), crate::settings::KvError> {
        self.put(key, MemValue::Blob(Vec::from(value)))
    }

    fn remove(&mut self, key: &str) -> Result<bool, crate::settings::KvError> {
        self.writes += 1;
        Ok(self.map.remove(key).is_some())
    }

    fn erase_all(&mut self) -> Result<(), crate::settings::KvError> {
        self.writes += 1;
        self.map.clear();
        Ok(())
    }
}
