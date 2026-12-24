//! Offline R12 to R15 bench for a synthetic pipe with two metered sections.
//! One immutable D01 archive drives both the D04 issue time and the R14 cutoff.
//! All UTC times except the D04 compute budget are simulated.

mod meters;

use std::collections::BTreeMap;

use gazflow_core::result::Fingerprint;
use serde::{Deserialize, Serialize};

use crate::{
    anticipation::{
        Anticipation, Confidence, CycleError, CyclePolicy, CycleReport, DemandVariant,
        PipeForecast, WindowStatus,
    },
    fingerprint,
    incidents::{
        AlarmKind, Assessment, Balance, CycleEvidence, Frame, Reading, SectionSample, Thresholds,
    },
    incidents_r14::{IndependentInventoryDetector, InventoryError},
    measurement_replay::{
        Archive, Arrival, Checkpoint, Provenance, Quality, Replay, ReplayError, Unit,
    },
    state_estimation::{EstimationMethod, EstimationOptions, PipeModel, PressureGauge},
};

const MINUTE: i64 = 60_000;
const GRACE: i64 = 5_000;
const CAPACITY: usize = 3;
const REDUCED: f64 = 0.75;
const LEGACY: &str = "gazflow-surveillance-pipe/v1";
const VERSION: &str = "gazflow-surveillance-pipe/v2";

