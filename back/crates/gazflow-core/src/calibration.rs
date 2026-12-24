//! Joint calibration of hydraulic pipe parameters from timestamped stationary observations.

use std::collections::{BTreeMap, BTreeSet};

use faer::{Mat, linalg::solvers::Svd};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    assembly::system::calibration::Tangent,
    elements::station::law::StationMode,
    gas::eos::EosSpecification,
    network::{Element, Network, SimulationConditions, StationControl},
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, PipeAdjustment, SteadyConfig, WarmStart},
    units::ReferenceConditions,
};

mod chi_square;
mod measurements;
use measurements::{PreparedMeasurements, Sensor, prepare};

/// Condition index of the column-equilibrated weighted Jacobian above which two or
/// more parameters are reported as nearly collinear. Belsley, Kuh and Welsch,
/// *Regression Diagnostics* (1980), ch. 3: indices of 30 and above reveal strong
/// near-dependencies. Equilibration makes the index independent of parameter units
/// and of a common scale of the declared uncertainties, unlike the raw condition
/// number: in the single-pipe roughness and efficiency case of the study audit
/// (E-02), the raw number is 695 while the 95 % roughness factor is ×117.
const COLLINEARITY_CONDITION_INDEX: f64 = 30.0;

/// Upper-tail probability under which the global chi-square test rejects the
/// model or the declared standard deviations.
const CHI_SQUARE_REJECTION: f64 = 0.01;

/// Quantity estimated jointly for an explicitly listed group of pipes.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ParameterQuantity {
    RoughnessM,
    PipeEfficiency,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Parameter {
    pub id: String,
    pub pipe_ids: Vec<String>,
    pub quantity: ParameterQuantity,
    pub lower: f64,
    pub upper: f64,
    pub initial: f64,
}

/// Input quantity before conversion to absolute pressure or signed mass flow.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementQuantity {
    Pressure,
    MassFlow,
    NormalVolumeFlow,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum MeasurementUnit {
    #[serde(rename = "Pa")]
    Pascal,
    #[serde(rename = "bar")]
    Bar,
    #[serde(rename = "kg/s")]
    KgPerS,
    #[serde(rename = "m3/s")]
    M3PerS,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PressureBasis {
    Absolute,
    Gauge,
}

/// One raw measurement. Required metrology fields are optional at the reader boundary
/// so their absence can be reported with the original row instead of losing the row.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Measurement {
    pub object_id: String,
    pub time: Option<String>,
    pub quantity: MeasurementQuantity,
    pub value: f64,
    pub unit: Option<MeasurementUnit>,
    pub standard_deviation: Option<f64>,
    pub pressure_basis: Option<PressureBasis>,
    pub atmospheric_pressure_pa_abs: Option<f64>,
    pub normal_reference: Option<ReferenceConditions>,
}

/// Boundary conditions and an RFC 3339 timestamp for one stationary snapshot.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct OperatingPoint {
    pub time: String,
    pub conditions: SimulationConditions,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct CalibrationOptions {
    pub model_options: ModelOptions,
    pub solver_options: SolverOptions,
    pub max_iterations: u32,
    pub logarithmic_step_tolerance: f64,
}

