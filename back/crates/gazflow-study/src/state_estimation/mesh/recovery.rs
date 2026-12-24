//! Optional mixed boundary snapshot for missing external injection readings.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::super::DISAGREEMENT_SIGMAS;
use super::{
    EstimationMethod, Forest, Issue, MeshEstimate, MeshEstimator, Replay, Result, Value,
    accumulate, sample, value,
};

/// Snapshot and evidence for the optional reconstruction. All map and set
/// keys are node IDs. A recovered flow is never tagged as a measurement.
#[derive(Debug, PartialEq, Serialize)]
pub struct RecoveryEstimate {
    /// Retains FlowMissing and the original excluded sensor IDs on recovery.
    pub estimate: MeshEstimate,
    /// Only filled on success, without the slack injection (already in state).
    pub recovered_injections_kg_s: BTreeMap<String, Value>,
    /// Required pressure boundaries without a usable current manometer.
    pub unanchored_nodes: BTreeSet<String>,
    /// Additional manometers compared against the reconstruction. Empty
    /// means no independent pressure check was possible or attempted.
    pub checked_nodes: BTreeSet<String>,
    /// A disagreement with any check rejects the whole reconstruction.
    pub conflicting_nodes: BTreeSet<String>,
}

struct MixedState {
    pressure: Vec<f64>,
    flow: Vec<f64>,
    injection: Vec<f64>,
}

impl MeshEstimator {
    /// Return the ordinary snapshot if no injection is missing. Otherwise
    /// require a current good pressure at the slack and each missing node.
    /// Additional pressures only cross-check the resulting state. No past
    /// reading is substituted and the replay is never modified.
    pub fn estimate_with_pressure_recovery(&self, replay: &Replay) -> Result<RecoveryEstimate> {
        let mut report = RecoveryEstimate {
            estimate: self.estimate(replay, EstimationMethod::Snapshot)?,
            recovered_injections_kg_s: BTreeMap::new(),
            unanchored_nodes: BTreeSet::new(),
            checked_nodes: BTreeSet::new(),
            conflicting_nodes: BTreeSet::new(),
        };
        if !report.estimate.issues.contains(&Issue::FlowMissing) {
            return Ok(report);
        }

        let now = report.estimate.utc_ms;
        let mut issues = BTreeSet::from([Issue::FlowMissing]);
        let mut required = BTreeSet::from([&self.model.slack_node]);
        // One independent input per node: pressure or prescribed injection.
        // Undeclared readings at zero-injection nodes stay exactly zero.
        let mut input = vec![0.0; self.index.len()];
        let mut errors = Vec::new();
        for (node, id) in &self.model.injection_sensors {
            // An injection without declared uncertainty is treated as unobserved.
            if let Some(obs) = sample(replay.reading(id, now), 0.0).filter(|s| s.sigma > 0.0) {
                let i = self.index[node];
                input[i] = obs.value;
                errors.push((i, obs.sigma));
                if obs.suspect {
                    issues.insert(Issue::FlowSuspect);
                }
            } else {
                required.insert(node);
            }
        }

        let mut checks = Vec::new();
        let mut roots = Vec::new();
        for (node, &i) in &self.index {
            let id = self.model.pressure_sensors.get(node);
            let obs = id
                .and_then(|id| sample(replay.reading(id, now), 0.0))
                .filter(|s| s.sigma > 0.0);
            if obs.is_some_and(|s| s.suspect) {
                issues.insert(Issue::PressureSuspect);
            }
            if required.contains(node) {
                if let Some(p) = obs.filter(|s| !s.suspect) {
                    input[i] = p.value;
                    errors.push((i, p.sigma));
                    roots.push(i);
                } else {
                    if let Some(id) = id.filter(|_| obs.is_some()) {
                        report.estimate.excluded_sensors.push(id.clone());
                    }
                    report.unanchored_nodes.insert(node.clone());
                }
            } else if let Some(p) = obs {
                checks.push((node, i, p));
            }
        }
        if !report.unanchored_nodes.is_empty() {
            issues.insert(Issue::PressureAnchorMissing);
            report.estimate.issues = issues.into_iter().collect();
            return Ok(report);
        }

        let forest = self.build_forest(&roots)?;
        let result = self.mixed_with_scales(&forest, &roots, &input, &errors);
        let slack = self.index[&self.model.slack_node];
        let candidate = result.and_then(|(base, sigma)| {
            let state = self.publish(
                &base.pressure,
                &sigma.pressure,
                &base.flow,
                &sigma.flow,
                &base.injection,
                sigma.injection[slack],
            )?;
            let mut recovered = BTreeMap::new();
            for node in required {
                let i = self.index[node];
                if i != slack {
                    recovered.insert(node.clone(), value(base.injection[i], sigma.injection[i])?);
                }
            }
            for (node, i, obs) in checks {
                report.checked_nodes.insert(node.clone());
                if (base.pressure[i] - obs.value).abs()
                    > DISAGREEMENT_SIGMAS * sigma.pressure[i].hypot(obs.sigma)
                {
                    report.conflicting_nodes.insert(node.clone());
                }
            }
            Some((state, recovered))
        });
        if let Some((state, recovered)) = candidate {
            report.estimate.pressure_age_ms = Some(0);
            if state
                .pressures_pa_abs
                .values()
                .any(|v| v.nominal_95_half_width > self.options.max_pressure_half_width_pa)
            {
                issues.insert(Issue::WideInterval);
            }
            if report.conflicting_nodes.is_empty() {
                report.estimate.state = Some(state);
                report.recovered_injections_kg_s = recovered;
            } else {
                issues.insert(Issue::PressureConflict);
            }
        } else {
            issues.insert(Issue::InvalidHydraulicState);
        }
        report.estimate.issues = issues.into_iter().collect();
        Ok(report)
    }

