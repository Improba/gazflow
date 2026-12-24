//! Causal state reconstruction for a horizontal quasi-steady pipe or passive network.

pub mod mesh;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::measurement_replay::{Quality, Reading, Replay, ReplayError, Unit};

const HUBER: f64 = 1.5;
const DISAGREEMENT_SIGMAS: f64 = 4.0;
const SUSPECT_MULTIPLIER: f64 = 3.0;
const NOMINAL_95: f64 = 1.96;
/// Minimum coincidences for a gauge offset. The standard error of the median,
/// 1.253 × 1.4826 × MAD / √n, is asymptotic: in Gaussian simulations, the ±1.96σ
/// interval covers only 65 % of the true offset at n = 3 and 89 % at n = 10.
const MIN_CALIBRATION_SAMPLES: usize = 10;

/// Errors in the definition or numerical domain of the reconstruction.
#[derive(Debug, thiserror::Error)]
pub enum EstimationError {
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Replay(#[from] ReplayError),
}

type Result<T> = std::result::Result<T, EstimationError>;

fn invalid(reason: impl Into<String>) -> EstimationError {
    EstimationError::Invalid(reason.into())
}

/// A pressure observation positioned on the pipe.
#[derive(Clone, Debug, PartialEq)]
pub struct PressureGauge {
    pub sensor: String,
    pub fraction: f64,
    pub noise_floor_pa: f64,
}

/// Metadata required to reconstruct a single constant-throughflow pipe.
#[derive(Clone, Debug, PartialEq)]
pub struct PipeModel {
    /// Total loss coefficient in Pa²/(kg/s)², for the equation in the module documentation.
    pub pressure_drop_coefficient: f64,
    /// Signed flow, positive from inlet to outlet.
    pub flow_sensor: String,
    /// Inlet reference against which any other gauge's constant offset is calibrated.
    pub reference_pressure: String,
    pub gauges: Vec<PressureGauge>,
}

/// Freshness and uncertainty limits held fixed across the replay.
#[derive(Clone, Copy, Debug)]
pub struct EstimationOptions {
    pub max_pressure_age_ms: u64,
    pub max_pressure_half_width_pa: f64,
    pub pressure_process_stddev_pa_per_minute: f64,
}

/// Instantaneous Huber fit, or a causal local-linear fit over historical Huber estimates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum EstimationMethod {
    Snapshot,
    Window { lookback_ms: u64 },
}

/// Offset relative to the designated reference instrument, computed on a prior interval.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GaugeCalibration {
    pub offset_pa: f64,
    pub offset_stddev_pa: f64,
    pub samples: usize,
}

/// Offline calibration bound to the pipe geometry, gauge mapping and interval.
#[derive(Clone, Debug, PartialEq)]
pub struct Calibration {
    model: PipeModel,
    interval: Range<i64>,
    pub gauges: BTreeMap<String, GaugeCalibration>,
}

/// A diagnostic accompanies each uncertain or unobservable result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Issue {
    FlowMissing,
    FlowSuspect,
    PressureAnchorMissing,
    PressureStale,
    HistoricalPressure,
    PressureSuspect,
    PressureConflict,
    WideInterval,
    InvalidHydraulicState,
}

/// Canonical value and propagated nominal interval half-width (1.96 × scale).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Value {
    pub value: f64,
    pub nominal_95_half_width: f64,
}

/// Unobservable quantities have no numeric estimate. Any issue requires explicit attention.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Estimate {
    pub utc_ms: i64,
    pub method: EstimationMethod,
    pub flow: Option<Value>,
    pub inlet: Option<Value>,
    pub outlet: Option<Value>,
    pub pressure_age_ms: Option<u64>,
    pub issues: Vec<Issue>,
}

/// Frozen estimator geometry, calibration and freshness policy.
pub struct Estimator {
    model: PipeModel,
    options: EstimationOptions,
    calibration: Option<Calibration>,
}

#[derive(Clone, Copy)]
struct Sample {
    value: f64,
    sigma: f64,
    suspect: bool,
}

struct Anchor {
    utc_ms: i64,
    pressure: f64,
    sigma: f64,
    conflict: bool,
    suspect: bool,
}

