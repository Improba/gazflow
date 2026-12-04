//! Outlet capacity is a sequence of fully verified nomination studies.
use super::{
    proof::PhysicalProof,
    verify::{BoundaryOutcome, Margin, Nomination, Reject, VerifiedPoint},
};
use crate::units::MassFlow;
use serde::Serialize;
use thiserror::Error;

/// The best phase-one point is evidence about the local search. Its constraint cost
/// and controls are retained independently from the hydraulically verified witness.
#[derive(Debug, Serialize)]
pub struct PhaseOnePoint {
    pub scaled_violation_sum: f64,
    pub pressure_pa_abs: std::collections::BTreeMap<String, f64>,
    pub mass_flow_kg_s: std::collections::BTreeMap<String, f64>,
    pub boundary_injection_kg_s: std::collections::BTreeMap<String, f64>,
    pub largest_normalized_violations: Vec<(String, f64)>,
    pub controls: crate::network::SimulationConditions,
    pub model_stamp: crate::result::ModelStamp,
}

#[derive(Debug, Default, Serialize)]
pub struct SearchFailure {
    pub diagnostics: Vec<String>,
    pub violations: Vec<Margin>,
    pub boundaries: std::collections::BTreeMap<String, BoundaryOutcome>,
    pub best_phase_one: Option<Box<PhaseOnePoint>>,
    pub hydraulic_error: Option<Box<crate::result::SolveError>>,
}

impl SearchFailure {
    pub fn from_reason(reason: impl Into<String>) -> Self {
        Self {
            diagnostics: vec![reason.into()],
            ..Self::default()
        }
    }

    pub fn from_replay(rejection: Reject) -> Self {
        let mut failure = Self::from_reason(rejection.to_string());
        match rejection {
            Reject::Operating {
                margins,
                modes,
                boundaries,
            } => {
                failure.violations = margins.into_iter().filter(Margin::violated).collect();
                failure.diagnostics.extend(modes);
                failure.boundaries = boundaries;
            }
            Reject::Simulation(error) => failure.hydraulic_error = Some(error),
            Reject::Input { .. } => {}
        }
        failure
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "verdict", content = "evidence", rename_all = "snake_case")]
pub enum Verdict {
    Feasible(Box<VerifiedPoint>),
    NotFound(Box<SearchFailure>),
    Infeasible(PhysicalProof),
}

#[derive(Debug, Serialize)]
pub struct Trial {
    pub fraction: f64,
    pub outcome: Verdict,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapacityStatus {
    AtRequestedMaximum,
    Bracketed,
    Unresolved,
    NonMonotone,
}

#[derive(Debug, Serialize)]
pub struct Capacity {
    pub exit_id: String,
    pub status: CapacityStatus,
    pub verified_fraction: Option<f64>,
    pub first_proven_infeasible_fraction: Option<f64>,
    pub trials: Vec<Trial>,
}

#[derive(Debug, Error)]
pub enum CapacityError {
    #[error("invalid fraction range or evaluation budget")]
    InvalidOptions,
    #[error("{0}: capacity requires a specified finite withdrawal interval")]
    InvalidExit(String),
}

/// Vary only the selected outlet. Other boundaries and the pressure anchor keep their
/// nominations. The caller supplies the same complete NoVa evaluator used for individual studies.
pub fn capacity(
    nomination: &Nomination,
    exit: &str,
    maximum: f64,
    resolution: f64,
    budget: usize,
    mut study: impl FnMut(&Nomination) -> Verdict,
) -> Result<Capacity, CapacityError> {
    if !maximum.is_finite()
        || maximum < 0.
        || !resolution.is_finite()
        || resolution <= 0.
        || budget < 3
    {
        return Err(CapacityError::InvalidOptions);
    }
    let base = nomination
        .boundaries
        .get(exit)
        .ok_or_else(|| CapacityError::InvalidExit(exit.into()))?
        .injection_kg_s;
    if base.min.is_none_or(|v| v.kg_per_second() >= 0.)
        || base.max.is_none_or(|v| v.kg_per_second() > 0.)
        || base.min.unwrap().kg_per_second() > base.max.unwrap().kg_per_second()
    {
        return Err(CapacityError::InvalidExit(exit.into()));
    }
    let mut trials: Vec<Trial> = Vec::new();
    let mut fraction = 0.;
    let mut initial = vec![maximum, maximum * 0.5].into_iter();
    let (status, lower, upper) = loop {
        let mut selected = nomination.clone();
        let b = &mut selected
            .boundaries
            .get_mut(exit)
            .expect("existing exit")
            .injection_kg_s;
        let scaled = |q: MassFlow| {
            MassFlow::from_kg_per_second(q.kg_per_second() * fraction)
                .map_err(|_| CapacityError::InvalidOptions)
        };
        b.min = base.min.map(scaled).transpose()?;
        b.max = base.max.map(scaled).transpose()?;
        let outcome = study(&selected);
        trials.push(Trial { fraction, outcome });
        trials.sort_by(|a, b| a.fraction.total_cmp(&b.fraction));
        let lo = trials
            .iter()
            .rev()
            .find(|t| matches!(t.outcome, Verdict::Feasible(_)))
            .map(|t| t.fraction);
        let hi = trials
            .iter()
            .find(|t| matches!(t.outcome, Verdict::Infeasible(_)))
            .map(|t| t.fraction);
        if lo.zip(hi).is_some_and(|(lo, hi)| lo > hi) {
            break (CapacityStatus::NonMonotone, lo, hi);
        }
        if let Some(next) = initial.find(|next| !trials.iter().any(|t| t.fraction == *next)) {
            fraction = next;
            continue;
        }
        if lo == Some(maximum) {
            break (CapacityStatus::AtRequestedMaximum, lo, hi);
        }
        if lo.zip(hi).is_some_and(|(lo, hi)| hi - lo <= resolution) {
            break (CapacityStatus::Bracketed, lo, hi);
        }
        if trials.len() >= budget {
            break (CapacityStatus::Unresolved, lo, hi);
        }
        // Explore both sides of inconclusive trials. They never tighten a certified bound.
        let left = lo.unwrap_or(0.);
        let right = hi.unwrap_or(maximum);
        let next = trials
            .windows(2)
            .filter_map(|pair| {
                let (a, b) = (pair[0].fraction, pair[1].fraction);
                let mid = a + (b - a) * 0.5;
                (a >= left && b <= right && b - a > resolution && mid > a && mid < b)
                    .then_some((b - a, mid))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0));
        match next {
            Some((_, mid)) => fraction = mid,
            None => break (CapacityStatus::Unresolved, lo, hi),
        }
    };
    Ok(Capacity {
        exit_id: exit.to_owned(),
        status,
        verified_fraction: lower,
        first_proven_infeasible_fraction: upper,
        trials,
    })
}
