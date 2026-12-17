//! Offline rolling forecasts for a single horizontal, homogeneous isothermal pipe.

use std::collections::BTreeSet;
use std::f64::consts::PI;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gazflow_core::{
    network::Network,
    result::{Fingerprint, ModelStamp, SolveStatus},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::measurement_replay::{Checkpoint, Quality, Reading, Replay, ReplayError, Unit};
use crate::state_estimation::{
    Calibration, Estimate, EstimationError, EstimationMethod, EstimationOptions, Estimator, Issue,
    PipeModel,
};
use crate::{PreparedTransient, TransientInput, fingerprint};

const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;
const INLET: &str = "inlet";
const OUTLET: &str = "outlet";
const PIPE: &str = "pipe";
const TEMPERATURE_K: f64 = 288.15;
const GAS_CONSTANT: f64 = 518.3;
const ROUGHNESS_M: f64 = 0.0005;
const DIAMETER_M: f64 = 0.5;
const SCHEMA: &str = "gazflow-anticipation/v1";

/// Invalid configuration or an unusable replay clock.
#[derive(Debug, thiserror::Error)]
pub enum CycleError {
    #[error("{0}")]
    Invalid(&'static str),
    #[error(transparent)]
    Replay(#[from] ReplayError),
    #[error(transparent)]
    Study(#[from] crate::StudyError),
    #[error(transparent)]
    Estimation(#[from] EstimationError),
}

type Result<T> = std::result::Result<T, CycleError>;

/// Cadence, admissible latency, measurement age and synchronous compute budget.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CyclePolicy {
    pub cadence_ms: i64,
    pub max_catch_up_age_ms: u64,
    pub max_state_age_ms: u64,
    pub budget: Duration,
}

/// Per-cycle measurement freshness at the logical emission instant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Freshness {
    Fresh,
    Expired,
    Missing,
}

/// The age limit is inclusive. A missing age is inconclusive.
pub fn freshness(age_ms: Option<u64>, maximum_ms: u64) -> Freshness {
    match age_ms {
        None => Freshness::Missing,
        Some(age) if age > maximum_ms => Freshness::Expired,
        Some(_) => Freshness::Fresh,
    }
}

/// Enumerate every due slot with its eligibility for retrospective computation.
pub fn cycle_due(
    first_uncommitted: i64,
    wall_utc_ms: i64,
    policy: CyclePolicy,
) -> Result<impl Iterator<Item = (i64, bool)>> {
    if policy.cadence_ms <= 0 {
        return Err(CycleError::Invalid("cadence positive requise"));
    }
    Ok(std::iter::successors(Some(first_uncommitted), move |at| {
        at.checked_add(policy.cadence_ms)
    })
    .take_while(move |&at| at <= wall_utc_ms)
    .map(move |at| (at, wall_utc_ms.abs_diff(at) <= policy.max_catch_up_age_ms)))
}

/// Positive multiplier, applied gradually during the first forecast minute.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandVariant {
    pub id: String,
    pub multiplier: f64,
}

/// Configuration of this D02 pipe adapter and the derived forecasts.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PipeForecast {
    pub pressure_floor_pa_abs: f64,
    pub horizons_minutes: Vec<u16>,
    pub variants: Vec<DemandVariant>,
}

/// Assembly of D02 state reconstruction, causal input forecasts and transient hydraulics.
pub struct Anticipation {
    pipe: PipeForecast,
    network: Arc<Network>,
    network_sha256: Fingerprint,
    length_m: f64,
    policy: CyclePolicy,
    estimator: Estimator,
    inlet_sensor: String,
    demand_sensor: String,
    method: EstimationMethod,
}

/// What consumers may conclude from a window's coverage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowStatus {
    Complete,
    CatchUpExpired,
    StateExpired,
    StateUnavailable,
    ForecastUnavailable,
    BudgetExceeded,
    SolverFailed,
}

/// Input confidence is qualitative. D02 nominal intervals apply to the initial state.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Eligible,
    Degraded,
    Unavailable,
}

/// First confirmed threshold breach at a numerical observation, with its time bracket.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FirstLimit {
    pub lower_utc_ms: i64,
    pub upper_utc_ms: i64,
    pub outlet_pressure_pa_abs: f64,
}

