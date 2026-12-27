use std::sync::Arc;

#[cfg(feature = "c12-prefix")]
use gazflow_core::transient::prefix::C12Prefix;
use gazflow_core::{
    network::{Network, NodeKind},
    units::{MassFlow, Pressure},
};
use serde::Serialize;

use super::{Quantity, Request, Trial, check, invalid};
use crate::{Result, StudyError, TransientInput, fingerprint};

/// Indices into Report.trials, including unsuccessful probes and rejected corrections.
#[derive(Debug, Serialize)]
pub struct Iteration {
    pub origin: usize,
    pub probes: Vec<usize>,
    pub sensitivity_kg_per_si: Vec<Option<f64>>,
    pub proposals: Vec<usize>,
    pub accepted: Option<usize>,
}

/// Only a successful cold replay populates both `verified` (index in trials) and `program`.
#[derive(Default, Serialize)]
pub struct Report {
    pub prior: Option<Trial>,
    pub trials: Vec<Trial>,
    pub iterations: Vec<Iteration>,
    /// Only probes and proposals may share a C12 history, never the final check.
    pub prefix_reused_steps: usize,
    pub prefix_fallbacks: usize,
    pub verified: Option<usize>,
    pub program: Option<TransientInput>,
    pub reason: Option<String>,
}

/// Reach the target inventory with the least weighted adjustment of entry ramps
/// in each local linear model. A failed search does not establish infeasibility.
pub fn optimize(
    network: Arc<Network>,
    template: &TransientInput,
    request: &Request,
) -> Result<Report> {
    solve(network, template, request, None)
}

/// Recheck the old schedule and re-optimize after a revision of future withdrawals.
/// Timing, model, opening state, mesh and the rest of the prior programme must be identical.
pub fn replan(
    network: Arc<Network>,
    previously_verified: &TransientInput,
    revised: &TransientInput,
    request: &Request,
) -> Result<Report> {
    let mut normalized = revised.clone();
    let mut old = previously_verified.clone();
    for node in network.nodes.iter().filter(|n| n.kind == NodeKind::Exit) {
        normalized.pilotage_profiles().restore_withdrawals(
            old.pilotage_profiles(),
            &node.id,
            request.frozen_until_s,
        );
    }
    if fingerprint(&normalized)? != fingerprint(previously_verified)? {
        return Err(invalid(
            "seuls les soutirages futurs à calendrier inchangé peuvent être révisés",
        ));
    }
    let prior = check(network.clone(), previously_verified, request)?;
    if let Some(reason) = &prior.reason {
        return Err(invalid(format!(
            "programme précédent non vérifié : {reason}"
        )));
    }
    solve(network, revised, request, Some(prior))
}

fn solve(
    network: Arc<Network>,
    template: &TransientInput,
    request: &Request,
    prior: Option<Trial>,
) -> Result<Report> {
    let mut baseline = check(network.clone(), template, request)?;
    if prior
        .as_ref()
        .is_some_and(|p| p.frozen_prefix_sha256 != baseline.frozen_prefix_sha256)
    {
        baseline.reject("la nouvelle demande altère le préfixe");
    }
    let mut search = Search {
        #[cfg(feature = "c12-prefix")]
        prefix: if request.frozen_until_s == 60.0
            && network.nodes.len() == 3
            && network.elements.len() == 3
        {
            let key = fingerprint(&("pilotage", &*network, template, request))?;
            Some(std::sync::Mutex::new(C12Prefix::new(true, key)))
        } else {
            None
        },
        network,
        template,
        request,
        report: Report {
            prior,
            trials: vec![baseline],
            ..Report::default()
        },
    };
    let mut current = 0;
    for _ in 0..request.max_iterations {
        let trial = &search.report.trials[current];
        if !trial.admissible || trial.reason.is_none() {
            break;
        }
        let iteration = search.step(current)?;
        let accepted = iteration.accepted;
        search.report.iterations.push(iteration);
        let Some(next) = accepted else { break };
        current = next;
    }
    let last = &search.report.trials[current];
    if !last.admissible {
        search.report.reason = last.reason.clone();
    } else if last.reason.is_some() {
        search.report.reason = Some(
            if search
                .report
                .iterations
                .last()
                .is_some_and(|i| i.accepted.is_none())
            {
                "aucune correction admissible réduisant le défaut".into()
            } else {
                "budget de corrections épuisé".into()
            },
        );
    } else {
        // Freeze exactly what a caller can archive and submit again.
        let candidate = request.program(template, &last.values)?;
        let bytes = serde_json::to_vec(&candidate).map_err(StudyError::internal)?;
        let frozen = serde_json::from_slice(&bytes).map_err(StudyError::internal)?;
        let mut replay = check(search.network, &frozen, request)?;
        if fingerprint(last)? != fingerprint(&replay)? {
            replay.reject("rejeu différent du programme retenu");
        }
        if replay.reason.is_none() {
            search.report.verified = Some(search.report.trials.len());
            search.report.program = Some(frozen);
        } else {
            search.report.reason = replay.reason.clone();
        }
        search.report.trials.push(replay);
    }
    Ok(search.report)
}

