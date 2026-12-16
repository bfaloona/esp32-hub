//! A scripted finger drag for the frame test build (cargo feature
//! `frame-test`, build setting `P4_FRAME_RUN` ending in `-drag`).
//!
//! It stands in for the touch controller: while the script runs, the input
//! glue takes its points and does not read the controller. Everything after
//! the read is the same code as for a finger: LVGL's input timer, the scroll
//! and the draw. The time from the finger's first move to the first scroll
//! step is the figure a touch read period changes.

/// What the frame test build runs after start, from the build setting
/// `P4_FRAME_RUN`:
/// - `read` (the default): the auto-scroll on the demo's Read page.
/// - `ttf`: the auto-scroll on the TrueType page.
/// - `ttf-mixed`: the same, with a line in each other script of the font set
///   between the sentences.
/// - `pages`: each page once, for the memory figures.
/// - `read-drag`, `ttf-drag`: the page only; the base then drags the scripted
///   finger over it.
pub const FRAME_RUN: &str = match option_env!("P4_FRAME_RUN") {
    Some(run) => run,
    None => "read",
};

/// The finger goes down this long after the script's start, and then once
/// every `PERIOD_US`. The period shares no factor with a read period of 10,
/// 16 or 33 ms, so each of the ten drags meets the read timer at another
/// point of its cycle.
const PERIOD_US: i64 = 1_373_000;
/// The finger rests before it moves.
const HOLD_US: i64 = 100_000;
/// The finger moves up one step in each of these.
const STEP_US: i64 = 16_000;
const STEP_PX: i64 = 8;
const STEPS: i64 = 60;
const DRAGS: i64 = 10;
/// Where the finger goes down: low in the Read page's text box.
const DOWN: (u16, u16) = (500, 560);

#[derive(Clone, Copy)]
pub struct DragScript {
    start_us: i64,
}

impl DragScript {
    pub fn new(start_us: i64) -> Self {
        DragScript { start_us }
    }

    /// When the finger of drag `n` (from 0) goes down.
    pub fn down_us(&self, n: i64) -> i64 {
        self.start_us + n * PERIOD_US
    }

    /// True after the last drag's release.
    pub fn done(&self, now_us: i64) -> bool {
        now_us >= self.down_us(DRAGS)
    }

    /// The line that a log reader needs to place each drag in time.
    pub fn log_done(&self) {
        log::info!(
            target: "perf",
            "drag stand-in done: {DRAGS} drags, finger down at {} ms and every {} ms after it, first move {} ms after each",
            self.start_us / 1000,
            PERIOD_US / 1000,
            HOLD_US / 1000
        );
    }

    /// The script's finger at `now_us`. None: the script does not run now,
    /// and the touch controller is read. Some(None): no finger.
    pub fn point(&self, now_us: i64) -> Option<Option<(u16, u16)>> {
        let t = now_us - self.start_us;
        if t < 0 || self.done(now_us) {
            return None;
        }
        let in_drag = t % PERIOD_US;
        if in_drag >= HOLD_US + STEPS * STEP_US {
            return Some(None);
        }
        let moved = if in_drag < HOLD_US {
            0
        } else {
            ((in_drag - HOLD_US) / STEP_US + 1) * STEP_PX
        };
        Some(Some((DOWN.0, (i64::from(DOWN.1) - moved) as u16)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_finger_rests_then_moves_up_then_lifts_and_comes_back() {
        let s = DragScript::new(1_000_000);
        assert_eq!(s.point(999_999), None, "before the start: the real touch");
        assert_eq!(s.point(1_000_000), Some(Some(DOWN)));
        assert_eq!(s.point(1_099_999), Some(Some(DOWN)), "resting");
        assert_eq!(s.point(1_100_000), Some(Some((500, 552))), "the first move");
        assert_eq!(s.point(1_116_000), Some(Some((500, 544))));
        let last = 1_000_000 + HOLD_US + STEPS * STEP_US - 1;
        assert_eq!(s.point(last), Some(Some((500, 80))));
        assert_eq!(s.point(last + 1), Some(None), "lifted");
        assert_eq!(s.point(s.down_us(1)), Some(Some(DOWN)), "the second drag");
    }

    #[test]
    fn each_drag_meets_a_read_timer_at_another_point_of_its_cycle() {
        for read_ms in [10, 16, 33] {
            let phase = |n: i64| (n * PERIOD_US / 1000) % read_ms;
            for a in 0..DRAGS {
                for b in 0..a {
                    assert_ne!(phase(a), phase(b), "read period {read_ms} ms");
                }
            }
        }
    }

    #[test]
    fn the_script_ends_after_its_last_drag() {
        let s = DragScript::new(0);
        assert!(!s.done(s.down_us(DRAGS) - 1));
        assert_eq!(s.point(s.down_us(DRAGS) - 1), Some(None));
        assert!(s.done(s.down_us(DRAGS)));
        assert_eq!(s.point(s.down_us(DRAGS)), None, "the real touch again");
    }
}
