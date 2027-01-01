//! Offline, bounded refinement by pipe. Every trial starts at a new stationary solve.
//! The markings indicate variation, not a bound on the solution error.

pub mod posterior;

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{
    BoundarySchedule, TransientConfig, TransientSeries, TransientState, TransientStepper,
    TimedSample, TransientDiagnostics, initial_state, integrator::IMPLICIT_WEIGHT,
    mesh::{PipeMesh, cell_length_for_step}, step_control::integrate_observed,
    study::initial_equilibrium,
};
use crate::{
    elements::pipe::PipeFriction,
    network::{Element, Network},
    options::{Integrator, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp, SolveError},
    steady,
};

/// Absolute marking scales and hard limits, including the original run.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct RefinementPolicy {
    pub pressure_pa: f64,
    pub flow_kg_s: f64,
    pub mole_fraction: f64,
    pub max_cells: usize,
    pub max_runs: usize,
    pub max_steps_per_run: usize,
}

/// Maxima on the initial state and all accepted endpoints of one trajectory.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Indicator {
    pub pressure_jump_pa: f64,
    pub pressure_change_pa: f64,
    pub flow_change_kg_s: f64,
    pub parcel_jump: f64,
    pub manoeuvre: bool,
    /// Refining this pipe would silently change its momentum law.
    pub algebraic_momentum: bool,
}

impl Indicator {
    fn score(&self, policy: RefinementPolicy) -> f64 {
        (self.pressure_jump_pa.max(self.pressure_change_pa) / policy.pressure_pa)
            .max(self.flow_change_kg_s / policy.flow_kg_s)
            .max(self.parcel_jump / policy.mole_fraction)
            .max(if self.manoeuvre { 1.0 } else { 0.0 })
    }

    fn observe(&mut self, id: &str, state: &TransientState, prior: &TransientState) {
        let points = &state.pipes[id];
        for pair in points.windows(2) {
            self.pressure_jump_pa = self
                .pressure_jump_pa
                .max((pair[0].pressure_pa_abs - pair[1].pressure_pa_abs).abs());
        }
        for (now, before) in points.iter().zip(&prior.pipes[id]) {
            self.pressure_change_pa = self
                .pressure_change_pa
                .max((now.pressure_pa_abs - before.pressure_pa_abs).abs());
            self.flow_change_kg_s = self
                .flow_change_kg_s
                .max((now.mass_flow_kg_s - before.mass_flow_kg_s).abs());
        }
        if let Some(quality) = &state.quality {
            let column = &quality.transport.columns()[id];
            for (a, b) in column.parcels().zip(column.parcels().skip(1)) {
                for (x, y) in a
                    .composition
                    .fractions()
                    .iter()
                    .zip(b.composition.fractions())
                {
                    self.parcel_jump = self.parcel_jump.max((x - y).abs());
                }
            }
        }
    }
}

/// Model used for the stationary solution on the final transient mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalDeparture {
    /// Solve the flow and temperature together before starting transport.
    Coupled,
    /// Start from uniform gas temperature and switch on heat exchange at zero.
    Isothermal,
}

/// Step proposal after acceptance. Neither variant changes the acceptance test.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalGrowth {
    /// Ordinary controller for lagged transport.
    Standard,
    /// Use a cube root instead of a square root on accepted thermal TR-BDF2 steps.
    Damped,
}

struct Observation<'a> {
    last_only: bool,
    growth: ThermalGrowth,
    visit: &'a mut dyn FnMut(&TransientState, &TimedSample),
}

/// One complete independent solve. Never splice states across runs.
#[derive(Debug, Serialize)]
pub struct Replay {
    /// Set when the mesh is sized for the smallest adaptive thermal step.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thermal_departure: Option<ThermalDeparture>,
    /// Proposal policy for a calendar-only replay, absent on full histories.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thermal_growth: Option<ThermalGrowth>,
    pub cells: BTreeMap<String, usize>,
    pub initial: TransientState,
    pub series: TransientSeries,
    pub indicators: BTreeMap<String, Indicator>,
    /// Strict lower bound from inverse CFL at departure, scaled to the normal full step.
    pub initial_floor_s: f64,
    /// Largest normal-step bound observed (also at departures and Euler restarts).
    pub peak_floor_s: f64,
}

