//! Between-sample diagnostics for two independently solved, continuous histories.
//! These compare numerical outputs. They neither reconstruct the physical solution
//! nor change step control, the accepted trajectory or any refinement verdict.

use super::{BoundarySchedule, TransientState, adaptation::Replay};
use serde::Serialize;

/// A signed difference in the units of the probe, at its first absolute maximum.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Peak {
    pub time_s: f64,
    pub difference: f64,
}

impl Peak {
    fn record(&mut self, time_s: f64, difference: f64) -> Result<(), Problem> {
        if !difference.is_finite() {
            return Err(Problem::InvalidValue { time_s });
        }
        if difference.abs() > self.difference.abs() {
            *self = Self { time_s, difference };
        }
        Ok(())
    }
}

/// Each maximum covers one scalar probe over the entire history.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct SamplingGaps {
    /// Fine minus pilot at shared dates, including departure.
    pub shared: Peak,
    /// Fine minus the linear interpolation of pilot values at fine-only dates.
    pub interior: Peak,
    /// Signed distance outside the range of the two surrounding **fine**
    /// values at shared dates. Independent of pilot values and interpolation.
    pub excursion: Peak,
}

/// Why the comparison could not be made.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum Problem {
    #[error("missing samples or incompatible histories")]
    Incompatible,
    #[error("interpolation across events, command jumps or mode changes is unsupported")]
    Discontinuous,
    #[error("pilot interval [{start_s}, {end_s}] is not strictly subdivided")]
    NotNested { start_s: f64, end_s: f64 },
    #[error("missing or nonfinite observation or difference at {time_s} s")]
    InvalidValue { time_s: f64 },
}

/// Borrowed histories with an interior observation in every pilot interval.
pub struct NestedReplays<'a> {
    pilot: &'a Replay,
    fine: &'a Replay,
}

impl<'a> NestedReplays<'a> {
    /// Use two fresh full replays with the same network, physics, departure
    /// procedure and continuous commands. The caller must ensure this provenance.
    /// Input fingerprints include the mesh and cannot establish that only
    /// resolution differs. Refuse even a declared conditional event.
    pub fn new(
        schedule: &BoundarySchedule,
        pilot: &'a Replay,
        fine: &'a Replay,
    ) -> Result<Self, Problem> {
        let stamp = &pilot.series.model_stamp;
        let mut solver = *stamp.solver_options();
        let other = &fine.series.model_stamp;
        solver.step_control.max_seconds = other.solver_options().step_control.max_seconds;
        if solver != *other.solver_options()
            || stamp.model_options() != other.model_options()
            || stamp.eos_evaluation() != other.eos_evaluation()
            || !pilot.cells.keys().eq(fine.cells.keys())
            || pilot.thermal_departure != fine.thermal_departure
        {
            return Err(Problem::Incompatible);
        }
        if !schedule.conditional_events().is_empty() || schedule.jumps_at(0.) {
            return Err(Problem::Discontinuous);
        }
        let same_mode = |s: &TransientState| {
            s.modes == pilot.initial.modes
                && s.logic_stopped_stations == pilot.initial.logic_stopped_stations
        };
        for run in [pilot, fine] {
            let series = &run.series;
            if series.samples.is_empty() || series.samples.len() != series.accepted_steps {
                return Err(Problem::Incompatible);
            }
            if !same_mode(&run.initial)
                || !series.events.is_empty()
                || series.conditional_monitoring.is_some()
                || !series.station_switch_intervals.is_empty()
                || series
                    .samples
                    .iter()
                    .any(|s| s.values.active_mode_changed || !same_mode(&s.values.state))
            {
                return Err(Problem::Discontinuous);
            }
        }
        let mut start_s = 0.;
        let mut remaining = fine.series.samples.iter();
        for end in &pilot.series.samples {
            let end_s = end.time_s;
            let error = Problem::NotNested { start_s, end_s };
            if !end_s.is_finite() || end_s <= start_s || end.integrator != solver.integrator {
                return Err(error);
            }
            if schedule.next_break(start_s).is_some_and(|t| t < end_s) || schedule.jumps_at(end_s) {
                return Err(Problem::Discontinuous);
            }
            let mut last = start_s;
            loop {
                let s = remaining.next().ok_or(error)?;
                if !(last < s.time_s && s.time_s <= end_s && s.integrator == end.integrator) {
                    return Err(error);
                }
                if s.time_s == end_s {
                    if last == start_s {
                        return Err(error);
                    }
                    break;
                }
                last = s.time_s;
            }
            start_s = end_s;
        }
        if remaining.next().is_some() {
            return Err(Problem::Incompatible);
        }
        Ok(Self { pilot, fine })
    }

    /// Scan one continuous observable with constant extra storage. Return
    /// `None` from the projection for a missing sensor. Use matching physical
    /// locations, e.g. the last point of a pipe on both meshes.
    pub fn probe(
        &self,
        value: impl Fn(&TransientState) -> Option<f64>,
    ) -> Result<SamplingGaps, Problem> {
        let read = |s: &TransientState, time_s| {
            value(s)
                .filter(|v| v.is_finite())
                .ok_or(Problem::InvalidValue { time_s })
        };
        let mut a = read(&self.pilot.initial, 0.)?;
        let mut x = read(&self.fine.initial, 0.)?;
        let mut fine = self.fine.series.samples.as_slice();
        let mut shared = Peak {
            time_s: 0.,
            difference: 0.,
        };
        shared.record(0., x - a)?;
        let mut interior = Peak {
            time_s: fine[0].time_s,
            difference: 0.,
        };
        let mut excursion = interior;
        let mut start = 0.;
        for end in &self.pilot.series.samples {
            let stop = end.time_s;
            let n = fine.iter().take_while(|s| s.time_s < stop).count();
            let b = read(&end.values.state, stop)?;
            let y = read(&fine[n].values.state, stop)?;
            shared.record(stop, y - b)?;
            for s in &fine[..n] {
                let t = s.time_s;
                let v = read(&s.values.state, t)?;
                let f = (t - start) / (stop - start);
                interior.record(t, v - (a + f * (b - a)))?;
                excursion.record(t, v - v.clamp(x.min(y), x.max(y)))?;
            }
            (a, x, start) = (b, y, stop);
            fine = &fine[n + 1..];
        }
        Ok(SamplingGaps {
            shared,
            interior,
            excursion,
        })
    }
}