struct Search<'a> {
    #[cfg(feature = "c12-prefix")]
    prefix: Option<std::sync::Mutex<C12Prefix>>,
    network: Arc<Network>,
    template: &'a TransientInput,
    request: &'a Request,
    report: Report,
}

impl Search<'_> {
    fn simulate(&mut self, program: &TransientInput) -> Result<Trial> {
        #[cfg(feature = "c12-prefix")]
        if let Some(prefix) = self.prefix.as_mut() {
            let before = prefix.get_mut().map_err(StudyError::internal)?.work().len();
            let trial = super::verification::run(
                self.network.clone(),
                program,
                self.request,
                Some(prefix),
            )?;
            let work = prefix.get_mut().map_err(StudyError::internal)?.work();
            if let Some(done) = work.get(before)
                && trial.frozen_prefix_sha256 == self.report.trials[0].frozen_prefix_sha256
            {
                self.report.prefix_reused_steps += done.reused_steps;
                return Ok(trial);
            }
            // A cutoff, interruption or ineligible history disables reuse for this family.
            self.prefix = None;
            self.report.prefix_fallbacks += 1;
        }
        check(self.network.clone(), program, self.request)
    }

    fn evaluate(&mut self, values: &[f64]) -> Result<usize> {
        let program = self.request.program(self.template, values)?;
        let mut trial = self.simulate(&program)?;
        if trial.frozen_prefix_sha256 != self.report.trials[0].frozen_prefix_sha256 {
            trial.reject("préfixe différent du témoin");
        }
        let index = self.report.trials.len();
        self.report.trials.push(trial);
        Ok(index)
    }

    fn step(&mut self, origin: usize) -> Result<Iteration> {
        let mut variables = Vec::new();
        for (i, c) in self.request.controls.iter().enumerate() {
            let node = self
                .network
                .nodes
                .iter()
                .find(|node| node.id == c.node_id)
                .unwrap();
            let (lo, hi) = match c.quantity {
                Quantity::PressurePaAbs => {
                    let b = &node.pressure_bounds_pa_abs;
                    (b.min.map(Pressure::pascals), b.max.map(Pressure::pascals))
                }
                Quantity::MassInjectionKgS => {
                    let b = &node.mass_flow_bounds_kg_s;
                    (
                        b.min.map(MassFlow::kg_per_second),
                        b.max.map(MassFlow::kg_per_second),
                    )
                }
            };
            let bounds = [
                lo.unwrap_or(c.min).max(c.min),
                hi.unwrap_or(c.max).min(c.max),
            ];
            let current = self.report.trials[origin].values[i];
            if !(bounds[0]..=bounds[1]).contains(&current) {
                return Err(invalid(format!("commande {i} hors des bornes du réseau")));
            }
            variables.push(Variable {
                current,
                reference: self.report.trials[0].values[i],
                bounds,
                span: c.max - c.min,
                weight: c.weight,
            });
        }
        correct(
            origin,
            &variables,
            self.report.trials[origin].stock_error_kg.unwrap(),
            self.request.stock_tolerance_kg,
            |_, values| {
                let index = self.evaluate(values)?;
                let trial = &self.report.trials[index];
                Ok((index, trial.stock_error_kg.filter(|_| trial.admissible)))
            },
        )
    }
}

pub(super) struct Variable {
    pub current: f64,
    pub reference: f64,
    pub bounds: [f64; 2],
    pub span: f64,
    pub weight: f64,
}

pub(super) enum Attempt {
    Probe,
    Proposal,
}

