//! Dynamic viscosity for homogeneous pipeline gases.

mod muzny;

pub use muzny::muzny_normal_hydrogen;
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
    #[error("the Muzny correlation requires pure normal hydrogen")]
    NormalHydrogenRequired,
    #[error("Muzny gas evaluation requires 200 to 400 K and density at most 25 kg/m³")]
    MuznyOutsideDomain,
    #[error("viscosity model does not yield a finite, positive value")]
    InvalidViscosity,
}

/// Hydrogen mole fraction above which [`ViscosityModel::from_composition`] uses the
/// Lennard-Jones model alone. Below it, [`ViscosityModel::HydrogenTransition`] blends the two
/// correlations so that viscosity stays continuous as H₂ traces appear or vanish.
/// This width is a numerical convention, not a fitted parameter: the validation blends of
/// Owuna et al. (10 % H₂ and above) all lie beyond it.
pub const HYDROGEN_TRANSITION_FRACTION: f64 = 0.01;

/// Dynamic viscosity correlation. The solver can hold this choice fixed for each study.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViscosityModel {
    /// Lee, Gonzalez and Eakin (1966), for natural gas without added hydrogen.
    LeeGonzalezEakin,
    /// Galliéro one-fluid corresponding states with Lorentz–Berthelot mixing.
    LennardJones,
    /// Linear weighting `(1 − w)·μ_LGE + w·μ_LJ`, `w = x_H₂ / HYDROGEN_TRANSITION_FRACTION`,
    /// for hydrogen traces below [`HYDROGEN_TRANSITION_FRACTION`]. LGE is evaluated with the
    /// molar mass of the actual mixture.
    HydrogenTransition,
}

impl ViscosityModel {
    /// LGE applies with zero H₂ and Lennard-Jones from [`HYDROGEN_TRANSITION_FRACTION`].
    /// Hydrogen traces in between use the continuous [`Self::HydrogenTransition`] weighting.
    pub fn from_composition(composition: &Composition) -> Self {
        let hydrogen = composition.fraction(Component::Hydrogen);
        if hydrogen >= HYDROGEN_TRANSITION_FRACTION {
            Self::LennardJones
        } else if hydrogen > 0.0 {
            Self::HydrogenTransition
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
            Self::HydrogenTransition => {
                let weight = (composition.fraction(Component::Hydrogen)
                    / HYDROGEN_TRANSITION_FRACTION)
                    .clamp(0.0, 1.0);
                let lj = lennard_jones(temperature, mass, density_kg_m3, composition)?;
                let lge = LeeGonzalezEakin::new(temperature, mass).raw(density_kg_m3);
                lge * R::from_f64(1.0 - weight) + lj * R::from_f64(weight)
            }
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
        let (epsilon_over_k, sigma_nm) = lj_parameters(component);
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

/// Lennard-Jones well depth ε/k_B (K) and diameter σ (nm) of one component.
fn lj_parameters(component: Component) -> (f64, f64) {
    // Owuna et al. (2025), Table 6, DOI 10.1021/acs.jced.5c00401, for the twelve species of
    // that table. Each pair is (ε/k_B in K, σ in nm).
    use Component::*;
    match component {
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
        // Svehla (1962), NASA TR R-132, Table I(a), force constants for molecules,
        // pp. 22–24 (σ given there in Å). Least-squares fits of viscosity data (method 1),
        // except helium: σ graphically from viscosity (2), ε/k from quantum formulas (22).
        Helium => (10.22, 0.2551),
        Oxygen => (106.7, 0.3467),
        CarbonMonoxide => (91.7, 0.3690),
        Water => (809.1, 0.2641),
        HydrogenSulfide => (301.1, 0.3623),
        // Svehla gives no n-heptane to n-decane. Chung et al. (1988), DOI 10.1021/ie00076a024:
        // ε/k_B = T_c / 1.2593 and σ = 0.809 V_c^(1/3) (Å, V_c in cm³/mol), with the
        // GERG-2008 critical constants of each alkane.
        NHeptane | NOctane | NNonane | NDecane => {
            let (critical_temperature, critical_density_mol_l) =
                super::eos::GERG_CRITICAL_POINTS[component as usize];
            let critical_volume_cm3_mol = 1000.0 / critical_density_mol_l;
            (
                critical_temperature / 1.2593,
                0.1 * 0.809 * critical_volume_cm3_mol.cbrt(),
            )
        }
    }
}
