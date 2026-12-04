use std::collections::BTreeMap;

use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::transport::{TransportError, ViscosityModel};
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
fn viscosity_rejects_unsupported_species_and_false_density() {
    let gas = Composition::from_components([(Component::Hydrogen, 0.5), (Component::Water, 0.5)])
        .unwrap();
    let temperature = Temperature::from_kelvin(298.15).unwrap();
    assert_eq!(
        ViscosityModel::LennardJones.evaluate(temperature, 10.0, &gas),
        Err(TransportError::UnsupportedComponent(Component::Water))
    );
    assert_eq!(
        ViscosityModel::LeeGonzalezEakin.evaluate(temperature, f64::NAN, &gas),
        Err(TransportError::InvalidDensity)
    );
    assert_eq!(
        ViscosityModel::LeeGonzalezEakin.evaluate(temperature, 10.0, &gas),
        Err(TransportError::HydrogenNotCovered)
    );
}
