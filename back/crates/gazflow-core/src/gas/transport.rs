//! Dynamic viscosity for homogeneous pipeline gases.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::composition::{Component, Composition};
use crate::real::Real;
use crate::units::Temperature;

// Exact values fixed by the BIPM SI Brochure (9th ed.), §2.2.
const BOLTZMANN_J_K: f64 = 1.380_649e-23;
const AVOGADRO_PER_MOL: f64 = 6.022_140_76e23;

/// Errors that prevent a viscosity calculation with the selected model.
#[derive(Clone, Copy, Debug, Error, PartialEq)]
pub enum TransportError {
    #[error("density must be finite and positive")]
    InvalidDensity,
    #[error("hydrogen blends require the Lennard-Jones viscosity model")]
    HydrogenNotCovered,
    #[error("no Lennard-Jones parameters available for {0:?}")]
    UnsupportedComponent(Component),
    #[error("viscosity model does not yield a finite, positive value")]
    InvalidViscosity,
}

/// Dynamic viscosity correlation. The solver can hold this choice fixed for each study.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViscosityModel {
    /// Lee, Gonzalez and Eakin (1966), for natural gas without added hydrogen.
    LeeGonzalezEakin,
    /// Galliéro one-fluid corresponding states with Lorentz–Berthelot mixing.
    LennardJones,
}

impl ViscosityModel {
    /// LGE applies with zero H₂. Any positive hydrogen fraction selects the mixture model.
    /// The zero threshold reflects the absence of a demonstrated LGE blend domain.
    pub fn from_composition(composition: &Composition) -> Self {
        if composition.fraction(Component::Hydrogen) > 0.0 {
            Self::LennardJones
        } else {
            Self::LeeGonzalezEakin
        }
    }

    /// Viscosity in Pa·s at absolute `temperature` and EOS mass density in kg/m³.
    pub fn evaluate(
        self,
        temperature: Temperature,
        density_kg_m3: f64,
        composition: &Composition,
    ) -> Result<f64, TransportError> {
        self.evaluate_real(temperature, density_kg_m3, composition)
    }

    /// Same viscosity law with automatic differentiation through the mass density.
    pub(crate) fn evaluate_real<R: Real>(
        self,
        temperature: Temperature,
        density_kg_m3: R,
        composition: &Composition,
    ) -> Result<R, TransportError> {
        if !density_kg_m3.value().is_finite() || density_kg_m3.value() <= 0.0 {
            return Err(TransportError::InvalidDensity);
        }
        let mass = composition.molar_mass_kg_mol();
        let temperature = temperature.kelvin();
        let value = match self {
            Self::LeeGonzalezEakin => {
                if composition.fraction(Component::Hydrogen) > 0.0 {
                    return Err(TransportError::HydrogenNotCovered);
                }
                LeeGonzalezEakin::new(temperature, mass).raw(density_kg_m3)
            }
            Self::LennardJones => lennard_jones(temperature, mass, density_kg_m3, composition)?,
        };
        checked_viscosity(value)
    }
}

fn checked_viscosity<R: Real>(value: R) -> Result<R, TransportError> {
    if value.value().is_finite() && value.value() > 0.0 {
        Ok(value)
    } else {
        Err(TransportError::InvalidViscosity)
    }
}

/// Coefficients shared by every evaluation of a fixed gas at one temperature.
#[derive(Clone, Copy)]
pub(crate) struct LeeGonzalezEakin {
    scale: f64,
    x: f64,
    y: f64,
}

impl LeeGonzalezEakin {
    fn new(temperature: f64, molar_mass_kg_mol: f64) -> Self {
        // Lee, Gonzalez and Eakin, JPT (1966), DOI 10.2118/1340-PA. The unrounded coefficient
        // set is reproduced in the SPE reservoir-fluid appendix, eq. A-29, and in
        // DOI 10.1016/j.petrol.2018.05.029 (eqs 19–22).
        let t = temperature * (9.0 / 5.0); // K to Rankine, exact unit ratio.
        let m = molar_mass_kg_mol * 1000.0;
        let k = (9.379 + 0.01607 * m) * t.powf(1.5) / (209.2 + 19.26 * m + t);
        let x = 3.448 + 986.4 / t + 0.01009 * m;
        let y = 2.447 - 0.2224 * x;
        Self {
            scale: 1e-7 * k,
            x,
            y,
        } // LGE 10⁻⁴ cP to Pa·s.
    }

    pub(crate) fn prepare(temperature: Temperature, composition: &Composition) -> Option<Self> {
        (ViscosityModel::from_composition(composition) == ViscosityModel::LeeGonzalezEakin)
            .then(|| Self::new(temperature.kelvin(), composition.molar_mass_kg_mol()))
    }

