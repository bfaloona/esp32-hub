//! Faults made on purpose, to show on the board what the firmware does about
//! each one (cargo feature `fault-test`). Nobody needs to be at the board.
//!
//! `P4_FAULT=name` at build time picks the fault. Each run ends by itself: a
//! fault that resets the board happens only on the first `FAULT_BOOTS` boots
//! after a power-on or a flash, so the board then runs on.

use crate::boot::BootRecord;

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
    /// A restart that the firmware asks for.
    Restart,
    /// One kind of reset on each boot: a panic, then a watchdog timeout, then
    /// a restart. Shows what the boot record keeps over each.
    Resets,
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
    } else if same(name, "restart") {
        Fault::Restart
    } else if same(name, "resets") {
        Fault::Resets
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
/// A fault happens on this many boots after a power-on, at most.
const FAULT_BOOTS: u32 = 3;

pub struct FaultTest {
    fault: Fault,
    at_us: Option<i64>,
}

impl FaultTest {
    /// The fault is armed on the first `FAULT_BOOTS` boots after a power-on,
    /// and never on a boot that skips the optional parts: so every run ends.
    pub fn new(now: i64, record: &BootRecord) -> Self {
        Self::with(FAULT, now, record)
    }

    fn with(fault: Fault, now: i64, record: &BootRecord) -> Self {
        let armed = record.boots <= FAULT_BOOTS && !record.skip_optional();
        let fault = match (fault, record.boots) {
            (Fault::Resets, 1) => Fault::Panic,
            (Fault::Resets, 2) => Fault::Spin,
            (Fault::Resets, 3) => Fault::Restart,
            (fault, _) => fault,
        };
        log::info!(target: "fault", "test: fault {fault:?}, {}", if armed { "armed" } else { "not armed on this boot" });
        FaultTest {
            fault,
            at_us: (armed && fault != Fault::None).then_some(now + AT_US),
        }
    }

    /// The fault to make, once, when its time has come.
    pub fn due(&mut self, now: i64) -> Option<Fault> {
        match self.at_us {
            Some(at) if now >= at => {
                self.at_us = None;
                log::info!(target: "fault", "test: {:?} now", self.fault);
                Some(self.fault)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hal::ResetClass;

    /// The record of boot `boots` after a power-on, each reset of class `reset`.
    fn record(boots: u32, reset: ResetClass) -> BootRecord {
        let mut record = BootRecord::next(BootRecord::default(), ResetClass::PowerOn);
        for _ in 1..boots {
            record = BootRecord::next(record, reset);
        }
        record
    }

    #[test]
    fn the_fault_names_parse() {
        assert_eq!(pick("spin"), Fault::Spin);
        assert_eq!(pick("block"), Fault::Block);
        assert_eq!(pick("lv-assert"), Fault::LvAssert);
        assert_eq!(pick("panic"), Fault::Panic);
        assert_eq!(pick("restart"), Fault::Restart);
        assert_eq!(pick("resets"), Fault::Resets);
        assert_eq!(pick("none"), Fault::None);
    }

    #[test]
    fn a_fault_is_due_once() {
        let mut test = FaultTest::with(Fault::Spin, 1_000, &record(1, ResetClass::Asked));
        assert_eq!(test.due(1_000 + AT_US - 1), None);
        assert_eq!(test.due(1_000 + AT_US), Some(Fault::Spin));
        assert_eq!(test.due(1_000 + 2 * AT_US), None, "once");
        let mut none = FaultTest::with(Fault::None, 0, &record(1, ResetClass::Asked));
        assert_eq!(none.due(AT_US), None);
    }

    #[test]
    fn a_panic_on_every_boot_stops_when_the_boot_skips_the_optional_parts() {
        for boots in 1..=3 {
            let mut test = FaultTest::with(Fault::Panic, 0, &record(boots, ResetClass::Abnormal));
            assert_eq!(test.due(AT_US), Some(Fault::Panic), "boot {boots}");
        }
        let fourth = record(4, ResetClass::Abnormal);
        assert!(fourth.skip_optional());
        assert_eq!(FaultTest::with(Fault::Panic, 0, &fourth).due(AT_US), None);
    }

    #[test]
    fn a_fault_that_is_not_abnormal_stops_after_three_boots() {
        let mut third = FaultTest::with(Fault::Restart, 0, &record(3, ResetClass::Asked));
        assert_eq!(third.due(AT_US), Some(Fault::Restart));
        let mut fourth = FaultTest::with(Fault::Restart, 0, &record(4, ResetClass::Asked));
        assert_eq!(fourth.due(AT_US), None);
    }

    #[test]
    fn the_resets_fault_makes_one_kind_of_reset_on_each_boot() {
        let kinds: alloc::vec::Vec<_> = (1..=4)
            .map(|boots| {
                FaultTest::with(Fault::Resets, 0, &record(boots, ResetClass::Asked)).due(AT_US)
            })
            .collect();
        assert_eq!(
            kinds,
            [
                Some(Fault::Panic),
                Some(Fault::Spin),
                Some(Fault::Restart),
                None
            ]
        );
    }
}
