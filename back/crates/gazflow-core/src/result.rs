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
    #[serde(
        serialize_with = "stamped_model_options",
        deserialize_with = "archived_model_options"
    )]
    model_options: ModelOptions,
    #[serde(deserialize_with = "validated_options")]
    solver_options: SolverOptions,
    network_sha256: Fingerprint,
    boundaries_sha256: Fingerprint,
    eos_evaluation: EosEvaluation,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) parcel_volume_storage: bool,
}

/// Key of the transient pipe storage law in the model options of a stamp.
const PIPE_STORAGE_KEY: &str = "pipe_storage";

/// Model options of a stamp, in the field order of [`ModelOptions`], always with the pipe
/// storage law, including `isothermal`.
fn stamped_model_options<S: serde::Serializer>(
    options: &ModelOptions,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    #[derive(Serialize)]
    struct Stamped<'a> {
        eos: &'a crate::options::EosModel,
        friction: &'a crate::options::FrictionLaw,
        convective_term: bool,
        thermal: bool,
        quality: bool,
        reference_conditions: &'a crate::units::ReferenceConditions,
        pipe_storage: crate::options::PipeStorage,
    }
    // Exhaustive: a new model option must be stamped here too.
    let ModelOptions {
        eos,
        friction,
        convective_term,
        thermal,
        quality,
        reference_conditions,
        pipe_storage,
    } = options;
    Stamped {
        eos,
        friction,
        convective_term: *convective_term,
        thermal: *thermal,
        quality: *quality,
        reference_conditions,
        pipe_storage: *pipe_storage,
    }
    .serialize(serializer)
}

/// A stamp written before the pipe storage law existed has no such key: its transient was
/// computed with the isothermal storage, whatever the default of a new study is.
fn archived_model_options<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<ModelOptions, D::Error> {
    let mut value = serde_json::Value::deserialize(d)?;
    if let Some(object) = value.as_object_mut()
        && !object.contains_key(PIPE_STORAGE_KEY)
    {
        let law = serde_json::to_value(crate::options::PipeStorage::Isothermal)
            .map_err(serde::de::Error::custom)?;
        object.insert(PIPE_STORAGE_KEY.into(), law);
    }
    ModelOptions::deserialize(value).map_err(serde::de::Error::custom)
}

fn validated_options<'de, D: serde::Deserializer<'de>>(d: D) -> Result<SolverOptions, D::Error> {
    // Only persisted stamps predate the prediction. Keep the ordinary defaults
    // and validation of every other option, including rejection of unknown keys.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ArchivedSolver {
        #[serde(default = "legacy_coupling")]
        composition_coupling: crate::options::CompositionCoupling,
        #[serde(flatten)]
        remaining: SolverOptions,
    }

    fn legacy_coupling() -> crate::options::CompositionCoupling {
        crate::options::CompositionCoupling::Lagged
    }

    let archived = ArchivedSolver::deserialize(d)?;
    let options = SolverOptions {
        composition_coupling: archived.composition_coupling,
        ..archived.remaining
    };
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
            parcel_volume_storage: false,
        })
    }
    /// Whether storage uses the predicted parcel volume moment.
    pub fn uses_parcel_volumes(&self) -> bool {
        self.parcel_volume_storage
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

#[cfg(test)]
mod stamp_tests {
    use super::*;
    use crate::options::PipeStorage;

    fn stamp(pipe_storage: PipeStorage) -> ModelStamp {
        ModelStamp::new(
            ModelOptions {
                pipe_storage,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(b"network"),
            Fingerprint::from_bytes(b"boundaries"),
            EosEvaluation::Direct,
        )
        .unwrap()
    }

    #[test]
    fn legacy_coupling_is_lagged_only_in_archived_stamps() {
        use crate::options::CompositionCoupling::{Lagged, Predicted};

        let mut value = serde_json::to_value(stamp(PipeStorage::Isothermal)).unwrap();
        let read = |value: &serde_json::Value| serde_json::from_value::<ModelStamp>(value.clone());
        let current = read(&value).unwrap();
        assert_eq!(current.solver_options().composition_coupling, Predicted);
        let options = &mut value["solver_options"];
        options.as_object_mut().unwrap().remove("composition_coupling");
        let input: SolverOptions = serde_json::from_value(options.clone()).unwrap();
        assert_eq!(input.composition_coupling, Predicted);
        let legacy = read(&value).unwrap();
        assert_eq!(legacy.solver_options().composition_coupling, Lagged);
        let saved = serde_json::to_value(legacy).unwrap();
        assert_eq!(saved["solver_options"]["composition_coupling"], "lagged");
        value["solver_options"]["composition_coupling"] = serde_json::Value::Null;
        assert!(read(&value).is_err());
        value["solver_options"]["composition_coupling"] = serde_json::json!("lagged");
        let explicit = read(&value).unwrap();
        assert_eq!(explicit.solver_options().composition_coupling, Lagged);
        value["solver_options"]["unknown"] = serde_json::json!(1);
        assert!(read(&value).is_err());
        value["solver_options"]
            .as_object_mut()
            .unwrap()
            .remove("unknown");
        value["solver_options"]["max_iterations"] = serde_json::json!(0);
        assert!(read(&value).is_err());
    }

    #[test]
    fn stamp_always_records_the_pipe_storage_and_reads_its_absence_as_isothermal() {
        for law in [
            PipeStorage::Isothermal,
            PipeStorage::Isentropic,
            PipeStorage::ThermalRelaxation,
        ] {
            let original = stamp(law);
            let mut value = serde_json::to_value(&original).unwrap();
            assert_eq!(
                value["model_options"]["pipe_storage"],
                serde_json::to_value(law).unwrap()
            );
            let read: ModelStamp = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(read, original);
            // An archive written before the field existed was computed isothermally.
            value["model_options"]
                .as_object_mut()
                .unwrap()
                .remove("pipe_storage");
            let legacy: ModelStamp = serde_json::from_value(value).unwrap();
            assert_eq!(legacy.model_options().pipe_storage, PipeStorage::Isothermal);
        }
        // The other model options keep their order, the law comes last.
        let text = serde_json::to_string(&stamp(PipeStorage::Isothermal)).unwrap();
        let options = &text[text.find("\"model_options\"").unwrap()..];
        let position = |key: &str| options.find(&format!("\"{key}\"")).unwrap();
        assert!(position("eos") < position("reference_conditions"));
        assert!(position("reference_conditions") < position("pipe_storage"));
        // A study input without the field takes the default law.
        let input: ModelOptions = serde_json::from_str("{}").unwrap();
        assert_eq!(input.pipe_storage, PipeStorage::ThermalRelaxation);
        // Unknown model options stay refused in a stamp.
        let mut value = serde_json::to_value(stamp(PipeStorage::Isothermal)).unwrap();
        value["model_options"]["unknown"] = serde_json::json!(1);
        assert!(serde_json::from_value::<ModelStamp>(value).is_err());
    }
}
