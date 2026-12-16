//! Faults made on purpose, to show on the board what the firmware does about
//! each one (cargo feature `fault-test`). Nobody needs to be at the board.
//!
//! `P4_FAULT=name` at build time picks the fault. Each run ends by itself: a
//! fault that resets the board happens only on the first `FAULT_BOOTS` boots
//! after a power-on or a flash, so the board then runs on.

/// The fault of this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// No fault: the build only logs that the test mode is on.
    None,
    /// The main task spins and never gives up the CPU.
    Spin,
    /// The main task waits and never feeds the watchdog. The idle tasks run.
    Block,
    /// A call into LVGL that fails one of LVGL's own checks.
    LvAssert,
    /// A Rust panic.
    Panic,
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const fn pick(name: &str) -> Fault {
    if same(name, "spin") {
        Fault::Spin
    } else if same(name, "block") {
        Fault::Block
    } else if same(name, "lv-assert") {
        Fault::LvAssert
    } else if same(name, "panic") {
        Fault::Panic
    } else if same(name, "none") {
        Fault::None
    } else {
        panic!("P4_FAULT: unknown fault name")
    }
}

pub const FAULT: Fault = match option_env!("P4_FAULT") {
    Some(name) => pick(name),
    None => Fault::None,
};

/// The fault happens this long after the main loop starts.
const AT_US: i64 = 5_000_000;

pub struct FaultTest {
    at_us: Option<i64>,
}

impl FaultTest {
    /// `armed` false: this boot runs with no fault.
    pub fn new(now: i64, armed: bool) -> Self {
        Self::with(FAULT, now, armed)
    }

    fn with(fault: Fault, now: i64, armed: bool) -> Self {
        log::info!(target: "fault", "test: fault {fault:?}, {}", if armed { "armed" } else { "not armed on this boot" });
        FaultTest {
            at_us: (armed && fault != Fault::None).then_some(now + AT_US),
        }
    }

    /// True once, when the time of the fault has come. The shell then makes
    /// the fault.
    pub fn due(&mut self, now: i64) -> bool {
        match self.at_us {
            Some(at) if now >= at => {
                self.at_us = None;
                log::info!(target: "fault", "test: {FAULT:?} now");
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fault_names_parse() {
        assert_eq!(pick("spin"), Fault::Spin);
        assert_eq!(pick("block"), Fault::Block);
        assert_eq!(pick("lv-assert"), Fault::LvAssert);
        assert_eq!(pick("panic"), Fault::Panic);
        assert_eq!(pick("none"), Fault::None);
    }

    #[test]
    fn a_fault_is_due_once_and_only_when_armed() {
        let mut test = FaultTest::with(Fault::Spin, 1_000, true);
        assert!(!test.due(1_000 + AT_US - 1));
        assert!(test.due(1_000 + AT_US));
        assert!(!test.due(1_000 + 2 * AT_US), "once");
        let mut not_armed = FaultTest::with(Fault::Spin, 0, false);
        assert!(!not_armed.due(AT_US));
        let mut none = FaultTest::with(Fault::None, 0, true);
        assert!(!none.due(AT_US));
    }
}