impl PipeModel {
    fn validate(&self) -> Result<()> {
        let mut names = BTreeSet::from([self.flow_sensor.as_str()]);
        if !self.pressure_drop_coefficient.is_finite()
            || self.pressure_drop_coefficient <= 0.0
            || self.flow_sensor.trim().is_empty()
            || !self
                .gauges
                .iter()
                .any(|gauge| gauge.sensor == self.reference_pressure && gauge.fraction == 0.0)
            || self.gauges.iter().any(|gauge| {
                gauge.sensor.trim().is_empty()
                    || !names.insert(&gauge.sensor)
                    || !(0.0..=1.0).contains(&gauge.fraction)
                    || !gauge.noise_floor_pa.is_finite()
                    || gauge.noise_floor_pa <= 0.0
            })
        {
            return Err(invalid(
                "configuration de la conduite ou des sondes invalide",
            ));
        }
        Ok(())
    }

    fn validate_archive(&self, replay: &Replay) -> Result<()> {
        let check = |name, unit| {
            if replay
                .sensor(name)
                .is_some_and(|sensor| sensor.unit.canonical() == unit)
            {
                Ok(())
            } else {
                Err(invalid(format!(
                    "capteur absent ou unité incompatible : {name}"
                )))
            }
        };
        check(&self.flow_sensor, Unit::KgS)?;
        for gauge in &self.gauges {
            check(&gauge.sensor, Unit::PaAbs)?;
        }
        Ok(())
    }
}

impl Estimator {
    /// Create an estimator with frozen settings. An absent calibration uses zero offsets.
    pub fn new(
        model: PipeModel,
        options: EstimationOptions,
        calibration: Option<Calibration>,
    ) -> Result<Self> {
        model.validate()?;
        if !options.max_pressure_half_width_pa.is_finite()
            || options.max_pressure_half_width_pa <= 0.0
            || !options.pressure_process_stddev_pa_per_minute.is_finite()
            || options.pressure_process_stddev_pa_per_minute < 0.0
        {
            return Err(invalid("limites d’incertitude invalides"));
        }
        if let Some(calibration) = &calibration {
            let mapped = model
                .gauges
                .iter()
                .filter(|gauge| gauge.sensor != model.reference_pressure);
            if calibration.model != model
                || mapped.clone().count() != calibration.gauges.len()
                || mapped.into_iter().any(|gauge| {
                    calibration.gauges.get(&gauge.sensor).is_none_or(|entry| {
                        entry.samples < MIN_CALIBRATION_SAMPLES
                            || !entry.offset_pa.is_finite()
                            || !entry.offset_stddev_pa.is_finite()
                            || entry.offset_stddev_pa < 0.0
                    })
                })
            {
                return Err(invalid("calibration incompatible avec la conduite"));
            }
        }
        Ok(Self {
            model,
            options,
            calibration,
        })
    }

    /// Estimate stable relative offsets from an independent prior interval. The replay clock
    /// must be at its end so late corrections received after calibration remain inaccessible.
    pub fn calibrate(
        model: &PipeModel,
        replay: &Replay,
        interval: Range<i64>,
    ) -> Result<Calibration> {
        model.validate()?;
        model.validate_archive(replay)?;
        if interval.start >= interval.end || replay.now_utc_ms() != interval.end {
            return Err(invalid("horloge et période de calibration incompatibles"));
        }
        let mut gauges = BTreeMap::new();
        for gauge in model
            .gauges
            .iter()
            .filter(|gauge| gauge.sensor != model.reference_pressure)
        {
            let mut offsets = Vec::new();
            for observed in replay.readings(&gauge.sensor, interval.clone())? {
                let at = observed.measured_utc_ms;
                let pressure = good(Some(observed));
                let inlet = good(replay.reading(&model.reference_pressure, at));
                let flow = good(replay.reading(&model.flow_sensor, at));
                if let (Some(pressure), Some(inlet), Some(flow)) = (pressure, inlet, flow) {
                    let coefficient = model.pressure_drop_coefficient * gauge.fraction;
                    if let Some(expected) = shifted_pressure(inlet, -coefficient, flow) {
                        offsets.push(pressure - expected);
                    }
                }
            }
            if offsets.len() < MIN_CALIBRATION_SAMPLES {
                return Err(invalid(format!(
                    "calibration inobservable pour {}",
                    gauge.sensor
                )));
            }
            let offset_pa = median(&mut offsets);
            let mut deviations: Vec<_> = offsets
                .iter()
                .map(|offset| (offset - offset_pa).abs())
                .collect();
            let offset_stddev_pa =
                1.253 * 1.4826 * median(&mut deviations) / (offsets.len() as f64).sqrt();
            gauges.insert(
                gauge.sensor.clone(),
                GaugeCalibration {
                    offset_pa,
                    offset_stddev_pa,
                    samples: offsets.len(),
                },
            );
        }
        Ok(Calibration {
            model: model.clone(),
            interval,
            gauges,
        })
    }

