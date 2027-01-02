//! Sparse Newton with a positivity-limited Armijo line search.

use crate::assembly::structure::{FloatingState, Partition};
use crate::assembly::system::{
    ActiveAssembly, Evaluation, EvaluationBuffers, FixedStationBypass, PseudoTime, System, TimeTerm,
};
use crate::elements::complementarity::NcpMethod;
use crate::linalg::{
    CscPattern, FaerNumericLu, FaerSparseLu, FaerSymbolicLu, SparseError, SparseSolver,
};
use crate::options::{ModelOptions, SolverOptions};
use crate::result::ConvergenceReport;
use crate::transient::{CellBalance, ModeSnapshot, near_roundoff};

use super::{WarmStart, init, ptc};
use std::collections::BTreeMap;

mod policy;
mod scaling;

// A C12 branch holds a read-only reference to the factors at its accepted checkpoint.
#[cfg(feature = "c12-prefix")]
type Numerical = std::sync::Arc<FaerNumericLu>;
#[cfg(not(feature = "c12-prefix"))]
type Numerical = FaerNumericLu;

const ARMIJO: f64 = 1e-4;
const MAX_BACKTRACKS: usize = 32;
const STAGNANT_PROGRESS: f64 = 1e-3;
const MAX_STAGNANT_STEPS: u32 = 3;
const MAX_REUSED_STEP_RATIO: f64 = 1.5;
/// Separately cached linearizations of a transient study (see [`LinearizationContext::slot`]).
pub(crate) const TANGENT_SLOTS: usize = 2;
const MAX_REUSED_SCALE_RATIO: f64 = 1.25;
const MIN_MODIFIED_NEWTON_CONTRACTION_SQUARED: f64 = 0.25;

#[derive(Debug, thiserror::Error)]
pub(crate) enum FailureReason {
    #[error("zero Jacobian column for {0} in the current active set")]
    ZeroColumn(String),
    #[error("{0}")]
    Other(String),
}

impl From<String> for FailureReason {
    fn from(reason: String) -> Self {
        Self::Other(reason)
    }
}

impl From<&str> for FailureReason {
    fn from(reason: &str) -> Self {
        Self::Other(reason.to_owned())
    }
}

pub(crate) struct Failure {
    pub reason: FailureReason,
    pub report: ConvergenceReport,
}

pub(super) struct StationaryFailure {
    pub failure: Box<Failure>,
    pub state: Option<Vec<f64>>,
}

type ModeReader<'a> = dyn Fn(&[f64]) -> Option<ModeSnapshot> + 'a;

pub(super) struct Newton<'a, 'system> {
    pub system: &'system System<'a>,
    pub options: &'system SolverOptions,
    pub state: Vec<f64>,
    pub iteration: u32,
    pub floating: FloatingState,
    symbolic: Option<FaerSymbolicLu>,
    time: TimeTerm<'system>,
    read_modes: Option<&'system ModeReader<'system>>,
    numeric: Option<Numerical>,
    reuse_numeric: bool,
    refine: bool,
    verify: bool,
    used_cached_direction: bool,
    trial: policy::Trial,
    factorizations: u32,
    eval: Evaluation,
    trial_eval: Evaluation,
    trial_state: Vec<f64>,
    /// Pressures at the start of an implicit step, held by closed zones without storage.
    /// Empty for a stationary solve, whose floating zones keep the current iterate.
    step_start: Vec<f64>,
}

pub(super) fn solve(
    system: &System<'_>,
    warm: Option<&WarmStart>,
    options: &SolverOptions,
) -> Result<(Vec<f64>, ConvergenceReport, FloatingState), StationaryFailure> {
    let symbolic = analyze(system).map_err(|failure| StationaryFailure {
        failure: Box::new(failure),
        state: None,
    })?;
    let seed = init::initial_state(system, symbolic.as_ref(), warm);
    let mut solver = Newton::new(system, options, symbolic, TimeTerm::Steady, seed, None);
    let mut attempt = solver.stage(None, options.max_iterations);
    if system.has_active() && warm.is_some() {
        // A structurally open network can be numerically blocked in a bad warm
        // mode. Let pseudo-time change pressures before discarding that state.
        attempt = solver.globalize(attempt);
    }
    if attempt.is_err() && warm.is_some() && solver.iteration < options.max_iterations {
        solver.state = init::initial_state(system, solver.symbolic.as_ref(), None);
        solver.floating = FloatingState::default();
        attempt = solver.stage(None, options.max_iterations);
    }
    let report = match solver.globalize(attempt) {
        Ok(report) => report,
        Err(failure) => return Err(StationaryFailure {
            failure: Box::new(failure),
            state: Some(solver.state),
        }),
    };
    if system.has_retained_station() {
        // A zero residual by itself can certify an arbitrary flow split when a
        // station and another active path impose the same pressure equation.
        if let Err(reason) = solver.direction() {
            return Err(StationaryFailure {
                failure: Box::new(Failure {
                    reason: format!(
                        "final stationary Jacobian at station operating point: {reason}"
                    )
                    .into(),
                    report,
                }),
                state: Some(solver.state),
            });
        }
    }
    Ok((solver.state, report, solver.floating))
}

