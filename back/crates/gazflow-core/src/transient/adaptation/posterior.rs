//! A posteriori comparison on a prescribed cross of five fresh solves.
//! The finer runs are reserved controls. No gap estimates the continuum error.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

mod history;

use super::{Observation, RefinementStudy, Replay, Stop, ThermalGrowth, invalid};
use crate::{
    network::Element,
    transient::{EventMonitoringStatus, StepWindow, mesh::PipeMesh, windows::mark_interval},
};
use history::{Attempt, Frame, Readings, modes};

/// Absolute comparison thresholds and hard per-run budgets. There are at most five runs.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct PosteriorPolicy {
    pub pressure_pa: f64,
    pub flow_kg_s: f64,
    pub linepack_kg: f64,
    pub max_cells: usize,
    pub max_steps_per_run: usize,
}

/// Numerical agreement at the sampled instants only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    WithinTolerance,
    AboveTolerance,
    Unresolved,
}

/// Differences between consecutive levels, over the same observations in both pairs.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Gaps {
    pub pilot_max: f64,
    pub control_max: f64,
    /// Number of observations with opposite nonzero signed increments.
    pub reversals: usize,
    /// Number of observations with a nonzero second gap at least as large as the first.
    pub non_contracting: usize,
}

impl Gaps {
    fn observe(&mut self, values: [f64; 3]) -> Result<f64, Problem> {
        let first = values[1] - values[0];
        let last = values[2] - values[1];
        if !first.is_finite() || !last.is_finite() {
            return Err(Problem::NonFinite);
        }
        self.pilot_max = self.pilot_max.max(first.abs());
        self.control_max = self.control_max.max(last.abs());
        if last != 0. {
            self.reversals +=
                usize::from(first != 0. && first.is_sign_positive() != last.is_sign_positive());
            self.non_contracting += usize::from(last.abs() >= first.abs());
        }
        Ok(first.abs())
    }
}

/// Why a nested comparison cannot support a numerical verdict.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    MissingPilot,
    MissingControl,
    NoSpatialChange,
    IncompleteHistory,
    IncomparableSteps { start_s: f64, end_s: f64 },
    DifferentModes { time_s: f64 },
    DifferentActions,
    UnresolvedEvent,
    MissingObservation { time_s: f64 },
    NonFinite,
}

/// Sampled indicators. The two sets of maxima have identical support.
/// Marks use the pilot pair alone and confer no approval on any subsequent grid.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Indicators {
    /// Number of pilot endpoints, excluding the stationary state (also compared).
    pub common_steps: usize,
    pub pressure_pa: Gaps,
    pub flow_kg_s: Gaps,
    pub linepack_kg: Gaps,
    /// Inertial pipes adjacent to a marked pressure or carrying a marked flow.
    pub marked_pipes: BTreeSet<String>,
    /// Pilot intervals marked for a smaller step on a subsequent replay.
    pub marked_windows: Vec<StepWindow>,
}

/// Both attempted solves, with the original solver refusal when applicable.
#[derive(Debug, Serialize)]
pub struct AxisReport {
    pub pilot: Result<Replay, Stop>,
    pub control: Result<Replay, Stop>,
    pub indicators: Result<Indicators, Problem>,
    pub status: Status,
}

/// The same middle trajectory is tested in both directions.
#[derive(Debug, Serialize)]
pub struct PosteriorReport {
    pub policy: PosteriorPolicy,
    pub candidate: Replay,
    pub space: AxisReport,
    pub time: AxisReport,
    pub status: Status,
}

