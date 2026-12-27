//! Single pressure offset controlled through complete, externally checked replays.
//!
//! The simulator must enforce the immutable inputs, accepted grid (including the
//! freeze), command interpolation and per-step checks. The controller consumes
//! the resulting evidence in order, never a caller-selected pair of points.

use gazflow_core::result::Fingerprint;
use serde::{Deserialize, Serialize};

use super::{
    Iteration,
    correction::{Attempt, Variable, correct},
    invalid, nonnegative, validate_budget,
};
use crate::{Result, StudyError};

/// Offset at the final knot of one source, in Pa relative to a fixed reference.
/// The bounds must already intersect the physical limits of that source.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    pub initial_delta_pa: f64,
    pub min_delta_pa: f64,
    pub max_delta_pa: f64,
    pub frozen_until_s: f64,
    pub horizon_s: f64,
    pub max_step_s: f64,
    pub fine_step_s: f64,
    /// Absent for restoration of the opening inventory.
    pub target_stock_kg: Option<f64>,
    pub stock_tolerance_kg: f64,
    pub fine_tolerance_kg: f64,
    pub balance_tolerance_kg: f64,
    pub max_iterations: usize,
    pub history: Vec<Observation>,
}

/// Each stage requires a separate integration from the same origin.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Baseline,
    Probe,
    Proposal,
    Confirmation,
    Fine,
}

/// Next integration requested from the external simulator.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Command {
    pub stage: Stage,
    pub delta_pa: f64,
    pub max_step_s: f64,
}

/// Evidence for one integration. Digest all observations, excluding volatile
/// metadata such as elapsed time. The frozen prefix includes its last instant.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub stage: Stage,
    pub delta_pa: f64,
    pub max_step_s: f64,
    pub opening_stock_kg: f64,
    pub stock_change_kg: f64,
    /// Maximum absolute error over steps, cumulative and recomputed balances.
    pub max_balance_error_kg: f64,
    /// Includes the initial state and each accepted step.
    pub limits_ok: bool,
    pub last_time_s: f64,
    pub max_step_after_freeze_s: f64,
    pub origin_sha256: Fingerprint,
    pub frozen_prefix_sha256: Fingerprint,
    pub trajectory_sha256: Fingerprint,
}

/// Complete iterations only. Indices refer to the supplied chronological history.
#[derive(Debug, Default, Serialize)]
pub struct Decision {
    pub next: Option<Command>,
    pub iterations: Vec<Iteration>,
    /// Index of the selected trial, retained even on a fine-grid veto.
    pub candidate: Option<usize>,
    /// True only after matching cold confirmation and a successful finer run.
    pub verified: bool,
    pub reason: Option<String>,
}

impl Campaign {
    /// Resume deterministically without any solver state. Reject extra or
    /// out-of-sequence evidence, including changes to the confirmed command.
    pub fn advance(&self) -> Result<Decision> {
        validate_budget(
            self.max_iterations,
            self.target_stock_kg,
            self.stock_tolerance_kg,
            self.balance_tolerance_kg,
        )?;
        let span = self.max_delta_pa - self.min_delta_pa;
        if !span.is_finite()
            || span <= 0.0
            || !(self.min_delta_pa..=self.max_delta_pa).contains(&self.initial_delta_pa)
            || !nonnegative(self.frozen_until_s)
            || !self.horizon_s.is_finite()
            || self.frozen_until_s >= self.horizon_s
            || !self.max_step_s.is_finite()
            || !(0.0 < self.fine_step_s && self.fine_step_s < self.max_step_s)
            || !(0.0 < self.fine_tolerance_kg && self.fine_tolerance_kg <= 1.0)
        {
            return Err(invalid("plage, horizon, grilles ou seuil fin invalides"));
        }
        let mut reader = Reader {
            campaign: self,
            cursor: 0,
        };
        let mut decision = Decision::default();
        match reader.search(&mut decision) {
            Ok(()) => decision.verified = true,
            Err(Stop::Pending(command)) => decision.next = Some(command),
            Err(Stop::Veto(reason)) => decision.reason = Some(reason.into()),
            Err(Stop::Invalid(error)) => return Err(error),
        }
        if reader.cursor != self.history.len() {
            return Err(invalid("essais supplémentaires après arrêt du pilote"));
        }
        Ok(decision)
    }

    /// Drive the same protocol directly. Only missing observations are simulated.
    pub fn run(
        &mut self,
        mut simulate: impl FnMut(Command) -> Result<Observation>,
    ) -> Result<Decision> {
        loop {
            let decision = self.advance()?;
            let Some(command) = decision.next else {
                return Ok(decision);
            };
            self.history.push(simulate(command)?);
        }
    }