fn analyze(system: &System<'_>) -> Result<Option<FaerSymbolicLu>, Failure> {
    system
        .pattern
        .as_ref()
        .map(|pattern| FaerSparseLu.analyze(pattern))
        .transpose()
        .map_err(|error| Failure {
            reason: error.to_string().into(),
            report: unavailable_report(),
        })
}

#[derive(Clone, Copy)]
pub(crate) struct LinearizationContext {
    pub seconds: f64,
    pub model: ModelOptions,
    pub pressure_ref: f64,
    pub flow_ref: f64,
    /// Prediction history used by this stage. The thermal relaxation storage slope
    /// depends on the time elapsed since the history state, which differs between the
    /// trapezoidal and BDF stages: each keeps its own factors.
    pub slot: usize,
}

impl LinearizationContext {
    fn compatible_with(self, next: Self) -> bool {
        let near = |old: f64, new: f64, limit| old / new <= limit && new / old <= limit;
        self.model == next.model
            && near(self.seconds, next.seconds, MAX_REUSED_STEP_RATIO)
            && near(self.pressure_ref, next.pressure_ref, MAX_REUSED_SCALE_RATIO)
            && near(self.flow_ref, next.flow_ref, MAX_REUSED_SCALE_RATIO)
    }
}

/// Reused symbolic analysis and the numerical linearization of a smooth transient study.
#[derive(Default)]
#[cfg_attr(feature = "c12-prefix", derive(Clone))]
pub(crate) struct TransientLinearCache {
    pattern: Option<CscPattern>,
    symbolic: Option<FaerSymbolicLu>,
    numeric: [Option<Numerical>; TANGENT_SLOTS],
    context: [Option<LinearizationContext>; TANGENT_SLOTS],
    fixed_bypasses: Vec<FixedStationBypass>,
    buffers: EvaluationBuffers,
    schedule: policy::Schedule,
}

pub(crate) struct SolvedStep {
    pub state: Vec<f64>,
    pub report: ConvergenceReport,
    pub balances: CellBalance,
    pub factorizations: u32,
    pub floating: FloatingState,
}

impl TransientLinearCache {
    pub(crate) fn with_policy(policy: crate::transient::NewtonPolicy) -> Self {
        Self {
            schedule: policy::Schedule::new(policy),
            ..Self::default()
        }
    }

    pub(crate) fn previous(&self, system: &System<'_>) -> Option<&Evaluation> {
        self.buffers.previous(system)
    }

    /// Solve with the current endpoint tangent, even if Newton used a cached linearization.
    pub(crate) fn solve_current_tangent(
        &self,
        system: &System<'_>,
        state: &[f64],
        time: TimeTerm<'_>,
        floating: &FloatingState,
        rhs: &[f64],
    ) -> Result<Vec<f64>, String> {
        let pattern = system.pattern.as_ref().ok_or("missing transient tangent pattern")?;
        let symbolic = self.symbolic.as_ref().ok_or("missing transient tangent analysis")?;
        let mut evaluation = system.evaluation();
        system.assemble_with_modes(
            state,
            time,
            None,
            true,
            ActiveAssembly { method: NcpMethod::Min, floating },
            &mut evaluation,
        )?;
        let factors = FaerSparseLu.factorize(symbolic, pattern, &evaluation.jacobian)
            .map_err(|error| error.to_string())?;
        FaerSparseLu.solve(&factors, rhs).map_err(|error| error.to_string())
    }
}

/// A new composition iterate changes the Newton guess, never the pressure
/// history of a closed pocket. Both vectors use the current system scaling.
pub(crate) struct StepSeed {
    pub initial: Vec<f64>,
    pub correction: Option<Vec<f64>>,
}

