//! Faults made on purpose, to show on the board what the firmware does about
//! each one (cargo feature `fault-test`). Nobody needs to be at the board.
//!
//! `P4_FAULT=name` at build time picks the fault. Each run ends by itself: a
//! fault that resets the board happens only on the first `FAULT_BOOTS` boots
//! after a power-on or a flash, so the board then runs on.

use core::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::boot::BootRecord;
use crate::hal::ResetClass;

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
    /// The touch controller does not answer: the platform layer asks at two
    /// bus addresses where nothing is.
    TouchAbsent,
    /// The touch controller answers only from the third try on.
    TouchLate,
    /// Not a fault: put the touch controller to sleep and wake it 50 times
    /// with different gaps, and count the reads that fail after each wake.
    TouchCycle,
    /// The touch controller misses its wake signal: the platform layer leaves
    /// out the first one, then the third and the fourth. The first round shows
    /// the second wake signal, the second round the reset.
    TouchStuck,
    /// The wake timer of a sleep cannot be armed. The shell then asks for a
    /// light sleep and a deep sleep, and with the `link` feature sends both
    /// sleep commands.
    SleepNoTimer,
    /// The wake line of a sleep cannot be armed. The shell asks for a light
    /// sleep of 5 s.
    SleepNoLine,
    /// Not a fault: a light sleep of 12 s, longer than the watchdog's time.
    SleepLong,
    /// Not a fault (needs the `link` feature): `SLEEP LIGHT` with nothing to
    /// wake the board, then on the first boot `SLEEP DEEP`. Build with a short
    /// `P4_SLEEP_MAX_S`.
    LinkSleep,
    /// The font file ends at half the length its header gives.
    FontCut,
    /// One byte of the last font is changed.
    FontCrc,
    /// The font file has format version 1.
    FontVersion,
    /// The header gives a length far past the end of the partition.
    FontLength,
    /// One kind of reset on each boot: a panic, then a watchdog timeout, then
    /// a restart. Shows what the boot record keeps over each.
    Resets,
    /// The panel's start step fails on boots 1 to `PANEL_DEAD_BOOTS` after a
    /// power-on, safe boots included, then works. Shows the pause between
    /// resets and the end of the row.
    PanelDead,
    /// On the first boot, a deep sleep of `DEEP_SLEEP_S`. At the start after
    /// the wake, every read of the touch controller is held to the bus's time
    /// limit, as a read that never returns would be without one.
    TouchHang,
    /// Not a fault: a deep sleep of `DEEP_SLEEP_S` on each boot, for
    /// `DEEP_LOOP_WAKES` wakes, to count hangs at the start after a wake.
    DeepLoop,
    /// No card answers: the platform layer's card probe fails as an empty
    /// socket's does.
    CardAbsent,
    /// The card's sector 0 reads as zeros: a card with no file system. The
    /// card's own bytes do not change.
    CardCorrupt,
    /// At the start, rounds of a touch read cut short by a 1 ms limit, each
    /// followed by the quick search of the touch addresses. Shows whether the
    /// search survives what a cut read leaves in the bus driver.
    TouchStaleRead,
    /// The settings store's start-up reports no free page on boot 1 after a
    /// power-on: the one allowed erase of the partition follows.
    NvsNoPages,
    /// The settings store's start-up reports no memory: no erase, no store.
    NvsNoMem,
    /// The settings store's start-up reports a format from another ESP-IDF.
    NvsNewer,
    /// The main task spins inside the store's start-up on boot 1.
    NvsStartHang,
    /// Every write to the settings store reports no space.
    NvsFull,
    /// Boot 1 stores a brightness out of range, a idle time as text and the
    /// hotspot password as a number, then restarts. Boot 2 reads them, then
    /// asks for a factory reset.
    SettingsBad,
    /// Boot 1 stores brightness 40 and a `schema` newer than this firmware's,
    /// then restarts. Boot 2 runs on defaults, tries one change, then asks
    /// for a factory reset.
    SettingsNewer,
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
    } else if same(name, "touch-absent") {
        Fault::TouchAbsent
    } else if same(name, "touch-late") {
        Fault::TouchLate
    } else if same(name, "touch-cycle") {
        Fault::TouchCycle
    } else if same(name, "touch-stuck") {
        Fault::TouchStuck
    } else if same(name, "sleep-no-timer") {
        Fault::SleepNoTimer
    } else if same(name, "sleep-no-line") {
        Fault::SleepNoLine
    } else if same(name, "sleep-long") {
        Fault::SleepLong
    } else if same(name, "link-sleep") {
        Fault::LinkSleep
    } else if same(name, "font-cut") {
        Fault::FontCut
    } else if same(name, "font-crc") {
        Fault::FontCrc
    } else if same(name, "font-version") {
        Fault::FontVersion
    } else if same(name, "font-length") {
        Fault::FontLength
    } else if same(name, "resets") {
        Fault::Resets
    } else if same(name, "panel-dead") {
        Fault::PanelDead
    } else if same(name, "touch-hang") {
        Fault::TouchHang
    } else if same(name, "deep-loop") {
        Fault::DeepLoop
    } else if same(name, "card-absent") {
        Fault::CardAbsent
    } else if same(name, "card-corrupt") {
        Fault::CardCorrupt
    } else if same(name, "touch-stale-read") {
        Fault::TouchStaleRead
    } else if same(name, "nvs-no-pages") {
        Fault::NvsNoPages
    } else if same(name, "nvs-no-mem") {
        Fault::NvsNoMem
    } else if same(name, "nvs-newer") {
        Fault::NvsNewer
    } else if same(name, "nvs-start-hang") {
        Fault::NvsStartHang
    } else if same(name, "nvs-full") {
        Fault::NvsFull
    } else if same(name, "settings-bad") {
        Fault::SettingsBad
    } else if same(name, "settings-newer") {
        Fault::SettingsNewer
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

impl Fault {
    /// True for a fault that the shell makes at a set time. The others change
    /// what a part does for the whole run.
    const fn timed(self) -> bool {
        matches!(
            self,
            Fault::Spin
                | Fault::NvsFull
                | Fault::Block
                | Fault::LvAssert
                | Fault::Panic
                | Fault::Restart
                | Fault::TouchCycle
                | Fault::TouchStuck
                | Fault::SleepNoTimer
                | Fault::SleepNoLine
                | Fault::SleepLong
                | Fault::LinkSleep
                | Fault::TouchHang
                | Fault::DeepLoop
                | Fault::SettingsBad
                | Fault::SettingsNewer
        )
    }
}

/// What the settings store's start-up does in this build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NvsStart {
    /// The real start-up.
    Real,
    /// Report this error in place of the start-up's result.
    NoFreePages,
    NoMem,
    NewVersion,
    /// Spin inside the start-up until the watchdog resets the chip.
    Hang,
}

