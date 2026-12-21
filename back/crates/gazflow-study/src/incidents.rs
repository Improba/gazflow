//! Causal alarm diagnostics for offline synthetic observations.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::anticipation::{Confidence, CycleReport, Freshness, WindowStatus};

/// Frozen thresholds and persistence for one replay.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Thresholds {
    pub cadence_ms: i64,
    pub confirmation_samples: u32,
    pub pressure_guard_pa: f64,
    pub balance_guard_kg_s: f64,
}

/// Observation and symmetric absolute error bound, in the field's SI unit.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub value: f64,
    pub bound: f64,
}

impl Reading {
    fn valid(self) -> bool {
        self.value.is_finite() && self.bound.is_finite() && self.bound >= 0.0
    }
}

/// A nominal pressure prediction issued before the sample it describes.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CycleEvidence {
    pub issued_utc_ms: i64,
    pub outlet_pressure_pa_abs: f64,
}

impl CycleEvidence {
    /// Select an exact sample from an eligible D04 forecast as available at the target.
    pub fn from_report(report: &CycleReport, variant: &str, target_utc_ms: i64) -> Option<Self> {
        if report.schema_version != "gazflow-anticipation/v1"
            || report.issued_utc_ms >= target_utc_ms
            || report.processed_at_utc_ms < report.issued_utc_ms
            || report.processed_at_utc_ms > target_utc_ms
            || !report.state_valid_at_processing
            || report.confidence != Confidence::Eligible
            || report.pressure_freshness != Freshness::Fresh
            || report.budget_exceeded
        {
            return None;
        }
        let sample = report
            .windows
            .iter()
            .filter(|window| {
                window.variant == variant
                    && window.status == WindowStatus::Complete
                    && window.forecast_sha256.is_some()
                    && window.model.is_some()
                    && window.start_utc_ms == report.issued_utc_ms
                    && window.end_utc_ms >= target_utc_ms
            })
            .filter_map(|window| {
                let sample = window
                    .samples
                    .iter()
                    .find(|sample| sample.utc_ms == target_utc_ms)?;
                Some((window.end_utc_ms, sample))
            })
            .min_by_key(|(end, _)| *end)?
            .1;
        let pressure = sample.outlet_pressure_pa_abs;
        (pressure.is_finite() && pressure > 0.0).then_some(Self {
            issued_utc_ms: report.issued_utc_ms,
            outlet_pressure_pa_abs: pressure,
        })
    }
}

/// Section observations. Flows are signed averages over the preceding interval.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SectionSample {
    pub inflow_kg_s: Reading,
    pub outflow_kg_s: Reading,
    pub linepack_kg: Reading,
}

impl SectionSample {
    fn valid(self) -> bool {
        self.inflow_kg_s.valid()
            && self.outflow_kg_s.valid()
            && self.linepack_kg.valid()
            && self.linepack_kg.value >= 0.0
    }
}

/// One synthetic clock slot. Use null to represent explicitly absent observations.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub utc_ms: i64,
    pub cycle: Option<CycleEvidence>,
    pub pressure_a: Option<Reading>,
    pub pressure_b: Option<Reading>,
    pub sections: BTreeMap<String, Option<SectionSample>>,
}

/// A class of alarm evaluated separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AlarmKind {
    InstrumentDrift,
    Unavailable,
    SimulatedLoss,
}

/// A candidate set. Its singleton, if any, is the resolved bench location.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    pub candidates: Vec<String>,
    pub resolved: Option<String>,
}

impl Location {
    fn new(candidates: Vec<String>) -> Self {
        let resolved = (candidates.len() == 1).then(|| candidates[0].clone());
        Self {
            candidates,
            resolved,
        }
    }
}

/// An alarm remains present in each slot where the confirmation rule holds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Alarm {
    pub kind: AlarmKind,
    pub location: Option<Location>,
}

/// Mass accounting residual and worst-case half width for a section.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Balance {
    pub residual_kg_s: f64,
    pub half_width_kg_s: f64,
}

/// All observability and diagnostic results at one slot.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assessment {
    pub utc_ms: i64,
    pub pressure_observable: bool,
    pub pressure_disagreement_pa: Option<f64>,
    pub missing_inputs: Vec<String>,
    pub unobservable_sections: Vec<String>,
    pub balances: BTreeMap<String, Balance>,
    pub alarms: Vec<Alarm>,
}