/// Shared by in-process integration and external full-day replays. A rejected
/// hydraulic trial has no usable stock error. An interrupted evaluation propagates.
pub(super) fn correct<E>(
    origin: usize,
    variables: &[Variable],
    error: f64,
    tolerance: f64,
    mut evaluate: impl FnMut(Attempt, &[f64]) -> std::result::Result<(usize, Option<f64>), E>,
) -> std::result::Result<Iteration, E> {
    let current: Vec<_> = variables.iter().map(|v| v.current).collect();
    let mut iteration = Iteration {
        origin,
        probes: Vec::new(),
        sensitivity_kg_per_si: Vec::new(),
        proposals: Vec::new(),
        accepted: None,
    };
    let mut axes = Vec::new();
    for (i, c) in variables.iter().enumerate() {
        let span = c.span;
        let x = c.current;
        let mut bounds = c.bounds;
        let mut points = [(x, error); 2];
        for (j, sign) in [-1.0, 1.0].into_iter().enumerate() {
            let mut probe = current.clone();
            probe[i] = (x + sign * 1e-3 * span).clamp(bounds[0], bounds[1]);
            if probe[i] != x {
                let (index, response) = evaluate(Attempt::Probe, &probe)?;
                iteration.probes.push(index);
                if let Some(value) = response {
                    points[j] = (probe[i], value);
                } else {
                    bounds[j] = x;
                }
            }
        }
        let [(a, fa), (b, fb)] = points;
        let slope = (fb - fa) / (b - a);
        let usable = slope.is_finite() && (slope * span).is_finite() && slope != 0.0;
        iteration
            .sensitivity_kg_per_si
            .push(usable.then_some(slope));
        if !usable {
            bounds = [x, x];
        }
        axes.push(Axis {
            reference: c.reference,
            current: x,
            span,
            gradient: if usable { slope * span } else { 0.0 },
            weight: c.weight,
            bounds,
        });
    }
    let Some(direction) = project(&axes, error) else {
        return Ok(iteration);
    };
    // Full correction, then successive halvings. A feasible single-axis fallback can
    // bypass a network limit blocking a joint move, without accepting that violation.
    let mut best = error.abs();
    for halvings in 0..=8 {
        let fraction = 0.5_f64.powi(halvings);
        let next: Vec<_> = axes
            .iter()
            .zip(&direction)
            .map(|(a, &y)| (a.current + fraction * (y - a.current)).clamp(a.bounds[0], a.bounds[1]))
            .collect();
        if next == current {
            break;
        }
        let (index, response) = evaluate(Attempt::Proposal, &next)?;
        iteration.proposals.push(index);
        if let Some(value) = response.filter(|v| v.abs() < best) {
            best = value.abs();
            iteration.accepted = Some(index);
            break;
        }
    }
    if axes.len() > 1
        && (iteration.accepted.is_none() || iteration.proposals.len() > 1)
        && best >= tolerance
    {
        for (i, axis) in axes.iter().enumerate().filter(|(_, a)| a.gradient != 0.0) {
            let mut next = current.clone();
            next[i] = (axis.current - error / axis.gradient * axis.span)
                .clamp(axis.bounds[0], axis.bounds[1]);
            if next == current {
                continue;
            }
            let (index, response) = evaluate(Attempt::Proposal, &next)?;
            iteration.proposals.push(index);
            if let Some(value) = response.filter(|v| v.abs() < best) {
                best = value.abs();
                iteration.accepted = Some(index);
            }
        }
    }
    Ok(iteration)
}

/// One dimension of the normalized, box-constrained linear model.
struct Axis {
    reference: f64,
    current: f64,
    span: f64,
    gradient: f64,
    weight: f64,
    bounds: [f64; 2],
}

impl Axis {
    fn value(&self, lambda: f64) -> f64 {
        (self.reference + lambda * (self.gradient / self.weight) * self.span)
            .clamp(self.bounds[0], self.bounds[1])
    }
}

/// Find the multiplier of the linear stock equality. The clamped response is monotone.
/// If the predicted zero is unreachable, use the nearest reachable extreme.
fn project(axes: &[Axis], error: f64) -> Option<Vec<f64>> {
    let mut scale = 0.0_f64;
    for axis in axes.iter().filter(|a| a.gradient != 0.0) {
        let ratio = axis.gradient / axis.weight;
        if !ratio.is_finite() || !(1.0 / ratio).is_finite() {
            return None;
        }
        scale = scale.max(1.0 / ratio.abs());
    }
    if scale == 0.0 {
        return None;
    }
    let (mut low, mut high) = (-scale, scale);
    for _ in 0..100 {
        let mid = low.midpoint(high);
        let predicted = axes.iter().fold(error, |sum, a| {
            sum + a.gradient * ((a.value(mid) - a.current) / a.span)
        });
        if !predicted.is_finite() {
            return None;
        }
        if predicted < 0.0 {
            low = mid
        } else {
            high = mid
        }
    }
    Some(axes.iter().map(|a| a.value(low.midpoint(high))).collect())
}

#[cfg(test)]
mod tests {
    use super::{Axis, project};

    #[test]
    fn mixed_units_and_opposite_sensitivities_share_the_normalized_adjustment() {
        // A 10 kPa rise and a 1 kg/s decrease each remove 50 kg of excess stock.
        // Equal relative effort for equal weights gives a 5 kPa rise and a 0.5 kg/s decrease.
        let mut axes = [
            Axis {
                reference: 5e6,
                current: 5e6,
                bounds: [4.99e6, 5.01e6],
                span: 2e4,
                gradient: -100.,
                weight: 1.,
            },
            Axis {
                reference: 1.,
                current: 1.,
                bounds: [0., 2.],
                span: 2.,
                gradient: 100.,
                weight: 1.,
            },
        ];
        let result = project(&axes, 50.).unwrap();
        assert!((result[0] - 5_005_000.).abs() < 1e-8);
        assert!((result[1] - 0.5).abs() < 1e-12);
        // A second linearization uses the original displacement penalty even after an
        // earlier partial move, while the stock residual is relative to the current point.
        axes[0].current += 2000.;
        let result = project(&axes, 40.).unwrap();
        assert!((result[0] - 5_005_000.).abs() < 1e-8);
        assert!((result[1] - 0.5).abs() < 1e-12);
        axes[0].bounds[1] = 5_002_000.;
        let result = project(&axes, 40.).unwrap();
        assert_eq!(result[0], 5_002_000.);
        assert!((result[1] - 0.2).abs() < 1e-12);
        axes[0].gradient = 0.;
        axes[1].gradient = 0.;
        assert!(project(&axes, 40.).is_none());
    }
}