impl RefinementStudy<'_> {
    /// Starting from the declared pipe grid and time ceilings, double inertial
    /// cells and halve ceilings to form the candidate. Independently change
    /// one axis at a time around it. Each run starts from its own steady solve.
    /// A failed middle solve returns its stop. Other failures remain in the report.
    pub fn posterior(&self, policy: PosteriorPolicy) -> Result<PosteriorReport, Stop> {
        self.compare_levels(policy, false)
    }

    /// Compare all accepted steps, keeping only the final sample in each
    /// returned replay. All other fields and decision rules match [Self::posterior].
    /// The scalar budget covers time, inventory, node pressures, element
    /// inlets and pipe outlets at every possible accepted step of one run.
    /// This excludes mode records, solver storage and the returned report.
    /// Reject an insufficient budget before starting any solve.
    pub fn posterior_compact(
        &self,
        policy: PosteriorPolicy,
        max_values_per_run: usize,
    ) -> Result<PosteriorReport, Stop> {
        let pipes = self
            .network
            .elements
            .iter()
            .filter(|e| matches!(e, Element::Pipe { .. }))
            .count();
        let width = 2 + self.network.nodes.len() + self.network.elements.len() + pipes;
        if policy.max_steps_per_run > max_values_per_run / width {
            return Err(invalid(format!(
                "compact history requires {width} values per step for up to {} steps per run, budget {max_values_per_run}",
                policy.max_steps_per_run
            )));
        }
        self.compare_levels(policy, true)
    }

    fn compare_levels(
        &self,
        policy: PosteriorPolicy,
        compact: bool,
    ) -> Result<PosteriorReport, Stop> {
        if [
            policy.pressure_pa,
            policy.flow_kg_s,
            policy.linepack_kg,
            self.duration_s,
        ]
        .iter()
        .any(|x| !x.is_finite() || *x <= 0.)
            || policy.max_cells == 0
            || policy.max_steps_per_run == 0
        {
            return Err(invalid(
                "positive finite thresholds, duration and nonzero budgets required",
            ));
        }
        let dates = self.checked_dates()?;
        let solve = |factor: usize, divisor: f64| {
            let mut cells = BTreeMap::new();
            let mut budget = policy.max_cells;
            for element in &self.network.elements {
                let Element::Pipe { link, length_m, .. } = element else {
                    continue;
                };
                let length = length_m.metres();
                let n = PipeMesh::for_pipe(length, 0., &self.config.hydraulic, &link.id)
                    .map_err(invalid)?
                    .cell_count();
                let algebraic = n == 1
                    && self
                        .config
                        .quasi_steady_below_m
                        .is_some_and(|l| length <= l);
                let count = if algebraic {
                    n
                } else {
                    n.checked_mul(factor).ok_or(Stop::CellBudget)?
                };
                budget = budget.checked_sub(count).ok_or(Stop::CellBudget)?;
                cells.insert(link.id.clone(), count);
            }
            let mut solver = self.solver;
            solver.step_control.max_seconds /= divisor;
            // Keep every physical breakpoint and startup interval. Simply
            // reducing the global ceiling can leave an entire window unchanged.
            let mut config = self.config.clone();
            for w in &mut config.step_windows {
                w.max_seconds /= divisor;
            }
            if let Some(jump) = &mut config.post_jump {
                jump.max_seconds /= divisor;
            }
            if let Some(first) = &mut config.initial_step_s {
                *first /= divisor;
            }
            let level = RefinementStudy {
                config: &config,
                solver,
                ..*self
            };
            if solver.step_control.max_seconds >= solver.step_control.min_seconds {
                level.checked_dates()?;
            }
            let mut frames = Vec::new();
            let mut record = |_: &crate::transient::TransientState,
                              sample: &crate::transient::TimedSample| {
                Frame::record(self.network, sample, &mut frames);
            };
            let observation = compact.then_some(Observation {
                growth: ThermalGrowth::Standard,
                last_only: true,
                visit: &mut record,
            });
            let replay = level.replay(
                &cells,
                solver,
                &dates,
                policy.max_steps_per_run,
                None,
                observation,
            )?;
            Ok(Attempt {
                replay,
                frames: compact.then_some(frames),
            })
        };
        let candidate = solve(2, 2.)?;
        let space_pilot = solve(1, 2.);
        let time_pilot = solve(2, 1.);
        let check = |pilot: Result<Attempt, Stop>, control: Result<Attempt, Stop>, temporal| {
            let indicators = match (&pilot, &control) {
                (Err(_), _) => Err(Problem::MissingPilot),
                (_, Err(_)) => Err(Problem::MissingControl),
                (Ok(a), Ok(b)) => self.assess([a, &candidate, b], temporal, policy),
            };
            let status = indicators
                .as_ref()
                .map_or(Status::Unresolved, |i| i.status(policy));
            AxisReport {
                pilot: pilot.map(|a| a.replay),
                control: control.map(|a| a.replay),
                indicators,
                status,
            }
        };
        let space = check(space_pilot, solve(4, 2.), false);
        let time = check(time_pilot, solve(2, 4.), true);
        let status = match (space.status, time.status) {
            (Status::Unresolved, _) | (_, Status::Unresolved) => Status::Unresolved,
            (Status::AboveTolerance, _) | (_, Status::AboveTolerance) => Status::AboveTolerance,
            _ => Status::WithinTolerance,
        };
        Ok(PosteriorReport {
            policy,
            candidate: candidate.replay,
            space,
            time,
            status,
        })
    }

    fn assess(
        &self,
        runs: [&Attempt; 3],
        temporal: bool,
        policy: PosteriorPolicy,
    ) -> Result<Indicators, Problem> {
        let [pilot, candidate, control] = runs;
        if !temporal
            && (pilot.replay.cells == candidate.replay.cells
                || candidate.replay.cells == control.replay.cells)
        {
            return Err(Problem::NoSpatialChange);
        }
        for r in runs {
            let series = &r.replay.series;
            if r.samples().len() != series.accepted_steps
                || r.samples().next_back().map(|s| s.time_s) != Some(self.duration_s)
            {
                return Err(Problem::IncompleteHistory);
            }
            if series.conditional_monitoring.as_ref().map_or_else(
                || !self.schedule.conditional_events().is_empty(),
                |m| {
                    m.status == EventMonitoringStatus::Unresolved
                        || !m.unresolved_intervals.is_empty()
                },
            ) || series.events.iter().any(|e| !e.tolerance_met)
            {
                return Err(Problem::UnresolvedEvent);
            }
        }
        for [a, b] in [[pilot, candidate], [candidate, control]] {
            fn actions(r: &Replay) -> impl Iterator<Item = (&str, f64, f64)> {
                r.series
                    .events
                    .iter()
                    .map(|e| (e.event_id.as_str(), e.trigger_time_s, e.action_time_s))
            }
            if actions(&a.replay).ne(actions(&b.replay))
                || a.replay.series.station_switch_intervals
                    != b.replay.series.station_switch_intervals
            {
                return Err(Problem::DifferentActions);
            }
            check_steps(a, b, temporal)?;
        }

        let mut result = Indicators::default();
        let initial = runs.map(|r| &r.replay.initial);
        let [Some(a), Some(b), Some(c)] = initial.map(|s| s.linepack_kg(self.network)) else {
            return Err(Problem::MissingObservation { time_s: 0. });
        };
        let space_grid = (!temporal).then_some(&pilot.replay.cells);
        result.observe(
            self,
            initial.map(Readings::State),
            [a, b, c],
            (0., 0.),
            space_grid,
            policy,
        )?;
        let mut start = 0.;
        let mut middle = candidate.samples();
        let mut fine = control.samples();
        for a in pilot.samples() {
            let at_date = |s: &history::Point| s.time_s == a.time_s;
            let b = middle.find(at_date).ok_or(Problem::IncompleteHistory)?;
            let c = fine.find(at_date).ok_or(Problem::IncompleteHistory)?;
            let points = [&a, &b, &c];
            let readings = points.map(|s| s.readings);
            let mass = points.map(|s| s.linepack_kg);
            result.observe(self, readings, mass, (start, a.time_s), space_grid, policy)?;
            result.common_steps += 1;
            start = a.time_s;
        }
        Ok(result)
    }
}