/// Stable sample fields for subsequent simulated incident and alarm evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HydraulicSample {
    pub utc_ms: i64,
    pub outlet_pressure_pa_abs: f64,
    pub outlet_flow_kg_s: f64,
    pub linepack_kg: f64,
    pub balance_error_kg: f64,
}

/// A window carries its own coverage. A failed window may contain a computed prefix.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Window {
    pub variant: String,
    pub start_utc_ms: i64,
    pub end_utc_ms: i64,
    pub status: WindowStatus,
    pub reason: Option<String>,
    pub forecast_sha256: Option<Fingerprint>,
    pub model: Option<ModelStamp>,
    pub samples: Vec<HydraulicSample>,
    pub first_limit_at_samples: Option<FirstLimit>,
}

/// Received previous-day profile plus original observation IDs, before applying a variant.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ForecastKnot {
    pub utc_ms: i64,
    pub pressure_pa_abs: f64,
    pub withdrawal_kg_s: f64,
    pub pressure_event_id: String,
    pub withdrawal_event_id: String,
    pub latest_received_utc_ms: i64,
}

/// Exact solver input reconstructed by D04 and reusable for offline planning.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanningState {
    network_sha256: Fingerprint,
    initial: Value,
    model: Value,
}

/// One commit unit. The checkpoint binds the output to the source archive and cycle instant.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CycleReport {
    pub schema_version: String,
    pub issued_utc_ms: i64,
    pub processed_at_utc_ms: i64,
    pub valid_through_utc_ms: Option<i64>,
    pub state_valid_at_processing: bool,
    pub checkpoint: Checkpoint,
    pub pressure_freshness: Freshness,
    pub confidence: Confidence,
    pub estimate: Option<Estimate>,
    /// State prepared by the same reconstruction as the hydraulic forecast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planning_state: Option<PlanningState>,
    pub forecast_method: Option<String>,
    pub forecast: Vec<ForecastKnot>,
    pub windows: Vec<Window>,
    pub budget_ms: u64,
    pub elapsed_ms: f64,
    pub budget_exceeded: bool,
}

impl Anticipation {
    /// Construct a pipe using the D02 loss coefficient and a fully rough isothermal closure.
    pub fn new(
        pipe: PipeForecast,
        policy: CyclePolicy,
        model: PipeModel,
        estimation: EstimationOptions,
        calibration: Option<Calibration>,
        method: EstimationMethod,
    ) -> Result<Self> {
        let ids = pipe
            .variants
            .iter()
            .map(|variant| variant.id.as_str())
            .collect::<BTreeSet<_>>();
        if policy.cadence_ms <= 0
            || !pipe.pressure_floor_pa_abs.is_finite()
            || pipe.pressure_floor_pa_abs <= 0.0
            || pipe.horizons_minutes.is_empty()
            || pipe.horizons_minutes[0] == 0
            || pipe.horizons_minutes.last().copied().unwrap_or_default() > 1440
            || pipe
                .horizons_minutes
                .windows(2)
                .any(|pair| pair[0] >= pair[1])
            || ids.is_empty()
            || ids.contains("")
            || ids.len() != pipe.variants.len()
            || pipe
                .variants
                .iter()
                .any(|variant| !variant.multiplier.is_finite() || variant.multiplier <= 0.0)
        {
            return Err(CycleError::Invalid(
                "configuration de l’anticipation invalide",
            ));
        }
        let friction = (-2.0 * (ROUGHNESS_M / DIAMETER_M / 3.7).log10()).powi(-2);
        let area = PI * DIAMETER_M.powi(2) / 4.0;
        let length_m = model.pressure_drop_coefficient * DIAMETER_M * area.powi(2)
            / (friction * GAS_CONSTANT * TEMPERATURE_K);
        let network: Network = serde_json::from_value(json!({
            "nodes": [{"id": INLET, "kind": "entry", "elevation_m": 0},
                      {"id": OUTLET, "kind": "exit", "elevation_m": 0}],
            "edges": [{"id": PIPE, "kind": "pipe", "from": INLET, "to": OUTLET,
                       "length_m": length_m, "diameter_m": DIAMETER_M, "roughness_m": ROUGHNESS_M}]
        }))
        .map_err(|_| CycleError::Invalid("géométrie de conduite hors domaine"))?;
        network.validate().map_err(crate::StudyError::from)?;
        let network_sha256 = fingerprint(&network)?;
        let inlet_sensor = model.reference_pressure.clone();
        let demand_sensor = model.flow_sensor.clone();
        let estimator = Estimator::new(model, estimation, calibration)?;
        Ok(Self {
            pipe,
            network: Arc::new(network),
            network_sha256,
            length_m,
            policy,
            estimator,
            inlet_sensor,
            demand_sensor,
            method,
        })
    }

