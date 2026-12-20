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
        let mass_kg_mol = model.mm / 1000.0;
        let drho_dp = mass_kg_mol / model.dp_dd; // dP/dD in kPa/(mol/L).
        let drho_dt = -model.mm * model.dp_dt / model.dp_dd; // dP/dT in kPa/K.
        // The inverse iteration operates on log(p). Use the forward pressure
        // and analytic slope already available to resolve the last few bits
        // in SI, before rounding D * M to kg/m³.
        let residual_pa = model.p.mul_add(-1000.0, p);
        let correction = drho_dp * residual_pa;
        let raw = model.d * model.mm;
        let rho = if correction.abs() <= f64::EPSILON.sqrt() * raw {
            model.d.mul_add(model.mm, correction)
        } else {
            // An ill-conditioned inverse cannot safely be polished to first
            // order. Keep the original root and all stability checks.
            raw
        };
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
    // properties() returns P(T,D,x) in kPa but leaves the requested
    // pressure in model.p. Retain the forward value after the inversion.
    model.p = model.properties();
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gas::composition::Preset;

    #[test]
    fn mass_density_and_slope_match_decimal_gaz_h_inversion() {
        // docs/science/validation/cases/gerg-nist-grid/precision.py
        // Three historical probes and both adjacent binary64 pressures.
        let mixture = Preset::GazH.composition();
        let temp = Temperature::from_kelvin(288.15).unwrap();
        let mut raw_error = 0.0;
        let mut refined_error = 0.0;
        for (center, densities, slope) in [
            (
                4_999_994.25_f64,
                [39.10470367990773, 39.104703679907736, 39.10470367990774],
                8.681041426314035e-6,
            ),
            (
                5_000_000.125,
                [39.10475468103221, 39.10475468103222, 39.104754681032226],
                8.681043504465152e-6,
            ),
            (
                5_000_032.5,
                [39.10503573000105, 39.105035730001056, 39.10503573000106],
                8.68105495640199e-6,
            ),
        ] {
            let pressures = [center.next_down(), center, center.next_up()];
            for (p, reference) in pressures.into_iter().zip(densities) {
                let pressure = Pressure::from_pascals(p).unwrap();
                let model = evaluated_model(p, temp.kelvin(), &mixture).unwrap();
                let state = Gerg2008.evaluate(pressure, temp, &mixture).unwrap();
                let raw = model.d * model.mm;
                let rho = state.values.density_kg_m3;
                let error = (rho - reference).abs();
                raw_error += (raw - reference).abs();
                refined_error += error;
                assert!(error <= 4.0 * f64::EPSILON * reference, "p={p} rho={rho}");
                assert!((state.density_gradient.pressure - slope).abs() <= 1e-12 * slope);
            }
        }
        assert!(refined_error < raw_error, "{refined_error} >= {raw_error}");
    }

    #[test]
    fn forward_pressure_responds_to_density_and_preserves_domain_checks() {
        let mixture = Preset::GazH.composition();
        let mut model = evaluated_model(5e6, 288.15, &mixture).unwrap();
        let p = model.p;
        let change = model.d * 1e-7;
        let expected = model.dp_dd * change;
        model.d += change;
        assert!(((model.properties() - p) / expected - 1.0).abs() < 1e-6);
        for (p, t) in [(70_000_001.0, 300.0), (1e5, 59.9), (1e5, 700.1)] {
            assert!(matches!(
                evaluated_model(p, t, &mixture),
                Err(EosError::OutsideDomain)
            ));
        }
    }
}