    fn raw<R: Real>(self, density_kg_m3: R) -> R {
        let rho = density_kg_m3 / R::from_f64(1000.0); // kg/m³ to g/cm³.
        R::from_f64(self.scale) * (R::from_f64(self.x) * rho.powf(self.y)).exp()
    }

    #[inline]
    pub(crate) fn evaluate<R: Real>(self, density: R) -> Result<R, TransportError> {
        if !density.value().is_finite() || density.value() <= 0.0 {
            return Err(TransportError::InvalidDensity);
        }
        checked_viscosity(self.raw(density))
    }
}

fn lennard_jones<R: Real>(
    temperature: f64,
    molar_mass_kg_mol: f64,
    density_kg_m3: R,
    composition: &Composition,
) -> Result<R, TransportError> {
    let mut parameters = [(0.0, 0.0, 0.0); super::composition::COMPONENT_COUNT];
    let mut count = 0;
    for component in Component::ALL {
        let x = composition.fraction(component);
        if x == 0.0 {
            continue;
        }
        let (epsilon_over_k, sigma_nm) =
            lj_parameters(component).ok_or(TransportError::UnsupportedComponent(component))?;
        parameters[count] = (x, epsilon_over_k, sigma_nm * 1e-9);
        count += 1;
    }
    let parameters = &parameters[..count];
    let mut sigma_cubed = 0.0;
    let mut energy_volume = 0.0;
    // Galliéro et al., DOI 10.1021/ie050154t, van der Waals one-fluid approximation:
    // σ_mix³ = Σ x_i x_j σ_ij³; ε_mix σ_mix³ = Σ x_i x_j ε_ij σ_ij³.
    // Lorentz–Berthelot: arithmetic diameter and geometric well depth for unlike pairs.
    for &(x_i, e_i, s_i) in parameters {
        for &(x_j, e_j, s_j) in parameters {
            let volume = x_i * x_j * (0.5 * (s_i + s_j)).powi(3);
            sigma_cubed += volume;
            energy_volume += volume * (e_i * e_j).sqrt();
        }
    }
    let epsilon_over_k = energy_volume / sigma_cubed;
    let mass_per_molecule = molar_mass_kg_mol / AVOGADRO_PER_MOL;
    let t = temperature / epsilon_over_k;
    let rho = density_kg_m3 * R::from_f64(sigma_cubed / mass_per_molecule);
    // Neufeld, Janzen & Aziz, DOI 10.1063/1.1678363, Ω(2,2), as transcribed
    // in Owuna et al. (2025), Eq. 6. Both exponential terms are linear in T*.
    let omega = 1.16145 * t.powf(-0.14874)
        + 0.52487 * (-0.77320 * t).exp()
        + 2.16178 * (-2.43787 * t).exp();
    // Owuna et al., DOI 10.1021/acs.jced.5c00401, Eq. 22–28. Eq. 27 uses A_c = 0.95.
    let dilute = (5.0 * 0.95 / 16.0) / omega * (t / core::f64::consts::PI).sqrt();
    let residual = R::from_f64(0.062692) * (R::from_f64(4.09557) * rho).exp_m1()
        - R::from_f64(8.743269e-6) * (R::from_f64(11.12492) * rho).exp_m1()
        + R::from_f64(2.542477e-6 / (t * t)) * (R::from_f64(14.86398) * rho).exp_m1();
    let epsilon_joule = epsilon_over_k * BOLTZMANN_J_K;
    let sigma = sigma_cubed.cbrt();
    Ok((R::from_f64(dilute) + residual)
        * R::from_f64((mass_per_molecule * epsilon_joule).sqrt() / (sigma * sigma)))
}

fn lj_parameters(component: Component) -> Option<(f64, f64)> {
    // Owuna et al. (2025), Table 6, DOI 10.1021/acs.jced.5c00401.
    // Each pair is (ε/k_B in K, σ in nm). The source has no entry for the remaining species.
    use Component::*;
    Some(match component {
        Methane => (174.0, 0.3670),
        Nitrogen => (100.017, 0.3650),
        CarbonDioxide => (251.196, 0.3750),
        Ethane => (245.0, 0.4370),
        Propane => (263.880, 0.4970),
        Isobutane => (418.0, 0.5092),
        NButane => (280.510, 0.5730),
        Isopentane => (365.560, 0.5450),
        NPentane => (349.440, 0.5790),
        NHexane => (399.300, 0.5950),
        Hydrogen => (59.700, 0.2830),
        Argon => (143.200, 0.3350),
        _ => return None,
    })
}
