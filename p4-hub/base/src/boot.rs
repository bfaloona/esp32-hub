//! The boot record: a count of resets that survives a reset, and the rule that
//! stops a reboot loop.
//!
//! The platform keeps the record in memory that a reset does not clear and
//! that nothing loads at boot. After a power-on that memory holds anything, so
//! the record carries a magic and a checksum, and a power-on starts it again
//! whatever it holds.
//!
//! The rule: after `SAFE_AFTER` abnormal resets in a row, the next boot skips
//! the parts the board can run without. A boot that runs for `HEALTHY_AFTER_US`
//! ends the row, and so does the wake from a deep sleep.

use crate::hal::ResetClass;

const MAGIC: u32 = 0x5034_4252; // "P4BR"

/// Abnormal resets in a row before a boot skips the optional parts.
pub const SAFE_AFTER: u32 = 3;
/// A boot that runs this long counts as healthy.
pub const HEALTHY_AFTER_US: i64 = 30_000_000;
/// The first pause before the board starts, once the safe boot has not
/// helped. It doubles with each abnormal reset after that.
pub const FIRST_PAUSE_MS: u32 = 2_000;
/// The longest pause before the board starts.
pub const LONGEST_PAUSE_MS: u32 = 60_000;

/// Four words, as the platform stores them.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BootRecord {
    pub magic: u32,
    /// Boots since the last power-on, this one included.
    pub boots: u32,
    /// Abnormal resets in a row, with no healthy run between them.
    pub abnormal: u32,
    pub check: u32,
}

impl BootRecord {
    fn checksum(boots: u32, abnormal: u32) -> u32 {
        !(MAGIC ^ boots.rotate_left(11) ^ abnormal.rotate_left(22))
    }

    fn sealed(boots: u32, abnormal: u32) -> Self {
        BootRecord {
            magic: MAGIC,
            boots,
            abnormal,
            check: Self::checksum(boots, abnormal),
        }
    }

    pub fn valid(&self) -> bool {
        self.magic == MAGIC && self.check == Self::checksum(self.boots, self.abnormal)
    }

    /// The record of this boot, from the record the last boot left and the
    /// reason for this reset.
    pub fn next(prior: BootRecord, reset: ResetClass) -> Self {
        let abnormal_now = u32::from(reset == ResetClass::Abnormal);
        if reset == ResetClass::PowerOn || !prior.valid() {
            return Self::sealed(1, abnormal_now);
        }
        let abnormal = match reset {
            ResetClass::Abnormal => prior.abnormal.saturating_add(1),
            // The firmware reached a sleep that it asked for, so the last run
            // worked. Without this, a board that sleeps soon after each wake
            // never has a healthy run, and three resets weeks apart make a row.
            ResetClass::Woke => 0,
            // A restart that the firmware asked for neither adds to the row
            // nor ends it: only a healthy run or a sleep ends it.
            _ => prior.abnormal,
        };
        Self::sealed(prior.boots.saturating_add(1), abnormal)
    }

    /// True: this boot skips the optional parts.
    pub fn skip_optional(&self) -> bool {
        self.abnormal >= SAFE_AFTER
    }

    /// The record after a healthy run.
    pub fn healthy(&self) -> Self {
        Self::sealed(self.boots, 0)
    }