    /// Network revision used by the reconstructed state and the D04 forecast.
    pub fn planning_network(&self) -> &Network {
        &self.network
    }

    /// Advance the replay to the slot, then reconstruct and forecast without seeing later arrivals.
    /// The caller commits the returned report before advancing to the next slot.
    pub fn run_cycle(
        &self,
        replay: &mut Replay,
        issued: i64,
        processed_at: i64,
    ) -> Result<CycleReport> {
        const FORECAST_METHOD: &str = "previous_utc_day_received/v1";
        if issued > processed_at || issued.checked_add(DAY).is_none() {
            return Err(CycleError::Invalid("instant de cycle hors domaine"));
        }
        let started = Instant::now();
        replay.advance_to(issued)?;
        let mut report = CycleReport {
            schema_version: SCHEMA.into(),
            issued_utc_ms: issued,
            processed_at_utc_ms: processed_at,
            valid_through_utc_ms: None,
            state_valid_at_processing: false,
            checkpoint: replay.checkpoint(),
            pressure_freshness: Freshness::Missing,
            confidence: Confidence::Unavailable,
            estimate: None,
            planning_state: None,
            forecast_method: None,
            forecast: Vec::new(),
            windows: Vec::new(),
            budget_ms: u64::try_from(self.policy.budget.as_millis()).unwrap_or(u64::MAX),
            elapsed_ms: 0.0,
            budget_exceeded: false,
        };
        let preparation = self.prepare_cycle(replay, &mut report, started);
        match preparation {
            Ok((estimate, forecast)) => {
                report.forecast_method = Some(FORECAST_METHOD.into());
                let version = fingerprint(&(FORECAST_METHOD, issued, &estimate, &forecast))?;
                for variant in &self.pipe.variants {
                    report
                        .windows
                        .extend(self.simulate(variant, &estimate, &forecast, &version, started));
                }
                report.forecast = forecast;
            }
            Err((status, reason)) => {
                report.windows = self
                    .pipe
                    .variants
                    .iter()
                    .flat_map(|variant| self.empty_windows(variant, issued, status, &reason))
                    .collect();
            }
        }
        let elapsed = started.elapsed();
        report.elapsed_ms = elapsed.as_secs_f64() * 1_000.0;
        report.budget_exceeded = elapsed >= self.policy.budget;
        Ok(report)
    }

    fn empty_windows(
        &self,
        variant: &DemandVariant,
        issued: i64,
        status: WindowStatus,
        reason: &str,
    ) -> Vec<Window> {
        self.pipe
            .horizons_minutes
            .iter()
            .map(|minutes| Window {
                variant: variant.id.clone(),
                start_utc_ms: issued,
                end_utc_ms: issued + i64::from(*minutes) * MINUTE,
                status,
                reason: Some(reason.into()),
                forecast_sha256: None,
                model: None,
                samples: Vec::new(),
                first_limit_at_samples: None,
            })
            .collect()
    }