pub(crate) fn solve_step(
    system: &System<'_>,
    seed: StepSeed,
    time: TimeTerm<'_>,
    options: &SolverOptions,
    cache: &mut TransientLinearCache,
    context: LinearizationContext,
    read_modes: &ModeReader<'_>,
) -> Result<SolvedStep, Failure> {
    let same_structure = match (&cache.pattern, &system.pattern) {
        (Some(old), Some(next)) => old.same_structure(next),
        (None, None) => true,
        _ => false,
    };
    if !same_structure {
        cache.pattern = system.pattern.clone();
        cache.symbolic = analyze(system)?;
        cache.numeric = Default::default();
        cache.context = Default::default();
    }
    let step_start = seed.initial[..system.pressure_count].to_vec();
    let mut solver = Newton::new(
        system,
        options,
        cache.symbolic.take(),
        time,
        seed.correction.unwrap_or(seed.initial),
        cache.buffers.take(system),
    );
    solver.read_modes = Some(read_modes);
    solver.step_start = step_start;
    // Branch-selecting laws need the current derivative. Explicit GasLib bypasses
    // have an affine pressure row, independent of flow and the NCP method.
    let fixed_bypasses = system.fixed_bypasses();
    solver.refine = cache.schedule.refines(system);
    solver.verify = cache.schedule.verifies(system);
    solver.reuse_numeric = fixed_bypasses.is_some() && !solver.refine;
    // Isothermal TR and BDF retain the single shared factorization of Reference.
    let slot = if context.model.pipe_storage.is_isothermal() {
        0
    } else {
        context.slot
    };
    if fixed_bypasses.as_ref() != Some(&cache.fixed_bypasses) {
        cache.numeric = Default::default();
        cache.context = Default::default();
    }
    if solver.reuse_numeric
        && cache.context[slot].is_some_and(|origin| origin.compatible_with(context))
    {
        solver.numeric = cache.numeric[slot].take();
    } else {
        cache.numeric[slot] = None;
        cache.context[slot] = None;
    }
    let track_stage = cache.schedule.prepare(&mut solver, context);
    let mut result = solver.stage(None, options.max_iterations);
    if let Err(Failure {
        reason: FailureReason::ZeroColumn(_),
        ..
    }) = &result
    {
        // A closed regulator as the only supply of a zone without storage that carries a
        // demand: the active set must change before the zone pressure enters the Jacobian.
        // Nodal pseudo-time moves that pressure; the accepted state satisfies the undamped
        // implicit equations, as in the stationary continuation.
        solver.numeric = None;
        solver.reuse_numeric = false;
        result = solver.globalize(result);
    }
    if system.has_active() {
        result = result.and_then(|report| solver.check_pocket_history(report));
    }
    cache.symbolic = solver.symbolic.take();
    let report = result?;
    if system.requires_implicit_rank_check(&solver.eval) {
        // Check the rank at the accepted endpoint using its current Jacobian.
        solver.symbolic = cache.symbolic.take();
        solver.numeric = None;
        let rank_check = solver.direction();
        cache.symbolic = solver.symbolic.take();
        rank_check.map_err(|reason| Failure {
            reason: format!("final implicit Jacobian at station operating point: {reason}").into(),
            report: report.clone(),
        })?;
    }
    if solver.numeric.is_some() && solver.factorizations > 0 {
        cache.context[slot] = Some(context);
    }
    cache.fixed_bypasses = fixed_bypasses.unwrap_or_default();
    if track_stage {
        cache
            .schedule
            .record(context.slot, report.iterations, solver.factorizations > 0, solver.trial);
    }
    cache.numeric[slot] = solver.numeric.take();
    let balances = system.transient_cell_balance(&solver.eval);
    cache.buffers.store(system, [solver.eval, solver.trial_eval]);
    Ok(SolvedStep {
        state: solver.state,
        report,
        balances,
        factorizations: solver.factorizations,
        floating: solver.floating,
    })
}

impl<'a, 'system> Newton<'a, 'system> {
    fn new(
        system: &'system System<'a>,
        options: &'system SolverOptions,
        symbolic: Option<FaerSymbolicLu>,
        time: TimeTerm<'system>,
        state: Vec<f64>,
        buffers: Option<[Evaluation; 2]>,
    ) -> Self {
        let [eval, trial_eval] = buffers.unwrap_or_else(|| [system.evaluation(), system.evaluation()]);
        Self {
            system,
            options,
            symbolic,
            time,
            state,
            read_modes: None,
            numeric: None,
            reuse_numeric: false,
            refine: false,
            verify: false,
            used_cached_direction: false,
            trial: policy::Trial::default(),
            factorizations: 0,
            iteration: 0,
            floating: FloatingState::default(),
            eval,
            trial_eval,
            trial_state: vec![0.0; system.dimension()],
            step_start: Vec::new(),
        }
    }
}

#[derive(Default)]
struct Island {
    has_pressure_reference: bool,
    has_mass_transfer: bool,
    has_storage: bool,
    potential_anchor: Option<usize>,
}

impl Newton<'_, '_> {
    fn globalize(
        &mut self,
        attempt: Result<ConvergenceReport, Failure>,
    ) -> Result<ConvergenceReport, Failure> {
        match attempt {
            Err(failure) if self.iteration < self.options.max_iterations => {
                ptc::recover(self, failure)
            }
            other => other,
        }
    }

    /// If a zero-flow tie concealed a detached pocket, restart at the
    /// pressure selected by its history. The retry has the original equations,
    /// continuity tolerance and remaining Newton budget.
    fn check_pocket_history(&mut self, report: ConvergenceReport) -> Result<ConvergenceReport, Failure> {
        let repair = self.pocket_corrections().map_err(|reason| Failure {
            reason: reason.into(),
            report: report.clone(),
        })?;
        if repair.is_empty() {
            return Ok(report);
        }
        for (column, pressure) in repair {
            self.state[column] = pressure;
        }
        self.numeric = None;
        let report = self.stage(None, self.options.max_iterations)?;
        let remaining = self.pocket_corrections().map_err(|reason| Failure {
            reason: reason.into(),
            report: report.clone(),
        })?;
        if !remaining.is_empty() {
            return Err(Failure {
                reason: "zero-flow pressure history inconsistent after Newton retry".into(),
                report,
            });
        }
        Ok(report)
    }

