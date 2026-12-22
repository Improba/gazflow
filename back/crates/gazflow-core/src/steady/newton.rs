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
const MAX_REUSED_SCALE_RATIO: f64 = 1.25;
const MIN_MODIFIED_NEWTON_CONTRACTION_SQUARED: f64 = 0.25;
const ZERO_COLUMN: &str = "zero Jacobian column";

pub(crate) struct Failure {
    pub reason: String,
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
    used_cached_direction: bool,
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
                    reason: format!("final stationary Jacobian at station operating point: {reason}"),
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
            reason: error.to_string(),
            report: unavailable_report(),
        })
}

#[derive(Clone, Copy)]
pub(crate) struct LinearizationContext {
    pub seconds: f64,
    pub model: ModelOptions,
    pub pressure_ref: f64,
    pub flow_ref: f64,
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
    numeric: Option<Numerical>,
    context: Option<LinearizationContext>,
    fixed_bypasses: Vec<FixedStationBypass>,
    buffers: EvaluationBuffers,
}

pub(crate) struct SolvedStep {
    pub state: Vec<f64>,
    pub report: ConvergenceReport,
    pub balances: CellBalance,
    pub factorizations: u32,
    pub floating: FloatingState,
}

impl TransientLinearCache {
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

pub(crate) fn solve_step(
    system: &System<'_>,
    seed: Vec<f64>,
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
        cache.numeric = None;
        cache.context = None;
    }
    let mut solver = Newton::new(
        system,
        options,
        cache.symbolic.take(),
        time,
        seed,
        cache.buffers.take(system),
    );
    solver.read_modes = Some(read_modes);
    solver.step_start = solver.state[..system.pressure_count].to_vec();
    // Branch-selecting laws need the current derivative. Explicit GasLib bypasses
    // have an affine pressure row, independent of flow and the NCP method.
    let fixed_bypasses = system.fixed_bypasses();
    solver.reuse_numeric = fixed_bypasses.is_some();
    if solver.reuse_numeric
        && fixed_bypasses.as_ref() == Some(&cache.fixed_bypasses)
        && cache
            .context
            .is_some_and(|origin| origin.compatible_with(context))
    {
        solver.numeric = cache.numeric.take();
    } else {
        cache.numeric = None;
        cache.context = None;
    }
    let mut result = solver.stage(None, options.max_iterations);
    if matches!(&result, Err(failure) if failure.reason.starts_with(ZERO_COLUMN)) {
        // A closed regulator as the only supply of a zone without storage that carries a
        // demand: the active set must change before the zone pressure enters the Jacobian.
        // Nodal pseudo-time moves that pressure; the accepted state satisfies the undamped
        // implicit equations, as in the stationary continuation.
        solver.numeric = None;
        solver.reuse_numeric = false;
        result = solver.globalize(result);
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
            reason: format!("final implicit Jacobian at station operating point: {reason}"),
            report: report.clone(),
        })?;
    }
    if solver.numeric.is_some() && solver.factorizations > 0 {
        cache.context = Some(context);
    }
    cache.fixed_bypasses = fixed_bypasses.unwrap_or_default();
    cache.numeric = solver.numeric.take();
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
            used_cached_direction: false,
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

    fn floating_at(&self, state: &[f64]) -> Result<FloatingState, String> {
        // An island with neither pressure reference, nor mass transfer, nor stored gas has a
        // free pressure level. Stationary: keep the current iterate. Implicit step: the
        // zero-volume limit of its mass balance keeps the pressure of the start of the step.
        if !self.system.has_active() {
            return Ok(FloatingState::default());
        }
        let points = &self.system.points;
        let tolerance = self.options.continuity_tolerance;
        let links = self.system.active_connectivity(state, tolerance)?;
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
                    points[point_index].id.as_str(),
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
                self.step_start[column] + self.system.closed_zone_shift(&trial, &inside)?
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
                reason,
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
                reason,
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
                self.system.report(&self.eval, self.iteration, scaled_step)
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
                if step_computed && converged(&report, self.options) {
                    return Ok(report);
                }
                if report.scaled_residual == 0.0 && report.relative_mass_imbalance == 0.0 {
                    return Ok(ConvergenceReport {
                        scaled_step: 0.0,
                        ..report
                    });
                }
            }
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
            let cached = if derivatives {
                None
            } else {
                let cached = self.cached_direction();
                if cached.is_none() {
                    derivatives = true;
                    report = self.assemble_current(method, pseudo, true, scaled_step)?;
                }
                cached
            };
            let mut direction = match cached.map_or_else(|| self.direction(), Ok) {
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
            if method == NcpMethod::Min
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
                if near_roundoff(tolerance)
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
            scaled_step = alpha * full_step;
            step_computed = true;
            std::mem::swap(&mut self.state, &mut self.trial_state);
            self.iteration += 1;
            if pseudo.is_none() {
                let previous = squared_norm(&self.eval.residual);
                let current = squared_norm(&self.trial_eval.residual);
                if current > MIN_MODIFIED_NEWTON_CONTRACTION_SQUARED * previous {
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

    fn direction(&mut self) -> Result<Vec<f64>, String> {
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
            return Err(format!("{ZERO_COLUMN} for {name} in the current active set"));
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
            .map_err(|error| error.to_string());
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
                && self
                    .system
                    .assemble_with_modes(
                        &self.trial_state,
                        self.time,
                        pseudo,
                        false,
                        ActiveAssembly {
                            method,
                            floating: &self.floating,
                        },
                        &mut self.trial_eval,
                    )
                    .is_ok()
                && squared_norm(&self.trial_eval.residual)
                    <= baseline * (1.0 - 2.0 * ARMIJO * alpha)
            {
                return Some(alpha);
            }
            alpha *= 0.5;
        }
        None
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
mod tests {
    use super::*;
    use crate::assembly::structure;
    use crate::gas::composition::{Component, Composition};
    use crate::gas::eos::IdealGas;
    use crate::network::{Network, SimulationConditions};
    use crate::options::ModelOptions;
    use crate::steady::SteadyConfig;
    use crate::units::Temperature;
    use serde_json::json;

    thread_local! {
        pub(super) static JACOBIAN_ASSEMBLIES: std::cell::Cell<u32> =
            const { std::cell::Cell::new(0) };
    }

    #[test]
    fn a_cached_transient_factor_uses_one_fresh_jacobian() {
        use crate::options::EosModel;
        use crate::result::{EosEvaluation, Fingerprint, ModelStamp};
        use crate::transient::{TransientConfig, TransientStepper, initial_state};
        use crate::units::MassFlow;

        let (network, mut conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"sink", "kind":"exit", "elevation_m":0.0}
                ],
                "edges": [
                    {"kind":"pipe", "id":"a", "from":"source", "to":"sink", "length_m":1_000.0,
                     "diameter_m":0.75, "roughness_m":0.0001}
                ]
            }, {
                "pressure_pa_abs":{"source":6000000.0},
                "mass_injection_kg_s":{"sink":-50.0}
            }]))
            .unwrap();
        let stamp = |conditions: &SimulationConditions| {
            ModelStamp::new(
                ModelOptions {
                    eos: EosModel::IdealGas,
                    ..Default::default()
                },
                SolverOptions::default(),
                Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
                Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
                EosEvaluation::Direct,
            )
            .unwrap()
        };
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config = TransientConfig::new(SteadyConfig::new(
            &gas,
            &composition,
            Temperature::from_kelvin(288.0).unwrap(),
        ));
        let stationary = crate::steady::solve(
            &network,
            &conditions,
            &config.hydraulic,
            None,
            stamp(&conditions),
        )
        .unwrap();
        let initial = initial_state(&network, &config, &stationary).unwrap();
        let mut stepper = TransientStepper::new(&network, &config);
        conditions.mass_injection_kg_s.insert(
            "sink".into(),
            MassFlow::from_kg_per_second(-50.1).unwrap(),
        );
        let first = stepper
            .euler(&conditions, &initial, 60.0, stamp(&conditions))
            .unwrap();
        assert!(first.values().numeric_factorizations > 0);
        conditions.mass_injection_kg_s.insert(
            "sink".into(),
            MassFlow::from_kg_per_second(-50.2).unwrap(),
        );
        JACOBIAN_ASSEMBLIES.with(|count| count.set(0));
        let second = stepper
            .euler(&conditions, &first.values().state, 60.0, stamp(&conditions))
            .unwrap();
        assert_eq!(second.values().numeric_factorizations, 0);
        assert_eq!(JACOBIAN_ASSEMBLIES.with(|count| count.get()), 1);
    }

    #[test]
    fn pseudo_time_recovers_and_checks_the_undamped_equations() {
        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"sink", "kind":"exit", "elevation_m":0.0}
                ],
                "edges": [
                    {"kind":"pipe", "id":"a", "from":"source", "to":"sink", "length_m":25000.0,
                     "diameter_m":0.75, "roughness_m":0.0001}
                ]
            }, {
                "pressure_pa_abs":{"source":6000000.0},
                "mass_injection_kg_s":{"sink":-50.0}
            }]))
            .unwrap();
        let structure = structure::build(&network, &conditions).unwrap();
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config =
            SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        let system = System::prepare(
            &network,
            &structure,
            &config,
            &ModelOptions::default(),
            &conditions,
        )
        .unwrap();
        let options = SolverOptions::default();
        let symbolic = Some(
            FaerSparseLu
                .analyze(system.pattern.as_ref().unwrap())
                .unwrap(),
        );
        // Start deliberately away from the steady solution, with low pressure and reversed flow.
        let mut solver = Newton {
            time: TimeTerm::Steady,
            read_modes: None,
            numeric: None,
            reuse_numeric: false,
            used_cached_direction: false,
            factorizations: 0,
            system: &system,
            options: &options,
            state: vec![0.4, -0.5],
            iteration: 0,
            floating: FloatingState::default(),
            symbolic,
            eval: system.evaluation(),
            trial_eval: system.evaluation(),
            trial_state: vec![0.0; system.dimension()],
            step_start: Vec::new(),
        };
        let report = ptc::recover(
            &mut solver,
            Failure {
                reason: "forced globalization".into(),
                report: unavailable_report(),
            },
        )
        .unwrap_or_else(|failure| panic!("{}", failure.reason));
        assert!(report.iterations > 0);
        let (_, unchecked) = solver.steady_residual().unwrap();
        assert!(converged(&unchecked, &options));
        assert!((solver.state[1] - 1.0).abs() <= options.continuity_tolerance);
    }

    #[test]
    fn pseudo_time_can_open_a_blocked_loaded_zone_without_restarting_cold() {
        let (network, conditions): (Network, SimulationConditions) = serde_json::from_value(json!([{
            "nodes": [
                {"id":"source", "kind":"entry", "elevation_m":0.0},
                {"id":"middle", "kind":"interior", "elevation_m":0.0},
                {"id":"exit", "kind":"exit", "elevation_m":0.0}
            ],
            "edges": [
                {"kind":"regulator", "id":"a", "from":"source", "to":"middle", "pressure_set_pa_abs":3000000.0},
                {"kind":"regulator", "id":"b", "from":"middle", "to":"exit", "pressure_set_pa_abs":3500000.0}
            ]
        }, {
            "pressure_pa_abs":{"source":7000000.0},
            "mass_injection_kg_s":{"exit":-3.0}
        }])).unwrap();
        let structure = structure::build(&network, &conditions).unwrap();
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config =
            SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        let system = System::prepare(
            &network,
            &structure,
            &config,
            &ModelOptions::default(),
            &conditions,
        )
        .unwrap();
        let options = SolverOptions::default();
        let symbolic = Some(
            FaerSparseLu
                .analyze(system.pattern.as_ref().unwrap())
                .unwrap(),
        );
        let warm = WarmStart {
            pressure_pa_abs: [("middle".into(), 7_500_000.0), ("exit".into(), 3_500_000.0)].into(),
            mass_flow_kg_s: [("a".into(), 0.0), ("b".into(), 3.0)].into(),
            ..WarmStart::default()
        };
        let mut solver = Newton {
            time: TimeTerm::Steady,
            read_modes: None,
            numeric: None,
            reuse_numeric: false,
            used_cached_direction: false,
            factorizations: 0,
            system: &system,
            options: &options,
            state: init::initial_state(&system, symbolic.as_ref(), Some(&warm)),
            iteration: 0,
            floating: FloatingState::default(),
            symbolic,
            eval: system.evaluation(),
            trial_eval: system.evaluation(),
            trial_state: vec![0.0; system.dimension()],
            step_start: Vec::new(),
        };
        let attempt = solver.stage(None, options.max_iterations);
        let report = solver
            .globalize(attempt)
            .unwrap_or_else(|failure| panic!("{}", failure.reason));
        assert!(converged(&report, &options));
        assert!(report.iterations > 0);
        for point in ["middle", "exit"] {
            let column = system
                .points
                .iter()
                .find(|candidate| candidate.id == point)
                .unwrap()
                .column
                .unwrap();
            assert!((solver.state[column] * system.pressure_ref - 3_000_000.0).abs() < 0.1);
        }
    }

    #[test]
    fn refinement_requires_a_measurable_decrease_in_merit() {
        assert!(improves_merit(&[1.0], &[0.0]));
        assert!(!improves_merit(&[1.0], &[1.0]));
        assert!(!improves_merit(&[1.0], &[f64::NAN]));
        assert!(!improves_merit(&[f64::MAX], &[1.0]));
        assert!(!improves_merit(&[1e-160], &[0.0]));
        assert!(!improves_merit(&[1e-200], &[0.0]));
    }

    #[test]
    fn implicit_refinement_keeps_a_converged_state_when_the_trial_is_worse() {
        use crate::elements::pipe::PipeFriction;
        use crate::transient::{TransientConfig, TransientState, integrator::StageScheme};

        let (network, conditions, previous): (Network, SimulationConditions, TransientState) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"a","kind":"entry","elevation_m":0.0},
                    {"id":"b","kind":"exit","elevation_m":0.0}
                ],
                "edges": [
                    {"kind":"pipe","id":"p","from":"a","to":"b","length_m":200.0,
                    "diameter_m":0.6,"roughness_m":0.0}
                ]
            }, {"pressure_pa_abs":{"a":3e6}}, {
                "pressure_pa_abs":{"a":3e6,"b":3e6},
                "element_inlet_flow_kg_s":{"p":0.0},
                "pipes":{"p":[
                    {"pressure_pa_abs":3e6,"density_kg_m3":20.0,"mass_flow_kg_s":0.0},
                    {"pressure_pa_abs":3e6,"density_kg_m3":20.0,"mass_flow_kg_s":0.0}
                ]}
            }]))
            .unwrap();
        let gas = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
        let mix = Composition::pure(Component::Methane);
        let mut hydraulic = SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(300.0).unwrap());
        hydraulic.friction = Some(PipeFriction::Frictionless);
        let config = TransientConfig::new(hydraulic);
        let topology = structure::build_transient(&network, &conditions, false).unwrap();
        let system = System::prepare_transient(
            &network,
            &topology,
            &config,
            &ModelOptions::default(),
            &conditions,
            &previous,
            None,
            None,
        )
        .unwrap();
        let (mut seed, old) = system.transient_seed(&previous).unwrap();
        let forcing = system
            .transient_forcing(&old, 30., StageScheme::Euler, None)
            .unwrap();
        let inlet = system.pressure_count;
        let error = 8.0 * f64::EPSILON;
        seed[inlet] = error;
        for (tolerance, expected_steps) in [
            (1e-8, 0),
            (65.0 * f64::EPSILON, 0),
            (64.0 * f64::EPSILON, 1),
        ] {
            let options = SolverOptions {
                relative_tolerance: tolerance,
                max_iterations: 1,
                ..Default::default()
            };
            let symbolic = analyze(&system).unwrap_or_else(|e| panic!("{}", e.reason));
            let mut solver = Newton::new(
                &system,
                &options,
                symbolic,
                TimeTerm::Implicit { forcing: &forcing },
                seed.clone(),
                None,
            );
            let report = solver
                .stage(None, 1)
                .unwrap_or_else(|e| panic!("{}", e.reason));
            assert!(converged(&report, &options));
            assert_eq!(report.iterations, expected_steps);
            assert_eq!(solver.factorizations, 1);
            if expected_steps == 0 {
                assert_eq!(solver.state, seed);
                continue;
            }
            assert!(solver.state[inlet].abs() < error);
            let accepted = solver.state.clone();
            let residual = solver.eval.residual.clone();
            let mut wrong = vec![0.0; seed.len()];
            wrong[inlet] = error;
            assert!(solver.refine_endpoint(&wrong, error).is_none());
            assert_eq!(solver.state, accepted);
            assert_eq!(solver.eval.residual, residual);
        }
    }

    #[test]
    fn line_search_limits_a_negative_pressure_trial() {
        let pressure = [1.0, 0.1];
        let direction = [-20.0, -0.5];
        let floor = 0.01;
        let alpha = positive_step(&pressure, &direction, floor);
        assert!(alpha < 0.05);
        assert!(
            pressure
                .iter()
                .zip(direction)
                .all(|(&p, d)| p + alpha * d > floor)
        );
    }
}