/// Common-time changes in the physical outputs. No interpolation across events.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Differences {
    pub common_times: usize,
    pub max_node_pressure_pa: f64,
    pub max_pipe_end_flow_kg_s: f64,
    pub max_linepack_kg: f64,
}

/// Compare two trajectories of this study on their exact common accepted dates.
fn compare(previous: &TransientSeries, current: &TransientSeries) -> Differences {
    let mut diff = Differences::default();
    let mut samples = current.samples.iter().peekable();
    for a in &previous.samples {
        while samples.peek().is_some_and(|b| b.time_s < a.time_s) {
            samples.next();
        }
        let Some(b) = samples.next_if(|b| b.time_s == a.time_s) else {
            continue;
        };
        diff.common_times += 1;
        diff.max_linepack_kg = diff
            .max_linepack_kg
            .max((a.values.linepack_kg - b.values.linepack_kg).abs());
        for (id, p) in &a.values.state.pressure_pa_abs {
            diff.max_node_pressure_pa = diff
                .max_node_pressure_pa
                .max((p - b.values.state.pressure_pa_abs[id]).abs());
        }
        for (id, pipe) in &a.values.state.pipes {
            let finer = &b.values.state.pipes[id];
            for (i, j) in [(0, 0), (pipe.len() - 1, finer.len() - 1)] {
                diff.max_pipe_end_flow_kg_s = diff
                    .max_pipe_end_flow_kg_s
                    .max((pipe[i].mass_flow_kg_s - finer[j].mass_flow_kg_s).abs());
            }
        }
    }
    diff
}

/// A stopped campaign retains its completed trajectories, including the original.
#[derive(Debug, Serialize, thiserror::Error)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum Stop {
    #[error("invalid refinement settings: {detail}")]
    Invalid { detail: String },
    #[error("no indicator reached its marking scale")]
    NoMarks,
    #[error("run budget exhausted")]
    RunBudget,
    #[error("cell budget exhausted")]
    CellBudget,
    #[error("accepted step budget exhausted at {time_s} s")]
    StepBudget { time_s: f64 },
    #[error("no equal-step partition at the projected floor on [{start_s}, {end_s}] s")]
    TimeFloor {
        start_s: f64,
        end_s: f64,
        inverse_cfl_s: f64,
        limiting_cell: Option<String>,
        minimum_s: f64,
        target_s: f64,
        cells: BTreeMap<String, usize>,
    },
    #[error("solver refused the replay: {error}")]
    Solver {
        #[from]
        error: Box<SolveError>,
    },
}

/// Only complete runs enter the differences, in consecutive pairs.
#[derive(Debug, Serialize)]
pub struct Campaign {
    pub policy: RefinementPolicy,
    pub runs: Vec<Replay>,
    pub differences: Vec<Differences>,
    pub stop: Stop,
}

fn invalid(why: impl ToString) -> Stop {
    Stop::Invalid {
        detail: why.to_string(),
    }
}

fn solver_stop(error: SolveError) -> Stop {
    Stop::Solver {
        error: Box::new(error),
    }
}

/// Inputs held fixed across all replays. The initial condition is the stationary
/// solution on the left of the first hydraulic knot. Prefix reuse and imported histories are excluded.
pub struct RefinementStudy<'a> {
    pub network: &'a Network,
    pub schedule: &'a BoundarySchedule,
    pub config: &'a TransientConfig<'a>,
    pub model: ModelOptions,
    pub solver: SolverOptions,
    pub duration_s: f64,
}