    fn pocket_corrections(&self) -> Result<Vec<(usize, f64)>, String> {
        let ties = self.system.reversing_boundaries(&self.state, &self.step_start, self.options)?;
        let mut repair = Vec::new();
        if !ties.is_empty() {
            self.floating_with(&self.state, &ties, &mut repair)?;
        }
        Ok(repair)
    }

    fn floating_at(&self, state: &[f64]) -> Result<FloatingState, String> {
        self.floating_with(state, &[], &mut Vec::new())
    }

    fn floating_with(
        &self,
        state: &[f64],
        ties: &[usize],
        repair: &mut Vec<(usize, f64)>,
    ) -> Result<FloatingState, String> {
        // An island with neither pressure reference, nor mass transfer, nor stored gas has a
        // free pressure level. Stationary: keep the current iterate. Implicit step: the
        // zero-volume limit of its mass balance keeps the pressure of the start of the step.
        if !self.system.has_active() {
            return Ok(FloatingState::default());
        }
        let points = &self.system.points;
        let tolerance = self.options.continuity_tolerance;
        let mut links = self.system.active_connectivity(state, tolerance)?;
        for &index in ties {
            let link = &mut links[index];
            link.passing = false;
            link.upstream_pressure_anchor = false;
            link.downstream_pressure_anchor = false;
        }
        let mut partition = Partition::new(points.len());
        for link in &links {
            if !link.flow_normalized.is_finite() || !link.discharge_flow_normalized.is_finite() {
                return Err(format!(
                    "{}: nonfinite mass flow on an active connection",
                    link.id
                ));
            }
            if link.passing {
                partition.join(link.from, link.to);
            }
        }
        let point_island: Vec<_> = (0..points.len())
            .map(|point| partition.root(point))
            .collect();
        let mut islands: Vec<_> = (0..points.len()).map(|_| Island::default()).collect();
        for (index, point) in points.iter().enumerate() {
            let island = &mut islands[point_island[index]];
            island.has_mass_transfer |= point.injection != 0.0;
            let Some(column) = point.column else {
                island.has_pressure_reference = true;
                continue;
            };
            let priority = |point_index: usize, column: usize| {
                (
                    !self.floating.anchors.contains_key(&column),
                    point_index >= self.system.structure.groups.len(),
                    points[point_index].id.as_ref(),
                )
            };
            if island.potential_anchor.is_none_or(|old| {
                priority(index, column) < priority(old, points[old].column.unwrap())
            }) {
                island.potential_anchor = Some(index);
            }
        }
        for point in self.system.storage_points() {
            islands[point_island[point]].has_storage = true;
        }
        for link in links {
            let from = point_island[link.from];
            let to = point_island[link.to];
            islands[from].has_pressure_reference |= link.upstream_pressure_anchor;
            islands[to].has_pressure_reference |= link.downstream_pressure_anchor;
            if from != to {
                islands[from].has_mass_transfer |= link.flow_normalized.abs() > tolerance;
                islands[to].has_mass_transfer |= link.discharge_flow_normalized.abs() > tolerance;
            }
            if let Some((point, fuel)) = link.fuel {
                islands[point_island[point]].has_mass_transfer |= fuel.abs() > tolerance;
            }
        }
        let floating: Vec<_> = islands
            .into_iter()
            .enumerate()
            .filter(|(_, island)| {
                !island.has_pressure_reference && !island.has_mass_transfer && !island.has_storage
            })
            .filter_map(|(root, island)| island.potential_anchor.map(|point| (root, point)))
            .collect();
        let mut anchors = BTreeMap::new();
        for (root, point) in floating {
            let column = points[point].column.unwrap();
            let pressure = if self.step_start.is_empty() {
                // Stationary: the level of a floating zone is arbitrary; keep the first one.
                self.floating
                    .anchors
                    .get(&column)
                    .copied()
                    .unwrap_or(state[column])
            } else {
                // Implicit step: vanishing-volume limit of the zone mass balance. The zone
                // keeps its start-of-step pressure, raised to the opening pressure of an
                // inflow law or lowered to that of an outflow law (anti-return or closed
                // devices let no gas leave or enter otherwise). Recomputed at each iterate
                // from the current boundary pressures, so the limit is path independent.
                let inside: Vec<_> = point_island.iter().map(|&island| island == root).collect();
                let mut trial = state.to_vec();
                for (index, at) in points.iter().enumerate() {
                    if let (true, Some(column)) = (inside[index], at.column) {
                        trial[column] = self.step_start[column];
                    }
                }
                let shift = self.system.closed_zone_shift(&trial, &inside)?;
                let target = self.step_start[column] + shift;
                if !ties.is_empty()
                    && !self.floating.anchors.contains_key(&column)
                    && (target - state[column]).abs() > self.options.relative_tolerance
                {
                    for (index, at) in points.iter().enumerate() {
                        if let (true, Some(i)) = (inside[index], at.column) {
                            repair.push((i, self.step_start[i] + shift));
                        }
                    }
                }
                target
            };
            anchors.insert(column, pressure);
        }
        Ok(FloatingState { anchors })
    }