/// A malformed threshold, signal or clock. An invalid frame leaves the detector unchanged.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct Invalid(&'static str);

/// Stateful detector. Use one fresh instance for each independent simulation.
pub struct Detector {
    thresholds: Thresholds,
    previous: Option<Frame>,
    drift_sign: bool,
    drift_streak: u32,
    unavailable_streak: u32,
    loss_streaks: BTreeMap<String, u32>,
}

fn streak(previous: u32, active: bool) -> u32 {
    if active {
        previous.saturating_add(1)
    } else {
        0
    }
}

impl Detector {
    /// Start without measurements or pending confirmations.
    pub fn new(thresholds: Thresholds) -> Result<Self, Invalid> {
        if thresholds.cadence_ms <= 0
            || thresholds.confirmation_samples == 0
            || !thresholds.pressure_guard_pa.is_finite()
            || !thresholds.balance_guard_kg_s.is_finite()
            || thresholds.pressure_guard_pa < 0.0
            || thresholds.balance_guard_kg_s < 0.0
        {
            return Err(Invalid("configuration du diagnostic invalide"));
        }
        Ok(Self {
            thresholds,
            previous: None,
            drift_sign: false,
            drift_streak: 0,
            unavailable_streak: 0,
            loss_streaks: BTreeMap::new(),
        })
    }

    /// Process one frame at the configured cadence using only previously admitted frames.
    pub fn observe(&mut self, frame: &Frame) -> Result<Assessment, Invalid> {
        self.validate(frame)?;
        let balances = self.balances(frame)?;
        let pressure = frame.cycle.zip(frame.pressure_a.zip(frame.pressure_b));
        let disagreement = pressure.map(|(_, (a, b))| a.value - b.value);
        if pressure.is_some_and(|(_, (a, b))| {
            !(a.bound + b.bound + self.thresholds.pressure_guard_pa).is_finite()
        }) {
            return Err(Invalid("incertitude de pression hors domaine"));
        }
        let mut missing_inputs = Vec::new();
        for (name, missing) in [
            ("cycle", frame.cycle.is_none()),
            ("pressure_a", frame.pressure_a.is_none()),
            ("pressure_b", frame.pressure_b.is_none()),
        ] {
            if missing {
                missing_inputs.push(name.to_owned());
            }
        }
        let mut unobservable_sections = Vec::new();
        for (id, sample) in &frame.sections {
            if sample.is_none() {
                missing_inputs.push(id.clone());
            }
            if !balances.contains_key(id) {
                unobservable_sections.push(id.clone());
            }
        }
        let mut alarms = Vec::new();
        if self.confirm_unavailable(!missing_inputs.is_empty()) {
            alarms.push(Alarm {
                kind: AlarmKind::Unavailable,
                location: None,
            });
        }
        if let Some(location) = self.confirm_pressure(pressure) {
            alarms.push(Alarm {
                kind: AlarmKind::InstrumentDrift,
                location: Some(location),
            });
        }
        if let Some(location) = self.confirm_loss(frame, &balances) {
            alarms.push(Alarm {
                kind: AlarmKind::SimulatedLoss,
                location: Some(location),
            });
        }
        self.previous = Some(frame.clone());

        Ok(Assessment {
            utc_ms: frame.utc_ms,
            pressure_observable: pressure.is_some(),
            pressure_disagreement_pa: disagreement,
            missing_inputs,
            unobservable_sections,
            balances,
            alarms,
        })
    }

    fn validate(&self, frame: &Frame) -> Result<(), Invalid> {
        if frame.sections.is_empty()
            || frame.sections.keys().any(|id| {
                id.trim().is_empty() || matches!(id.as_str(), "cycle" | "pressure_a" | "pressure_b")
            })
            || frame
                .sections
                .values()
                .flatten()
                .any(|sample| !sample.valid())
            || [frame.pressure_a, frame.pressure_b]
                .into_iter()
                .flatten()
                .any(|sample| !sample.valid() || sample.value <= 0.0)
            || frame.cycle.is_some_and(|cycle| {
                cycle.issued_utc_ms >= frame.utc_ms
                    || !cycle.outlet_pressure_pa_abs.is_finite()
                    || cycle.outlet_pressure_pa_abs <= 0.0
            })
        {
            return Err(Invalid("observations ou prévision nominale invalides"));
        }
        if let Some(previous) = &self.previous {
            if previous.utc_ms.checked_add(self.thresholds.cadence_ms) != Some(frame.utc_ms)
                || previous.sections.keys().ne(frame.sections.keys())
            {
                return Err(Invalid("horloge ou sections du rejeu incohérentes"));
            }
        }
        Ok(())
    }