impl RefinementStudy<'_> {
    /// Double marked pipes in decreasing indicator order and halve the time ceiling.
    /// Always inspect the stop reason, retained event diagnostics and actual steps.
    pub fn run(&self, policy: RefinementPolicy) -> Campaign {
        let mut runs = Vec::new();
        let stop = self
            .refine(policy, &mut runs)
            .err()
            .unwrap_or(Stop::NoMarks);
        let differences = runs
            .windows(2)
            .map(|p| compare(&p[0].series, &p[1].series))
            .collect();
        Campaign {
            policy,
            runs,
            differences,
            stop,
        }
    }

    fn refine(&self, policy: RefinementPolicy, runs: &mut Vec<Replay>) -> Result<(), Stop> {
        if [
            policy.pressure_pa,
            policy.flow_kg_s,
            policy.mole_fraction,
            self.duration_s,
        ]
        .iter()
        .any(|v| !v.is_finite() || *v <= 0.0)
            || policy.max_steps_per_run == 0
            || policy.max_runs == 0
            || policy.max_cells == 0
        {
            return Err(invalid(
                "positive finite scales, duration and nonzero budgets required",
            ));
        }
        let dates = self.checked_dates()?;
        let mut cells = BTreeMap::new();
        let mut remaining = policy.max_cells;
        for element in &self.network.elements {
            if let Element::Pipe { link, length_m, .. } = element {
                let mesh = PipeMesh::new(
                    length_m.metres(),
                    0.0,
                    self.config.hydraulic.max_cell_length_m,
                )
                .map_err(invalid)?;
                remaining = remaining
                    .checked_sub(mesh.cell_count())
                    .ok_or(Stop::CellBudget)?;
                cells.insert(link.id.clone(), mesh.cell_count());
            }
        }
        let mut solver = self.solver;
        loop {
            let replay = self.replay(&cells, solver, &dates, policy.max_steps_per_run, None, None)?;
            let mut marked: Vec<_> = replay
                .indicators
                .iter()
                .filter_map(|(id, i)| {
                    let score = i.score(policy);
                    (score >= 1.0).then_some((id.clone(), score, i.algebraic_momentum))
                })
                .collect();
            runs.push(replay);
            if marked.is_empty() {
                return Ok(());
            }
            if runs.len() >= policy.max_runs {
                return Err(Stop::RunBudget);
            }
            // Stable ties follow the pipe identifier in the ordered map.
            marked.sort_by(|a, b| b.1.total_cmp(&a.1));
            let mut changed = false;
            let mut dynamic = false;
            for (id, _, algebraic) in marked {
                if algebraic {
                    continue;
                }
                dynamic = true;
                let n = cells.get_mut(&id).unwrap();
                if *n <= remaining && *n < usize::MAX / 2 {
                    remaining -= *n;
                    *n *= 2;
                    changed = true;
                }
            }
            if dynamic && !changed {
                return Err(Stop::CellBudget);
            }
            // For a short algebraic pipe only the time ceiling may change.
            solver.step_control.max_seconds *= 0.5;
        }
    }

    fn checked_dates(&self) -> Result<Vec<f64>, Stop> {
        #[cfg(feature = "c12-prefix")]
        if self.config.prefix.is_some() {
            return Err(invalid("prefix reuse is incompatible with changing grids"));
        }
        self.solver.validate().map_err(invalid)?;
        let controls = self.solver.step_control;
        super::windows::validate(&self.config.step_windows, self.duration_s, controls)
            .map_err(invalid)?;
        if let Some(policy) = self.config.post_jump {
            policy.validate(controls).map_err(invalid)?;
        }
        if self.config.initial_step_s.is_some_and(|h| {
            !(controls.min_seconds..=controls.max_seconds).contains(&h)
        }) {
            return Err(invalid("initial step outside study limits"));
        }
        if let Some(PipeFriction::Dynamic(law)) = self.config.hydraulic.friction
            && law != self.model.friction
        {
            return Err(invalid(
                "dynamic pipe friction differs from the model stamp",
            ));
        }
        let mut dates = vec![0.0];
        while let Some(t) = self
            .schedule
            .next_break(*dates.last().unwrap())
            .filter(|t| *t < self.duration_s)
        {
            dates.push(t);
        }
        dates.push(self.duration_s);
        if self
            .config
            .output_times_s
            .iter()
            .flatten()
            .any(|t| !dates.contains(t))
        {
            return Err(invalid("outputs must be calendar stops"));
        }
        Ok(dates)
    }

    /// Size a thermal replay for the declared minimum adaptive step. Never
    /// coarsen the input grid or turn an algebraic pipe into an inertial one.
    /// The estimate uses the reference gas. All actual stages still check CFL.
    pub fn thermal_start_grid(&self, max_cells: usize) -> Result<BTreeMap<String, usize>, Stop> {
        let gas = &self.config.hydraulic;
        if !self.model.thermal || gas.thermal.is_none() || !self.solver.step_control.adaptive {
            return Err(invalid("thermal startup requires adaptive thermal transport"));
        }
        self.solver.validate().map_err(invalid)?;
        let left = self.schedule.interval_end(0.0).map_err(invalid)?;
        let pressures: Vec<_> = left.pressure_pa_abs.values().map(|p| p.pascals()).collect();
        let target = cell_length_for_step(
            gas, &self.solver, &pressures, self.model.pipe_storage,
            self.solver.step_control.min_seconds,
        ).map_err(invalid)?;
        let mut remaining = max_cells;
        let mut cells = BTreeMap::new();
        for element in &self.network.elements {
            if let Element::Pipe { link, length_m, .. } = element {
                let length = length_m.metres();
                let original = PipeMesh::for_pipe(length, 0.0, gas, &link.id)
                    .map_err(invalid)?.cell_count();
                let algebraic = original == 1
                    && self.config.quasi_steady_below_m.is_some_and(|limit| length <= limit);
                let count = if algebraic {
                    original
                } else {
                    original.max(PipeMesh::new(length, 0.0, Some(target)).map_err(invalid)?.cell_count())
                };
                remaining = remaining.checked_sub(count).ok_or(Stop::CellBudget)?;
                cells.insert(link.id.clone(), count);
            }
        }
        Ok(cells)
    }

    /// One bounded, fresh solve from the declared left limit on the grid
    /// returned by [Self::thermal_start_grid]. No change to the solver options.
    pub fn thermal_start(
        &self,
        departure: ThermalDeparture,
        max_cells: usize,
        max_steps: usize,
    ) -> Result<Replay, Stop> {
        self.thermal_replay(departure, max_cells, max_steps, None)
    }

    /// Like [Self::thermal_start], retaining only calendar stops and the final state.
    /// The observer receives the initial state and each accepted sample, even
    /// between stops. On failure it may have seen a prefix only. Indicators and
    /// the step budget cover all accepted samples regardless of retention.
    pub fn thermal_start_observed(
        &self,
        departure: ThermalDeparture,
        max_cells: usize,
        max_steps: usize,
        growth: ThermalGrowth,
        mut visit: impl FnMut(&TransientState, &TimedSample),
    ) -> Result<Replay, Stop> {
        self.thermal_replay(
            departure, max_cells, max_steps,
            Some(Observation { last_only: false, growth, visit: &mut visit }),
        )
    }

    fn thermal_replay(
        &self,
        departure: ThermalDeparture,
        max_cells: usize,
        max_steps: usize,
        observation: Option<Observation<'_>>,
    ) -> Result<Replay, Stop> {
        if max_steps == 0 || !self.duration_s.is_finite() || self.duration_s <= 0.0 {
            return Err(invalid("positive step budget and finite positive duration required"));
        }
        let dates = self.checked_dates()?;
        let cells = self.thermal_start_grid(max_cells)?;
        self.replay(&cells, self.solver, &dates, max_steps, Some(departure), observation)
    }

    fn replay(
        &self,
        cells: &BTreeMap<String, usize>,
        solver: SolverOptions,
        dates: &[f64],
        budget: usize,
        departure: Option<ThermalDeparture>,
        mut observation: Option<Observation<'_>>,
    ) -> Result<Replay, Stop> {
        let mut config = self.config.clone();
        config.hydraulic.pipe_cells = Some(cells);
        config.retain_outputs_only = observation.is_some();
        let last_only = observation.as_ref().is_some_and(|o| o.last_only);
        if config.retain_outputs_only && !last_only {
            config.output_times_s = Some(dates[1..].to_vec());
        }
        let growth = observation.as_ref().map_or(ThermalGrowth::Standard, |o| o.growth);
        let target_s = solver.step_control.max_seconds;
        // A below-minimum target is never passed to the solver.
        let mut validated = solver;
        validated.step_control.max_seconds = target_s.max(solver.step_control.min_seconds);
        let ceiling = validated.step_control.max_seconds;
        config.initial_step_s = config.initial_step_s.map(|h| h.min(ceiling));
        if let Some(policy) = &mut config.post_jump {
            policy.max_seconds = policy.max_seconds.min(ceiling);
        }
        for w in &mut config.step_windows {
            w.max_seconds = w.max_seconds.min(ceiling);
        }
        let fingerprint = |data: Result<Vec<u8>, _>| {
            data.map(|bytes| Fingerprint::from_bytes(&bytes))
                .map_err(invalid)
        };
        let gas = &config.hydraulic;
        let boundaries = (
            "stationary_replay",
            self.schedule,
            self.duration_s,
            cells,
            (
                gas.eos.specification(),
                gas.temperature,
                gas.composition,
                gas.quality,
                gas.thermal,
            ),
            gas.table
                .map(|(table, fractions)| (table.specification(), fractions)),
            gas.friction,
            gas.constant_viscosity_pa_s,
            gas.pipe_adjustments,
            config.quasi_steady_below_m,
            config.exchange_time_factor.to_bits(),
            config.exact_relaxed_storage,
        );
        let input = if let Some(policy) = config.post_jump {
            serde_json::to_vec(&(boundaries, departure, &config.step_windows, config.initial_step_s, growth, policy))
        } else if growth != ThermalGrowth::Standard {
            serde_json::to_vec(&(boundaries, departure, &config.step_windows, config.initial_step_s, growth))
        } else if departure.is_some() || !config.step_windows.is_empty() || config.initial_step_s.is_some() {
            serde_json::to_vec(&(boundaries, departure, &config.step_windows, config.initial_step_s))
        } else {
            serde_json::to_vec(&boundaries)
        };
        let network_hash = fingerprint(serde_json::to_vec(self.network))?;
        let input_hash = fingerprint(input)?;
        let make_stamp = |model| ModelStamp::new(
            model,
            validated,
            network_hash.clone(),
            input_hash.clone(),
            gas.table.map_or(EosEvaluation::Direct, |(t, _)| t.evaluation()),
        ).map_err(invalid);
        let stamp = make_stamp(self.model)?;
        // Preserve a declared jump at departure. The permanent belongs to the left
        // side, while the controller assesses the new command on the right.
        let left = self.schedule.interval_end(0.0).map_err(invalid)?;
        let conditions = &self.schedule.knots()[0].conditions;
        let mut initial_gas = gas.clone();
        let mut initial_model = self.model;
        if departure == Some(ThermalDeparture::Isothermal) {
            initial_gas.thermal = None;
            initial_model.thermal = false;
        }
        let stationary = steady::solve(self.network, &left, &initial_gas, None, make_stamp(initial_model)?)
            .map_err(solver_stop)?;
        let initial = initial_state(self.network, &config, &stationary).map_err(solver_stop)?;
        let boundary = TransientStepper::new(self.network, &config)
            .transport_boundary(conditions, &stamp)
            .map_err(solver_stop)?;
        let (proof, ..) = initial_equilibrium(
            self.network,
            self.schedule,
            &config,
            &initial,
            &boundary,
            &stamp,
        )
        .map_err(solver_stop)?;
        let stage = match solver.integrator {
            Integrator::ImplicitEuler => 1.0,
            Integrator::TrBdf2 => IMPLICIT_WEIGHT,
        };
        let fraction = if solver.step_control.adaptive {
            stage / 2.0
        } else {
            stage
        };
        let initial_floor_s = proof
            .inverse_cfl
            .as_ref()
            .map_or(0.0, |f| f.seconds / fraction);
        for interval in dates.windows(2) {
            let span = interval[1] - interval[0];
            let dt = span / (span / target_s).ceil().max(1.0);
            if dt <= initial_floor_s
                || dt < solver.step_control.min_seconds
                || target_s < solver.step_control.min_seconds
            {
                return Err(Stop::TimeFloor {
                    start_s: interval[0],
                    end_s: interval[1],
                    inverse_cfl_s: initial_floor_s,
                    limiting_cell: proof.inverse_cfl.map(|f| f.pipe_cell),
                    minimum_s: solver.step_control.min_seconds,
                    target_s,
                    cells: cells.clone(),
                });
            }
        }
        let mut count = 0;
        let mut time_s = 0.0;
        let mut peak_floor_s = initial_floor_s;
        let mut indicators = BTreeMap::new();
        for id in initial.pipes.keys() {
            let mut indicator = Indicator::default();
            indicator.observe(id, &initial, &initial);
            indicators.insert(id.clone(), indicator);
        }
        let mut stops = dates[1..].iter().peekable();
        let series = integrate_observed(
            self.network,
            self.schedule,
            &config,
            &initial,
            self.duration_s,
            stamp,
            growth,
            last_only,
            |previous, sample, _| {
                if let Some(floor) = &sample.values.inverse_cfl {
                    peak_floor_s = peak_floor_s.max(floor.seconds / fraction);
                }
                for (id, indicator) in &mut indicators {
                    indicator.observe(id, &sample.values.state, previous);
                }
                let _ = stops.next_if(|&&t| t == sample.time_s);
                if let Some(o) = &mut observation {
                    (o.visit)(&initial, sample);
                }
                count += 1;
                time_s = sample.time_s;
                count < budget || time_s == self.duration_s
            },
            &mut TransientDiagnostics::default(),
        )
        .map_err(solver_stop)?
        .ok_or(Stop::StepBudget { time_s })?;
        if let Some(date) = stops.next() {
            return Err(invalid(format!("missing calendar stop at {date} s")));
        }
        self.mark_manoeuvres(&initial, &series, &mut indicators)?;
        Ok(Replay {
            thermal_departure: departure,
            thermal_growth: observation.filter(|_| !last_only).map(|o| o.growth),
            cells: cells.clone(),
            initial,
            series,
            indicators,
            initial_floor_s,
            peak_floor_s,
        })
    }

    fn mark_manoeuvres(
        &self,
        initial: &TransientState,
        series: &TransientSeries,
        indicators: &mut BTreeMap<String, Indicator>,
    ) -> Result<(), Stop> {
        let mut nodes = BTreeSet::new();
        let mut previous = self.schedule.interval_end(0.0).map_err(invalid)?;
        for knot in self.schedule.knots() {
            let end = knot.time_s.min(self.duration_s);
            let left = self.schedule.interval_end(end).map_err(invalid)?;
            let right = self.schedule.sample(end).map_err(invalid)?;
            // A ramp may end with a jump back to its starting value.
            for (a, b) in [(&previous, &left), (&left, &right)] {
                if a == b {
                    continue;
                }
                for node in &self.network.nodes {
                    let id = &node.id;
                    if a.pressure_pa_abs.get(id) != b.pressure_pa_abs.get(id)
                        || a.mass_injection_kg_s.get(id) != b.mass_injection_kg_s.get(id)
                        || a.normal_volume_flow.get(id) != b.normal_volume_flow.get(id)
                    {
                        nodes.insert(id);
                    }
                }
                for element in &self.network.elements {
                    let link = element.link();
                    let id = &link.id;
                    if a.closed_elements.contains(id) != b.closed_elements.contains(id)
                        || a.stations.get(id) != b.stations.get(id)
                        || a.regulation.get(id) != b.regulation.get(id)
                        || a.bypass_directions.get(id) != b.bypass_directions.get(id)
                    {
                        nodes.extend([&link.from, &link.to]);
                    }
                }
            }
            previous = right;
            if end == self.duration_s {
                break;
            }
        }
        let actions: BTreeSet<_> = series
            .events
            .iter()
            .filter(|e| e.action_time_s <= self.duration_s)
            .filter_map(|e| {
                self.schedule
                    .conditional_events()
                    .iter()
                    .find(|c| c.id == e.event_id)
            })
            .map(|c| c.action.element_id())
            .chain(
                series
                    .station_switch_intervals
                    .iter()
                    .map(|interval| interval.station_id.as_str()),
            )
            .collect();
        for element in &self.network.elements {
            let link = element.link();
            if actions.contains(link.id.as_str()) {
                nodes.extend([&link.from, &link.to]);
            }
        }
        for element in &self.network.elements {
            let Element::Pipe { link, length_m, .. } = element else {
                continue;
            };
            let id = &link.id;
            let indicator = indicators.get_mut(id).ok_or_else(|| invalid("missing pipe state"))?;
            indicator.manoeuvre = nodes.contains(&link.from) || nodes.contains(&link.to);
            indicator.algebraic_momentum = initial.pipes[id].len() == 2
                && self.config.quasi_steady_below_m.is_some_and(|length| length_m.metres() <= length);
        }
        Ok(())
    }
}