    fn error(&self, index: usize) -> f64 {
        let trial = &self.history[index];
        trial.stock_change_kg
            - (self.target_stock_kg.unwrap_or(trial.opening_stock_kg) - trial.opening_stock_kg)
    }
}

enum Stop {
    Pending(Command),
    Veto(&'static str),
    Invalid(StudyError),
}

struct Reader<'a> {
    campaign: &'a Campaign,
    cursor: usize,
}

impl Reader<'_> {
    fn read(
        &mut self,
        stage: Stage,
        delta_pa: f64,
    ) -> std::result::Result<(usize, Option<f64>), Stop> {
        let c = self.campaign;
        let max_step_s = if stage == Stage::Fine {
            c.fine_step_s
        } else {
            c.max_step_s
        };
        let index = self.cursor;
        let Some(row) = c.history.get(index) else {
            return Err(Stop::Pending(Command {
                stage,
                delta_pa,
                max_step_s,
            }));
        };
        let first = &c.history[0];
        let terminal = row.opening_stock_kg + row.stock_change_kg;
        let after_freeze = max_step_s.min(c.horizon_s - c.frozen_until_s);
        if row.stage != stage
            || row.delta_pa != delta_pa
            || row.max_step_s != max_step_s
            || row.last_time_s != c.horizon_s
            || row.origin_sha256 != first.origin_sha256
            || row.opening_stock_kg != first.opening_stock_kg
            || !row.opening_stock_kg.is_finite()
            || row.opening_stock_kg <= 0.0
            || !terminal.is_finite()
            || terminal <= 0.0
            || !c.error(index).is_finite()
            || !nonnegative(row.max_balance_error_kg)
            || !(0.0 < row.max_step_after_freeze_s
                && row.max_step_after_freeze_s <= after_freeze + 2.0 * f64::EPSILON * c.horizon_s)
            || (stage != Stage::Fine && row.frozen_prefix_sha256 != first.frozen_prefix_sha256)
        {
            return Err(Stop::Invalid(invalid(format!(
                "essai {index} incompatible avec le rejeu demandé"
            ))));
        }
        self.cursor += 1;
        let admissible = row.limits_ok && row.max_balance_error_kg <= c.balance_tolerance_kg;
        Ok((index, admissible.then(|| c.error(index))))
    }

    fn search(&mut self, report: &mut Decision) -> std::result::Result<(), Stop> {
        let c = self.campaign;
        let (mut current, baseline) = self.read(Stage::Baseline, c.initial_delta_pa)?;
        let mut error = baseline.ok_or(Stop::Veto("limites ou bilan du témoin non vérifiés"))?;
        while error.abs() >= c.stock_tolerance_kg {
            if report.iterations.len() == c.max_iterations {
                return Err(Stop::Veto("budget de corrections épuisé"));
            }
            let variable = Variable {
                reference: c.initial_delta_pa,
                current: c.history[current].delta_pa,
                bounds: [c.min_delta_pa, c.max_delta_pa],
                span: c.max_delta_pa - c.min_delta_pa,
                weight: 1.0,
            };
            let iteration = correct(
                current,
                &[variable],
                error,
                c.stock_tolerance_kg,
                |attempt, values| {
                    let stage = match attempt {
                        Attempt::Probe => Stage::Probe,
                        Attempt::Proposal => Stage::Proposal,
                    };
                    self.read(stage, values[0])
                },
            )?;
            let accepted = iteration.accepted;
            report.iterations.push(iteration);
            current = accepted.ok_or(Stop::Veto(
                "aucune correction admissible réduisant le défaut",
            ))?;
            error = c.error(current);
        }
        report.candidate = Some(current);
        let selected = &c.history[current];
        let (confirmation, _) = self.read(Stage::Confirmation, selected.delta_pa)?;
        let mut expected = selected.clone();
        expected.stage = Stage::Confirmation;
        if c.history[confirmation] != expected {
            return Err(Stop::Veto("confirmation différente du programme retenu"));
        }
        let (fine, result) = self.read(Stage::Fine, selected.delta_pa)?;
        if c.history[fine].max_step_after_freeze_s >= selected.max_step_after_freeze_s {
            return Err(Stop::Veto("pas effectif non réduit après le gel"));
        }
        let error = result.ok_or(Stop::Veto("limites ou bilan non vérifiés à pas fin"))?;
        if error.abs() >= c.fine_tolerance_kg {
            return Err(Stop::Veto("stock final hors cible à pas fin"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