/// The settings store's start-up on boot `boots` since power-on.
pub fn nvs_start(fault: Fault, boots: u32) -> NvsStart {
    match fault {
        Fault::NvsNoPages if boots == 1 => NvsStart::NoFreePages,
        Fault::NvsNoMem => NvsStart::NoMem,
        Fault::NvsNewer => NvsStart::NewVersion,
        Fault::NvsStartHang if boots == 1 => NvsStart::Hang,
        _ => NvsStart::Real,
    }
}

/// The fault whose bad values the platform stores before the settings load,
/// on boot 1 after a power-on.
pub fn bad_settings(fault: Fault, boots: u32) -> Option<Fault> {
    (matches!(fault, Fault::SettingsBad | Fault::SettingsNewer) && boots == 1).then_some(fault)
}

/// Boots since power-on that the panel fault acts on.
pub const PANEL_DEAD_BOOTS: u32 = 7;
/// The deep sleep of `touch-hang` and `deep-loop`.
pub const DEEP_SLEEP_S: u32 = 3;
/// The wakes of `deep-loop`: the boot after the last one stays up.
pub const DEEP_LOOP_WAKES: u32 = 30;

/// This boot's count since power-on, and whether it is a wake from a deep
/// sleep, for the faults that the platform layer makes before the shell runs.
static BOOTS: AtomicU32 = AtomicU32::new(0);
static WOKE: AtomicBool = AtomicBool::new(false);

/// Called once at start with this boot's record and reset class.
pub fn note_boot(record: &BootRecord, reset: ResetClass) {
    BOOTS.store(record.boots, Ordering::Relaxed);
    WOKE.store(reset == ResetClass::Woke, Ordering::Relaxed);
}

/// True: the touch controller's reads at this start are held to the bus's
/// time limit (`touch-hang`, at the start after the deep sleep).
pub fn touch_hangs() -> bool {
    touch_hangs_on(FAULT, WOKE.load(Ordering::Relaxed))
}

fn touch_hangs_on(fault: Fault, woke: bool) -> bool {
    fault == Fault::TouchHang && woke
}

