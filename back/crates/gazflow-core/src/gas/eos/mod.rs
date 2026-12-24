//! Equation-of-state implementations for a homogeneous gas phase.

mod gerg;
mod reduced;

pub(crate) use gerg::{CRITICAL_POINTS as GERG_CRITICAL_POINTS, caloric as gerg_caloric};
pub use gerg::{Gerg2008, GergRange};
pub use reduced::{IdealGas, PseudoCritical, PseudoCriticalForm};

use serde::Serialize;
use thiserror::Error;

use super::composition::Composition;
use crate::units::{Pressure, Temperature};

// Exact gas constant R = N_A k_B from the BIPM SI Brochure (9th ed.), §2.2.
// GERG instead uses its own fitted reference constant inside the source implementation.
pub(super) const UNIVERSAL_GAS_CONSTANT: f64 = 8.314_462_618_153_24;

/// Gas properties on a mass basis and in absolute SI units.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct EosValues {
    pub compressibility: f64,
    pub density_kg_m3: f64,
    pub cp_j_kg_k: f64,
    pub cv_j_kg_k: f64,
    pub joule_thomson_k_pa: f64,
    pub speed_of_sound_m_s: f64,
    pub isentrope_exponent: f64,
    pub enthalpy_j_kg: f64,
}

/// Partial derivatives with respect to absolute pressure and temperature at fixed composition.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct PtGradient {
    /// Partial derivative per pascal at fixed temperature.
    pub pressure: f64,
    /// Partial derivative per kelvin at fixed pressure.
    pub temperature: f64,
}

/// Point properties and derivatives used by the hydraulic equations.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct EosState {
    pub values: EosValues,
    pub density_gradient: PtGradient,
    pub compressibility_gradient: PtGradient,
}

impl EosState {
    fn checked(self) -> Result<Self, EosError> {
        let v = self.values;
        let valid = [
            v.compressibility,
            v.density_kg_m3,
            v.cp_j_kg_k,
            v.cv_j_kg_k,
            v.speed_of_sound_m_s,
            v.isentrope_exponent,
            self.density_gradient.pressure,
        ]
        .into_iter()
        .all(|value| value.is_finite() && value > 0.0)
            && [
                v.joule_thomson_k_pa,
                v.enthalpy_j_kg,
                self.density_gradient.temperature,
                self.compressibility_gradient.pressure,
                self.compressibility_gradient.temperature,
            ]
            .into_iter()
            .all(f64::is_finite);
        if valid {
            Ok(self)
        } else {
            Err(EosError::InvalidState)
        }
    }
}

/// Failure to evaluate the requested EOS state.
#[derive(Clone, Copy, Debug, Error, PartialEq)]
pub enum EosError {
    #[error("invalid equation-of-state parameter: {0}")]
    InvalidParameter(&'static str),
    #[error("pressure and temperature are outside the EOS domain")]
    OutsideDomain,
    #[error("GERG could not establish density for the supplied state")]
    DensityNotConverged,
    /// The density root is denser than the pseudo-critical density below the pseudo-critical
    /// temperature: a liquid-like state that the homogeneous gas model does not publish.
    #[error("GERG density root is liquid-like (below the pseudo-critical temperature)")]
    LiquidLikeRoot,
    #[error("EOS returned a nonfinite or unstable state")]
    InvalidState,
}

/// Reproducible EOS identity including the numerical parameters of reduced models.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, serde::Deserialize)]
#[serde(tag = "model", rename_all = "snake_case", deny_unknown_fields)]
pub enum EosSpecification {
    Gerg2008,
    IdealGas {
        cp_j_kg_k: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        specific_gas_constant_j_kg_k: Option<f64>,
    },
    PseudoCritical {
        pressure_pa_abs: Pressure,
        temperature_k: Temperature,
        molar_mass_kg_mol: f64,
        ideal_cp_j_kg_k: f64,
        form: PseudoCriticalForm,
    },
}

impl EosSpecification {
    pub(crate) fn ideal_parameters(self, composition: &Composition) -> Option<(f64, f64)> {
        let Self::IdealGas {
            cp_j_kg_k,
            specific_gas_constant_j_kg_k,
        } = self
        else {
            return None;
        };
        let r = specific_gas_constant_j_kg_k
            .unwrap_or_else(|| UNIVERSAL_GAS_CONSTANT / composition.molar_mass_kg_mol());
        Some((cp_j_kg_k, r))
    }

    pub(crate) fn ideal_isothermal_coefficient(
        self,
        temperature: Temperature,
        composition: &Composition,
    ) -> Option<f64> {
        self.ideal_parameters(composition)
            .map(|(_, r)| r * temperature.kelvin())
    }

    pub fn model(self) -> crate::options::EosModel {
        use crate::options::EosModel;
        match self {
            Self::Gerg2008 => EosModel::Gerg2008,
            Self::IdealGas { .. } => EosModel::IdealGas,
            Self::PseudoCritical {
                form: PseudoCriticalForm::Papay,
                ..
            } => EosModel::PseudoCriticalPapay,
            Self::PseudoCritical {
                form: PseudoCriticalForm::AgaLinear,
                ..
            } => EosModel::PseudoCriticalAgaLinear,
        }
    }
}

/// Thermodynamic properties at a pressure, temperature and checked composition.
pub trait Eos {
    /// An external evaluator may omit its identity for stand-alone evaluation.
    /// Publishing a stamped solution requires a verifiable specification.
    fn specification(&self) -> Option<EosSpecification> {
        None
    }

    /// Evaluates a point and returns physical derivatives. Failed solves do not use a substitute EOS.
    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<EosState, EosError>;
}
