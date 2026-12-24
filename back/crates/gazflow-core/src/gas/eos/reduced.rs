//! Ideal and pseudo-critical gas models for tests and literature comparisons.

use super::{Eos, EosError, EosState, EosValues, PtGradient, UNIVERSAL_GAS_CONSTANT};
use crate::gas::composition::Composition;
use crate::real::{Dual2, Real};
use crate::units::{Pressure, Temperature};

/// Calorically perfect gas with an explicitly supplied mass-specific heat capacity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IdealGas {
    cp: f64,
    specific_gas_constant: Option<f64>,
}

impl IdealGas {
    /// Configures the ideal gas heat capacity at constant pressure, in J/(kg·K).
    pub fn new(cp_j_kg_k: f64) -> Result<Self, EosError> {
        if cp_j_kg_k.is_finite() && cp_j_kg_k > 0.0 {
            Ok(Self {
                cp: cp_j_kg_k,
                specific_gas_constant: None,
            })
        } else {
            Err(EosError::InvalidParameter("cp_j_kg_k"))
        }
    }
    /// Calorically perfect reference fluid with prescribed mass-specific R, as used
    /// by synthetic isothermal benchmarks without chemical composition.
    pub fn with_specific_gas_constant(cp_j_kg_k: f64, r_j_kg_k: f64) -> Result<Self, EosError> {
        let mut gas = Self::new(cp_j_kg_k)?;
        if !r_j_kg_k.is_finite() || r_j_kg_k <= 0.0 || r_j_kg_k >= gas.cp {
            return Err(EosError::InvalidParameter("specific_gas_constant_j_kg_k"));
        }
        gas.specific_gas_constant = Some(r_j_kg_k);
        Ok(gas)
    }
}

impl Eos for IdealGas {
    fn specification(&self) -> Option<super::EosSpecification> {
        Some(super::EosSpecification::IdealGas {
            cp_j_kg_k: self.cp,
            specific_gas_constant_j_kg_k: self.specific_gas_constant,
        })
    }

    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<EosState, EosError> {
        let p = pressure.pascals();
        let t = temperature.kelvin();
        let r = self
            .specific_gas_constant
            .unwrap_or_else(|| UNIVERSAL_GAS_CONSTANT / composition.molar_mass_kg_mol());
        let cv = self.cp - r;
        let rho = p / (r * t);
        let kappa = self.cp / cv;
        EosState {
            values: EosValues {
                compressibility: 1.0,
                density_kg_m3: rho,
                cp_j_kg_k: self.cp,
                cv_j_kg_k: cv,
                joule_thomson_k_pa: 0.0,
                speed_of_sound_m_s: (kappa * r * t).sqrt(),
                isentrope_exponent: kappa,
                enthalpy_j_kg: self.cp * t,
            },
            density_gradient: PtGradient {
                pressure: rho / p,
                temperature: -rho / t,
            },
            compressibility_gradient: PtGradient {
                pressure: 0.0,
                temperature: 0.0,
            },
        }
        .checked()
    }
}

/// Choice of reduced-pressure and reduced-temperature correlation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PseudoCriticalForm {
    Papay,
    AgaLinear,
}

impl PseudoCriticalForm {
    /// Highest absolute pressure, in Pa, for which the correlation is stated to apply to
    /// natural gas: 70 bar for the AGA linear form, 150 bar for Papay. Steinbach (2015),
    /// Evaluating Gas Network Capacities, ch. 10, §10.1.1. The source gives no temperature
    /// bound, and neither form is qualified for hydrogen-rich gases.
    pub const fn max_pressure_pa(self) -> f64 {
        match self {
            Self::Papay => 150e5,
            Self::AgaLinear => 70e5,
        }
    }
}

/// Reduced-variable approximation using explicitly supplied pseudo-critical constants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PseudoCritical {
    pressure: Pressure,
    temperature: Temperature,
    molar_mass_kg_mol: f64,
    ideal_cp: f64,
    form: PseudoCriticalForm,
}

impl PseudoCritical {
    /// Configures pseudo-critical pressure, temperature, molar mass and ideal-gas heat capacity.
    pub fn new(
        pressure: Pressure,
        temperature: Temperature,
        molar_mass_kg_mol: f64,
        ideal_cp_j_kg_k: f64,
        form: PseudoCriticalForm,
    ) -> Result<Self, EosError> {
        if !molar_mass_kg_mol.is_finite() || molar_mass_kg_mol <= 0.0 {
            return Err(EosError::InvalidParameter("molar_mass_kg_mol"));
        }
        let ideal_cp = IdealGas::new(ideal_cp_j_kg_k)?.cp;
        Ok(Self {
            pressure,
            temperature,
            molar_mass_kg_mol,
            ideal_cp,
            form,
        })
    }

    /// Whether `pressure` lies within the published pressure range of the selected form
    /// ([`PseudoCriticalForm::max_pressure_pa`]). Evaluation does not refuse other states.
    pub fn within_stated_pressure_range(&self, pressure: Pressure) -> bool {
        pressure.pascals() <= self.form.max_pressure_pa()
    }

