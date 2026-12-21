//! Optional R14 replay for synthetic stocks independent of the pressure forecast.
//!
//! D05 stays authoritative for clock, input validation, drift and availability.
//! A missing pressure forecast cannot invalidate independent interval accounting.
//! Never apply this assumption to stocks reconstructed from that forecast.

use std::collections::BTreeMap;

use crate::incidents::{
    Alarm, AlarmKind, Assessment, Balance, Detector, Frame, Invalid, Location, Reading, Thresholds,
};

/// One trajectory of a bench supplying independently bounded observations.
/// Keep the ordinary D05 detector when independence cannot be established.
pub struct IndependentInventoryDetector {
    baseline: Detector,
    thresholds: Thresholds,
    stocks: BTreeMap<String, Reading>,
    streaks: BTreeMap<String, u32>,
    previous_cycle_available: bool,
}

impl IndependentInventoryDetector {
    /// Start a new independent trajectory with the same guards and cadence as D05.
    pub fn new(thresholds: Thresholds) -> Result<Self, Invalid> {
        Ok(Self {
            baseline: Detector::new(thresholds)?,
            thresholds,
            stocks: BTreeMap::new(),
            streaks: BTreeMap::new(),
            previous_cycle_available: false,
        })
    }

    /// Submit only samples available at this tick, using null for absent or late sections.
    /// Invalid input does not advance either the pressure or mass history.
    pub fn observe(&mut self, frame: &Frame) -> Result<Assessment, InventoryError> {
        // Compute before committing the D05 frame. Errors must leave both channels intact.
        let supplemental = if frame.cycle.is_none() || !self.previous_cycle_available {
            self.independent_balances(frame)?
        } else {
            BTreeMap::new()
        };
        let mut assessment = self.baseline.observe(frame)?;
        assessment.balances.extend(supplemental);
        assessment
            .unobservable_sections
            .retain(|id| !assessment.balances.contains_key(id));
        // One streak per section across both modes, even at the boundaries of outages.
        assessment
            .alarms
            .retain(|a| a.kind != AlarmKind::SimulatedLoss);
        let mut confirmed = false;
        let mut candidates = Vec::new();
        let guard = self.thresholds.balance_guard_kg_s;
        self.stocks.clear();
        for (id, section) in &frame.sections {
            if let Some(sample) = section {
                self.stocks.insert(id.clone(), sample.linepack_kg);
            }
            let balance = assessment.balances.get(id);
            let count = self.streaks.entry(id.clone()).or_default();
            if balance.is_some_and(|b| b.residual_kg_s - b.half_width_kg_s > guard) {
                *count = count.saturating_add(1);
            } else {
                *count = 0;
            }
            confirmed |= *count >= self.thresholds.confirmation_samples;
            if balance.is_none_or(|b| b.residual_kg_s + b.half_width_kg_s > guard) {
                candidates.push(id.clone());
            }
        }
        if confirmed {
            assessment.alarms.push(Alarm {
                kind: AlarmKind::SimulatedLoss,
                location: Some(Location {
                    resolved: (candidates.len() == 1).then(|| candidates[0].clone()),
                    candidates,
                }),
            });
        }
        self.previous_cycle_available = frame.cycle.is_some();
        Ok(assessment)
    }

    fn independent_balances(
        &self,
        frame: &Frame,
    ) -> Result<BTreeMap<String, Balance>, InventoryError> {
        let duration_s = self.thresholds.cadence_ms as f64 / 1000.0;
        let mut balances = BTreeMap::new();
        for (id, section) in &frame.sections {
            let (Some(now), Some(previous)) = (section, self.stocks.get(id)) else {
                continue;
            };
            let residual_kg_s = now.inflow_kg_s.value
                - now.outflow_kg_s.value
                - (now.linepack_kg.value - previous.value) / duration_s;
            let half_width_kg_s = now.inflow_kg_s.bound
                + now.outflow_kg_s.bound
                + (now.linepack_kg.bound + previous.bound) / duration_s;
            if !(residual_kg_s.abs() + half_width_kg_s + self.thresholds.balance_guard_kg_s)
                .is_finite()
            {
                return Err(InventoryError::Overflow);
            }
            balances.insert(
                id.clone(),
                Balance {
                    residual_kg_s,
                    half_width_kg_s,
                },
            );
        }
        Ok(balances)
    }
}

/// Invalid observation or overflow in a balance unavailable to D05.
#[derive(Debug, thiserror::Error)]
pub enum InventoryError {
    #[error(transparent)]
    Invalid(#[from] Invalid),
    #[error("résidu ou incertitude de bilan indépendant hors domaine")]
    Overflow,
}