    /// How long this boot waits before it starts the board. A part the board
    /// needs (the panel, the backlight, the draw buffer) can fail on every
    /// boot, safe boot included; without a pause the board then resets about
    /// every 1.7 s. No pause up to the safe boot, then 2 s, 4 s, 8 s and so on,
    /// with `LONGEST_PAUSE_MS` as the most.
    pub fn pause_ms(&self) -> u32 {
        if self.abnormal <= SAFE_AFTER {
            return 0;
        }
        // From 16 doublings on, the shift would overflow; the limit is long reached.
        let doublings = (self.abnormal - SAFE_AFTER - 1).min(16);
        (FIRST_PAUSE_MS << doublings).min(LONGEST_PAUSE_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GARBAGE: BootRecord = BootRecord {
        magic: 0xDEAD_BEEF,
        boots: 77,
        abnormal: 99,
        check: 5,
    };

    #[test]
    fn garbage_is_not_a_valid_record() {
        assert!(!GARBAGE.valid());
        assert!(!BootRecord::default().valid());
        let mut bad_sum = BootRecord::sealed(4, 2);
        assert!(bad_sum.valid());
        bad_sum.abnormal = 3;
        assert!(!bad_sum.valid(), "one changed field fails the checksum");
    }

    #[test]
    fn a_power_on_starts_the_record_again_even_when_the_old_one_is_valid() {
        let old = BootRecord::sealed(9, 5);
        let now = BootRecord::next(old, ResetClass::PowerOn);
        assert_eq!((now.boots, now.abnormal), (1, 0));
        assert!(now.valid());
        assert!(!now.skip_optional());
    }

    #[test]
    fn garbage_starts_the_record_and_counts_an_abnormal_reset() {
        let now = BootRecord::next(GARBAGE, ResetClass::Abnormal);
        assert_eq!((now.boots, now.abnormal), (1, 1));
        let now = BootRecord::next(GARBAGE, ResetClass::Asked);
        assert_eq!((now.boots, now.abnormal), (1, 0));
    }

    #[test]
    fn the_third_abnormal_reset_in_a_row_skips_the_optional_parts() {
        let mut record = BootRecord::next(GARBAGE, ResetClass::PowerOn);
        for row in 1..=2 {
            record = BootRecord::next(record, ResetClass::Abnormal);
            assert_eq!(record.abnormal, row);
            assert!(!record.skip_optional(), "reset {row} boots as usual");
        }
        record = BootRecord::next(record, ResetClass::Abnormal);
        assert_eq!((record.boots, record.abnormal), (4, 3));
        assert!(record.skip_optional());
        record = BootRecord::next(record, ResetClass::Abnormal);
        assert!(record.skip_optional(), "and so does each one after it");
    }

    #[test]
    fn the_pause_starts_after_the_safe_boot_and_doubles_to_a_limit() {
        let pauses: alloc::vec::Vec<u32> = (0..=12)
            .map(|abnormal| BootRecord::sealed(abnormal + 1, abnormal).pause_ms())
            .collect();
        assert_eq!(
            pauses,
            [0, 0, 0, 0, 2_000, 4_000, 8_000, 16_000, 32_000, 60_000, 60_000, 60_000, 60_000]
        );
        assert_eq!(BootRecord::sealed(9, u32::MAX).pause_ms(), LONGEST_PAUSE_MS);
        assert_eq!(BootRecord::sealed(9, 40).pause_ms(), LONGEST_PAUSE_MS);
    }

    #[test]
    fn a_healthy_run_and_a_power_on_end_the_pause() {
        let long_row = BootRecord::sealed(12, 9);
        assert_eq!(long_row.pause_ms(), LONGEST_PAUSE_MS);
        assert_eq!(long_row.healthy().pause_ms(), 0);
        assert_eq!(BootRecord::next(long_row, ResetClass::PowerOn).pause_ms(), 0);
        assert_eq!(BootRecord::next(long_row, ResetClass::Woke).pause_ms(), 0);
    }

    #[test]
    fn a_restart_the_firmware_asked_for_keeps_the_row() {
        let mut record = BootRecord::next(GARBAGE, ResetClass::PowerOn);
        record = BootRecord::next(record, ResetClass::Abnormal);
        record = BootRecord::next(record, ResetClass::Abnormal);
        record = BootRecord::next(record, ResetClass::Asked);
        assert_eq!((record.boots, record.abnormal), (4, 2));
        record = BootRecord::next(record, ResetClass::Abnormal);
        assert!(record.skip_optional());
    }

    #[test]
    fn a_healthy_run_ends_the_row() {
        let mut record = BootRecord::sealed(4, 3);
        assert!(record.skip_optional());
        record = record.healthy();
        assert!(record.valid());
        assert_eq!((record.boots, record.abnormal), (4, 0));
        record = BootRecord::next(record, ResetClass::Abnormal);
        assert_eq!((record.boots, record.abnormal), (5, 1));
        assert!(!record.skip_optional());
    }

    #[test]
    fn the_counts_stop_at_the_top_and_do_not_wrap() {
        let record = BootRecord::next(BootRecord::sealed(u32::MAX, u32::MAX), ResetClass::Abnormal);
        assert_eq!((record.boots, record.abnormal), (u32::MAX, u32::MAX));
        assert!(record.skip_optional());
    }

    #[test]
    fn a_deep_sleep_wake_ends_the_row() {
        let mut record = BootRecord::next(BootRecord::default(), ResetClass::PowerOn);
        record = BootRecord::next(record, ResetClass::Abnormal);
        record = BootRecord::next(record, ResetClass::Abnormal);
        assert_eq!(record.abnormal, 2);
        record = BootRecord::next(record, ResetClass::Woke);
        assert_eq!((record.boots, record.abnormal), (4, 0));
        record = BootRecord::next(record, ResetClass::Abnormal);
        assert!(!record.skip_optional());
    }
}