/// True: the panel's start step fails on this boot.
pub fn panel_fails() -> bool {
    panel_fails_on(FAULT, BOOTS.load(Ordering::Relaxed))
}

fn panel_fails_on(fault: Fault, boots: u32) -> bool {
    fault == Fault::PanelDead && (1..=PANEL_DEAD_BOOTS).contains(&boots)
}

/// The font file with this build's fault in it, or as it is.
pub fn corrupt(fault: Fault, blob: &'static [u8]) -> &'static [u8] {
    use crate::fonts::{LENGTH_AT, VERSION_AT, le_u32};
    if blob.len() < LENGTH_AT + 4 {
        return blob;
    }
    // The length the header gives, held inside the bytes that are there.
    let stated = le_u32(blob, LENGTH_AT) as usize;
    let file = &blob[..stated.min(blob.len())];
    // The start of the file with one header field changed.
    let head_with = |at: usize, value: u32| -> &'static [u8] {
        let mut bytes = blob[..blob.len().min(64)].to_vec();
        bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        bytes.leak()
    };
    match fault {
        Fault::FontCut => &file[..file.len() / 2],
        Fault::FontCrc => {
            let mut bytes = file.to_vec();
            if let Some(last) = bytes.last_mut() {
                *last ^= 0x80;
            }
            bytes.leak()
        }
        Fault::FontVersion => head_with(VERSION_AT, 1),
        Fault::FontLength => head_with(LENGTH_AT, u32::MAX),
        _ => blob,
    }
}

