//! Options par requête. Les valeurs par défaut sont décrites dans le document des conventions.
use crate::units::ReferenceConditions;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EosModel {
    #[default]
    Gerg2008,
    IdealGas,
    PseudoCriticalPapay,
    PseudoCriticalAgaLinear,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrictionLaw {
    #[default]
    ColebrookWhite,
    Hofer,
    Nikuradse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Integrator {
    #[default]
    ImplicitEuler,
    TrBdf2,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModelOptions {
    pub eos: EosModel,
    pub friction: FrictionLaw,
    pub convective_term: bool,
    pub thermal: bool,
    pub quality: bool,
    pub reference_conditions: ReferenceConditions,
    /// Loi de stockage des mailles de conduite en transitoire, `thermal_relaxation` par défaut
    /// dans une entrée d'étude. Absente de la sérialisation ordinaire quand elle vaut la loi
    /// par défaut, de sorte qu'une entrée relue garde sa loi ; l'estampille
    /// ([`crate::result::ModelStamp`]) l'écrit toujours et lit son absence, propre aux archives
    /// antérieures au champ, comme `isothermal`. Avec `thermal`, la relaxation est ramenée au
    /// stockage isotherme ([`ModelOptions::effective_pipe_storage`]).
    #[serde(skip_serializing_if = "PipeStorage::is_default")]
    pub pipe_storage: PipeStorage,
}

impl ModelOptions {
    /// Loi de stockage appliquée : la thermique couplée garde pour l'instant le stockage
    /// isotherme, car le transport des lots ajoute déjà le travail de pression avec un pas
    /// de retard. Le stockage isentropique explicite y reste refusé.
    pub fn effective_pipe_storage(&self) -> PipeStorage {
        if self.thermal && self.pipe_storage == PipeStorage::ThermalRelaxation {
            PipeStorage::Isothermal
        } else {
            self.pipe_storage
        }
    }
}

/// Masse volumique utilisée par le terme de stockage d'une maille de conduite transitoire.
///
/// Elle fixe la célérité des ondes de pression du modèle, `c² = dp/dρ` le long de la loi
/// choisie. Voir `docs/science/model/02-pipe.md` (stockage isentropique).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PipeStorage {
    /// `ρ(p, T_réf)` : célérité isotherme `c_T`. Variations lentes avec échange au sol.
    Isothermal,
    /// `ρ(p, s_réf)` sur l'isentrope issue de l'état de départ de chaque point de conduite :
    /// célérité adiabatique `c_s` du gaz réel. Transitoires rapides, sans couplage thermique.
    Isentropic,
    /// `ρ(p, T_réf + θ)`, où l'écart de température `θ` de chaque côté de maille suit
    /// `dθ/dt = (∂T/∂p)_s dp/dt − θ/τ`, avec un temps d'échange `τ` gaz-paroi calculé.
    /// Adiabatique (`c_s`) pour une variation rapide devant `τ`, isotherme (`c_T`) pour une
    /// variation lente. Loi par défaut, hors thermique couplée pour l'instant.
    #[default]
    ThermalRelaxation,
}

impl PipeStorage {
    pub fn is_isothermal(&self) -> bool {
        *self == Self::Isothermal
    }

    /// Vrai pour la loi par défaut, omise de la sérialisation ordinaire des options.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Local error estimator of the adaptive TR-BDF2 step control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorEstimator {
    /// Compares one full step with two half steps (six implicit stages per accepted step).
    #[default]
    StepDoubling,
    /// Embedded third-order pair of Hosea and Shampine (two implicit stages per accepted step).
    /// A step without the previous derivative falls back to step doubling.
    Embedded,
}

impl ErrorEstimator {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Gas composition seen by the hydraulic stages of a step with parcel transport.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompositionCoupling {
    /// Composition and temperature of the last accepted state, one step late. Kept to replay
    /// results produced before the prediction.
    Lagged,
    /// Composition and temperature predicted at each stage by moving the parcels with the flows
    /// at the start of the step. The accepted transport is unchanged.
    #[default]
    Predicted,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StepControl {
    pub adaptive: bool,
    pub min_seconds: f64,
    pub max_seconds: f64,
    pub max_step_ratio: f64,
    pub relative_tolerance: f64,
    pub absolute_density_kg_m3: f64,
    pub absolute_flow_kg_s: f64,
    /// Absolute floor of the accepted thermal temperature difference between trial solutions.
    pub absolute_temperature_k: f64,
    /// Local error estimator of the adaptive TR-BDF2 control. Omitted from the stamp when default.
    #[serde(skip_serializing_if = "ErrorEstimator::is_default")]
    pub error_estimator: ErrorEstimator,
}
impl Default for StepControl {
    fn default() -> Self {
        Self {
            adaptive: true,
            min_seconds: 0.1,
            max_seconds: 300.0,
            max_step_ratio: 2.0,
            relative_tolerance: 1e-4,
            absolute_density_kg_m3: 1e-6,
            absolute_flow_kg_s: 1e-6,
            absolute_temperature_k: 1e-3,
            error_estimator: ErrorEstimator::StepDoubling,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SolverOptions {
    pub relative_tolerance: f64,
    pub continuity_tolerance: f64,
    /// Maximum scaled residual at which Newton switches from Fischer-Burmeister to min.
    pub ncp_switch_residual: f64,
    pub max_iterations: u32,
    pub integrator: Integrator,
    pub step_control: StepControl,
    /// Always written in the stamp: a stamp without it predates the prediction.
    pub composition_coupling: CompositionCoupling,
}

impl Default for SolverOptions {
    fn default() -> Self {
        Self {
            relative_tolerance: 1e-8,    // plan §5.1
            continuity_tolerance: 1e-12, // plan §4.3
            ncp_switch_residual: 1e-4,   // scaled merit threshold for active equations
            max_iterations: 80,
            integrator: Integrator::default(),
            step_control: StepControl::default(),
            composition_coupling: CompositionCoupling::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
#[error("invalid solver option: {0}")]
pub struct InvalidOption(pub &'static str);

impl SolverOptions {
    /// Check the complete configuration before creating a model stamp.
    pub fn validate(&self) -> Result<(), InvalidOption> {
        let step = self.step_control;
        for (field, value) in [
            ("relative_tolerance", self.relative_tolerance),
            ("continuity_tolerance", self.continuity_tolerance),
            ("ncp_switch_residual", self.ncp_switch_residual),
            ("step_control.min_seconds", step.min_seconds),
            ("step_control.max_seconds", step.max_seconds),
            ("step_control.relative_tolerance", step.relative_tolerance),
            (
                "step_control.absolute_density_kg_m3",
                step.absolute_density_kg_m3,
            ),
            ("step_control.absolute_flow_kg_s", step.absolute_flow_kg_s),
            (
                "step_control.absolute_temperature_k",
                step.absolute_temperature_k,
            ),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(InvalidOption(field));
            }
        }
        if self.max_iterations == 0 {
            return Err(InvalidOption("max_iterations"));
        }
        if !step.max_step_ratio.is_finite() || step.max_step_ratio < 1.0 {
            return Err(InvalidOption("step_control.max_step_ratio"));
        }
        if step.max_seconds < step.min_seconds {
            return Err(InvalidOption("step_control.max_seconds"));
        }
        Ok(())
    }
}