    fn balances(&self, frame: &Frame) -> Result<BTreeMap<String, Balance>, Invalid> {
        let Some(previous) = self
            .previous
            .as_ref()
            .filter(|previous| previous.cycle.is_some() && frame.cycle.is_some())
        else {
            return Ok(BTreeMap::new());
        };
        let duration_s = self.thresholds.cadence_ms as f64 / 1000.0;
        let mut balances = BTreeMap::new();
        for (id, reading) in &frame.sections {
            let Some((now, earlier)) = reading.zip(previous.sections[id]) else {
                continue;
            };
            let residual = now.inflow_kg_s.value
                - now.outflow_kg_s.value
                - (now.linepack_kg.value - earlier.linepack_kg.value) / duration_s;
            let bound = now.inflow_kg_s.bound
                + now.outflow_kg_s.bound
                + (now.linepack_kg.bound + earlier.linepack_kg.bound) / duration_s;
            if !residual.is_finite()
                || !(residual.abs() + bound + self.thresholds.balance_guard_kg_s).is_finite()
            {
                return Err(Invalid("résidu ou incertitude de bilan hors domaine"));
            }
            balances.insert(
                id.clone(),
                Balance {
                    residual_kg_s: residual,
                    half_width_kg_s: bound,
                },
            );
        }
        Ok(balances)
    }

    fn confirm_unavailable(&mut self, missing: bool) -> bool {
        self.unavailable_streak = streak(self.unavailable_streak, missing);
        self.unavailable_streak >= self.thresholds.confirmation_samples
    }

    fn confirm_pressure(
        &mut self,
        observed: Option<(CycleEvidence, (Reading, Reading))>,
    ) -> Option<Location> {
        let Some((cycle, (a, b))) = observed else {
            self.drift_streak = 0;
            return None;
        };
        let delta = a.value - b.value;
        let sign = delta.is_sign_positive();
        let guard = self.thresholds.pressure_guard_pa;
        let discordant = delta.abs() > a.bound + b.bound + guard;
        let previous = if sign == self.drift_sign {
            self.drift_streak
        } else {
            0
        };
        self.drift_sign = sign;
        self.drift_streak = streak(previous, discordant);
        if self.drift_streak < self.thresholds.confirmation_samples {
            return None;
        }
        let off_nominal = |sample: Reading| {
            (sample.value - cycle.outlet_pressure_pa_abs).abs() > sample.bound + guard
        };
        let names = match (off_nominal(a), off_nominal(b)) {
            (true, false) => vec!["pressure_a"],
            (false, true) => vec!["pressure_b"],
            _ => vec!["pressure_a", "pressure_b"],
        };
        Some(Location::new(
            names.into_iter().map(str::to_owned).collect(),
        ))
    }

    fn confirm_loss(
        &mut self,
        frame: &Frame,
        balances: &BTreeMap<String, Balance>,
    ) -> Option<Location> {
        let mut confirmed = false;
        let mut candidates = Vec::new();
        let guard = self.thresholds.balance_guard_kg_s;
        for id in frame.sections.keys() {
            let balance = balances.get(id);
            let above = balance
                .is_some_and(|evidence| evidence.residual_kg_s - evidence.half_width_kg_s > guard);
            let pending = self.loss_streaks.entry(id.clone()).or_default();
            *pending = streak(*pending, above);
            confirmed |= *pending >= self.thresholds.confirmation_samples;
            if balance
                .is_none_or(|evidence| evidence.residual_kg_s + evidence.half_width_kg_s > guard)
            {
                candidates.push(id.clone());
            }
        }
        confirmed.then(|| Location::new(candidates))
    }
}
