//! Adapter for the NIST GERG-2008 Rust port.

use aga8::composition::Composition as AgaComposition;
use aga8::gerg2008::Gerg2008 as AgaGerg;

use super::{Eos, EosError, EosState, EosValues, PtGradient};
use crate::gas::composition::{COMPONENT_COUNT, Composition};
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
        #[cfg(feature = "d14-timings")]
        crate::timings::count_eos_evaluation();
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

/// Critical temperature (K) and critical molar density (mol/L) of the 21 pure components,
/// in GERG order. Kunz & Wagner (2012), pure-component reducing parameters, as transcribed in
/// `aga8` 0.6.1 (`gerg2008const.rs`, arrays `TC` and `DC`).
pub(crate) const CRITICAL_POINTS: [(f64, f64); COMPONENT_COUNT] = [
    (190.564, 10.139_342_719),
    (126.192, 11.183_9),
    (304.128_2, 10.624_978_698),
    (305.322, 6.870_854_54),
    (369.825, 5.000_043_088),
    (407.817, 3.860_142_94),
    (425.125, 3.920_016_792),
    (460.35, 3.271),
    (469.7, 3.215_577_588),
    (507.82, 2.705_877_875),
    (540.13, 2.315_324_434),
    (569.32, 2.056_404_127),
    (594.55, 1.81),
    (617.7, 1.64),
    (33.19, 14.94),
    (154.595, 13.63),
    (132.86, 10.85),
    (647.096, 17.873_716_09),
    (373.1, 10.19),
    (5.195_3, 17.399),
    (150.687, 13.407_429_659),
];

/// Upper temperature (K) and pressure (Pa) of the GERG-2008 normal range, where Kunz & Wagner
/// (2012) state the 0.1 % density uncertainty. The lower bound is 90 K.
const NORMAL_RANGE: (f64, f64, f64) = (90.0, 450.0, 35e6);

/// Validity range of GERG-2008 that contains a pressure and temperature (Kunz & Wagner, 2012).
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum GergRange {
    /// 90–450 K and at most 35 MPa: published density uncertainty of 0.1 %.
    Normal,
    /// 60–700 K and at most 70 MPa outside the normal range: larger, state-dependent uncertainty.
    Extended,
    /// Rejected by [`Gerg2008`] with [`EosError::OutsideDomain`].
    Outside,
}

impl Gerg2008 {
    /// Range of the published GERG-2008 uncertainty that applies at `pressure` and `temperature`.
    /// The evaluation itself accepts the extended range; callers can report extended states.
    pub fn range(pressure: Pressure, temperature: Temperature) -> GergRange {
        range_of(pressure.pascals(), temperature.kelvin())
    }
}

fn range_of(p: f64, t: f64) -> GergRange {
    let (t_min, t_max, p_max) = NORMAL_RANGE;
    if (t_min..=t_max).contains(&t) && p <= p_max {
        GergRange::Normal
    } else if (60.0..=700.0).contains(&t) && p <= 70e6 {
        GergRange::Extended
    } else {
        GergRange::Outside
    }
}

/// Kay-rule pseudo-critical point (molar density in mol/L, temperature in K), the same
/// combination that `aga8` uses to restart its density search in the liquid region.
fn pseudo_critical(composition: &Composition) -> (f64, f64) {
    let (mut temperature, mut volume) = (0.0, 0.0);
    for (&x, &(t_c, d_c)) in composition.fractions().iter().zip(&CRITICAL_POINTS) {
        temperature += x * t_c;
        volume += x / d_c;
    }
    (1.0 / volume, temperature)
}

fn evaluated_model(p: f64, t: f64, composition: &Composition) -> Result<AgaGerg, EosError> {
    // Kunz & Wagner (2012), §6: extended temperature and pressure range, not a phase test.
    if range_of(p, t) == GergRange::Outside {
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
    // With iflag = 0, aga8 restarts a failed vapour-side search from 3, 2.5 and 2 times the
    // pseudo-critical density and may return a liquid root without notice. A root denser than
    // the pseudo-critical density below the pseudo-critical temperature is liquid-like:
    // no gas state is published from it. Dense supercritical states (T above the
    // pseudo-critical temperature) are unaffected.
    let (critical_density, critical_temperature) = pseudo_critical(composition);
    if t < critical_temperature && model.d > critical_density {
        return Err(EosError::LiquidLikeRoot);
    }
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

    fn state(gas: &Composition, bar: f64, kelvin: f64) -> Result<EosState, EosError> {
        Gerg2008.evaluate(
            Pressure::from_pascals(bar * 1e5).unwrap(),
            Temperature::from_kelvin(kelvin).unwrap(),
            gas,
        )
    }

    #[test]
    fn liquid_like_roots_are_refused_and_dense_gas_is_kept() {
        use crate::gas::composition::Component;
        // CO₂ is liquid above its 41.6 bar vapour pressure at 280 K; aga8 still returns a root.
        let co2 = Composition::pure(Component::CarbonDioxide);
        let mut raw = AgaGerg::new();
        raw.set_composition(&to_aga8(&co2)).unwrap();
        (raw.t, raw.p) = (280.0, 5000.0);
        assert!(raw.density(0).is_ok());
        assert_eq!(state(&co2, 50.0, 280.0), Err(EosError::LiquidLikeRoot));
        assert_eq!(state(&co2, 80.0, 300.0), Err(EosError::LiquidLikeRoot));
        assert!(state(&co2, 20.0, 280.0).is_ok());
        assert!(state(&co2, 50.0, 300.0).is_ok());
        // Cold rich gas: pseudo-critical temperature 243.5 K.
        let rich = Composition::from_components([
            (Component::Methane, 0.70),
            (Component::Ethane, 0.12),
            (Component::Propane, 0.10),
            (Component::NButane, 0.05),
            (Component::NHexane, 0.03),
        ])
        .unwrap();
        assert_eq!(state(&rich, 50.0, 220.0), Err(EosError::LiquidLikeRoot));
        assert!(state(&rich, 100.0, 263.15).is_ok());
        // Dense pipeline states of an H gas remain available, including supercritical ones.
        let gaz_h = Preset::GazH.composition();
        for (bar, kelvin) in [(100.0, 263.15), (150.0, 220.0), (80.0, 250.0)] {
            assert!(state(&gaz_h, bar, kelvin).is_ok(), "{bar} bar, {kelvin} K");
        }
    }

    #[test]
    fn normal_and_extended_ranges_follow_kunz_and_wagner() {
        let range = |bar: f64, kelvin: f64| {
            Gerg2008::range(
                Pressure::from_pascals(bar * 1e5).unwrap(),
                Temperature::from_kelvin(kelvin).unwrap(),
            )
        };
        assert_eq!(range(70.0, 288.15), GergRange::Normal);
        assert_eq!(range(350.0, 450.0), GergRange::Normal);
        assert_eq!(range(351.0, 288.15), GergRange::Extended);
        assert_eq!(range(10.0, 89.0), GergRange::Extended);
        assert_eq!(range(10.0, 500.0), GergRange::Extended);
        assert_eq!(range(701.0, 300.0), GergRange::Outside);
        assert_eq!(range(10.0, 59.0), GergRange::Outside);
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