/// The touch cycle test: milliseconds asleep before each wake. The list runs
/// until `TOUCH_CYCLES` cycles are done. Before the fix every gap up to 15 ms failed and
/// every gap from 20 ms on passed.
pub const TOUCH_GAPS_MS: [u32; 10] = [1, 5, 8, 10, 12, 15, 20, 52, 250, 1000];
pub const TOUCH_CYCLES: usize = 50;
/// Reads after each wake, and the time between two of them.
pub const TOUCH_READS: u32 = 25;
pub const TOUCH_READ_GAP_MS: u32 = 20;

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
        let armed = match fault {
            // Each wake ends the row, so these boots are never safe boots.
            Fault::DeepLoop => record.boots <= DEEP_LOOP_WAKES,
            // The sleep comes on the first boot only; the hang is at the wake.
            Fault::TouchHang => record.boots == 1,
            // Boot 1 stores the bad values and restarts, boot 2 checks them.
            Fault::SettingsBad | Fault::SettingsNewer => record.boots <= 2,
            _ => record.boots <= FAULT_BOOTS && !record.skip_optional(),
        };
        let fault = match (fault, record.boots) {
            (Fault::Resets, 1) => Fault::Panic,
            (Fault::Resets, 2) => Fault::Spin,
            (Fault::Resets, 3) => Fault::Restart,
            (Fault::SettingsBad | Fault::SettingsNewer, 1) => Fault::Restart,
            (fault, _) => fault,
        };
        log::info!(target: "fault", "test: fault {fault:?}, {}", if armed { "armed" } else { "not armed on this boot" });
        FaultTest {
            fault,
            at_us: (armed && fault.timed()).then_some(now + AT_US),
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
        assert_eq!(pick("panel-dead"), Fault::PanelDead);
        assert_eq!(pick("touch-hang"), Fault::TouchHang);
        assert_eq!(pick("deep-loop"), Fault::DeepLoop);
        assert_eq!(pick("card-absent"), Fault::CardAbsent);
        assert_eq!(pick("card-corrupt"), Fault::CardCorrupt);
        assert_eq!(pick("touch-stale-read"), Fault::TouchStaleRead);
        assert_eq!(pick("nvs-no-pages"), Fault::NvsNoPages);
        assert_eq!(pick("nvs-no-mem"), Fault::NvsNoMem);
        assert_eq!(pick("nvs-newer"), Fault::NvsNewer);
        assert_eq!(pick("nvs-start-hang"), Fault::NvsStartHang);
        assert_eq!(pick("nvs-full"), Fault::NvsFull);
        assert_eq!(pick("settings-bad"), Fault::SettingsBad);
        assert_eq!(pick("settings-newer"), Fault::SettingsNewer);
        assert_eq!(pick("none"), Fault::None);
    }

    #[test]
    fn each_font_fault_gives_a_blob_that_the_parser_refuses() {
        use crate::fonts::{FontBlob, FontError, tests::pack};
        let good: &'static [u8] =
            pack(&[("latin", &[0, 1, 0, 0, 9, 9]), ("cjk", b"OTTO..")]).leak();
        assert!(FontBlob::parse(corrupt(Fault::None, good)).is_ok());
        // With an erased partition after the file, as on the board.
        let mut long = good.to_vec();
        long.extend_from_slice(&[0xFF; 256]);
        let long: &'static [u8] = long.leak();
        for blob in [good, long] {
            let have = blob.len() as u32;
            assert!(matches!(
                FontBlob::parse(corrupt(Fault::FontCut, blob)).err(),
                Some(FontError::Length { .. })
            ));
            assert!(matches!(
                FontBlob::parse(corrupt(Fault::FontCrc, blob)).err(),
                Some(FontError::Checksum { .. })
            ));
            assert_eq!(
                FontBlob::parse(corrupt(Fault::FontVersion, blob)).err(),
                Some(FontError::Version(1))
            );
            assert_eq!(
                FontBlob::parse(corrupt(Fault::FontLength, blob)).err(),
                Some(FontError::Length {
                    stated: u32::MAX,
                    have: have.min(64)
                })
            );
        }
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
    fn the_panel_fails_on_boots_one_to_seven_only() {
        let fails: alloc::vec::Vec<bool> = (0..=8)
            .map(|boots| panel_fails_on(Fault::PanelDead, boots))
            .collect();
        assert_eq!(
            fails,
            [false, true, true, true, true, true, true, true, false]
        );
        assert!(!panel_fails_on(Fault::None, 1));
    }

    #[test]
    fn the_touch_hangs_only_at_a_wake_in_its_own_test() {
        assert!(touch_hangs_on(Fault::TouchHang, true));
        assert!(!touch_hangs_on(Fault::TouchHang, false));
        assert!(!touch_hangs_on(Fault::DeepLoop, true));
    }

    #[test]
    fn the_deep_sleep_faults_arm_on_their_own_boots() {
        let hang: alloc::vec::Vec<_> = (1..=3)
            .map(|boots| {
                FaultTest::with(Fault::TouchHang, 0, &record(boots, ResetClass::Woke)).due(AT_US)
            })
            .collect();
        assert_eq!(hang, [Some(Fault::TouchHang), None, None]);
        let woke = |boots| {
            FaultTest::with(Fault::DeepLoop, 0, &record(boots, ResetClass::Woke)).due(AT_US)
        };
        assert_eq!(woke(DEEP_LOOP_WAKES), Some(Fault::DeepLoop));
        assert_eq!(
            woke(DEEP_LOOP_WAKES + 1),
            None,
            "the boot after the last wake stays up"
        );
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

    #[test]
    fn the_store_start_faults_act_on_their_boots() {
        assert_eq!(nvs_start(Fault::NvsNoPages, 1), NvsStart::NoFreePages);
        assert_eq!(nvs_start(Fault::NvsNoPages, 2), NvsStart::Real);
        assert_eq!(nvs_start(Fault::NvsStartHang, 1), NvsStart::Hang);
        assert_eq!(nvs_start(Fault::NvsStartHang, 2), NvsStart::Real);
        assert_eq!(nvs_start(Fault::NvsNoMem, 3), NvsStart::NoMem);
        assert_eq!(nvs_start(Fault::NvsNewer, 3), NvsStart::NewVersion);
        assert_eq!(nvs_start(Fault::None, 1), NvsStart::Real);
        assert_eq!(
            bad_settings(Fault::SettingsBad, 1),
            Some(Fault::SettingsBad)
        );
        assert_eq!(bad_settings(Fault::SettingsNewer, 2), None);
        assert_eq!(bad_settings(Fault::NvsFull, 1), None);
    }

    #[test]
    fn the_bad_settings_faults_restart_then_check() {
        for fault in [Fault::SettingsBad, Fault::SettingsNewer] {
            let mut boot1 = FaultTest::with(fault, 0, &record(1, ResetClass::Asked));
            assert_eq!(boot1.due(AT_US), Some(Fault::Restart));
            let mut boot2 = FaultTest::with(fault, 0, &record(2, ResetClass::Asked));
            assert_eq!(boot2.due(AT_US), Some(fault));
            let mut boot3 = FaultTest::with(fault, 0, &record(3, ResetClass::Asked));
            assert_eq!(boot3.due(AT_US), None);
        }
    }
}