impl Default for CalibrationOptions {
    fn default() -> Self {
        Self {
            model_options: ModelOptions::default(),
            solver_options: SolverOptions::default(),
            max_iterations: 40,
            logarithmic_step_tolerance: 1e-8,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CalibrationStatus {
    Completed,
    NotConverged,
    IllPosed,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Identifiability {
    Identified,
    RankDeficient,
    Undetermined,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActiveBound {
    Lower,
    Upper,
}

#[derive(Clone, Debug, Serialize)]
pub struct Estimate {
    pub object_id: String,
    pub pipe_ids: Vec<String>,
    pub quantity: ParameterQuantity,
    pub value: f64,
    pub active_bound: Option<ActiveBound>,
    pub confidence_interval: Option<[f64; 2]>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Statistics {
    pub count: usize,
    /// Root mean square of the residual divided by its declared standard deviation.
    pub weighted_rmse: Option<f64>,
    /// Mean of predicted minus observed values: positive when the model overestimates.
    pub bias_si: Option<f64>,
    pub rmse_si: Option<f64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RejectedRow {
    /// One-based position in the submitted list.
    pub row: usize,
    pub object_id: String,
    pub time: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct Residual {
    pub row: usize,
    pub object_id: String,
    pub time: String,
    pub quantity: MeasurementQuantity,
    pub observed_si: f64,
    pub predicted_si: f64,
    pub standard_deviation_si: f64,
    pub standardized: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct FittedSnapshot {
    pub time: String,
    pub model_stamp: ModelStamp,
}

#[derive(Clone, Debug, Serialize)]
pub struct CalibrationResult {
    pub status: CalibrationStatus,
    /// Estimates presented as a result: filled only when the status is `Completed`.
    pub estimates: Vec<Estimate>,
    /// Last iterate of an unfinished fit, kept for diagnosis only. It is never a result.
    pub last_iterate: Option<Vec<Estimate>>,
    /// Covariance on the physical parameter scales in the same order as estimates.
    pub covariance: Option<Vec<Vec<f64>>>,
    pub condition_number: Option<f64>,
    /// Condition number after scaling each Jacobian column to unit norm. Above 30,
    /// some parameters are nearly collinear and a warning is issued.
    pub scaled_condition_number: Option<f64>,
    /// Sum of squared standardized residuals at the last evaluated iterate.
    pub chi_square: Option<f64>,
    /// Accepted rows minus parameter groups.
    pub degrees_of_freedom: Option<usize>,
    /// P(χ²_ν > chi_square). Below 0.01 the model or the declared uncertainties
    /// are rejected and the published intervals are likely too narrow.
    pub chi_square_p_value: Option<f64>,
    pub identifiability: Identifiability,
    pub rank: usize,
    pub pressure_statistics: Statistics,
    pub flow_statistics: Statistics,
    pub objective: Option<f64>,
    pub iterations: u32,
    pub residuals: Vec<Residual>,
    pub rejected: Vec<RejectedRow>,
    pub snapshots: Vec<FittedSnapshot>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Error)]
pub enum CalibrationError {
    #[error("invalid calibration input: {0}")]
    Input(String),
    #[error("no exact hydraulic sensitivity: {0}")]
    UnsupportedDerivative(String),
    #[error("calibration numerical failure: {0}")]
    Numerical(String),
}

struct Evaluation {
    jacobian: Mat<f64>,
    residuals: Vec<Residual>,
    standardized: Vec<f64>,
    cost: f64,
    snapshots: Vec<FittedSnapshot>,
    warm: Vec<WarmStart>,
}

struct Fit<'a> {
    network: &'a Network,
    parameters: &'a [Parameter],
    points: &'a [OperatingPoint],
    measurements: &'a PreparedMeasurements,
    config: &'a SteadyConfig<'a>,
    model: ModelOptions,
    solver: SolverOptions,
}

impl Fit<'_> {
    fn evaluate(&self, x: &[f64], warm: Option<&[WarmStart]>) -> Result<Evaluation, String> {
        let adjustments = adjusted_pipes(self.config, self.parameters, x);
        let config = SteadyConfig {
            pipe_adjustments: Some(&adjustments),
            ..*self.config
        };
        let network_fingerprint = Fingerprint::from_bytes(
            &serde_json::to_vec(&(self.network, &adjustments)).map_err(|why| why.to_string())?,
        );
        let evaluation_mode = config
            .table
            .map_or(EosEvaluation::Direct, |(table, _)| table.evaluation());
        let mut jacobian = Mat::zeros(self.measurements.accepted, self.parameters.len());
        let mut residuals = Vec::with_capacity(self.measurements.accepted);
        let mut standardized = Vec::with_capacity(self.measurements.accepted);
        let mut snapshots = Vec::new();
        let mut next_warm = Vec::new();
        for (i, (point, measurements)) in self.measurements.by_time.iter().enumerate() {
            let source = &self.points[*point];
            let time = &source.time;
            let conditions_fingerprint = Fingerprint::from_bytes(
                &serde_json::to_vec(&source.conditions).map_err(|why| why.to_string())?,
            );
            let stamp = ModelStamp::new(
                self.model,
                self.solver,
                network_fingerprint.clone(),
                conditions_fingerprint,
                evaluation_mode,
            )
            .map_err(|why| why.to_string())?;
            let mut tangents: Vec<Tangent> = Vec::new();
            let solution = steady::solve_observed(
                self.network,
                &source.conditions,
                &config,
                warm.and_then(|w| w.get(i)),
                stamp,
                |system, state, floating| {
                    tangents = system.calibration_tangents(
                        state,
                        floating,
                        &source.conditions,
                        self.parameters,
                    )?;
                    Ok(())
                },
            )
            .map_err(|why| format!("{time}: {why}"))?;
            let observed = solution.values();
            if observed
                .compressor_stations
                .values()
                .any(|point| point.mode == StationMode::OutsideEnvelope)
            {
                return Err(format!(
                    "{time}: compressor station outside its operating envelope"
                ));
            }
            for measurement in measurements {
                let row = residuals.len();
                let predicted = match measurement.sensor {
                    Sensor::Pressure => observed.pressure_pa_abs[&measurement.object_id],
                    Sensor::Flow => observed.mass_flow_kg_s[&measurement.object_id],
                };
                let z = (predicted - measurement.value) / measurement.sigma;
                for (column, tangent) in tangents.iter().enumerate() {
                    let slope = match measurement.sensor {
                        Sensor::Pressure => tangent.pressures[&measurement.object_id],
                        Sensor::Flow => tangent.flows[&measurement.object_id],
                    };
                    jacobian[(row, column)] = slope / measurement.sigma;
                }
                standardized.push(z);
                residuals.push(Residual {
                    row: measurement.row,
                    object_id: measurement.object_id.clone(),
                    time: measurement.time.clone(),
                    quantity: measurement.quantity,
                    observed_si: measurement.value,
                    predicted_si: predicted,
                    standard_deviation_si: measurement.sigma,
                    standardized: z,
                });
            }
            next_warm.push(WarmStart::from(observed));
            snapshots.push(FittedSnapshot {
                time: time.clone(),
                model_stamp: solution.stamp().clone(),
            });
        }
        let cost = standardized.iter().map(|z| 0.5 * z * z).sum::<f64>();
        if !cost.is_finite()
            || jacobian
                .col_iter()
                .any(|column| column.iter().any(|v| !v.is_finite()))
        {
            return Err("nonfinite weighted residual or sensitivity".into());
        }
        Ok(Evaluation {
            jacobian,
            residuals,
            standardized,
            cost,
            snapshots,
            warm: next_warm,
        })
    }
}

fn adjusted_pipes(
    config: &SteadyConfig<'_>,
    parameters: &[Parameter],
    x: &[f64],
) -> BTreeMap<String, PipeAdjustment> {
    let mut resolved = config.pipe_adjustments.cloned().unwrap_or_default();
    for (parameter, &log_value) in parameters.iter().zip(x) {
        let value = log_value.exp().clamp(parameter.lower, parameter.upper);
        for id in &parameter.pipe_ids {
            let pipe = resolved.entry(id.clone()).or_default();
            match parameter.quantity {
                ParameterQuantity::RoughnessM => pipe.roughness_m = Some(value),
                ParameterQuantity::PipeEfficiency => pipe.efficiency = Some(value),
            }
        }
    }
    resolved
}

fn validate_parameters(
    network: &Network,
    parameters: &[Parameter],
) -> Result<(), CalibrationError> {
    if parameters.is_empty() {
        return Err(CalibrationError::Input(
            "expected at least one pipe parameter group".into(),
        ));
    }
    let mut group_ids = BTreeSet::new();
    let mut adjustments = BTreeSet::new();
    for p in parameters {
        if p.id.trim().is_empty()
            || !group_ids.insert(&p.id)
            || p.pipe_ids.is_empty()
            || ![p.lower, p.upper, p.initial]
                .into_iter()
                .all(|v| v > 0.0 && v.is_finite())
            || p.lower >= p.upper
            || !(p.lower..=p.upper).contains(&p.initial)
        {
            return Err(CalibrationError::Input(format!(
                "invalid parameter group {}",
                p.id
            )));
        }
        for id in &p.pipe_ids {
            let Some(Element::Pipe { diameter_m, .. }) =
                network.elements.iter().find(|e| e.link().id == *id)
            else {
                return Err(CalibrationError::Input(format!("{id} is not a pipe")));
            };
            if !adjustments.insert((p.quantity, id)) {
                return Err(CalibrationError::Input(format!(
                    "duplicate {:?} parameter for {id}",
                    p.quantity
                )));
            }
            if match p.quantity {
                ParameterQuantity::RoughnessM => p.upper >= diameter_m.metres(),
                ParameterQuantity::PipeEfficiency => p.upper > 1.0,
            } {
                return Err(CalibrationError::Input(format!(
                    "unphysical parameter bounds for {id}"
                )));
            }
        }
    }
    Ok(())
}

/// Pipes carrying both a roughness and an efficiency group. On one pipe the effective
/// friction factor is λ(ε, Re)/η²: the two Jacobian columns differ only through the
/// weak Reynolds dependence of Colebrook-White.
fn confounded_pipes(parameters: &[Parameter]) -> Vec<String> {
    let mut quantities: BTreeMap<&str, BTreeSet<ParameterQuantity>> = BTreeMap::new();
    for p in parameters {
        for id in &p.pipe_ids {
            quantities.entry(id).or_default().insert(p.quantity);
        }
    }
    quantities
        .into_iter()
        .filter(|(_, set)| set.len() > 1)
        .map(|(id, _)| id.to_owned())
        .collect()
}

/// Condition number of the weighted Jacobian after scaling each column to unit norm.
fn scaled_condition_number(jacobian: &Mat<f64>) -> Option<f64> {
    let norms: Vec<f64> = jacobian
        .col_iter()
        .map(|column| column.iter().map(|v| v * v).sum::<f64>().sqrt())
        .collect();
    if norms.iter().any(|n| !(n.is_finite() && *n > 0.0)) {
        return None;
    }
    let scaled = Mat::from_fn(jacobian.nrows(), jacobian.ncols(), |i, j| {
        jacobian[(i, j)] / norms[j]
    });
    let singular = singular_values(&scaled.thin_svd().ok()?);
    let largest = singular.iter().copied().fold(0.0, f64::max);
    let smallest = singular.iter().copied().fold(f64::INFINITY, f64::min);
    (smallest > 0.0).then(|| largest / smallest)
}

fn validate_exact_closure(
    network: &Network,
    points: &[OperatingPoint],
    config: &SteadyConfig<'_>,
) -> Result<(), CalibrationError> {
    if config.table.is_some()
        || matches!(
            config.eos.specification(),
            Some(EosSpecification::IdealGas { .. })
        )
    {
        return Ok(());
    }
    for element in &network.elements {
        let id = &element.link().id;
        let needs_caloric_derivative = match element {
            Element::CvValve { .. } => true,
            Element::CompressorStation { .. } => points.iter().any(|p| {
                matches!(
                    p.conditions.stations.get(id),
                    Some(StationControl::InService(_) | StationControl::Simplified(_))
                )
            }),
            _ => false,
        };
        if needs_caloric_derivative {
            return Err(CalibrationError::UnsupportedDerivative(format!(
                "{id} needs an EOS interpolant with caloric derivatives for nonideal gas",
            )));
        }
    }
    Ok(())
}

fn singular_values(svd: &Svd<f64>) -> Vec<f64> {
    let diagonal = svd.S().column_vector();
    (0..diagonal.nrows()).map(|i| diagonal[i]).collect()
}

fn step(svd: &Svd<f64>, sigma: &[f64], residual: &[f64], lambda: f64, n: usize) -> Vec<f64> {
    let u = svd.U();
    let v = svd.V();
    let projected: Vec<_> = sigma
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let product: f64 = residual
                .iter()
                .enumerate()
                .map(|(j, &r)| u[(j, i)] * r)
                .sum();
            -s * product / (s * s + lambda)
        })
        .collect();
    (0..n)
        .map(|i| {
            projected
                .iter()
                .enumerate()
                .map(|(j, &p)| v[(i, j)] * p)
                .sum()
        })
        .collect()
}

fn feasible_gradient(
    evaluation: &Evaluation,
    x: &[f64],
    lo: &[f64],
    hi: &[f64],
    tolerance: f64,
) -> (Vec<usize>, f64) {
    let mut free = Vec::new();
    let mut stationarity = 0.0_f64;
    for (i, column) in evaluation.jacobian.col_iter().enumerate() {
        let gradient: f64 = column
            .iter()
            .zip(&evaluation.standardized)
            .map(|(&j, &r)| j * r)
            .sum();
        let curvature: f64 = column.iter().map(|j| j * j).sum();
        let blocked = ((x[i] - lo[i]).abs() <= tolerance && gradient >= 0.0)
            || ((hi[i] - x[i]).abs() <= tolerance && gradient <= 0.0);
        if curvature > 0.0 && !blocked {
            free.push(i);
            stationarity = stationarity.max(gradient.abs() / curvature);
        }
    }
    (free, stationarity)
}

fn covariance(svd: &Svd<f64>, sigma: &[f64], params: &[Estimate]) -> Vec<Vec<f64>> {
    let v = svd.V();
    (0..params.len())
        .map(|i| {
            (0..params.len())
                .map(|j| {
                    let log_covariance: f64 = sigma
                        .iter()
                        .enumerate()
                        .map(|(k, &s)| v[(i, k)] * v[(j, k)] / (s * s))
                        .sum();
                    params[i].value * params[j].value * log_covariance
                })
                .collect()
        })
        .collect()
}

fn statistics(rows: &[Residual], is_pressure: bool) -> Statistics {
    let mut total = Statistics::default();
    let (mut bias, mut variance, mut weighted) = (0.0, 0.0, 0.0);
    for row in rows
        .iter()
        .filter(|row| (row.quantity == MeasurementQuantity::Pressure) == is_pressure)
    {
        total.count += 1;
        let delta = row.predicted_si - row.observed_si;
        bias += delta;
        variance += delta * delta;
        weighted += row.standardized * row.standardized;
    }
    if total.count != 0 {
        let n = total.count as f64;
        total.bias_si = Some(bias / n);
        total.rmse_si = Some((variance / n).sqrt());
        total.weighted_rmse = Some((weighted / n).sqrt());
    }
    total
}

fn estimates(parameters: &[Parameter], x: &[f64], active_tolerance: f64) -> Vec<Estimate> {
    parameters
        .iter()
        .zip(x)
        .map(|(p, &z)| Estimate {
            object_id: p.id.clone(),
            pipe_ids: p.pipe_ids.clone(),
            quantity: p.quantity,
            value: z.exp().clamp(p.lower, p.upper),
            active_bound: if (z - p.lower.ln()).abs() <= active_tolerance {
                Some(ActiveBound::Lower)
            } else if (z - p.upper.ln()).abs() <= active_tolerance {
                Some(ActiveBound::Upper)
            } else {
                None
            },
            confidence_interval: None,
        })
        .collect()
}

fn no_fit(
    status: CalibrationStatus,
    reason: String,
    rejected: Vec<RejectedRow>,
    parameters: &[Parameter],
    x: &[f64],
    options: &CalibrationOptions,
) -> CalibrationResult {
    CalibrationResult {
        status,
        estimates: Vec::new(),
        last_iterate: Some(estimates(parameters, x, options.logarithmic_step_tolerance)),
        covariance: None,
        condition_number: None,
        scaled_condition_number: None,
        chi_square: None,
        degrees_of_freedom: None,
        chi_square_p_value: None,
        identifiability: Identifiability::Undetermined,
        rank: 0,
        pressure_statistics: Statistics::default(),
        flow_statistics: Statistics::default(),
        objective: None,
        iterations: 0,
        residuals: Vec::new(),
        rejected,
        snapshots: Vec::new(),
        warnings: vec![reason],
    }
}

/// Fits one or more bounded logarithmic pipe parameters against all matched stationary
/// snapshots. Every residual is divided by the uncertainty declared on its own row.
pub fn calibrate(
    network: &Network,
    parameters: &[Parameter],
    points: &[OperatingPoint],
    measurements: &[Measurement],
    config: &SteadyConfig<'_>,
    options: &CalibrationOptions,
) -> Result<CalibrationResult, CalibrationError> {
    validate_parameters(network, parameters)?;
    validate_exact_closure(network, points, config)?;
    if options.max_iterations == 0
        || !options.logarithmic_step_tolerance.is_finite()
        || options.logarithmic_step_tolerance <= 0.0
    {
        return Err(CalibrationError::Input(
            "invalid iteration count or logarithmic step tolerance".into(),
        ));
    }
    options
        .solver_options
        .validate()
        .map_err(|why| CalibrationError::Input(why.to_string()))?;
    let prepared = prepare(network, points, measurements, config)?;
    let lo: Vec<_> = parameters.iter().map(|p| p.lower.ln()).collect();
    let hi: Vec<_> = parameters.iter().map(|p| p.upper.ln()).collect();
    let mut x: Vec<_> = parameters.iter().map(|p| p.initial.ln()).collect();
    if prepared.accepted == 0 {
        return Ok(no_fit(
            CalibrationStatus::IllPosed,
            "no usable measurements".into(),
            prepared.rejected,
            parameters,
            &x,
            options,
        ));
    }
    let fit = Fit {
        network,
        parameters,
        points,
        measurements: &prepared,
        config,
        model: options.model_options,
        solver: options.solver_options,
    };
    let mut current = match fit.evaluate(&x, None) {
        Ok(value) => value,
        Err(reason) => {
            return Ok(no_fit(
                CalibrationStatus::NotConverged,
                reason,
                prepared.rejected,
                parameters,
                &x,
                options,
            ));
        }
    };
    let mut warnings = Vec::new();
    let mut converged = false;
    let mut damping = 1e-3;
    let mut iterations = 0;
    for iteration in 0..options.max_iterations {
        iterations = iteration + 1;
        let (free, stationarity) =
            feasible_gradient(&current, &x, &lo, &hi, options.logarithmic_step_tolerance);
        if stationarity <= options.logarithmic_step_tolerance {
            converged = true;
            break;
        }
        let feasible_jacobian = Mat::from_fn(current.jacobian.nrows(), free.len(), |i, j| {
            current.jacobian[(i, free[j])]
        });
        let svd = feasible_jacobian
            .thin_svd()
            .map_err(|why| CalibrationError::Numerical(format!("{why:?}")))?;
        let singular = singular_values(&svd);
        let largest = singular.iter().copied().fold(0.0, f64::max);
        let mut accepted = false;
        for _ in 0..14 {
            let proposal = step(
                &svd,
                &singular,
                &current.standardized,
                damping * largest * largest,
                free.len(),
            );
            let mut trial = x.clone();
            for (&i, &delta) in free.iter().zip(&proposal) {
                trial[i] = (x[i] + delta).clamp(lo[i], hi[i]);
            }
            if trial
                .iter()
                .zip(&x)
                .all(|(&a, &b)| (a - b).abs() <= options.logarithmic_step_tolerance)
            {
                break;
            }
            if let Ok(evaluation) = fit.evaluate(&trial, Some(&current.warm))
                && evaluation.cost < current.cost
            {
                x = trial;
                current = evaluation;
                damping = (damping * 0.25).max(f64::EPSILON);
                accepted = true;
                break;
            }
            damping *= 8.0;
        }
        if converged || !accepted {
            break;
        }
    }
    if !converged {
        warnings.push("calibration did not converge to the declared logarithmic tolerance".into());
    }
    // After the convergence diagnosis, which callers report first as the failure reason.
    warnings.extend(confounded_pipes(parameters).into_iter().map(|id| {
        format!(
            "{id} carries both a roughness and an efficiency group: only the effective \
             friction factor λ/η² is well determined, the two values are not separately identifiable"
        )
    }));
    let svd = current
        .jacobian
        .thin_svd()
        .map_err(|why| CalibrationError::Numerical(format!("{why:?}")))?;
    let sigma = singular_values(&svd);
    let largest = sigma.iter().copied().fold(0.0, f64::max);
    let cutoff =
        f64::EPSILON * current.jacobian.nrows().max(current.jacobian.ncols()) as f64 * largest;
    let rank = sigma.iter().filter(|&&s| s > cutoff).count();
    let identifiable = rank == parameters.len();
    let identifiability = if identifiable {
        Identifiability::Identified
    } else {
        Identifiability::RankDeficient
    };
    let condition_number =
        identifiable.then(|| largest / sigma.iter().copied().fold(f64::INFINITY, f64::min));
    let scaled_condition_number = identifiable
        .then(|| scaled_condition_number(&current.jacobian))
        .flatten();
    if scaled_condition_number.is_some_and(|index| index > COLLINEARITY_CONDITION_INDEX) {
        warnings.push(format!(
            "scaled condition number {:.0} above {COLLINEARITY_CONDITION_INDEX}: nearly collinear \
             parameters, the linearized intervals are wide and fragile",
            scaled_condition_number.unwrap_or_default()
        ));
    }
    let chi_square = 2.0 * current.cost;
    let degrees_of_freedom = current.standardized.len().saturating_sub(parameters.len());
    let chi_square_p_value = (degrees_of_freedom > 0)
        .then(|| chi_square::survival(chi_square, degrees_of_freedom as f64));
    if converged && chi_square_p_value.is_some_and(|p| p < CHI_SQUARE_REJECTION) {
        warnings.push(format!(
            "chi-square {chi_square:.3} for {degrees_of_freedom} degrees of freedom rejected \
             (p < {CHI_SQUARE_REJECTION}): model or declared standard deviations inconsistent, \
             intervals likely too narrow by about ×{:.2}",
            (chi_square / degrees_of_freedom as f64).sqrt()
        ));
    }
    let mut estimates = estimates(parameters, &x, options.logarithmic_step_tolerance);
    let at_bound = estimates.iter().any(|p| p.active_bound.is_some());
    if !identifiable {
        warnings.push(format!(
            "weighted Jacobian rank {rank}/{}: uncertainty intervals are undetermined",
            parameters.len()
        ));
    }
    if at_bound {
        warnings.push(
            "active parameter bound: unconstrained confidence intervals are not reported".into(),
        );
    }
    let mut published_covariance = None;
    if converged && identifiable && !at_bound {
        let covariance = covariance(&svd, &sigma, &estimates);
        // 97.5th percentile of the standard normal, NIST/SEMATECH e-Handbook §1.3.6.7.1.
        const CENTRAL_95_NORMAL_QUANTILE: f64 = 1.959_963_984_540_054;
        let intervals: Vec<_> = estimates
            .iter()
            .zip(&x)
            .enumerate()
            .map(|(i, (p, &z))| {
                let spread = CENTRAL_95_NORMAL_QUANTILE * covariance[i][i].sqrt() / p.value;
                [(z - spread).exp(), (z + spread).exp()]
            })
            .collect();
        if covariance.iter().flatten().all(|v| v.is_finite())
            && intervals
                .iter()
                .flatten()
                .all(|v| v.is_finite() && *v > 0.0)
        {
            for ((p, bounds), [lower, upper]) in estimates.iter_mut().zip(parameters).zip(intervals)
            {
                // The linearized interval may leave the declared physical domain.
                let clipped = [lower.max(bounds.lower), upper.min(bounds.upper)];
                if clipped != [lower, upper] {
                    warnings.push(format!(
                        "confidence interval of {} truncated to its declared bounds \
                         [{}, {}]: the linearized uncertainty exceeds them",
                        p.object_id, bounds.lower, bounds.upper
                    ));
                }
                p.confidence_interval = Some(clipped);
            }
            published_covariance = Some(covariance);
        } else {
            warnings.push("the local uncertainty exceeds representable parameter values".into());
        }
    }
    let mut residuals = current.residuals;
    residuals.sort_by_key(|row| row.row);
    let (estimates, last_iterate) = if converged {
        (estimates, None)
    } else {
        (Vec::new(), Some(estimates))
    };
    Ok(CalibrationResult {
        status: if converged {
            CalibrationStatus::Completed
        } else {
            CalibrationStatus::NotConverged
        },
        estimates,
        last_iterate,
        covariance: published_covariance,
        condition_number,
        scaled_condition_number,
        chi_square: Some(chi_square),
        degrees_of_freedom: Some(degrees_of_freedom),
        chi_square_p_value,
        identifiability,
        rank,
        pressure_statistics: statistics(&residuals, true),
        flow_statistics: statistics(&residuals, false),
        objective: Some(current.cost),
        iterations,
        residuals,
        rejected: prepared.rejected,
        snapshots: current.snapshots,
        warnings,
    })
}