    fn assemble_current(
        &mut self,
        method: NcpMethod,
        pseudo: Option<PseudoTime<'_>>,
        derivatives: bool,
        scaled_step: f64,
    ) -> Result<ConvergenceReport, Failure> {
        #[cfg(test)]
        if derivatives {
            tests::JACOBIAN_ASSEMBLIES.with(|count| count.set(count.get() + 1));
        }
        self.system
            .assemble_with_modes(
                &self.state,
                self.time,
                pseudo,
                derivatives,
                ActiveAssembly {
                    method,
                    floating: &self.floating,
                },
                &mut self.eval,
            )
            .map_err(|reason| Failure {
                reason: reason.into(),
                report: unavailable_report_at(self.iteration),
            })?;
        Ok(self.system.report(&self.eval, self.iteration, scaled_step))
    }

    pub fn stage(
        &mut self,
        pseudo: Option<PseudoTime<'_>>,
        limit: u32,
    ) -> Result<ConvergenceReport, Failure> {
        let mut scaled_step = 0.0;
        // The step criterion needs a computed Newton direction: the initial zero above is only a
        // placeholder for the report, never evidence that the state is a fixed point.
        let mut step_computed = false;
        let mut stagnant_steps = 0;
        let final_iteration = self
            .iteration
            .saturating_add(limit)
            .min(self.options.max_iterations);
        loop {
            let next_anchors = self.floating_at(&self.state).map_err(|reason| Failure {
                reason: reason.into(),
                report: unavailable_report_at(self.iteration),
            })?;
            if self.floating != next_anchors {
                self.floating = next_anchors;
                stagnant_steps = 0;
            }
            let mut method = if self.system.has_active() {
                NcpMethod::FischerBurmeister
            } else {
                NcpMethod::Min
            };
            // A compatible cached factor can supply the next direction using only the
            // residual. Check convergence and any active derivatives with full assembly.
            let mut derivatives = self.numeric.is_none() || method != NcpMethod::Min;
            let mut report = if !derivatives && step_computed {
                // In the smooth case the line search already evaluated this state.
                std::mem::swap(&mut self.eval, &mut self.trial_eval);
                let report = self.system.report(&self.eval, self.iteration, scaled_step);
                if self.trial.target == self.iteration && self.eval.has_spatial_terms(self.system) {
                    // Only charge a saving if Reference would have assembled
                    // the Jacobian here to check convergence.
                    derivatives = true;
                    self.trial.differentiated(self.residual_converged(&report));
                }
                report
            } else {
                self.assemble_current(method, pseudo, derivatives, scaled_step)?
            };
            if !derivatives
                && (self.residual_converged(&report)
                    || self.iteration >= final_iteration
                    || stagnant_steps == MAX_STAGNANT_STEPS)
            {
                derivatives = true;
                report = self.assemble_current(method, pseudo, true, scaled_step)?;
            }
            if method == NcpMethod::FischerBurmeister
                && (report.scaled_residual.max(report.relative_mass_imbalance)
                    <= self.options.ncp_switch_residual
                    || self.residual_converged(&report))
            {
                method = NcpMethod::Min;
                report = self.assemble_current(method, pseudo, true, scaled_step)?;
            }
            if method == NcpMethod::Min {
                if !self.verify && step_computed && converged(&report, self.options) {
                    // This exit has the current Jacobian but no direction yet.
                    // A failed optional solve leaves the certified state intact.
                    if self.iteration < final_iteration
                        && self.wants_correction()
                        && let Ok(direction) = self.direction()
                        && let Some(improved) = self
                            .refine_endpoint(&direction, step_norm(&self.state, &direction, 1.0))
                    {
                        return Ok(improved);
                    }
                    return Ok(report);
                }
                if report.scaled_residual == 0.0
                    && report.relative_mass_imbalance == 0.0
                    && (!self.verify || self.eval.residual.iter().all(|&r| r == 0.0))
                {
                    return Ok(ConvergenceReport {
                        scaled_step: 0.0,
                        ..report
                    });
                }
            }
            // The previous displacement may have been damped, and a cached
            // LU can belong to a different step. Check the actual endpoint
            // before the update limit. A check does not move the state.
            let checked = if self.verify && self.residual_converged(&report) {
                debug_assert!(derivatives);
                self.numeric = None;
                let direction = self.direction().map_err(|reason| Failure {
                    reason,
                    report: report.clone(),
                })?;
                if direction.len() != self.state.len() {
                    return Err(Failure {
                        reason: "missing current Newton direction".into(),
                        report,
                    });
                }
                report.scaled_step = step_norm(&self.state, &direction, 1.0);
                if converged(&report, self.options) {
                    return Ok(report);
                }
                Some(direction)
            } else {
                None
            };
            if self.iteration >= final_iteration || stagnant_steps == MAX_STAGNANT_STEPS {
                let reason = if self.iteration >= final_iteration {
                    "Newton iteration limit reached"
                } else {
                    "Newton merit function stalled"
                };
                return Err(Failure {
                    reason: reason.into(),
                    report,
                });
            }
            let available = if derivatives {
                checked
            } else {
                let cached = self.cached_direction();
                if cached.is_none() {
                    derivatives = true;
                    report = self.assemble_current(method, pseudo, true, scaled_step)?;
                }
                cached
            };
            let mut direction = match available.map_or_else(|| self.direction(), Ok) {
                Ok(direction) => direction,
                Err(_) if self.system.has_active() => {
                    // The other generalized derivative can supply a pivot without changing the state.
                    method = match method {
                        NcpMethod::Min => NcpMethod::FischerBurmeister,
                        NcpMethod::FischerBurmeister => NcpMethod::Min,
                    };
                    report = self.assemble_current(method, pseudo, true, scaled_step)?;
                    self.direction().map_err(|reason| Failure {
                        reason,
                        report: report.clone(),
                    })?
                }
                Err(reason) => return Err(Failure { reason, report }),
            };
            let mut full_step = step_norm(&self.state, &direction, 1.0);
            if !self.verify
                && method == NcpMethod::Min
                && self.residual_converged(&report)
                && full_step <= self.options.relative_tolerance
            {
                // The iteration limit above allows one more update, including
                // the optional refinement. No new direction is computed.
                // On an active system target explicit requests for near-roundoff
                // continuity. Keep the existing passive and balance policies.
                let tolerance = if self.system.has_active() {
                    self.options.continuity_tolerance
                } else {
                    self.options.relative_tolerance
                };
                if (near_roundoff(tolerance) || self.wants_correction())
                    && matches!(self.time, TimeTerm::Implicit { .. })
                    && pseudo.is_none()
                    && let Some(improved) = self.refine_endpoint(&direction, full_step)
                {
                    return Ok(improved);
                }
                return Ok(ConvergenceReport {
                    scaled_step: full_step,
                    ..report
                });
            }
            let mut alpha = self.accepted_step(&direction, pseudo, method);
            if alpha.is_none() && self.used_cached_direction {
                self.trial.interrupt();
                self.numeric = None;
                if !derivatives {
                    report = self.assemble_current(method, pseudo, true, scaled_step)?;
                }
                direction = self.direction().map_err(|reason| Failure {
                    reason,
                    report: report.clone(),
                })?;
                full_step = step_norm(&self.state, &direction, 1.0);
                alpha = self.accepted_step(&direction, pseudo, method);
            }
            // Both residual requests hold and only the step request is open. The line search then
            // compares rounding noise: take the full step if those requests still hold after it.
            // Nothing is accepted here, the next direction must meet the unchanged step request.
            if alpha.is_none()
                && method == NcpMethod::Min
                && pseudo.is_none()
                && matches!(self.time, TimeTerm::Implicit { .. })
                && near_roundoff(self.options.continuity_tolerance)
                && self.residual_converged(&report)
                && self.full_step_keeps_residuals(&direction)
            {
                alpha = Some(1.0);
            }
            let alpha = alpha.ok_or_else(|| Failure {
                reason: "line search could not reduce scaled residual within the pressure domain"
                    .into(),
                report,
            })?;
            if alpha < 1.0 {
                self.trial.interrupt();
            }
            scaled_step = alpha * full_step;
            step_computed = true;
            std::mem::swap(&mut self.state, &mut self.trial_state);
            self.iteration += 1;
            if pseudo.is_none() {
                let previous = squared_norm(&self.eval.residual);
                let current = squared_norm(&self.trial_eval.residual);
                if current > MIN_MODIFIED_NEWTON_CONTRACTION_SQUARED * previous {
                    self.trial.interrupt();
                    self.numeric = None;
                }
                stagnant_steps = if current >= previous * (1.0 - STAGNANT_PROGRESS) {
                    stagnant_steps + 1
                } else {
                    0
                };
            }
        }
    }

