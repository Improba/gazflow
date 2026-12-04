//! Equation-of-state implementations for a homogeneous gas phase.

mod gerg;
mod reduced;

pub use gerg::Gerg2008;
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
    #[error("EOS returned a nonfinite or unstable state")]
    InvalidState,
}

/// Thermodynamic properties at a pressure, temperature and checked composition.
pub trait Eos {
    /// Evaluates a point and returns physical derivatives. Failed solves do not use a substitute EOS.
    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<EosState, EosError>;
}