    /// Reconstruct the present state from received readings. Aggregates and bad values
    /// are excluded; historical revisions affect only estimates made after their reception.
    pub fn estimate(&self, replay: &Replay, method: EstimationMethod) -> Result<Estimate> {
        self.model.validate_archive(replay)?;
        let now = replay.now_utc_ms();
        if self
            .calibration
            .as_ref()
            .is_some_and(|calibration| now < calibration.interval.end)
        {
            return Err(invalid("estimation antérieure à la fin de la calibration"));
        }
        let mut issues = BTreeSet::new();
        let flow = sample(replay.reading(&self.model.flow_sensor, now), 0.0);
        match flow {
            None => {
                issues.insert(Issue::FlowMissing);
            }
            Some(flow) if flow.suspect => {
                issues.insert(Issue::FlowSuspect);
            }
            _ => {}
        }
        let mut anchors = self.anchors(replay, method, &mut issues)?;
        let pressure_age_ms = anchors.last().map(|anchor| now.abs_diff(anchor.utc_ms));
        let (inlet, outlet) = match pressure_age_ms {
            None => {
                issues.insert(Issue::PressureAnchorMissing);
                (None, None)
            }
            Some(age) if age > self.options.max_pressure_age_ms => {
                issues.insert(Issue::PressureStale);
                (None, None)
            }
            Some(age) => {
                if age > 0 {
                    issues.insert(Issue::HistoricalPressure);
                }
                if anchors.iter().any(|anchor| anchor.conflict) {
                    issues.insert(Issue::PressureConflict);
                }
                if anchors.iter().any(|anchor| anchor.suspect) {
                    issues.insert(Issue::PressureSuspect);
                }
                let (pressure, sigma) = match method {
                    EstimationMethod::Snapshot => {
                        let anchor = anchors.pop().expect("pressure age implies an anchor");
                        (anchor.pressure, anchor.sigma)
                    }
                    EstimationMethod::Window { lookback_ms } => {
                        linear_window(&anchors, now, lookback_ms)
                    }
                };
                let sigma = sigma
                    + self.options.pressure_process_stddev_pa_per_minute * age as f64 / 60_000.0;
                let inlet = value(pressure, sigma).filter(|estimate| estimate.value > 0.0);
                let outlet = flow.filter(|_| inlet.is_some()).and_then(|flow| {
                    let coefficient = self.model.pressure_drop_coefficient;
                    let estimate = shifted_pressure(pressure, -coefficient, flow.value)?;
                    let propagated = sigma * pressure / estimate
                        + (coefficient * flow.value.abs() / estimate) * flow.sigma;
                    value(estimate, propagated)
                });
                if inlet.is_none() || (outlet.is_none() && flow.is_some()) {
                    issues.insert(Issue::InvalidHydraulicState);
                }
                if inlet.iter().chain(outlet.iter()).any(|estimated| {
                    estimated.nominal_95_half_width > self.options.max_pressure_half_width_pa
                }) {
                    issues.insert(Issue::WideInterval);
                }
                (inlet, outlet)
            }
        };
        Ok(Estimate {
            utc_ms: now,
            method,
            flow: flow.and_then(|flow| value(flow.value, flow.sigma)),
            inlet,
            outlet,
            pressure_age_ms,
            issues: issues.into_iter().collect(),
        })
    }

    fn anchors(
        &self,
        replay: &Replay,
        method: EstimationMethod,
        issues: &mut BTreeSet<Issue>,
    ) -> Result<Vec<Anchor>> {
        let now = replay.now_utc_ms();
        let mut times = BTreeSet::from([now]);
        if let EstimationMethod::Window { lookback_ms } = method {
            if lookback_ms == 0 || lookback_ms < self.options.max_pressure_age_ms {
                return Err(invalid(
                    "fenêtre temporelle inférieure à l’âge admis ou vide",
                ));
            }
            let start =
                (i128::from(now) - i128::from(lookback_ms)).max(i128::from(i64::MIN)) as i64;
            // Calibration samples remain outside the online fit and its historical window.
            let start = self
                .calibration
                .as_ref()
                .map_or(start, |calibration| start.max(calibration.interval.end));
            for gauge in &self.model.gauges {
                times.extend(
                    replay
                        .readings(&gauge.sensor, start..now)?
                        .map(|reading| reading.measured_utc_ms),
                );
            }
        }
        Ok(times
            .into_iter()
            .filter_map(|at| self.anchor(replay, at, issues))
            .collect())
    }