    fn wants_correction(&self) -> bool {
        self.refine
            && self.system.pattern.as_ref().is_some_and(|pattern| {
                scaling::above_roundoff(
                    pattern,
                    &self.eval.jacobian,
                    &self.state,
                    &self.eval.residual,
                )
            })
    }

    /// Try the already available direction once before returning a converged
    /// implicit state. Reassemble the full Jacobian for the endpoint.
    fn refine_endpoint(&mut self, direction: &[f64], mut step: f64) -> Option<ConvergenceReport> {
        let n = self.system.pressure_count;
        let floor = self.system.pressure_floor();
        if positive_step(&self.state[..n], &direction[..n], floor) < 1.0 {
            return None;
        }
        for (i, ((target, &start), &dx)) in self
            .trial_state
            .iter_mut()
            .zip(&self.state)
            .zip(direction)
            .enumerate()
        {
            *target = start + dx;
            if !target.is_finite() || (i < n && *target <= floor) {
                return None;
            }
            step = step.max((*target - start).abs() / start.abs().max(1.0));
        }
        if self.trial_state == self.state || step > self.options.relative_tolerance {
            return None;
        }
        #[cfg(test)]
        tests::JACOBIAN_ASSEMBLIES.with(|count| count.set(count.get() + 1));
        self.system
            .assemble_with_modes(
                &self.trial_state,
                self.time,
                None,
                true,
                ActiveAssembly {
                    method: NcpMethod::Min,
                    floating: &self.floating,
                },
                &mut self.trial_eval,
            )
            .ok()?;
        let report = self
            .system
            .report(&self.trial_eval, self.iteration + 1, step);
        if !converged(&report, self.options)
            || !improves_merit(&self.eval.residual, &self.trial_eval.residual)
        {
            return None;
        }
        if self.system.has_active() {
            // The trial was assembled with the current anchors. It must still
            // select them, and preserve even coincident device boundaries.
            if self.floating_at(&self.trial_state).ok()? != self.floating {
                return None;
            }
            let modes = self.read_modes?;
            if modes(&self.state)? != modes(&self.trial_state)? {
                return None;
            }
        }
        self.iteration += 1;
        std::mem::swap(&mut self.state, &mut self.trial_state);
        std::mem::swap(&mut self.eval, &mut self.trial_eval);
        Some(report)
    }

