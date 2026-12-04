//! Sparse Newton with a positivity-limited Armijo line search.

use crate::assembly::system::{Evaluation, PseudoTime, System, TimeTerm};
use crate::linalg::{FaerSparseLu, FaerSymbolicLu, SparseSolver};
use crate::options::SolverOptions;
use crate::result::ConvergenceReport;

use super::{WarmStart, init, ptc};

const ARMIJO: f64 = 1e-4;
const MAX_BACKTRACKS: usize = 32;
const STAGNANT_PROGRESS: f64 = 1e-3;
const MAX_STAGNANT_STEPS: u32 = 3;

pub(super) struct Failure {
    pub reason: String,
    pub report: ConvergenceReport,
}

pub(super) struct Newton<'a, 'system> {
    pub system: &'system System<'a>,
    pub options: &'system SolverOptions,
    pub state: Vec<f64>,
    pub iteration: u32,
    symbolic: Option<FaerSymbolicLu>,
    eval: Evaluation,
    trial_eval: Evaluation,
    trial_state: Vec<f64>,
}

pub(super) fn solve(
    system: &System<'_>,
    warm: Option<&WarmStart>,
    options: &SolverOptions,
) -> Result<(Vec<f64>, ConvergenceReport), Failure> {
    let symbolic = system
        .pattern
        .as_ref()
        .map(|pattern| FaerSparseLu.analyze(pattern))
        .transpose()
        .map_err(|error| Failure {
            reason: error.to_string(),
            report: unavailable_report(),
        })?;
    let mut solver = Newton {
        system,
        options,
        state: init::initial_state(system, symbolic.as_ref(), warm),
        symbolic,
        iteration: 0,
        eval: system.evaluation(),
        trial_eval: system.evaluation(),
        trial_state: vec![0.0; system.dimension()],
    };
    let mut attempt = solver.stage(None, options.max_iterations);
    if attempt.is_err() && warm.is_some() && solver.iteration < options.max_iterations {
        solver.state = init::initial_state(system, solver.symbolic.as_ref(), None);
        attempt = solver.stage(None, options.max_iterations);
    }
    let report = match attempt {
        Ok(report) => report,
        Err(failure) if solver.iteration < options.max_iterations => {
            ptc::recover(&mut solver, failure)?
        }
        Err(failure) => return Err(failure),
    };
    Ok((solver.state, report))
}

impl Newton<'_, '_> {
    pub fn stage(
        &mut self,
        pseudo: Option<PseudoTime<'_>>,
        limit: u32,
    ) -> Result<ConvergenceReport, Failure> {
        let mut scaled_step = 0.0;
        let mut stagnant_steps = 0;
        let final_iteration = self
            .iteration
            .saturating_add(limit)
            .min(self.options.max_iterations);
        loop {
            self.system
                .assemble(&self.state, TimeTerm::Steady, pseudo, true, &mut self.eval)
                .map_err(|reason| Failure {
                    reason,
                    report: unavailable_report_at(self.iteration),
                })?;
            let report = self.system.report(&self.eval, self.iteration, scaled_step);
            if converged(&report, self.options) {
                return Ok(report);
            }
            if report.scaled_residual == 0.0 && report.relative_mass_imbalance == 0.0 {
                return Ok(ConvergenceReport {
                    scaled_step: 0.0,
                    ..report
                });
            }
            if self.iteration >= final_iteration {
                return Err(Failure {
                    reason: "Newton iteration limit reached".into(),
                    report,
                });
            }
            let direction = self.direction().map_err(|reason| Failure {
                reason,
                report: report.clone(),
            })?;
            if self.residual_converged(&report)
                && step_norm(&self.state, &direction, 1.0) <= self.options.relative_tolerance
            {
                return Ok(ConvergenceReport {
                    scaled_step: step_norm(&self.state, &direction, 1.0),
                    ..report
                });
            }
            let alpha = self
                .accepted_step(&direction, pseudo)
                .ok_or_else(|| Failure {
                    reason:
                        "line search could not reduce scaled residual within the pressure domain"
                            .into(),
                    report,
                })?;
            scaled_step = step_norm(&self.state, &direction, alpha);
            std::mem::swap(&mut self.state, &mut self.trial_state);
            self.iteration += 1;
            if pseudo.is_none() {
                let previous = squared_norm(&self.eval.residual);
                let current = squared_norm(&self.trial_eval.residual);
                stagnant_steps = if current >= previous * (1.0 - STAGNANT_PROGRESS) {
                    stagnant_steps + 1
                } else {
                    0
                };
                if stagnant_steps == MAX_STAGNANT_STEPS {
                    let report = self
                        .system
                        .report(&self.trial_eval, self.iteration, scaled_step);
                    if converged(&report, self.options) {
                        return Ok(report);
                    }
                    return Err(Failure {
                        reason: "Newton merit function stalled".into(),
                        report,
                    });
                }
            }
        }
    }

    fn direction(&self) -> Result<Vec<f64>, String> {
        let (Some(pattern), Some(symbolic)) = (&self.system.pattern, &self.symbolic) else {
            return Ok(vec![]);
        };
        let factors = FaerSparseLu
            .factorize(symbolic, pattern, &self.eval.jacobian)
            .map_err(|error| error.to_string())?;
        let rhs: Vec<_> = self.eval.residual.iter().map(|value| -value).collect();
        FaerSparseLu
            .solve(&factors, &rhs)
            .map_err(|error| error.to_string())
    }

    fn residual_converged(&self, report: &ConvergenceReport) -> bool {
        report.scaled_residual <= self.options.relative_tolerance
            && report.relative_mass_imbalance <= self.options.continuity_tolerance
    }

    fn accepted_step(&mut self, direction: &[f64], pseudo: Option<PseudoTime<'_>>) -> Option<f64> {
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
                    .assemble(
                        &self.trial_state,
                        TimeTerm::Steady,
                        pseudo,
                        false,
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

    pub fn steady_residual(&mut self) -> Option<(f64, ConvergenceReport)> {
        self.system
            .assemble(&self.state, TimeTerm::Steady, None, false, &mut self.eval)
            .ok()?;
        Some((
            squared_norm(&self.eval.residual),
            self.system.report(&self.eval, self.iteration, 0.0),
        ))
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
        let system =
            System::prepare(&network, &structure, &config, &ModelOptions::default()).unwrap();
        let options = SolverOptions::default();
        let symbolic = Some(
            FaerSparseLu
                .analyze(system.pattern.as_ref().unwrap())
                .unwrap(),
        );
        // Start deliberately away from the steady solution, with low pressure and reversed flow.
        let mut solver = Newton {
            system: &system,
            options: &options,
            state: vec![0.4, -0.5],
            iteration: 0,
            symbolic,
            eval: system.evaluation(),
            trial_eval: system.evaluation(),
            trial_state: vec![0.0; system.dimension()],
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