    fn anchor(&self, replay: &Replay, at: i64, issues: &mut BTreeSet<Issue>) -> Option<Anchor> {
        let flow = sample(replay.reading(&self.model.flow_sensor, at), 0.0);
        let mut pressures = Vec::new();
        for gauge in &self.model.gauges {
            let Some(mut pressure) =
                sample(replay.reading(&gauge.sensor, at), gauge.noise_floor_pa)
            else {
                continue;
            };
            if let Some(offset) = self
                .calibration
                .as_ref()
                .and_then(|calibration| calibration.gauges.get(&gauge.sensor))
            {
                pressure.value -= offset.offset_pa;
                pressure.sigma = pressure.sigma.hypot(offset.offset_stddev_pa);
            }
            let coefficient = self.model.pressure_drop_coefficient * gauge.fraction;
            if coefficient != 0.0 {
                let Some(flow) = flow else { continue };
                let Some(inlet) = shifted_pressure(pressure.value, coefficient, flow.value) else {
                    issues.insert(Issue::InvalidHydraulicState);
                    continue;
                };
                pressure.sigma = pressure.sigma * pressure.value / inlet
                    + (coefficient * flow.value.abs() / inlet) * flow.sigma;
                pressure.value = inlet;
                pressure.suspect |= flow.suspect;
            }
            if pressure.value > 0.0
                && pressure.sigma > 0.0
                && value(pressure.value, pressure.sigma).is_some()
            {
                pressures.push(pressure);
            } else {
                issues.insert(Issue::InvalidHydraulicState);
            }
        }
        robust_anchor(at, &pressures)
    }
}

fn sample(reading: Option<&Reading>, minimum_sigma: f64) -> Option<Sample> {
    let reading = reading?;
    if !reading.quality.observable() || reading.window_start_utc_ms.is_some() {
        return None;
    }
    let suspect = reading.quality == Quality::Suspect;
    let sigma = reading.uncertainty_stddev.max(minimum_sigma)
        * if suspect { SUSPECT_MULTIPLIER } else { 1.0 };
    let measured = reading.value?;
    value(measured, sigma)?;
    Some(Sample {
        value: measured,
        sigma,
        suspect,
    })
}

fn good(reading: Option<&Reading>) -> Option<f64> {
    sample(reading, 0.0)
        .filter(|sample| !sample.suspect)
        .map(|sample| sample.value)
}

fn shifted_pressure(pressure: f64, coefficient: f64, flow: f64) -> Option<f64> {
    if !pressure.is_finite() || pressure <= 0.0 {
        return None;
    }
    let squared = pressure.powi(2) + coefficient * flow * flow.abs();
    (squared.is_finite() && squared > 0.0).then(|| squared.sqrt())
}

fn value(value: f64, sigma: f64) -> Option<Value> {
    let nominal_95_half_width = NOMINAL_95 * sigma;
    (value.is_finite() && nominal_95_half_width.is_finite() && sigma >= 0.0).then_some(Value {
        value,
        nominal_95_half_width,
    })
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    let middle = values.len() / 2;
    if values.len().is_multiple_of(2) {
        values[middle - 1].midpoint(values[middle])
    } else {
        values[middle]
    }
}

fn robust_anchor(at: i64, samples: &[Sample]) -> Option<Anchor> {
    let mut lower = samples
        .iter()
        .map(|sample| sample.value)
        .min_by(f64::total_cmp)?;
    let mut upper = samples
        .iter()
        .map(|sample| sample.value)
        .max_by(f64::total_cmp)?;
    let min_sigma = samples
        .iter()
        .map(|sample| sample.sigma)
        .min_by(f64::total_cmp)?;
    let spread = upper - lower;
    // Normalized score preserves the Huber root while keeping reciprocal weights bounded.
    for _ in 0..50 {
        let center = lower.midpoint(upper);
        if center == lower || center == upper {
            break;
        }
        let score: f64 = samples
            .iter()
            .map(|sample| {
                ((sample.value - center) / sample.sigma).clamp(-HUBER, HUBER)
                    * (min_sigma / sample.sigma)
            })
            .sum();
        if score == 0.0 {
            lower = center;
            upper = center;
            break;
        }
        if score > 0.0 {
            lower = center;
        } else {
            upper = center;
        }
    }
    let pressure = lower.midpoint(upper);
    let mut weight_sum = 0.0;
    let mut weighted_sigma = 0.0;
    for sample in samples {
        let residual = ((sample.value - pressure) / sample.sigma).abs();
        let weight = (min_sigma / sample.sigma).powi(2) * (HUBER / residual.max(HUBER));
        weight_sum += weight;
        weighted_sigma += weight * sample.sigma;
    }
    let conflict = samples.iter().enumerate().any(|(index, left)| {
        samples[index + 1..].iter().any(|right| {
            (left.value - right.value).abs() > DISAGREEMENT_SIGMAS * left.sigma.hypot(right.sigma)
        })
    });
    let sigma = (weighted_sigma / weight_sum).max(if conflict { spread } else { 0.0 });
    Some(Anchor {
        utc_ms: at,
        pressure,
        sigma,
        conflict,
        suspect: samples.iter().any(|sample| sample.suspect),
    })
}

