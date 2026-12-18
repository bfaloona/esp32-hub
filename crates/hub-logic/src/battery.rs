//! The battery level: millivolts to percent, and when a reading means no battery at all.

/// Millivolts of one LiPo cell at 100%, 90%, ... 0%: Meshtastic's default open-circuit curve
/// (`OCV_ARRAY` in its `src/power.h`).
const CURVE_MV: [u16; 11] = [
    4190, 4050, 3990, 3890, 3800, 3720, 3630, 3530, 3420, 3300, 3100,
];

/// A mean outside this range is no cell: a floating pin or no divider.
const LOWEST_CELL_MV: u16 = 2500;
const HIGHEST_CELL_MV: u16 = 4400;

/// A cell reads steady; a floating pin jumps (it moved between about 1.0 V and 2.8 V on the M2).
const MAX_SPREAD_MV: u16 = 200;

/// Percent of a battery from its millivolts, in straight lines between the curve's points.
pub fn percent(mv: u16) -> u8 {
    if mv >= CURVE_MV[0] {
        return 100;
    }
    for (step, pair) in CURVE_MV.windows(2).enumerate() {
        let (upper, lower) = (u32::from(pair[0]), u32::from(pair[1]));
        let mv = u32::from(mv);
        if mv >= lower {
            let top = 100 - 10 * step as u32;
            return (top - 10 * (upper - mv) / (upper - lower)) as u8;
        }
    }
    0
}

/// The battery level from one reading's samples, or `None` when they show no battery.
pub fn level(samples_mv: &[u16]) -> Option<u8> {
    let min = *samples_mv.iter().min()?;
    let max = *samples_mv.iter().max()?;
    let mean = samples_mv.iter().map(|&mv| u32::from(mv)).sum::<u32>() / samples_mv.len() as u32;
    let mean = mean as u16;
    let in_range = (LOWEST_CELL_MV..=HIGHEST_CELL_MV).contains(&mean);
    (in_range && max - min <= MAX_SPREAD_MV).then(|| percent(mean))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_at_full_is_100() {
        assert_eq!(percent(4190), 100);
    }

    #[test]
    fn percent_above_full_is_100() {
        assert_eq!(percent(4300), 100);
    }

    #[test]
    fn percent_at_empty_is_0() {
        assert_eq!(percent(3100), 0);
    }

    #[test]
    fn percent_at_zero_is_0() {
        assert_eq!(percent(0), 0);
    }

    #[test]
    fn percent_between_points_is_linear() {
        assert!((80..=81).contains(&percent(3995)), "{}", percent(3995));
        assert_eq!(percent(3800), 60);
        assert_eq!(percent(3845), 65);
    }

    #[test]
    fn level_of_steady_samples_is_their_percent() {
        assert_eq!(level(&[3800; 8]), Some(60));
    }

    #[test]
    fn level_allows_a_small_spread() {
        assert_eq!(level(&[3700, 3900, 3800, 3800]), Some(60));
    }

    #[test]
    fn level_is_none_with_no_samples() {
        assert_eq!(level(&[]), None);
    }

    #[test]
    fn level_is_none_below_range() {
        assert_eq!(level(&[1000; 8]), None);
    }

    #[test]
    fn level_is_none_above_range() {
        assert_eq!(level(&[4500; 8]), None);
    }

    #[test]
    fn level_is_none_when_samples_spread() {
        assert_eq!(
            level(&[3000, 3800, 3600, 3800, 3800, 3800, 3800, 3800]),
            None
        );
    }
}