    fn direction(&mut self) -> Result<Vec<f64>, FailureReason> {
        self.used_cached_direction = false;
        let system = self.system;
        let Some(pattern) = &system.pattern else {
            return Ok(vec![]);
        };
        if self.symbolic.is_none() {
            return Ok(vec![]);
        }
        if self.system.has_active()
            && let Some(column) = pattern.col_offsets().windows(2).position(|bounds| {
                self.eval.jacobian[bounds[0]..bounds[1]]
                    .iter()
                    .all(|&value| value == 0.0)
            })
        {
            // A provisionally blocked island can make the current generalized
            // Jacobian singular. Leave this expected case to globalization.
            let name = self.system.unknown_label(column);
            return Err(FailureReason::ZeroColumn(name.to_owned()));
        }
        if let Some(direction) = self.cached_direction() {
            return Ok(direction);
        }
        let symbolic = self.symbolic.as_ref().expect("checked symbolic factors");
        let rhs: Vec<_> = self.eval.residual.iter().map(|value| -value).collect();
        self.factorizations += 1;
        let factors = FaerSparseLu
            .factorize(symbolic, pattern, &self.eval.jacobian)
            .map_err(|error| match error {
                SparseError::NumericBreakdown | SparseError::StructuralSingularity { .. } => {
                    format!(
                        "{error}; {}",
                        self.system
                            .active_jacobian_rank(pattern, &self.eval.jacobian),
                    )
                }
                _ => error.to_string(),
            })?;
        let result = FaerSparseLu
            .solve(&factors, &rhs)
            .map_err(|error| FailureReason::Other(error.to_string()));
        if self.reuse_numeric && result.is_ok() {
            #[cfg(feature = "c12-prefix")]
            let factors = std::sync::Arc::new(factors);
            self.numeric = Some(factors);
        }
        result
    }

    fn cached_direction(&mut self) -> Option<Vec<f64>> {
        let numeric = self.numeric.as_ref()?;
        let rhs: Vec<_> = self.eval.residual.iter().map(|value| -value).collect();
        if let Ok(direction) = FaerSparseLu.solve(numeric, &rhs) {
            self.used_cached_direction = true;
            return Some(direction);
        }
        self.trial.interrupt();
        self.numeric = None;
        None
    }

    fn residual_converged(&self, report: &ConvergenceReport) -> bool {
        report.scaled_residual <= self.options.relative_tolerance
            && report.relative_mass_imbalance <= self.options.continuity_tolerance
    }

    fn accepted_step(
        &mut self,
        direction: &[f64],
        pseudo: Option<PseudoTime<'_>>,
        method: NcpMethod,
    ) -> Option<f64> {
        let baseline = squared_norm(&self.eval.residual);
        let count = self.system.pressure_count;
        let floor = self.system.pressure_floor();
        let mut alpha = positive_step(&self.state[..count], &direction[..count], floor);
        for _ in 0..MAX_BACKTRACKS {
            for ((target, &current), &delta) in
                self.trial_state.iter_mut().zip(&self.state).zip(direction)
            {
                *target = current + alpha * delta;
            }
            if alpha > 0.0
                && self.trial_state.iter().all(|value| value.is_finite())
                && self.trial_state[..count]
                    .iter()
                    .all(|&pressure| pressure > floor)
                && self.assemble_trial(pseudo, method, alpha)
                && squared_norm(&self.trial_eval.residual)
                    <= baseline * (1.0 - 2.0 * ARMIJO * alpha)
            {
                return Some(alpha);
            }
            alpha *= 0.5;
        }
        None
    }

