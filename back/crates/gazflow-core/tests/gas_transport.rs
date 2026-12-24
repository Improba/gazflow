use std::collections::BTreeMap;

use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::transport::{HYDROGEN_TRANSITION_FRACTION, TransportError, ViscosityModel};
use gazflow_core::units::{Pressure, Temperature};
use serde::Deserialize;
use serde_json::Value;

const CASE_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/science/validation/cases/viscosity-owuna/case.json"
));
const ORACLE_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/science/validation/cases/viscosity-owuna/oracle.json"
));

#[derive(Deserialize)]
struct Case {
    input: Input,
    comparisons: Vec<Comparison>,
}
#[derive(Deserialize)]
struct Input {
    points: Vec<Point>,
}
#[derive(Deserialize)]
struct Point {
    id: String,
    pressure_pa_abs: f64,
    temperature_k: f64,
    mole_fractions: BTreeMap<Component, f64>,
}
#[derive(Deserialize)]
struct Comparison {
    path: String,
    absolute_tolerance: f64,
    relative_tolerance: f64,
}

#[test]
fn viscosity_matches_independent_capillary_measurements() {
    let case: Case = serde_json::from_str(CASE_JSON).unwrap();
    let oracle: Value = serde_json::from_str(ORACLE_JSON).unwrap();
    assert_eq!(
        oracle["provenance"]["input_sha256"],
        serde_json::to_value(gazflow_core::result::Fingerprint::from_bytes(
            CASE_JSON.as_bytes()
        ))
        .unwrap()
    );
    assert_eq!(case.input.points.len(), case.comparisons.len());
    let mut max_error: f64 = 0.0;
    for (point, comparison) in case.input.points.into_iter().zip(case.comparisons) {
        assert_eq!(
            comparison.path,
            format!("/points/{}/dynamic_viscosity_pa_s", point.id)
        );
        let gas = Composition::from_components(point.mole_fractions).unwrap();
        let pressure = Pressure::from_pascals(point.pressure_pa_abs).unwrap();
        let temperature = Temperature::from_kelvin(point.temperature_k).unwrap();
        let density = Gerg2008
            .evaluate(pressure, temperature, &gas)
            .unwrap()
            .values
            .density_kg_m3;
        let actual = ViscosityModel::from_composition(&gas)
            .evaluate(temperature, density, &gas)
            .unwrap();
        let expected = oracle["results"]
            .pointer(&comparison.path)
            .unwrap()
            .as_f64()
            .unwrap();
        max_error = max_error.max((actual / expected - 1.0).abs());
        let allowance = comparison
            .absolute_tolerance
            .max(comparison.relative_tolerance * expected.abs());
        assert!(
            (actual - expected).abs() <= allowance,
            "{} at {} Pa and {} K: {actual:.5e} vs {expected:.5e} Pa·s (allowance {allowance:.4e})",
            point.id,
            point.pressure_pa_abs,
            point.temperature_k
        );
    }
    println!("Maximum relative deviation across capillary measurements: {max_error:.4e}");
}

#[test]
fn viscosity_rejects_false_density_and_lge_with_hydrogen() {
    let gas = Composition::from_components([(Component::Hydrogen, 0.5), (Component::Water, 0.5)])
        .unwrap();
    let temperature = Temperature::from_kelvin(298.15).unwrap();
    assert_eq!(
        ViscosityModel::LeeGonzalezEakin.evaluate(temperature, f64::NAN, &gas),
        Err(TransportError::InvalidDensity)
    );
    assert_eq!(
        ViscosityModel::LeeGonzalezEakin.evaluate(temperature, 10.0, &gas),
        Err(TransportError::HydrogenNotCovered)
    );
}

fn gerg_viscosity(gas: &Composition, model: ViscosityModel, pressure_pa: f64) -> f64 {
    let pressure = Pressure::from_pascals(pressure_pa).unwrap();
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let density = Gerg2008
        .evaluate(pressure, temperature, gas)
        .unwrap()
        .values
        .density_kg_m3;
    model.evaluate(temperature, density, gas).unwrap()
}

