//! Résultats du noyau, diagnostics de convergence et provenance du modèle.
use crate::options::{InvalidOption, ModelOptions, SolverOptions};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// SHA-256 of a canonical input encoding provided by the caller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Fingerprint(String);

impl Fingerprint {
    /// Lowercase hexadecimal SHA-256.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn from_bytes(bytes: &[u8]) -> Self {
        Self(format!("{:x}", Sha256::digest(bytes)))
    }
}

impl TryFrom<String> for Fingerprint {
    type Error = &'static str;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        if s.len() != 64 || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("SHA-256 must contain exactly 64 hexadecimal digits");
        }
        Ok(Self(s.to_ascii_lowercase()))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EosEvaluation {
    #[default]
    Direct,
    PressureTable,
    PressureTemperatureTable,
    CompositionTable,
    /// Local binary spline at fixed temperature with 96 fraction and 120 pressure cells.
    LocalBinaryIsothermalTable,
    /// Local ternary spline at fixed temperature with 120 pressure cells and 64×64 or 96×96 fraction cells.
    LocalTernaryIsothermalTable,
    /// Local thermal spline of pressure, temperature and one independent source fraction.
    LocalBinaryThermalTable,
    /// Local thermal spline of pressure, temperature and two independent source fractions.
    LocalTernaryThermalTable,
}

/// Configuration actually used by the solve and hashes of its two inputs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelStamp {
    version: String,
    model_options: ModelOptions,
    #[serde(deserialize_with = "validated_options")]
    solver_options: SolverOptions,
    network_sha256: Fingerprint,
    boundaries_sha256: Fingerprint,
    eos_evaluation: EosEvaluation,
}

fn validated_options<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SolverOptions, D::Error> {
    let options = SolverOptions::deserialize(d)?;
    options.validate().map_err(serde::de::Error::custom)?;
    Ok(options)
}

impl ModelStamp {
    pub fn new(
        model_options: ModelOptions,
        solver_options: SolverOptions,
        network_sha256: Fingerprint,
        boundaries_sha256: Fingerprint,
        eos_evaluation: EosEvaluation,
    ) -> Result<Self, InvalidOption> {
        solver_options.validate()?;
        Ok(Self {
            version: env!("CARGO_PKG_VERSION").into(),
            model_options,
            solver_options,
            network_sha256,
            boundaries_sha256,
            eos_evaluation,
        })
    }
    /// Equation-of-state evaluation regime actually selected before solving.
    pub fn eos_evaluation(&self) -> EosEvaluation {
        self.eos_evaluation
    }

    pub(crate) fn with_integrator(&self, integrator: crate::options::Integrator) -> Self {
        let mut stamp = self.clone();
        stamp.solver_options.integrator = integrator;
        stamp
    }

    pub fn model_options(&self) -> &ModelOptions {
        &self.model_options
    }
    pub fn solver_options(&self) -> &SolverOptions {
        &self.solver_options
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SolveStatus {
    Converged,
    NotConverged,
    IllPosed,
}

/// Units of the residual before normalization. Complementarity rows can be intrinsically scaled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum ResidualUnit {
    #[serde(rename = "kg/s")]
    MassFlow,
    #[serde(rename = "(kg/s)^2")]
    MassFlowSquared,
    #[serde(rename = "Pa")]
    Pressure,
    #[serde(rename = "Pa^2")]
    PressureSquared,
    #[serde(rename = "1")]
    Dimensionless,
}

/// Signed physical residual and the magnitude used to compare unlike equations.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ResidualDiagnostic {
    pub value: f64,
    pub unit: ResidualUnit,
    pub scaled_magnitude: f64,
}

/// Diagnostics computed on the final state, with residuals expressed as scaled norms.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ConvergenceReport {
    pub iterations: u32,
    pub worst_equation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worst_residual: Option<ResidualDiagnostic>,
    pub scaled_residual: f64,
    pub relative_mass_imbalance: f64,
    pub scaled_step: f64,
}

#[derive(Clone, Debug, Error, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum SolveError {
    #[error("not converged: {reason}")]
    NotConverged {
        reason: String,
        report: ConvergenceReport,
        model_stamp: Box<ModelStamp>,
    },
    #[error("ill-posed problem: {reason}")]
    IllPosed {
        reason: String,
        objects: Vec<String>,
        model_stamp: Box<ModelStamp>,
    },
}
impl SolveError {
    pub fn status(&self) -> SolveStatus {
        match self {
            Self::NotConverged { .. } => SolveStatus::NotConverged,
            Self::IllPosed { .. } => SolveStatus::IllPosed,
        }
    }
}

/// A published solution can only be constructed after checking all three convergence norms.
#[derive(Clone, Debug, Serialize)]
pub struct Solution<T> {
    status: SolveStatus,
    model_stamp: ModelStamp,
    report: ConvergenceReport,
    values: T,
}

impl<T> Solution<T> {
    pub fn checked(
        values: T,
        stamp: ModelStamp,
        report: ConvergenceReport,
    ) -> Result<Self, SolveError> {
        let options = stamp.solver_options();
        let checks = [
            (
                "element residual",
                report.scaled_residual,
                options.relative_tolerance,
            ),
            (
                "continuity residual",
                report.relative_mass_imbalance,
                options.continuity_tolerance,
            ),
            ("step norm", report.scaled_step, options.relative_tolerance),
        ];
        for (name, norm, limit) in checks {
            if !(0.0..=limit).contains(&norm) {
                return Err(SolveError::NotConverged {
                    reason: format!("{name} = {norm}, tolerance = {limit}"),
                    report,
                    model_stamp: Box::new(stamp),
                });
            }
        }
        Ok(Self {
            status: SolveStatus::Converged,
            model_stamp: stamp,
            report,
            values,
        })
    }
    pub fn status(&self) -> SolveStatus {
        self.status
    }
    pub fn values(&self) -> &T {
        &self.values
    }

    pub(crate) fn into_values(self) -> T {
        self.values
    }

    /// Numerical convergence diagnostics for this checked state.
    pub fn report(&self) -> &ConvergenceReport {
        &self.report
    }

    pub fn stamp(&self) -> &ModelStamp {
        &self.model_stamp
    }
}