    fn assemble_trial(
        &mut self,
        pseudo: Option<PseudoTime<'_>>,
        method: NcpMethod,
        alpha: f64,
    ) -> bool {
        let mut assemble = |derivatives| {
            self.system
                .assemble_with_modes(
                    &self.trial_state,
                    self.time,
                    pseudo,
                    derivatives,
                    ActiveAssembly {
                        method,
                        floating: &self.floating,
                    },
                    &mut self.trial_eval,
                )
                .is_ok()
        };
        let predicted = if self.trial.target == self.iteration + 1
            && self.used_cached_direction
            && alpha == 1.0
            && pseudo.is_none()
            && method == NcpMethod::Min
        {
            #[cfg(feature = "d14-timings")]
            let _cost = crate::timings::scope("newton_predicted_trial");
            #[cfg(test)]
            tests::JACOBIAN_ASSEMBLIES.with(|count| count.set(count.get() + 1));
            let success = assemble(true);
            if !success {
                self.trial.interrupt();
            }
            success
        } else {
            false
        };
        if predicted {
            return true;
        }
        // A derivative may fail at an otherwise legal Armijo probe.
        // Retry this very point through the reference residual path.
        #[cfg(test)]
        tests::SCALAR_TRIALS.with(|count| count.set(count.get() + 1));
        assemble(false)
    }

    fn full_step_keeps_residuals(&mut self, direction: &[f64]) -> bool {
        let count = self.system.pressure_count;
        let floor = self.system.pressure_floor();
        if positive_step(&self.state[..count], &direction[..count], floor) < 1.0 {
            return false;
        }
        for ((target, &current), &delta) in
            self.trial_state.iter_mut().zip(&self.state).zip(direction)
        {
            *target = current + delta;
        }
        let assembly = ActiveAssembly {
            method: NcpMethod::Min,
            floating: &self.floating,
        };
        self.trial_state.iter().all(|value| value.is_finite())
            && self
                .system
                .assemble_with_modes(
                    &self.trial_state,
                    self.time,
                    None,
                    false,
                    assembly,
                    &mut self.trial_eval,
                )
                .is_ok()
            && self.residual_converged(&self.system.report(&self.trial_eval, self.iteration, 0.0))
    }

    pub fn steady_residual(&mut self) -> Option<(f64, ConvergenceReport)> {
        let method = if self.system.has_active() {
            NcpMethod::FischerBurmeister
        } else {
            NcpMethod::Min
        };
        let report = self.assemble_current(method, None, false, 0.0).ok()?;
        Some((squared_norm(&self.eval.residual), report))
    }
}

fn converged(report: &ConvergenceReport, options: &SolverOptions) -> bool {
    report.scaled_residual <= options.relative_tolerance
        && report.relative_mass_imbalance <= options.continuity_tolerance
        && report.scaled_step <= options.relative_tolerance
}

fn positive_step(pressures: &[f64], delta: &[f64], floor: f64) -> f64 {
    pressures
        .iter()
        .zip(delta)
        .filter(|&(_, &direction)| direction < 0.0)
        .map(|(&pressure, &direction)| 0.99 * (pressure - floor) / -direction)
        .fold(1.0, f64::min)
}

fn step_norm(state: &[f64], delta: &[f64], alpha: f64) -> f64 {
    state
        .iter()
        .zip(delta)
        .map(|(&value, &direction)| alpha * direction.abs() / value.abs().max(1.0))
        .fold(0.0, f64::max)
}

// Do not accept a last correction on a zero, underflowed or nonfinite merit.
fn improves_merit(before: &[f64], after: &[f64]) -> bool {
    let baseline = squared_norm(before);
    let trial = squared_norm(after);
    baseline.is_normal() && trial.is_finite() && trial <= baseline * (1.0 - 2.0 * ARMIJO)
}

fn squared_norm(residual: &[f64]) -> f64 {
    residual.iter().map(|value| value * value).sum()
}

fn unavailable_report() -> ConvergenceReport {
    unavailable_report_at(0)
}

fn unavailable_report_at(iterations: u32) -> ConvergenceReport {
    ConvergenceReport {
        iterations,
        scaled_residual: f64::INFINITY,
        relative_mass_imbalance: f64::INFINITY,
        scaled_step: f64::INFINITY,
        worst_equation: "residual cannot be evaluated".into(),
        worst_residual: None,
    }
}

#[cfg(test)]
mod tests;
