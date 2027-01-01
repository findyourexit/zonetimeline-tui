//! Pure rendering logic for the heat-ribbon timeline.
//!
//! No ratatui drawing here — only classification and layout math, so it can be
//! exhaustively unit-tested.

use jiff::civil::Time;

use crate::core::model::MinuteClass;
use crate::core::windows::Availability;

/// Aggregate per-column zone counts into the model's `MinuteClass` tiers.
/// Thin wrapper over [`crate::core::model::classify_reach`] — the single source
/// of truth — so the ribbon and the minute bitmap never disagree.
pub fn overlap_class(in_count: usize, reach_count: usize, total: usize) -> MinuteClass {
    crate::core::model::classify_reach(in_count, reach_count, total)
}

/// Sub-samples taken per column-width when averaging state coverage. Higher
/// values give a smoother colour ramp across a transition.
pub const SUBCELLS: usize = 8;

/// Per-column state coverage, sampled over a window that overlaps `radius`
/// columns into each neighbour so a work-window boundary renders as a
/// multi-cell colour gradient rather than a hard step.
///
/// Returns per-column counts indexed by [`Availability::index`] (Core=0,
/// Shoulder=1, Off=2); every column's counts sum to the same total. Columns far
/// from any boundary sample a single state and stay pure; only columns within
/// `radius` of a boundary pick up a blend, so solid bands stay crisp. `state_at`
/// maps a minute offset from the start of the range to a [`Availability`] and may
/// be queried just outside `0..total_minutes`.
pub fn column_coverage<F>(
    width: usize,
    total_minutes: i64,
    radius: f64,
    mut state_at: F,
) -> Vec<[u16; 3]>
where
    F: FnMut(i64) -> Availability,
{
    if width == 0 || total_minutes <= 0 {
        return Vec::new();
    }
    let m_per_col = total_minutes as f64 / width as f64;
    // Half the sampling window, in minutes: the column itself plus `radius`
    // columns of overlap on each side.
    let half = (radius + 0.5) * m_per_col;
    let step = m_per_col / SUBCELLS as f64;
    let n = ((2.0 * half / step).round() as i64).max(1);
    (0..width)
        .map(|c| {
            let center = (c as f64 + 0.5) * m_per_col;
            let mut counts = [0u16; 3];
            for s in 0..n {
                let frac = if n == 1 {
                    0.5
                } else {
                    s as f64 / (n - 1) as f64
                };
                let minute = center - half + frac * (2.0 * half);
                counts[state_at(minute.round() as i64).index()] += 1;
            }
            counts
        })
        .collect()
}