// Require every accepted coarse interval to be split, even in quiet periods.
// A changed step ceiling on its own does not provide a second observation.
fn check_steps(a: &Attempt, b: &Attempt, temporal: bool) -> Result<(), Problem> {
    let mut finer = b.samples();
    let mut previous = modes(&a.replay.initial);
    if previous != modes(&b.replay.initial) {
        return Err(Problem::DifferentModes { time_s: 0. });
    }
    let mut start_s = 0.;
    for coarse in a.samples() {
        let end_s = coarse.time_s;
        let problem = Problem::IncomparableSteps { start_s, end_s };
        let mut last = start_s;
        loop {
            let Some(fine) = finer.next() else {
                return Err(problem);
            };
            if !(last < fine.time_s && fine.time_s <= end_s) {
                return Err(problem);
            }
            if fine.time_s == end_s {
                if temporal != (last > start_s)
                    || (!temporal && fine.integrator != coarse.integrator)
                {
                    return Err(problem);
                }
                if coarse.modes != fine.modes || coarse.changed != fine.changed {
                    return Err(Problem::DifferentModes { time_s: end_s });
                }
                break;
            }
            if !temporal {
                return Err(problem);
            }
            if previous != fine.modes || fine.changed {
                return Err(Problem::DifferentModes {
                    time_s: fine.time_s,
                });
            }
            last = fine.time_s;
        }
        previous = coarse.modes;
        start_s = end_s;
    }
    if finer.next().is_some() {
        return Err(Problem::IncompleteHistory);
    }
    Ok(())
}

