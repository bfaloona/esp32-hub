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
    let mv = u32::from(mv);
    for (step, pair) in CURVE_MV.windows(2).enumerate() {
        let (upper, lower) = (u32::from(pair[0]), u32::from(pair[1]));
        if mv >= lower {
            let top = 100 - 10 * step as u32;
            return (top - 10 * (upper - mv) / (upper - lower)) as u8;
        }
    }
    0
}

/// One battery reading: the figures of its samples, and the level they show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reading {
    pub mean_mv: u16,
    pub min_mv: u16,
    pub max_mv: u16,
    /// `None` when the samples show no battery: no samples, out of range, or too jumpy.
    pub percent: Option<u8>,
}

impl Reading {
    pub fn from_samples(samples_mv: &[u16]) -> Reading {
        let (Some(&min_mv), Some(&max_mv)) = (samples_mv.iter().min(), samples_mv.iter().max())
        else {
            return Reading::default();
        };
        let sum: u32 = samples_mv.iter().map(|&mv| u32::from(mv)).sum();
        let mean_mv = (sum / samples_mv.len() as u32) as u16;
        let a_cell = (LOWEST_CELL_MV..=HIGHEST_CELL_MV).contains(&mean_mv)
            && max_mv - min_mv <= MAX_SPREAD_MV;
        Reading {
            mean_mv,
            min_mv,
            max_mv,
            percent: a_cell.then(|| percent(mean_mv)),
        }
    }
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
    fn reading_of_steady_samples_is_their_percent() {
        assert_eq!(Reading::from_samples(&[3800; 8]).percent, Some(60));
    }

    #[test]
    fn reading_allows_a_small_spread() {
        assert_eq!(
            Reading::from_samples(&[3700, 3900, 3800, 3800]).percent,
            Some(60)
        );
    }

    #[test]
    fn reading_is_none_with_no_samples() {
        assert_eq!(Reading::from_samples(&[]).percent, None);
    }

    #[test]
    fn reading_is_none_below_range() {
        assert_eq!(Reading::from_samples(&[1000; 8]).percent, None);
    }

    #[test]
    fn reading_is_none_above_range() {
        assert_eq!(Reading::from_samples(&[4500; 8]).percent, None);
    }

    #[test]
    fn reading_keeps_the_mean_and_spread() {
        let reading = Reading::from_samples(&[3700, 3900, 3800, 3800]);
        assert_eq!(
            (
                reading.mean_mv,
                reading.min_mv,
                reading.max_mv,
                reading.percent
            ),
            (3800, 3700, 3900, Some(60))
        );
    }

    #[test]
    fn reading_of_no_samples_is_zero_and_no_battery() {
        assert_eq!(Reading::from_samples(&[]), Reading::default());
    }

    #[test]
    fn reading_is_none_when_samples_spread() {
        assert_eq!(
            Reading::from_samples(&[3000, 3800, 3600, 3800, 3800, 3800, 3800, 3800]).percent,
            None
        );
    }
}