fn linear_window(anchors: &[Anchor], now: i64, lookback_ms: u64) -> (f64, f64) {
    let latest = anchors
        .last()
        .expect("window requires at least one pressure anchor");
    if anchors.len() == 1 {
        return (latest.pressure, latest.sigma);
    }
    let min_sigma = anchors
        .iter()
        .map(|anchor| anchor.sigma)
        .fold(f64::INFINITY, f64::min);
    let points: Vec<_> = anchors
        .iter()
        .map(|anchor| {
            let x = -(now.abs_diff(anchor.utc_ms) as f64) / lookback_ms as f64;
            (x, (min_sigma / anchor.sigma).powi(2), anchor)
        })
        .collect();
    let weight_sum: f64 = points.iter().map(|(_, weight, _)| weight).sum();
    let mean_x = points.iter().map(|(x, weight, _)| weight * x).sum::<f64>() / weight_sum;
    let mean_pressure = points
        .iter()
        .map(|(_, weight, anchor)| weight * anchor.pressure)
        .sum::<f64>()
        / weight_sum;
    let spread_x: f64 = points
        .iter()
        .map(|(x, weight, _)| weight * (x - mean_x).powi(2))
        .sum();
    if spread_x <= f64::EPSILON {
        return (latest.pressure, latest.sigma);
    }
    let slope = points
        .iter()
        .map(|(x, weight, anchor)| weight * (x - mean_x) * (anchor.pressure - mean_pressure))
        .sum::<f64>()
        / spread_x;
    let inlet = mean_pressure - slope * mean_x;
    let uncertainty: f64 = points
        .iter()
        .map(|(x, weight, anchor)| {
            let influence = weight * (1.0 / weight_sum - mean_x * (x - mean_x) / spread_x);
            influence.abs() * anchor.sigma
        })
        .sum();
    // The line spends two degrees of freedom. With inverse-variance weights,
    // E[Σ w r²] = (n − 2) σ₀², so the mean weighted square is scaled by n/(n − 2).
    // Two anchors fit exactly and leave no residual to correct.
    let n = points.len() as f64;
    let degrees_of_freedom_correction = if points.len() > 2 { n / (n - 2.0) } else { 1.0 };
    let residual_variance: f64 = points
        .iter()
        .map(|(x, weight, anchor)| weight * (anchor.pressure - (inlet + slope * x)).powi(2))
        .sum::<f64>()
        / weight_sum
        * degrees_of_freedom_correction;
    (inlet, uncertainty + residual_variance.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(utc_ms: i64, pressure: f64) -> Anchor {
        Anchor {
            utc_ms,
            pressure,
            sigma: 10.0,
            conflict: false,
            suspect: false,
        }
    }

    /// Audit E-09: three anchors at x = −1, −½, 0 with residuals (−⅔, 4⁄3, −⅔) Pa.
    /// Σ r² = 8⁄3 over n − 2 = 1 degree of freedom gives a residual scale of √(8⁄3),
    /// not √(8⁄9) as the uncorrected weighted mean square.
    #[test]
    fn window_residual_scale_counts_the_two_fitted_coefficients() {
        let anchors = [
            anchor(0, 100.0),
            anchor(60_000, 112.0),
            anchor(120_000, 120.0),
        ];
        let (inlet, sigma) = linear_window(&anchors, 120_000, 120_000);
        assert!((inlet - 362.0 / 3.0).abs() < 1e-9);
        // Influences (−1⁄6, 1⁄3, 5⁄6) times 10 Pa, then the residual term.
        let expected = 40.0 / 3.0 + (8.0_f64 / 3.0).sqrt();
        assert!((sigma - expected).abs() < 1e-9, "{sigma} {expected}");
        // Two anchors fit exactly: influences (0, 1), no residual term.
        let (_, two) = linear_window(&anchors[1..], 120_000, 120_000);
        assert!((two - 10.0).abs() < 1e-9, "{two}");
    }
}