/// Axis ticks: `(minute offset, local time)` for every offset in `0..total_minutes`
/// at which the local time is a multiple of `every` minutes past midnight.
///
/// `local_at` maps a minute offset to a local time. Asking it for every tick that
/// could be, rather than counting from the start, keeps labels right across a clock
/// change.
pub fn ticks(total_minutes: i64, every: u16, local_at: impl Fn(i64) -> Time) -> Vec<(i64, Time)> {
    let minute = |time: Time| i64::from(time.hour()) * 60 + i64::from(time.minute());
    // Clocks change by a multiple of this, and every tick falls on one.
    let grain = i64::from(every.clamp(1, 15));
    let first = (grain - minute(local_at(0)) % grain) % grain;
    (first..total_minutes)
        .step_by(grain as usize)
        .map(|offset| (offset, local_at(offset)))
        .filter(|(_, time)| minute(*time) % i64::from(every.max(1)) == 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_all_core_is_ideal() {
        assert_eq!(overlap_class(6, 6, 6), MinuteClass::Ideal);
    }

    #[test]
    fn overlap_all_reachable_is_feasible() {
        assert_eq!(overlap_class(4, 6, 6), MinuteClass::Feasible);
    }

    #[test]
    fn overlap_some_reachable_is_partial() {
        assert_eq!(overlap_class(1, 3, 6), MinuteClass::Partial(3));
    }

    #[test]
    fn overlap_none_reachable_is_none() {
        assert_eq!(overlap_class(0, 0, 6), MinuteClass::None);
    }

    #[test]
    fn column_coverage_pure_when_uniform() {
        let cov = column_coverage(100, 1440, 1.0, |_| Availability::Core);
        assert_eq!(cov.len(), 100);
        // Core=0; every column is entirely core, nothing in shoulder/off.
        assert!(cov.iter().all(|c| c[0] > 0 && c[1] == 0 && c[2] == 0));
    }

    #[test]
    fn column_coverage_is_pure_far_from_boundaries() {
        // Off for the first half, Core for the second.
        let cov = column_coverage(100, 6000, 1.0, |m| {
            if m < 3000 {
                Availability::Off
            } else {
                Availability::Core
            }
        });
        // The far-left column is entirely Off, the far-right entirely Core.
        assert!(cov[0][0] == 0 && cov[0][1] == 0 && cov[0][2] > 0);
        let last = cov.len() - 1;
        assert!(cov[last][0] > 0 && cov[last][1] == 0 && cov[last][2] == 0);
    }

    #[test]
    fn column_coverage_blends_monotonically_across_a_boundary() {
        // Off → Core at the midpoint ramps smoothly: core coverage never drops
        // left→right, and at least one column is a genuine two-state blend.
        let cov = column_coverage(60, 6000, 1.0, |m| {
            if m < 3000 {
                Availability::Off
            } else {
                Availability::Core
            }
        });
        let core: Vec<u16> = cov.iter().map(|c| c[0]).collect();
        assert!(
            core.windows(2).all(|w| w[0] <= w[1]),
            "core coverage must be non-decreasing across the boundary"
        );
        assert!(
            cov.iter().any(|c| c[0] > 0 && c[2] > 0),
            "expected a blended transition column"
        );
    }

    #[test]
    fn column_coverage_empty_for_zero_width() {
        assert!(column_coverage(0, 120, 1.0, |_| Availability::Core).is_empty());
    }

    /// Local clock for a range starting at `start` minutes past midnight.
    fn clock(start: i64) -> impl Fn(i64) -> Time {
        move |offset| at((start + offset).rem_euclid(1440))
    }

    fn at(minute: i64) -> Time {
        Time::constant((minute / 60) as i8, (minute % 60) as i8, 0, 0)
    }

    #[test]
    fn ticks_fall_on_whole_hours() {
        let hours = |ticks: Vec<(i64, Time)>| -> Vec<(i64, i8)> {
            assert!(ticks.iter().all(|(_, time)| time.minute() == 0));
            ticks.iter().map(|(at, time)| (*at, time.hour())).collect()
        };
        assert_eq!(
            hours(ticks(360, 120, clock(0))),
            [(0, 0), (120, 2), (240, 4)]
        );
        // Starting mid-hour, and past midnight.
        assert_eq!(hours(ticks(120, 60, clock(30))), [(30, 1), (90, 2)]);
        assert_eq!(
            hours(ticks(120, 60, clock(23 * 60 + 30))),
            [(30, 0), (90, 1)]
        );
        // 01:00 is followed by 03:00.
        let spring = |offset: i64| clock(0)(if offset < 120 { offset } else { offset + 60 });
        assert_eq!(
            hours(ticks(300, 60, spring)),
            [(0, 0), (60, 1), (120, 3), (180, 4), (240, 5)]
        );
    }

    #[test]
    fn ticks_can_be_closer_than_an_hour_and_start_anywhere() {
        assert_eq!(
            ticks(30, 10, clock(9 * 60 + 53)),
            [(7, at(600)), (17, at(610)), (27, at(620))]
        );
        assert_eq!(ticks(31, 30, clock(1)), [(29, at(30))]);
    }
}