    fn prepare_cycle(
        &self,
        replay: &Replay,
        report: &mut CycleReport,
        started: Instant,
    ) -> std::result::Result<(Estimate, Vec<ForecastKnot>), (WindowStatus, String)> {
        let issued = report.issued_utc_ms;
        if report.processed_at_utc_ms.abs_diff(issued) > self.policy.max_catch_up_age_ms {
            return Err((
                WindowStatus::CatchUpExpired,
                "créneau hors délai de rattrapage".into(),
            ));
        }
        if started.elapsed() >= self.policy.budget {
            return Err((
                WindowStatus::BudgetExceeded,
                "budget épuisé avant estimation".into(),
            ));
        }
        let estimate =
            self.estimator
                .estimate(replay, self.method)
                .map_err(|error: EstimationError| {
                    (WindowStatus::StateUnavailable, error.to_string())
                })?;
        report.estimate = Some(estimate.clone());
        report.pressure_freshness =
            freshness(estimate.pressure_age_ms, self.policy.max_state_age_ms);
        if report.pressure_freshness == Freshness::Expired {
            return Err((
                WindowStatus::StateExpired,
                "âge de la dernière pression supérieur à la limite".into(),
            ));
        }
        if report.pressure_freshness != Freshness::Fresh
            || estimate.inlet.is_none()
            || estimate.outlet.is_none()
            || estimate.flow.is_none()
            || estimate
                .issues
                .iter()
                .any(|issue| *issue != Issue::HistoricalPressure)
        {
            return Err((
                WindowStatus::StateUnavailable,
                "état D02 incomplet ou incertain".into(),
            ));
        }
        let flow = estimate.flow.expect("checked state").value;
        if !(4.0..=20.0).contains(&flow) {
            return Err((
                WindowStatus::StateUnavailable,
                "débit initial hors domaine du banc".into(),
            ));
        }
        let inlet = estimate.inlet.expect("checked state").value;
        let outlet = estimate.outlet.expect("checked state").value;
        if [inlet, outlet]
            .into_iter()
            .any(|pressure| !(5_000_000.0..=7_000_000.0).contains(&pressure))
        {
            return Err((
                WindowStatus::StateUnavailable,
                "pression initiale hors domaine du banc".into(),
            ));
        }
        let age = estimate.pressure_age_ms.expect("fresh state has age");
        let validity = self.policy.max_state_age_ms - age;
        report.valid_through_utc_ms =
            Some(issued.saturating_add(i64::try_from(validity).unwrap_or(i64::MAX)));
        report.state_valid_at_processing = report
            .valid_through_utc_ms
            .is_some_and(|until| report.processed_at_utc_ms <= until);
        report.confidence = if age > 0 {
            Confidence::Degraded
        } else {
            Confidence::Eligible
        };
        if report.state_valid_at_processing {
            report.planning_state = Some(self.planning_state(&estimate));
        }
        let forecast = self
            .forecast(replay, issued)
            .map_err(|reason| (WindowStatus::ForecastUnavailable, reason))?;
        Ok((estimate, forecast))
    }

    fn forecast(
        &self,
        replay: &Replay,
        issued: i64,
    ) -> std::result::Result<Vec<ForecastKnot>, String> {
        let minutes = *self
            .pipe
            .horizons_minutes
            .last()
            .expect("validated horizons");
        (1..=minutes)
            .map(|minute| {
                let utc_ms = issued + i64::from(minute) * MINUTE;
                let source = utc_ms
                    .checked_sub(DAY)
                    .ok_or("date hors domaine de l’historique")?;
                let find = |sensor: &str, unit, range: std::ops::RangeInclusive<f64>| {
                    causal_value(replay.reading(sensor, source), issued, unit, range)
                        .ok_or_else(|| format!("historique indisponible pour {sensor} à {source}"))
                };
                let (pressure, pressure_pa_abs) =
                    find(&self.inlet_sensor, Unit::PaAbs, 5_000_000.0..=7_000_000.0)?;
                let (withdrawal, withdrawal_kg_s) =
                    find(&self.demand_sensor, Unit::KgS, 4.0..=20.0)?;
                Ok(ForecastKnot {
                    utc_ms,
                    pressure_pa_abs,
                    withdrawal_kg_s,
                    pressure_event_id: pressure.event_id.clone(),
                    withdrawal_event_id: withdrawal.event_id.clone(),
                    latest_received_utc_ms: pressure
                        .received_utc_ms
                        .max(withdrawal.received_utc_ms),
                })
            })
            .collect()
    }