    fn mixed_with_scales(
        &self,
        forest: &Forest,
        roots: &[usize],
        input: &[f64],
        errors: &[(usize, f64)],
    ) -> Option<(MixedState, MixedState)> {
        let solve = |mut x: Vec<f64>| {
            let mut drop = vec![0.0; x.len()];
            for &i in roots {
                if x[i] <= 0.0 {
                    return None;
                }
                drop[i] = -x[i].powi(2);
                x[i] = 0.0;
            }
            let solution = self.solve_forest(forest, &x, drop)?;
            let pressure: Vec<_> = solution.drop.iter().map(|d| (-d).sqrt()).collect();
            if pressure.iter().any(|p| !p.is_finite() || *p <= 0.0) {
                return None;
            }
            let mut net = vec![0.0; x.len()];
            for (p, &q) in self.pipes.iter().zip(&solution.flow) {
                net[p.from] += q;
                net[p.to] -= q;
            }
            for &i in roots {
                x[i] = net[i];
            }
            Some(MixedState {
                pressure,
                flow: solution.flow,
                injection: x,
            })
        };

        // Perturb the actual observations one at a time, solving the full
        // inverse problem again, including reversals and zero flows.
        let base = solve(input.to_vec())?;
        let mut scale = MixedState {
            pressure: vec![0.0; input.len()],
            flow: vec![0.0; self.pipes.len()],
            injection: vec![0.0; input.len()],
        };
        for &(i, sigma) in errors {
            if sigma == 0.0 {
                continue;
            }
            let perturb = |dx: f64| {
                let mut x = input.to_vec();
                x[i] += dx;
                solve(x)
            };
            let a = perturb(sigma)?;
            let b = perturb(-sigma)?;
            accumulate(
                &mut scale.pressure,
                &base.pressure,
                &a.pressure,
                &b.pressure,
            );
            accumulate(&mut scale.flow, &base.flow, &a.flow, &b.flow);
            accumulate(
                &mut scale.injection,
                &base.injection,
                &a.injection,
                &b.injection,
            );
        }
        Some((base, scale))
    }
}
