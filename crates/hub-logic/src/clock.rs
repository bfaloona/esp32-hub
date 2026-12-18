//! The hub's wall clock. It starts from the companion's clock, which never starts below
//! [`EARLIEST_UNIX`], and a phone's page may move it forward once per start.

/// 2026-12-01 00:00 UTC. The firmware passes it as the companion's `build_epoch`, so the
/// companion's clock never starts lower.
pub const EARLIEST_UNIX: u32 = 1_796_083_200;
/// A phone's time past this is taken as wrong.
pub const LATEST_PHONE_UNIX: u32 = EARLIEST_UNIX + 5 * 365 * 86_400;

#[derive(Default)]
pub struct WallClock {
    /// Unix time at an uptime, both in seconds.
    base: Option<(u32, u32)>,
    phone_set: bool,
}

impl WallClock {
    pub fn now(&self, uptime_s: u32) -> Option<u32> {
        self.base
            .map(|(unix, at)| unix + uptime_s.saturating_sub(at))
    }

    pub fn set_from_companion(&mut self, unix: u32, uptime_s: u32) {
        self.base = Some((unix, uptime_s));
    }

    /// Move the clock to a phone's time; true if taken. Accepted once per start,
    /// only after the companion's time is known, and only forward to at most
    /// [`LATEST_PHONE_UNIX`]. It stays in the hub and never goes to the companion, which
    /// saves its clock to flash: a wrong phone time then ends at the next start.
    pub fn offer_phone_time(&mut self, unix: u32, uptime_s: u32) -> bool {
        let Some(now) = self.now(uptime_s) else {
            return false;
        };
        if self.phone_set || unix <= now || unix > LATEST_PHONE_UNIX {
            return false;
        }
        self.phone_set = true;
        self.base = Some((unix, uptime_s));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_runs_from_the_companion_time() {
        let mut clock = WallClock::default();
        assert_eq!(clock.now(5), None);
        clock.set_from_companion(EARLIEST_UNIX, 10);
        assert_eq!(clock.now(70), Some(EARLIEST_UNIX + 60));
    }

    #[test]
    fn a_phone_sets_the_clock_once() {
        let mut clock = WallClock::default();
        clock.set_from_companion(EARLIEST_UNIX, 0);
        let real = EARLIEST_UNIX + 86_400;
        assert!(clock.offer_phone_time(real, 0));
        assert_eq!(clock.now(10), Some(real + 10));
        assert!(!clock.offer_phone_time(real + 3_600, 20));
    }

    #[test]
    fn implausible_phone_times_are_ignored() {
        let mut clock = WallClock::default();
        // companion time not read yet
        assert!(!clock.offer_phone_time(EARLIEST_UNIX + 10, 0));
        clock.set_from_companion(EARLIEST_UNIX + 100, 0);
        assert!(!clock.offer_phone_time(EARLIEST_UNIX + 50, 0)); // backward
        assert!(!clock.offer_phone_time(LATEST_PHONE_UNIX + 1, 0)); // far future
        assert!(clock.offer_phone_time(LATEST_PHONE_UNIX, 0));
    }
}
