//! Adapter for the NIST GERG-2008 Rust port.

use aga8::composition::Composition as AgaComposition;
use aga8::gerg2008::Gerg2008 as AgaGerg;

use super::{Eos, EosError, EosState, EosValues, PtGradient};
use crate::gas::composition::Composition;
use crate::units::{Pressure, Temperature};

/// GERG-2008 in the normal and extended coordinate ranges of Kunz and Wagner (2012).
/// This adapter evaluates homogeneous states and does not perform vapor-liquid flash calculations.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gerg2008;

impl Eos for Gerg2008 {
    fn specification(&self) -> Option<super::EosSpecification> {
        Some(super::EosSpecification::Gerg2008)
    }

    fn evaluate(
        &self,
        pressure: Pressure,
        temperature: Temperature,
        composition: &Composition,
    ) -> Result<EosState, EosError> {
        let p = pressure.pascals();
        let t = temperature.kelvin();
        let model = evaluated_model(p, t, composition)?;
        let rho = model.d * model.mm; // (mol/L)(g/mol) = kg/m³.
        let mass_kg_mol = model.mm / 1000.0;
        let drho_dp = mass_kg_mol / model.dp_dd; // dP/dD in kPa/(mol/L).
        let drho_dt = -model.mm * model.dp_dt / model.dp_dd; // dP/dT in kPa/K.
        EosState {
            values: EosValues {
                compressibility: model.z,
                density_kg_m3: rho,
                cp_j_kg_k: model.cp / mass_kg_mol,
                cv_j_kg_k: model.cv / mass_kg_mol,
                joule_thomson_k_pa: model.jt / 1000.0,
                speed_of_sound_m_s: model.w,
                isentrope_exponent: model.kappa,
                enthalpy_j_kg: model.h / mass_kg_mol,
            },
            density_gradient: PtGradient {
                pressure: drho_dp,
                temperature: drho_dt,
            },
            compressibility_gradient: PtGradient {
                pressure: model.z * (1.0 / p - drho_dp / rho),
                temperature: -model.z * (1.0 / t + drho_dt / rho),
            },
        }
        .checked()
    }
}

/// Molar-Helmholtz caloric properties converted to a mass basis for compressor isentropes.
pub(crate) fn caloric(
    pressure: Pressure,
    temperature: Temperature,
    composition: &Composition,
) -> Result<(f64, f64), EosError> {
    let model = evaluated_model(pressure.pascals(), temperature.kelvin(), composition)?;
    let mass = model.mm / 1000.0;
    let enthalpy = model.h / mass;
    let entropy = model.s / mass;
    if !(enthalpy.is_finite() && entropy.is_finite() && model.cp > 0.0 && model.dp_dd > 0.0) {
        return Err(EosError::InvalidState);
    }
    Ok((enthalpy, entropy))
}

fn evaluated_model(p: f64, t: f64, composition: &Composition) -> Result<AgaGerg, EosError> {
    // Kunz & Wagner (2012), §6: extended temperature and pressure range, not a phase test.
    if !(60.0..=700.0).contains(&t) || p > 70e6 {
        return Err(EosError::OutsideDomain);
    }
    let mut model = AgaGerg::new();
    model
        .set_composition(&to_aga8(composition))
        .map_err(|_| EosError::InvalidParameter("composition"))?;
    model.t = t;
    model.p = p / 1000.0; // aga8 uses kPa for pressure.
    model
        .density(0)
        .map_err(|_| EosError::DensityNotConverged)?;
    model.properties();
    Ok(model)
}

fn to_aga8(composition: &Composition) -> AgaComposition {
    let &[
        methane,
        nitrogen,
        carbon_dioxide,
        ethane,
        propane,
        isobutane,
        n_butane,
        isopentane,
        n_pentane,
        hexane,
        heptane,
        octane,
        nonane,
        decane,
        hydrogen,
        oxygen,
        carbon_monoxide,
        water,
        hydrogen_sulfide,
        helium,
        argon,
    ] = composition.fractions();
    AgaComposition {
        methane,
        nitrogen,
        carbon_dioxide,
        ethane,
        propane,
        isobutane,
        n_butane,
        isopentane,
        n_pentane,
        hexane,
        heptane,
        octane,
        nonane,
        decane,
        hydrogen,
        oxygen,
        carbon_monoxide,
        water,
        hydrogen_sulfide,
        helium,
        argon,
    }
}