impl Indicators {
    fn status(&self, policy: PosteriorPolicy) -> Status {
        let measures = [
            (&self.pressure_pa, policy.pressure_pa),
            (&self.flow_kg_s, policy.flow_kg_s),
            (&self.linepack_kg, policy.linepack_kg),
        ];
        if measures
            .iter()
            .any(|(g, _)| g.non_contracting != 0 || g.reversals != 0)
        {
            Status::Unresolved
        } else if measures.iter().any(|(g, t)| g.control_max > *t) {
            Status::AboveTolerance
        } else {
            Status::WithinTolerance
        }
    }

    fn observe(
        &mut self,
        study: &RefinementStudy<'_>,
        readings: [Readings<'_>; 3],
        mass: [f64; 3],
        (start, time_s): (f64, f64),
        space_grid: Option<&BTreeMap<String, usize>>,
        policy: PosteriorPolicy,
    ) -> Result<(), Problem> {
        let mut streams = readings.map(|r| r.iter(study.network));
        let mut next = || {
            let [Some(a), Some(b), Some(c)] = streams.each_mut().map(Iterator::next) else {
                return Err(Problem::MissingObservation { time_s });
            };
            Ok([a, b, c])
        };
        let mut marked = self.linepack_kg.observe(mass)? > policy.linepack_kg;
        let mut nodes = BTreeSet::new();
        for node in &study.network.nodes {
            if self.pressure_pa.observe(next()?)? > policy.pressure_pa {
                nodes.insert(&node.id);
                marked = true;
            }
        }
        for element in &study.network.elements {
            let link = element.link();
            let id = &link.id;
            let mut flow_mark = self.flow_kg_s.observe(next()?)? > policy.flow_kg_s;
            if let Element::Pipe { length_m, .. } = element {
                flow_mark |= self.flow_kg_s.observe(next()?)? > policy.flow_kg_s;
                // The spatial pilot grid is fixed over the whole replay.
                if let Some(cells) = space_grid {
                    let algebraic = cells[id] == 1
                        && study
                            .config
                            .quasi_steady_below_m
                            .is_some_and(|l| length_m.metres() <= l);
                    if !algebraic
                        && (flow_mark || nodes.contains(&link.from) || nodes.contains(&link.to))
                    {
                        self.marked_pipes.insert(id.clone());
                    }
                }
            }
            marked |= flow_mark;
        }
        if space_grid.is_none() && marked && time_s > start {
            mark_interval(
                &mut self.marked_windows,
                start,
                time_s,
                (time_s - start) / 2.,
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const POLICY: PosteriorPolicy = PosteriorPolicy {
        pressure_pa: 1.,
        flow_kg_s: 1.,
        linepack_kg: 1.,
        max_cells: 1,
        max_steps_per_run: 1,
    };

    #[test]
    fn threshold_is_absolute_and_applies_to_the_reserved_control() {
        let mut i = Indicators::default();
        i.pressure_pa.observe([100., 110., 111.]).unwrap();
        assert_eq!(i.status(POLICY), Status::WithinTolerance);
        i.linepack_kg.observe([100., 90., 88.]).unwrap();
        assert_eq!(i.status(POLICY), Status::AboveTolerance);
    }

    #[test]
    fn shrinking_norm_does_not_hide_local_oscillation_stagnation_or_growth() {
        for values in [[0., 1., 0.5], [0., 1., 2.], [1., 1., 2.], [0., 0.5, 1.25]] {
            let mut i = Indicators::default();
            i.flow_kg_s.observe([0., 10., 10.]).unwrap();
            i.flow_kg_s.observe(values).unwrap();
            assert!(i.flow_kg_s.control_max < i.flow_kg_s.pilot_max);
            assert!(i.flow_kg_s.control_max <= POLICY.flow_kg_s);
            assert_eq!(i.status(POLICY), Status::Unresolved);
        }
    }

    #[test]
    fn invalid_gaps_cannot_disappear_in_a_maximum() {
        for values in [
            [f64::NAN, 0., 0.],
            [0., 0., f64::INFINITY],
            [-f64::MAX, f64::MAX, 0.],
        ] {
            assert_eq!(Gaps::default().observe(values), Err(Problem::NonFinite));
        }
    }
}
