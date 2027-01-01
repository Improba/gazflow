//! Step ceilings on physical time intervals. The original boundary schedule
//! remains the only source of interpolated conditions.
use crate::options::StepControl;

/// Bound steps starting in the first `span_s` seconds after startup or
/// a boundary jump. The last step may end after the interval. This avoids
/// imposing an extra, possibly unreachable calendar stop.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostJump {
    pub span_s: f64,
    pub max_seconds: f64,
}

impl PostJump {
    /// Check the duration and ceiling against the declared study bounds.
    pub fn validate(self, controls: StepControl) -> Result<(), &'static str> {
        if !self.span_s.is_finite()
            || self.span_s <= 0.0
            || !(controls.min_seconds..=controls.max_seconds).contains(&self.max_seconds)
        {
            return Err("invalid duration or step ceiling after boundary jumps");
        }
        Ok(())
    }
}

/// Local step ceiling, in seconds, on [start_s, end_s).
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepWindow {
    pub start_s: f64,
    pub end_s: f64,
    pub max_seconds: f64,
}

/// Limit step sizes at startup and after known command changes. Events can
/// be unsorted or shared by multiple devices. The schedule itself still
/// imposes its stops even when the corresponding windows overlap.
pub fn maneuver_windows(
    duration_s: f64,
    events: &[f64],
    span_s: f64,
    max_seconds: f64,
) -> Result<Vec<StepWindow>, String> {
    if [duration_s, span_s, max_seconds]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.0)
        || events.iter().any(|t| !(0.0..=duration_s).contains(t))
    {
        return Err("invalid maneuver window or event outside the simulation".into());
    }
    let mut starts = events.to_vec();
    starts.sort_unstable_by(f64::total_cmp);
    let mut windows = vec![StepWindow {
        start_s: 0.0,
        end_s: span_s.min(duration_s),
        max_seconds,
    }];
    for start_s in starts {
        if start_s == duration_s {
            continue;
        }
        let end_s = (start_s + span_s).min(duration_s);
        if end_s <= start_s {
            return Err("maneuver window below clock resolution".into());
        }
        if let Some(last) = windows.last_mut().filter(|w| start_s <= w.end_s) {
            last.end_s = last.end_s.max(end_s);
        } else {
            windows.push(StepWindow {
            start_s,
            end_s,
            max_seconds,
        });
        }
    }
    Ok(windows)
}

/// Mark intervals ending at observations where two preliminary runs disagree.
/// Input pairs are (common observation time, maximum absolute pressure gap).
/// The caller must compare the same nodes, initial state and commands. The
/// gap is a refinement indicator, not an estimate of the exact solution.
/// The output is intended for a fresh run, followed by an independent check.
pub fn pressure_refinement(
    observations: &[(f64, f64)],
    threshold_pa: f64,
    max_seconds: f64,
) -> Result<Vec<StepWindow>, &'static str> {
    if observations.is_empty()
        || !threshold_pa.is_finite()
        || threshold_pa <= 0.0
        || !max_seconds.is_finite()
        || max_seconds <= 0.0
    {
        return Err("invalid pressure refinement controls");
    }
    let mut windows: Vec<StepWindow> = Vec::new();
    let mut start = 0.0;
    for &(end, gap) in observations {
        if !end.is_finite() || end <= start || !gap.is_finite() || gap < 0.0 {
            return Err("invalid refinement time or pressure difference");
        }
        if gap > threshold_pa {
            mark_interval(&mut windows, start, end, max_seconds);
        }
        start = end;
    }
    Ok(windows)
}

pub(super) fn mark_interval(
    windows: &mut Vec<StepWindow>,
    start_s: f64,
    end_s: f64,
    max_seconds: f64,
) {
    if let Some(last) = windows
        .last_mut()
        .filter(|w| w.end_s == start_s && w.max_seconds == max_seconds)
    {
        last.end_s = end_s;
    } else {
        windows.push(StepWindow {
            start_s,
            end_s,
            max_seconds,
        });
    }
}