/// A full publication queue rejects the tick before any observation is consumed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("file de publication pleine")]
    Full,
    #[error("instant de rejeu ou de réception incompatible")]
    Clock,
    #[error("registre incompatible avec le banc synthétique")]
    Registry,
    #[error("journal ou destinataire incompatible")]
    Conflict,
    #[error(transparent)]
    Replay(#[from] ReplayError),
    #[error(transparent)]
    Cycle(#[from] CycleError),
    #[error(transparent)]
    Inventory(#[from] InventoryError),
    #[error(transparent)]
    Invalid(#[from] crate::incidents::Invalid),
    #[error(transparent)]
    Study(#[from] crate::StudyError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

type Result<T> = std::result::Result<T, Error>;

/// Nominal service is preferred. A reduction is a proposal requiring review.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    Nominal,
    Reduced,
    Infeasible,
    Unavailable,
    Expired,
}

fn select(cycle: &CycleReport) -> Plan {
    if !cycle.state_valid_at_processing
        || cycle.confidence != Confidence::Eligible
        || cycle.budget_exceeded
        || cycle.planning_state.is_none()
        || cycle.windows.iter().any(|w| {
            w.status != WindowStatus::Complete
                || w.samples.iter().any(|s| s.balance_error_kg.abs() > 0.001)
        })
    {
        return Plan::Unavailable;
    }
    for window in &cycle.windows {
        if window.first_limit_at_samples.is_none() {
            return if window.variant == "nominal" {
                Plan::Nominal
            } else {
                Plan::Reduced
            };
        }
    }
    Plan::Infeasible
}

/// A missing section prevents clearance. A singleton concerns the section only,
/// never a distinction between an actual loss and a common-mode measurement bias.
/// A balance whose upper bound stays below minus the guard (an unexplained gain
/// of mass) is a metering inconsistency and also leads to an abstention.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Clear,
    Abstain,
    Ambiguous,
    Alarm,
}

// A balance that stays below `-guard` even at its upper bound is a gain of mass
// that its own bounds cannot explain: a metering or stock inconsistency, as in
// `meters.rs`. Such a minute is never cleared, because the gain can hide a loss.
fn verdict(a: &Assessment) -> Verdict {
    if let Some(alarm) = a.alarms.iter().find(|a| a.kind == AlarmKind::SimulatedLoss) {
        return if alarm
            .location
            .as_ref()
            .is_some_and(|l| l.resolved.is_some())
        {
            Verdict::Alarm
        } else {
            Verdict::Ambiguous
        };
    }
    let guard = thresholds().balance_guard_kg_s;
    if !a.unobservable_sections.is_empty()
        || a.balances.values().any(|balance| {
            let upper = balance.residual_kg_s + balance.half_width_kg_s;
            upper > guard || upper < -guard
        })
    {
        return Verdict::Abstain;
    }
    Verdict::Clear
}

fn thresholds() -> Thresholds {
    Thresholds {
        cadence_ms: MINUTE,
        pressure_guard_pa: 1_000.0,
        balance_guard_kg_s: 0.30,
        confirmation_samples: 2,
    }
}

fn forecaster() -> Result<Anticipation> {
    Ok(Anticipation::new(
        PipeForecast {
            pressure_floor_pa_abs: 5_995_000.0,
            horizons_minutes: vec![5],
            variants: vec![
                DemandVariant {
                    id: "nominal".into(),
                    multiplier: 1.0,
                },
                DemandVariant {
                    id: "reduced".into(),
                    multiplier: REDUCED,
                },
            ],
        },
        CyclePolicy {
            cadence_ms: MINUTE,
            max_state_age_ms: 60_000,
            max_catch_up_age_ms: 60_000,
            budget: std::time::Duration::from_millis(500),
        },
        PipeModel {
            pressure_drop_coefficient: 220_000_000.0,
            flow_sensor: "demand".into(),
            reference_pressure: "inlet".into(),
            gauges: vec![PressureGauge {
                sensor: "inlet".into(),
                fraction: 0.0,
                noise_floor_pa: 20.0,
            }],
        },
        EstimationOptions {
            max_pressure_age_ms: 60_000,
            max_pressure_half_width_pa: 1_000.0,
            pressure_process_stddev_pa_per_minute: 20.0,
        },
        None,
        EstimationMethod::Snapshot,
    )?)
}

/// Required D01 names and SI units. Separate flow meters cover the previous minute.
pub const SENSORS: [(&str, Unit); 10] = [
    ("inlet", Unit::PaAbs),
    ("demand", Unit::KgS),
    ("pressure_a", Unit::PaAbs),
    ("pressure_b", Unit::PaAbs),
    ("entry", Unit::KgS),
    ("middle", Unit::KgS),
    ("exit", Unit::KgS),
    ("check_exit", Unit::KgS),
    ("stock_up", Unit::Kg),
    ("stock_down", Unit::Kg),
];

/// Independent forward register check at this minute's cutoff.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegisterCheck {
    Consistent,
    Unavailable,
    Conflict,
    MissingMeter,
}

type Checks = BTreeMap<String, RegisterCheck>;

// A reset or a missing endpoint cannot corroborate even a unanimous set
// of meters. A register never replaces a measured flow.
fn register_rate(replay: &Replay, at: i64, id: &str) -> Option<Reading> {
    let endpoint = |time| {
        let r = replay.reading(id, time)?;
        let value = r.value?;
        (r.quality == Quality::Good
            && r.window_start_utc_ms.is_none()
            && r.received_utc_ms <= time + GRACE
            && (0.0..=(1_u64 << 50) as f64).contains(&value))
        .then_some(value)
    };
    let mass = endpoint(at)? - endpoint(at - MINUTE)?;
    if mass < 0.0 {
        return None;
    }
    let seconds = MINUTE as f64 / 1000.;
    Some(Reading {
        value: mass / seconds,
        bound: 1.0 / seconds,
    })
}

fn frame(
    replay: &Replay,
    at: i64,
    previous: Option<&CycleReport>,
    expired: bool,
) -> (Frame, bool, Checks, Option<meters::Sample>) {
    // Absolute worst-case bounds supplied by the bench, distinct from D01 standard deviations.
    let read = |id, window, bound| {
        let r = replay.reading(id, at)?;
        if expired || r.quality != Quality::Good || r.window_start_utc_ms != window {
            return None;
        }
        Some(Reading {
            value: r.value?,
            bound,
        })
    };
    let flow = |id| read(id, Some(at - MINUTE), 0.025);
    let primary = flow("exit");
    let secondary = flow("check_exit");
    let mismatch = |a: Reading, b: Reading| (a.value - b.value).abs() > a.bound + b.bound;
    let mut conflict = primary.zip(secondary).is_some_and(|(a, b)| mismatch(a, b));
    let local = primary.or(secondary);
    let custody = flow("custody");
    for meter in [primary, secondary].into_iter().flatten() {
        conflict |= custody.is_some_and(|other| mismatch(meter, other));
    }
    // A receiving volume supplies a second balance. The previous endpoint
    // must also have arrived by its own cutoff. Never substitute demand.
    let buffer = if replay.sensor("buffer_mass").is_some() {
        let independent = (|| {
            let last = replay.reading("buffer_mass", at - MINUTE)?;
            if last.quality != Quality::Good
                || last.window_start_utc_ms.is_some()
                || last.received_utc_ms > at - MINUTE + GRACE
            {
                return None;
            }
            let stock = read("buffer_mass", None, 0.5)?;
            let use_rate = flow("buffer_use")?;
            let previous = last.value?;
            if previous < 0. || stock.value < 0. {
                return None;
            }
            let seconds = MINUTE as f64 / 1000.;
            Some(Reading {
                value: use_rate.value + (stock.value - previous) / seconds,
                bound: use_rate.bound + 2. * stock.bound / seconds,
            })
        })();
        for meter in [primary, secondary, custody].into_iter().flatten() {
            conflict |= independent.is_some_and(|other| mismatch(meter, other));
        }
        independent
    } else {
        None
    };
    let mut checks = Checks::new();
    let mut checked = |port: &str, id, local: Option<Reading>, witnesses: &[Option<Reading>]| {
        if replay.sensor(id).is_none() {
            return local;
        }
        let status = match register_rate(replay, at, id) {
            _ if expired => RegisterCheck::Unavailable,
            None => RegisterCheck::Unavailable,
            Some(r) if witnesses.iter().flatten().any(|&v| mismatch(r, v)) => {
                RegisterCheck::Conflict
            }
            Some(_) if local.is_none() => RegisterCheck::MissingMeter,
            Some(_) => RegisterCheck::Consistent,
        };
        checks.insert(port.into(), status);
        local.filter(|_| status == RegisterCheck::Consistent)
    };
    let raw_entry = flow("entry");
    let raw_middle = flow("middle");
    let entry = checked("entry", "total_entry", raw_entry, &[raw_entry]);
    let middle = checked("middle", "total_middle", raw_middle, &[raw_middle]);
    let witnessed = if replay.sensor("buffer_mass").is_some() {
        local.filter(|_| buffer.is_some())
    } else if replay.sensor("custody").is_some() {
        local.filter(|_| custody.is_some())
    } else {
        primary.filter(|_| secondary.is_some())
    };
    let terminal = if replay.sensor("total_exit").is_some() {
        checked(
            "exit",
            "total_exit",
            local,
            &[primary, secondary, custody, buffer],
        )
    } else {
        witnessed
    };
    let terminal = terminal.filter(|_| !conflict);
    conflict |= checks
        .values()
        .any(|status| *status == RegisterCheck::Conflict);
    let mut stock = |id, backup| {
        let first = read(id, None, 0.5);
        let other = read(backup, None, 0.5);
        if first.zip(other).is_some_and(|(a, b)| mismatch(a, b)) {
            conflict = true;
            return None;
        }
        first.or(other)
    };
    let up = stock("stock_up", "backup_up");
    let down = stock("stock_down", "backup_down");
    let section = |inflow_kg_s, outflow_kg_s, stock| {
        Some(SectionSample {
            inflow_kg_s: inflow_kg_s?,
            outflow_kg_s: outflow_kg_s?,
            linepack_kg: stock?,
        })
    };
    let upstream = section(entry, middle, up);
    let downstream = section(middle, terminal, down);
    // Keep an independent sequence of the same observations admitted by
    // the bench without registers. A register disagreement vetoes it too.
    let meters = (|| {
        if conflict || checks.is_empty() {
            return None;
        }
        let flows = [raw_entry?, raw_middle?, witnessed?];
        let stocks = [up?, down?];
        flows
            .iter()
            .chain(&stocks)
            .all(|r| r.value >= 0. && r.value.is_finite())
            .then_some(meters::Sample { flows, stocks })
    })();
    (
        Frame {
            utc_ms: at,
            cycle: previous
                .filter(|_| !expired)
                .and_then(|report| CycleEvidence::from_report(report, "nominal", at)),
            pressure_a: read("pressure_a", None, 100.0),
            pressure_b: read("pressure_b", None, 100.0),
            sections: [("up".into(), upstream), ("down".into(), downstream)].into(),
        },
        conflict,
        checks,
        meters,
    )
}

/// A committed minute preserves both candidate trajectories and the exact detector inputs.
#[derive(Debug, Serialize, Deserialize)]
pub struct Record {
    pub cycle: CycleReport,
    pub plan: Plan,
    pub frame: Frame,
    pub meter_conflict: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub register_checks: Checks,
    /// Persistent meter deficits for review only. Not a loss alarm or a clearance.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub meter_discrepancies: BTreeMap<String, Balance>,
    pub assessment: Assessment,
    pub verdict: Verdict,
}

/// Collector time is the first acceptance time, including on redelivery.
#[derive(Debug, Clone, Serialize)]
pub struct Receipt {
    pub issued_utc_ms: i64,
    pub received_utc_ms: i64,
    pub record_sha256: Fingerprint,
    pub plan_at_reception: Plan,
    /// Proposed outlet flow knots only for a valid plan. No command is applied.
    pub withdrawals_kg_s: Vec<(i64, f64)>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub register_checks: Checks,
    /// Persistent meter deficits for review only. Not a loss alarm or a clearance.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub meter_discrepancies: BTreeMap<String, Balance>,
    pub assessment: Assessment,
    pub verdict: Verdict,
}

/// Simulated recipient with a durable (across producer restarts) ordered inbox.
#[derive(Default)]
pub struct Collector {
    receipts: Vec<Receipt>,
}

impl Collector {
    /// Exactly one entry per accepted message.
    pub fn receipts(&self) -> &[Receipt] {
        &self.receipts
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Journal {
    version: String,
    checkpoint: Checkpoint,
    next: i64,
    clock: i64,
    acknowledged: usize,
    records: Vec<Record>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    meters: Option<meters::History>,
}

/// Single-writer laboratory service. Use a fresh collector per trajectory.
pub struct Surveillance {
    replay: Replay,
    anticipation: Anticipation,
    detector: IndependentInventoryDetector,
    end: i64,
    journal: Journal,
}

impl Surveillance {
    /// Admit a complete synthetic archive. Processing never consults future arrivals.
    pub fn new(archive: Archive, first_utc_ms: i64) -> Result<Self> {
        let end = archive.window_end_utc_ms;
        if first_utc_ms < archive.window_start_utc_ms
            || first_utc_ms >= end
            || first_utc_ms.checked_sub(MINUTE).is_none()
            || end.checked_add(86_400_000).is_none()
        {
            return Err(Error::Clock);
        }
        let replay = Replay::new(archive)?;
        if replay.sensor("buffer_use").is_some() != replay.sensor("buffer_mass").is_some() {
            return Err(Error::Registry);
        }
        let extra = [
            ("custody", Unit::KgS),
            ("buffer_use", Unit::KgS),
            ("buffer_mass", Unit::Kg),
            ("backup_up", Unit::Kg),
            ("backup_down", Unit::Kg),
            ("total_entry", Unit::Kg),
            ("total_middle", Unit::Kg),
            ("total_exit", Unit::Kg),
        ]
        .into_iter()
        .filter(|(id, _)| replay.sensor(id).is_some());
        for (id, unit) in SENSORS.into_iter().chain(extra) {
            if replay.sensor(id).is_none_or(|s| {
                s.unit.canonical() != unit || !matches!(s.provenance, Provenance::Synthetic { .. })
            }) {
                return Err(Error::Registry);
            }
        }
        Ok(Self {
            end,
            journal: Journal {
                version: VERSION.into(),
                checkpoint: replay.checkpoint(),
                next: first_utc_ms,
                clock: first_utc_ms,
                acknowledged: 0,
                records: vec![],
                meters: Some(meters::History::default()),
            },
            replay,
            anticipation: forecaster()?,
            detector: IndependentInventoryDetector::new(thresholds())?,
        })
    }

    /// Preserve the original decision and receipt format for existing v1 journals.
    pub fn into_legacy(mut self) -> Result<Self> {
        if !self.journal.records.is_empty() {
            return Err(Error::Conflict);
        }
        self.journal.version = LEGACY.into();
        self.journal.meters = None;
        Ok(self)
    }

    /// The immutable prefix, including messages still waiting in the FIFO.
    pub fn records(&self) -> &[Record] {
        &self.journal.records
    }

    /// D01 disposition journal, including retransmissions and late corrections.
    pub fn arrivals(&self) -> &[Arrival] {
        self.replay.journal()
    }

    /// Process the next minute. Even during catch-up the observation cutoff stays fixed.
    pub fn tick(&mut self, now: i64) -> Result<()> {
        let at = self.check_time(now)?;
        let cycle = self.anticipation.run_cycle(&mut self.replay, at, now)?;
        self.commit_cycle(cycle)
    }

    fn check_time(&self, now: i64) -> Result<i64> {
        let j = &self.journal;
        let at = j.next;
        if j.records.len() - j.acknowledged >= CAPACITY {
            return Err(Error::Full);
        }
        if at >= self.end || now < at + GRACE || now < j.clock {
            return Err(Error::Clock);
        }
        Ok(at)
    }

    /// Restore one trusted, previously sealed D04 report in order. Rebuild the
    /// observations and detector from the bound archive without solving again.
    /// Discard this instance on error, just as on a failed storage transaction.
    pub fn restore_cycle(&mut self, cycle: CycleReport) -> Result<()> {
        let at = self.check_time(cycle.processed_at_utc_ms)?;
        if cycle.issued_utc_ms != at {
            return Err(Error::Clock);
        }
        self.replay.advance_to(at)?;
        if cycle.checkpoint != self.replay.checkpoint() {
            return Err(Error::Conflict);
        }
        self.commit_cycle(cycle)
    }

    fn commit_cycle(&mut self, cycle: CycleReport) -> Result<()> {
        let j = &mut self.journal;
        let at = j.next;
        let now = cycle.processed_at_utc_ms;
        self.replay.advance_to(at + GRACE)?;
        let (frame, meter_conflict, register_checks, meters) = frame(
            &self.replay,
            at,
            j.records.last().map(|r| &r.cycle),
            now > at + MINUTE,
        );
        let assessment = self.detector.observe(&frame)?;
        let meter_discrepancies = j.meters.as_mut().map_or_else(BTreeMap::new, |history| {
            history.observe(
                meters,
                &assessment,
                &register_checks,
                j.records.last().map(|r| &r.register_checks),
            )
        });
        j.records.push(Record {
            plan: select(&cycle),
            cycle,
            frame,
            meter_conflict,
            register_checks,
            meter_discrepancies,
            verdict: verdict(&assessment),
            assessment,
        });
        j.checkpoint = self.replay.checkpoint();
        j.next += MINUTE;
        j.clock = now;
        Ok(())
    }

    /// Store the FIFO head at the recipient without acknowledging it.
    /// Retries preserve the first acceptance time and plan.
    pub fn receive(&mut self, recipient: &mut Collector, now: i64) -> Result<bool> {
        self.deliver(recipient, now, self.journal.acknowledged)
    }

    /// Number of accepted records whose acknowledgement has been committed.
    pub fn acknowledged(&self) -> usize {
        self.journal.acknowledged
    }

    /// Submit the FIFO head and acknowledge its receipt.
    pub fn publish(&mut self, recipient: &mut Collector, now: i64) -> Result<bool> {
        let sent = self.receive(recipient, now)?;
        if sent {
            self.journal.acknowledged += 1;
        }
        Ok(sent)
    }

    /// Copy the next committed message to an independent reader. The primary
    /// queue retains its head until explicitly acknowledged by the primary.
    pub fn mirror(&mut self, reader: &mut Collector, now: i64) -> Result<bool> {
        let next = reader.receipts.len();
        self.deliver(reader, now, next)
    }

    fn deliver(&mut self, recipient: &mut Collector, now: i64, i: usize) -> Result<bool> {
        let j = &mut self.journal;
        if now < j.clock
            || recipient
                .receipts
                .last()
                .is_some_and(|r| now < r.received_utc_ms)
        {
            return Err(Error::Clock);
        }
        let Some(record) = j.records.get(i) else {
            return Ok(false);
        };
        if i > 0
            && recipient.receipts.get(i - 1).map(|r| &r.record_sha256)
                != Some(&fingerprint(&j.records[i - 1])?)
        {
            return Err(Error::Conflict);
        }
        let record_sha256 = fingerprint(record)?;
        if let Some(old) = recipient.receipts.get(i) {
            if old.record_sha256 != record_sha256 {
                return Err(Error::Conflict);
            }
        } else if recipient.receipts.len() != i {
            return Err(Error::Conflict);
        } else {
            let plan_at_reception = if record
                .cycle
                .valid_through_utc_ms
                .is_some_and(|until| now > until)
            {
                Plan::Expired
            } else {
                record.plan
            };
            let withdrawals_kg_s = match plan_at_reception {
                Plan::Nominal | Plan::Reduced => {
                    let multiplier = if plan_at_reception == Plan::Nominal {
                        1.0
                    } else {
                        REDUCED
                    };
                    record
                        .cycle
                        .forecast
                        .iter()
                        .map(|k| (k.utc_ms, k.withdrawal_kg_s * multiplier))
                        .collect()
                }
                _ => vec![],
            };
            recipient.receipts.push(Receipt {
                withdrawals_kg_s,
                register_checks: record.register_checks.clone(),
                meter_discrepancies: record.meter_discrepancies.clone(),
                assessment: record.assessment.clone(),
                issued_utc_ms: record.frame.utc_ms,
                received_utc_ms: now,
                record_sha256,
                plan_at_reception,
                verdict: record.verdict,
            });
        }
        j.clock = now;
        Ok(true)
    }

    /// Serialize replay cursor, frozen decisions and pending publications as one checksummed unit.
    pub fn snapshot(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec(&(
            fingerprint(&self.journal)?,
            &self.journal,
        ))?)
    }

    /// Restore a trusted snapshot after verifying its checksum and the exact D01 input.
    /// Rebuild confirmation streaks without solving or changing any prior plan.
    pub fn resume(archive: Archive, bytes: &[u8]) -> Result<Self> {
        let (digest, journal): (Fingerprint, Journal) = serde_json::from_slice(bytes)?;
        if !matches!(
            (journal.version.as_str(), &journal.meters),
            (VERSION, Some(_)) | (LEGACY, None)
        ) || fingerprint(&journal)? != digest
            || journal.acknowledged > journal.records.len()
            || journal.records.len() - journal.acknowledged > CAPACITY
        {
            return Err(Error::Conflict);
        }
        let end = archive.window_end_utc_ms;
        let replay = Replay::resume(archive, journal.checkpoint.clone())?;
        let mut detector = IndependentInventoryDetector::new(thresholds())?;
        for record in &journal.records {
            detector.observe(&record.frame)?;
        }
        Ok(Self {
            replay,
            anticipation: forecaster()?,
            detector,
            end,
            journal,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assessment(residual_kg_s: f64) -> Assessment {
        Assessment {
            utc_ms: 0,
            pressure_observable: true,
            pressure_disagreement_pa: None,
            missing_inputs: vec![],
            unobservable_sections: vec![],
            balances: [
                (
                    "up".into(),
                    Balance {
                        residual_kg_s: 0.0,
                        half_width_kg_s: 1.0 / 15.0,
                    },
                ),
                (
                    "down".into(),
                    Balance {
                        residual_kg_s,
                        half_width_kg_s: 1.0 / 15.0,
                    },
                ),
            ]
            .into(),
            alarms: vec![],
        }
    }

    #[test]
    fn an_unexplained_gain_of_mass_is_never_cleared() {
        // Audit E-01: a real 0.4 kg/s loss hidden by an inlet meter reading 0.9 kg/s low.
        assert_eq!(verdict(&assessment(-0.50)), Verdict::Abstain);
        // Within the guard on both sides, the minute stays clear.
        assert_eq!(verdict(&assessment(-0.30)), Verdict::Clear);
        assert_eq!(verdict(&assessment(0.20)), Verdict::Clear);
        assert_eq!(verdict(&assessment(0.25)), Verdict::Abstain);
    }
}