    fn simulate(
        &self,
        variant: &DemandVariant,
        estimate: &Estimate,
        forecast: &[ForecastKnot],
        version: &Fingerprint,
        started: Instant,
    ) -> Vec<Window> {
        let issued = estimate.utc_ms;
        let failure = |status, reason: &str| {
            let mut windows = self.empty_windows(variant, issued, status, reason);
            for window in &mut windows {
                window.forecast_sha256 = Some(version.clone());
            }
            windows
        };
        if started.elapsed() >= self.policy.budget {
            return failure(
                WindowStatus::BudgetExceeded,
                "budget épuisé avant la variante",
            );
        }
        if forecast
            .iter()
            .any(|knot| !(4.0..=20.0).contains(&(knot.withdrawal_kg_s * variant.multiplier)))
        {
            return failure(
                WindowStatus::ForecastUnavailable,
                "soutirage de la variante hors domaine du banc",
            );
        }
        let prepared = match self.transient(variant, estimate, forecast) {
            Ok(prepared) => prepared,
            Err(error) => return failure(WindowStatus::SolverFailed, &error.to_string()),
        };
        let mut samples = Vec::new();
        let mut invalid_state = false;
        let execution = prepared.run_while(|sample, _, _, _, _| {
            if started.elapsed() >= self.policy.budget {
                return false;
            }
            let values = &sample.values;
            let observed = HydraulicSample {
                utc_ms: issued + (1_000.0 * sample.time_s).round() as i64,
                outlet_pressure_pa_abs: values.state.pressure_pa_abs[OUTLET],
                outlet_flow_kg_s: values.state.pipes[PIPE]
                    .last()
                    .expect("validated mesh")
                    .mass_flow_kg_s,
                linepack_kg: values.linepack_kg,
                balance_error_kg: values.linepack_balance_error_kg,
            };
            if !(5_000_000.0..=7_000_000.0).contains(&observed.outlet_pressure_pa_abs)
                || !(4.0..=20.0).contains(&observed.outlet_flow_kg_s)
                || !observed.linepack_kg.is_finite()
                || !observed.balance_error_kg.is_finite()
            {
                invalid_state = true;
                return false;
            }
            samples.push(observed);
            true
        });
        if started.elapsed() >= self.policy.budget {
            return failure(
                WindowStatus::BudgetExceeded,
                "budget épuisé pendant la résolution",
            );
        }
        let reason = match execution {
            Err(error) => Some(error.to_string()),
            Ok(None) if invalid_state => Some("sortie hydraulique hors domaine du banc".into()),
            Ok(None) => Some("résolution interrompue".into()),
            Ok(Some(execution)) if execution.status != SolveStatus::Converged => execution.reason,
            Ok(Some(_)) => None,
        };
        self.pipe
            .horizons_minutes
            .iter()
            .map(|minutes| {
                let end_utc_ms = issued + i64::from(*minutes) * MINUTE;
                let end = samples.partition_point(|sample| sample.utc_ms <= end_utc_ms);
                let prefix = &samples[..end];
                let complete = prefix
                    .last()
                    .is_some_and(|sample| sample.utc_ms == end_utc_ms);
                Window {
                    variant: variant.id.clone(),
                    start_utc_ms: issued,
                    end_utc_ms,
                    status: if complete {
                        WindowStatus::Complete
                    } else {
                        WindowStatus::SolverFailed
                    },
                    reason: (!complete).then(|| {
                        reason
                            .clone()
                            .unwrap_or_else(|| "horizon non couvert".into())
                    }),
                    forecast_sha256: Some(version.clone()),
                    model: Some(prepared.stamp().clone()),
                    samples: prefix.to_vec(),
                    first_limit_at_samples: first_limit(
                        prefix,
                        estimate,
                        self.pipe.pressure_floor_pa_abs,
                    ),
                }
            })
            .collect()
    }