/// Check ordering, disjointness and bounds on the study time axis.
pub fn validate(
    windows: &[StepWindow],
    duration: f64,
    controls: StepControl,
) -> Result<(), &'static str> {
    let mut previous = 0.0;
    for w in windows {
        if !(w.start_s >= previous
            && w.end_s > w.start_s
            && w.end_s <= duration
            && w.max_seconds >= controls.min_seconds
            && w.max_seconds <= controls.max_seconds)
        {
            return Err(
                "local steps require ordered disjoint windows within the horizon and study step bounds",
            );
        }
        previous = w.end_s;
    }
    Ok(())
}

pub(super) fn limit(windows: &[StepWindow], time: f64, stop: f64, ceiling: f64) -> (f64, f64) {
    match windows.get(windows.partition_point(|w| w.end_s <= time)) {
        Some(w) if time < w.start_s => (stop.min(w.start_s), ceiling),
        Some(w) => (stop.min(w.end_s), w.max_seconds),
        None => (stop, ceiling),
    }
}

/// Before a tighter window, start reducing the step while the remaining
/// distance still permits a geometric descent at the maximum allowed ratio.
pub(super) fn approach(windows: &[StepWindow], time: f64, mut cap: f64, ratio: f64) -> f64 {
    let first = windows.partition_point(|w| w.start_s <= time);
    for window in &windows[first..] {
        let descent = (window.start_s - time) * (1.0 - ratio.recip());
        if descent >= cap {
            break;
        }
        cap = cap.min(descent.max(ratio * window.max_seconds));
    }
    cap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maneuver_windows_merge_clip_and_reject_invalid_events() {
        let w = maneuver_windows(100., &[90., 10., 20., 10., 100.], 20., 2.).unwrap();
        assert_eq!(w.len(), 2);
        assert_eq!(limit(&w, 0., 100., 10.), (40., 2.));
        assert_eq!(limit(&w, 40., 100., 10.), (90., 10.));
        assert_eq!(limit(&w, 90., 100., 10.), (100., 2.));
        for bad in [f64::NAN, -1., 101.] {
            assert!(maneuver_windows(100., &[bad], 1., 0.5).is_err());
        }
        assert!(maneuver_windows(100., &[], 0., 0.5).is_err());
        assert!(maneuver_windows(100., &[], 1., f64::INFINITY).is_err());
    }
    #[test]
    fn approach_allows_the_first_fine_step() {
        let windows = pressure_refinement(&[(4., 0.), (8., 2.)], 1., 0.5).unwrap();
        assert_eq!(approach(&windows, 0., 4., 2.), 2.);
        assert_eq!(approach(&windows, 2., 4., 2.), 1.);
        assert_eq!(approach(&windows, 3., 4., 2.), 1.);
        assert_eq!(approach(&windows, 0., 4., 1.), 0.5);
    }

    #[test]
    fn only_adjacent_marked_intervals_merge() {
        let w = pressure_refinement(
            &[(5., 5.), (9., 7.), (12., 9.), (15., 0.), (20., 6.)],
            5.,
            1.,
        )
        .unwrap();
        assert_eq!(
            w,
            [
                StepWindow {
                    start_s: 5.,
                    end_s: 12.,
                    max_seconds: 1.
                },
                StepWindow {
                    start_s: 15.,
                    end_s: 20.,
                    max_seconds: 1.
                }
            ]
        );
        assert_eq!(limit(&w, 0., 10., 4.), (5., 4.));
        assert_eq!(limit(&w, 5., 10., 4.), (10., 1.));
        assert_eq!(limit(&w, 10., 15., 4.), (12., 1.));
        assert_eq!(limit(&w, 12., 20., 4.), (15., 4.));
        assert_eq!(limit(&w, 20., 30., 4.), (30., 4.));
        assert!(validate(&w, 19., StepControl::default()).is_err());
        assert!(validate(&[w[0], w[0]], 20., StepControl::default()).is_err());
        for bad in [
            vec![],
            vec![(3., f64::NAN)],
            vec![(2., 1.), (1., 1.)],
            vec![(1., -1.)],
        ] {
            assert!(pressure_refinement(&bad, 5., 1.).is_err());
        }
    }
}