/// Analysed natural gas with traces of every species that lacked Lennard-Jones parameters.
fn analysed_gas(hydrogen: f64) -> Composition {
    let traces = [
        (Component::Helium, 0.0005),
        (Component::Oxygen, 0.0002),
        (Component::CarbonMonoxide, 0.0001),
        (Component::Water, 0.00005),
        (Component::HydrogenSulfide, 0.000_002),
        (Component::NHeptane, 0.0002),
        (Component::NOctane, 0.00005),
        (Component::NNonane, 0.00002),
        (Component::NDecane, 0.00001),
        (Component::Ethane, 0.03),
        (Component::Propane, 0.005),
        (Component::Nitrogen, 0.01),
        (Component::CarbonDioxide, 0.01),
    ];
    let other: f64 = traces.iter().map(|(_, x)| x).sum();
    let mut components: Vec<_> = traces.to_vec();
    components.push((Component::Hydrogen, hydrogen));
    components.push((Component::Methane, 1.0 - other - hydrogen));
    Composition::from_components(components.into_iter().filter(|(_, x)| *x > 0.0)).unwrap()
}

#[test]
fn hydrogen_blend_of_analysed_natural_gas_is_accepted() {
    // 2 % H₂ added to a chromatographic analysis with He, O₂, CO, H₂O, H₂S and C₇–C₁₀.
    let gas = analysed_gas(0.02);
    assert_eq!(
        ViscosityModel::from_composition(&gas),
        ViscosityModel::LennardJones
    );
    let mu = gerg_viscosity(&gas, ViscosityModel::LennardJones, 60e5);
    let lge = gerg_viscosity(&analysed_gas(0.0), ViscosityModel::LeeGonzalezEakin, 60e5);
    println!("2 % H₂ analysed gas, 60 bar, 288.15 K: LJ {mu:.5e} Pa·s, without H₂ LGE {lge:.5e}");
    assert!((10e-6..14e-6).contains(&mu), "{mu}");
}

#[test]
fn hydrogen_traces_do_not_make_viscosity_jump() {
    let pressure = 70e5;
    let base = analysed_gas(0.0);
    let lge = gerg_viscosity(&base, ViscosityModel::from_composition(&base), pressure);
    let lj_without_hydrogen = gerg_viscosity(&base, ViscosityModel::LennardJones, pressure);
    // The gap between both correlations, which an H₂ trace used to switch at once.
    let gap = lj_without_hydrogen / lge - 1.0;
    println!("LJ/LGE − 1 at 70 bar, 288.15 K, analysed gas without H₂: {gap:.4}");
    assert!(gap < -0.03, "{gap}");
    let methane = Composition::pure(Component::Methane);
    for p in [1e5, 70e5] {
        let lge = gerg_viscosity(&methane, ViscosityModel::LeeGonzalezEakin, p);
        let lj = gerg_viscosity(&methane, ViscosityModel::LennardJones, p);
        println!(
            "methane {:.0} bar: LGE {lge:.4e}, LJ {lj:.4e}, gap {:.4}",
            p / 1e5,
            lj / lge - 1.0
        );
    }
    for trace in [1e-12, 1e-9, 1e-6] {
        let gas = analysed_gas(trace);
        let mu = gerg_viscosity(&gas, ViscosityModel::from_composition(&gas), pressure);
        assert!(
            (mu / lge - 1.0).abs() < 1e-3,
            "x_H2 = {trace}: {mu} vs {lge}"
        );
    }
    // Continuous at the end of the transition, then pure Lennard-Jones.
    let edge = HYDROGEN_TRANSITION_FRACTION;
    let below = analysed_gas(edge * (1.0 - 1e-9));
    let above = analysed_gas(edge);
    let mu_below = gerg_viscosity(&below, ViscosityModel::from_composition(&below), pressure);
    let mu_above = gerg_viscosity(&above, ViscosityModel::from_composition(&above), pressure);
    assert_eq!(
        ViscosityModel::from_composition(&below),
        ViscosityModel::HydrogenTransition
    );
    assert!(
        (mu_below / mu_above - 1.0).abs() < 1e-6,
        "{mu_below} vs {mu_above}"
    );
}