    fn planning_state(&self, estimate: &Estimate) -> PlanningState {
        let flow = estimate.flow.expect("checked state").value;
        let inlet = estimate.inlet.expect("checked state").value;
        let outlet = estimate.outlet.expect("checked state").value;
        let cells = 4;
        let profile: Vec<_> = (0..=cells).map(|index| {
            let fraction = f64::from(index) / f64::from(cells);
            let pressure = match index {
                0 => inlet,
                index if index == cells => outlet,
                _ => (inlet.powi(2) * (1.0 - fraction) + outlet.powi(2) * fraction).sqrt(),
            };
            json!({"position_m": fraction * self.length_m, "pressure_pa_abs": pressure, "mass_flow_kg_s": flow})
        }).collect();
        let model = json!({
            "model_options": {"eos": "ideal_gas", "friction": "nikuradse"},
            "solver_options": {"step_control": {"adaptive": false, "max_seconds": 60.0}},
            "closure": {
                "temperature_k": TEMPERATURE_K,
                "mole_fractions": {"CH4": 1.0},
                "eos": {"model": "ideal_gas", "cp_j_kg_k": 2250.0, "specific_gas_constant_j_kg_k": GAS_CONSTANT},
                "max_cell_length_m": self.length_m / f64::from(cells)
            }
        });
        let initial = json!({"method": "supplied", "pressure_pa_abs": {(INLET): inlet, (OUTLET): outlet},
                        "pipe_profiles": {(PIPE): profile},
                        "conditions": {"pressure_pa_abs": {(INLET): inlet}, "mass_injection_kg_s": {(OUTLET): -flow}}});
        PlanningState {
            network_sha256: self.network_sha256.clone(),
            initial,
            model,
        }
    }

    fn transient(
        &self,
        variant: &DemandVariant,
        estimate: &Estimate,
        forecast: &[ForecastKnot],
    ) -> std::result::Result<PreparedTransient, Box<dyn std::error::Error>> {
        let state = self.planning_state(estimate);
        let inlet = estimate.inlet.expect("checked state").value;
        let flow = estimate.flow.expect("checked state").value;
        let mut pressure = vec![json!({"time_s": 0, "value": inlet})];
        let mut withdrawal = vec![json!({"time_s": 0, "value": -flow})];
        for knot in forecast {
            let time_s = (knot.utc_ms - estimate.utc_ms) / 1_000;
            pressure.push(json!({"time_s": time_s, "value": knot.pressure_pa_abs}));
            withdrawal.push(
                json!({"time_s": time_s, "value": -knot.withdrawal_kg_s * variant.multiplier}),
            );
        }
        let input: TransientInput = serde_json::from_value(json!({
            "duration_s": forecast.len() * 60,
            "model_options": state.model["model_options"],
            "solver_options": state.model["solver_options"],
            "closure": state.model["closure"],
            "initial": state.initial,
            "boundary_profiles": {
                "pressure_pa_abs": {(INLET): {"interpolation": "linear", "points": pressure}},
                "mass_injection_kg_s": {(OUTLET): {"interpolation": "linear", "points": withdrawal}}
            }
        }))?;
        Ok(PreparedTransient::prepare(
            Arc::clone(&self.network),
            input,
        )?)
    }
}

fn causal_value(
    reading: Option<&Reading>,
    issued: i64,
    unit: Unit,
    range: std::ops::RangeInclusive<f64>,
) -> Option<(&Reading, f64)> {
    let reading = reading?;
    let value = reading.value?;
    (reading.unit == unit
        && reading.quality == Quality::Good
        && reading.received_utc_ms <= issued
        && reading.measured_utc_ms <= issued
        && reading.window_start_utc_ms.is_none()
        && range.contains(&value))
    .then_some((reading, value))
}

fn first_limit(samples: &[HydraulicSample], estimate: &Estimate, floor: f64) -> Option<FirstLimit> {
    let initial = estimate.outlet?.value;
    if initial < floor {
        return Some(FirstLimit {
            lower_utc_ms: estimate.utc_ms,
            upper_utc_ms: estimate.utc_ms,
            outlet_pressure_pa_abs: initial,
        });
    }
    let index = samples
        .iter()
        .position(|sample| sample.outlet_pressure_pa_abs < floor)?;
    let upper = samples[index];
    Some(FirstLimit {
        lower_utc_ms: index
            .checked_sub(1)
            .map_or(estimate.utc_ms, |prior| samples[prior].utc_ms),
        upper_utc_ms: upper.utc_ms,
        outlet_pressure_pa_abs: upper.outlet_pressure_pa_abs,
    })
}