    fn coefficients<R: Real>(&self, t: R) -> (R, R) {
        let pc = R::from_f64(self.pressure.pascals());
        let tr = t / R::from_f64(self.temperature.kelvin());
        match self.form {
            // Papay as reproduced by Steinbach (2015), Evaluating Gas Network Capacities,
            // ch. 10, §2.2, and the original-notation coefficients in Miskolc p. 26.
            PseudoCriticalForm::Papay => (
                R::from_f64(-3.52) * (R::from_f64(-0.9813 * core::f64::consts::LN_10) * tr).exp()
                    / pc,
                R::from_f64(0.274) * (R::from_f64(-0.8157 * core::f64::consts::LN_10) * tr).exp()
                    / (pc * pc),
            ),
            // GazFlow v2 plan §4.1, reduced-variable AGA linear approximation.
            PseudoCriticalForm::AgaLinear => (
                (R::from_f64(0.257) - R::from_f64(0.533) / tr) / pc,
                R::from_f64(0.0),
            ),
        }
    }
}

impl Eos for PseudoCritical {
    fn specification(&self) -> Option<super::EosSpecification> {
        Some(super::EosSpecification::PseudoCritical {
            pressure_pa_abs: self.pressure,
            temperature_k: self.temperature,
            molar_mass_kg_mol: self.molar_mass_kg_mol,
            ideal_cp_j_kg_k: self.ideal_cp,
            form: self.form,
        })
    }

    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        _composition: &Composition,
    ) -> Result<EosState, EosError> {
        let p = pressure.pascals();
        let t = temperature.kelvin();
        let r = UNIVERSAL_GAS_CONSTANT / self.molar_mass_kg_mol;
        let (a, b) = self.coefficients(Dual2::<1>::variable(t, 0));
        let z = 1.0 + a.value() * p + b.value() * p * p;
        let z_p = a.value() + 2.0 * b.value() * p;
        let z_t = a.gradient()[0] * p + b.gradient()[0] * p * p;
        let rho = p / (r * t * z);
        let v = z * r * t / p;
        let v_p = r * t * (z_p / p - z / (p * p));
        let v_t = r * (z + t * z_t) / p;
        // Integrate (∂h/∂p)ₜ = v − T(∂v/∂T)ₚ from zero pressure for Z = 1 + ap + bp².
        let integral = a.gradient()[0] * p + b.gradient()[0] * p * p / 2.0;
        let integral_t = a.hessian()[0][0] * p + b.hessian()[0][0] * p * p / 2.0;
        let cp = self.ideal_cp - r * (2.0 * t * integral + t * t * integral_t);
        let cv = cp + t * v_t * v_t / v_p;
        let sound_squared = -cp / (cv * rho * rho * v_p);
        EosState {
            values: EosValues {
                compressibility: z,
                density_kg_m3: rho,
                cp_j_kg_k: cp,
                cv_j_kg_k: cv,
                joule_thomson_k_pa: (t * v_t - v) / cp,
                speed_of_sound_m_s: sound_squared.sqrt(),
                isentrope_exponent: rho * sound_squared / p,
                enthalpy_j_kg: self.ideal_cp * t - r * t * t * integral,
            },
            density_gradient: PtGradient {
                pressure: -v_p * rho * rho,
                temperature: -v_t * rho * rho,
            },
            compressibility_gradient: PtGradient {
                pressure: z_p,
                temperature: z_t,
            },
        }
        .checked()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::composition::Component;
    use crate::gas::eos::Gerg2008;

    #[test]
    fn stated_pressure_ranges_do_not_flag_pure_hydrogen() {
        let pressure = Pressure::from_pascals(70e5).unwrap();
        let temperature = Temperature::from_kelvin(283.15).unwrap();
        let hydrogen = Composition::pure(Component::Hydrogen);
        // Critical constants of normal hydrogen as used in the TransHyDE comparison.
        let papay = PseudoCritical::new(
            Pressure::from_pascals(12.964e5).unwrap(),
            Temperature::from_kelvin(33.145).unwrap(),
            hydrogen.molar_mass_kg_mol(),
            14_300.0,
            PseudoCriticalForm::Papay,
        )
        .unwrap();
        assert!(papay.within_stated_pressure_range(pressure));
        assert!(!papay.within_stated_pressure_range(Pressure::from_pascals(151e5).unwrap()));
        assert_eq!(PseudoCriticalForm::AgaLinear.max_pressure_pa(), 70e5);
        let z_papay = papay
            .evaluate(pressure, temperature, &hydrogen)
            .unwrap()
            .values
            .compressibility;
        let z_gerg = Gerg2008
            .evaluate(pressure, temperature, &hydrogen)
            .unwrap()
            .values
            .compressibility;
        // Outside its natural-gas fit, Papay returns an almost ideal Z for H₂ (Tr ≈ 8.5).
        assert!((z_papay - 1.0).abs() < 1e-4, "{z_papay}");
        assert!(z_gerg - z_papay > 0.03, "{z_gerg} vs {z_papay}");
        println!("H₂ 70 bar 283.15 K: Z Papay {z_papay:.6}, Z GERG {z_gerg:.6}");
    }
}
