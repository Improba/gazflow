use std::collections::BTreeMap;

use gazflow_core::gas::composition::{COMPONENT_COUNT, Component, Composition, Preset};
use gazflow_core::gas::eos::{Eos, Gerg2008, IdealGas, PseudoCritical, PseudoCriticalForm};
use gazflow_core::units::{Pressure, Temperature};
use serde::Deserialize;
use serde_json::Value;

const NIST_CASE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/science/validation/cases/gerg-nist-grid/case.json"
));
const NIST_OUTPUT: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../docs/science/validation/cases/gerg-nist-grid/oracle.json"
));

#[derive(Deserialize)]
struct Case {
    input: Input,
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

fn assert_relative(actual: f64, expected: f64, tolerance: f64, context: &str) {
    assert!(
        (actual - expected).abs() <= tolerance * expected.abs(),
        "{context}: got {actual:.17e}, expected {expected:.17e}; tolerance {tolerance}"
    );
}

#[test]
fn strict_mole_fractions_and_en_437_reference_gases() {
    let mut x = [0.0; COMPONENT_COUNT];
    x[0] = 0.99;
    assert!(Composition::new(x).is_err());
    x[1] = -0.01;
    assert!(Composition::new(x).is_err());
    x[1] = f64::NAN;
    assert!(Composition::new(x).is_err());
    x[0] = 1.0 - 5e-13;
    x[1] = 0.0;
    assert_eq!(Composition::new(x).unwrap().fractions(), &x);
    assert_eq!(
        Preset::MethanePur.composition(),
        Composition::pure(Component::Methane)
    );
    let g25 = Preset::G25.composition();
    assert_eq!(
        (
            g25.fraction(Component::Methane),
            g25.fraction(Component::Nitrogen)
        ),
        (0.86, 0.14)
    );
    // NIST AGA8 SetupGERG and EN 437 nominal G25 composition, exact independently weighted result.
    assert_relative(
        g25.molar_mass_kg_mol(),
        (0.86 * 16.04246 + 0.14 * 28.0134) / 1000.0,
        1e-14,
        "G25 mass",
    );
}

#[test]
fn nist_gerg_grid_replaces_legacy_pr78_and_threshold() {
    let case: Case = serde_json::from_str(NIST_CASE).unwrap();
    let oracle: Value = serde_json::from_str(NIST_OUTPUT).unwrap();
    assert_eq!(
        oracle["provenance"]["input_sha256"],
        serde_json::to_value(gazflow_core::result::Fingerprint::from_bytes(
            NIST_CASE.as_bytes()
        ))
        .unwrap()
    );
    assert_eq!(case.input.points.len(), 294);
    for point in case.input.points {
        let gas = Composition::from_components(point.mole_fractions).unwrap();
        let state = Gerg2008
            .evaluate(
                Pressure::from_pascals(point.pressure_pa_abs).unwrap(),
                Temperature::from_kelvin(point.temperature_k).unwrap(),
                &gas,
            )
            .unwrap_or_else(|err| panic!("{}: {err}", point.id));
        let expected = &oracle["results"]["points"][&point.id];
        for (property, actual) in [
            ("compressibility", state.values.compressibility),
            ("density_kg_m3", state.values.density_kg_m3),
            ("cp_j_kg_k", state.values.cp_j_kg_k),
            ("cv_j_kg_k", state.values.cv_j_kg_k),
            ("joule_thomson_k_pa", state.values.joule_thomson_k_pa),
            ("speed_of_sound_m_s", state.values.speed_of_sound_m_s),
            ("isentrope_exponent", state.values.isentrope_exponent),
            ("enthalpy_j_kg", state.values.enthalpy_j_kg),
            ("drho_dp_kg_m3_pa", state.density_gradient.pressure),
            ("drho_dt_kg_m3_k", state.density_gradient.temperature),
        ] {
            assert_relative(
                actual,
                expected[property].as_f64().unwrap(),
                1e-6,
                &format!("{} {property}", point.id),
            );
        }
    }
}

#[test]
fn ideal_gas_and_pseudocritical_differentials() {
    let gas = Composition::pure(Component::Methane);
    let p = |value| Pressure::from_pascals(value).unwrap();
    let t = |value| Temperature::from_kelvin(value).unwrap();
    let ideal = IdealGas::new(2200.0).unwrap();
    let state = ideal.evaluate(p(5e6), t(300.0), &gas).unwrap();
    // CODATA gas constant converted to mass basis with the NIST methane molar mass.
    let r: f64 = 8.314_462_618_153_24 / 0.016_042_46;
    assert_eq!(state.values.compressibility, 1.0);
    assert_relative(
        state.values.density_kg_m3,
        5e6 / (r * 300.0),
        1e-14,
        "ideal density",
    );
    assert_relative(
        state.values.speed_of_sound_m_s,
        (2200.0 / (2200.0 - r) * r * 300.0).sqrt(),
        1e-14,
        "ideal speed of sound",
    );
    assert_eq!(state.values.joule_thomson_k_pa, 0.0);
    for form in [PseudoCriticalForm::Papay, PseudoCriticalForm::AgaLinear] {
        let model =
            PseudoCritical::new(p(4.6e6), t(190.0), gas.molar_mass_kg_mol(), 2200.0, form).unwrap();
        let state = model.evaluate(p(5e6), t(300.0), &gas).unwrap();
        let eval = |pressure, temperature| {
            model
                .evaluate(p(pressure), t(temperature), &gas)
                .unwrap()
                .values
        };
        let dp_fd = (eval(5e6 + 100.0, 300.0).density_kg_m3
            - eval(5e6 - 100.0, 300.0).density_kg_m3)
            / 200.0;
        let dt_fd = (eval(5e6, 300.01).density_kg_m3 - eval(5e6, 299.99).density_kg_m3) / 0.02;
        let cp_fd = (eval(5e6, 300.01).enthalpy_j_kg - eval(5e6, 299.99).enthalpy_j_kg) / 0.02;
        assert_relative(
            state.density_gradient.pressure,
            dp_fd,
            1e-7,
            "pseudo-critical dρ/dp",
        );
        assert_relative(
            state.density_gradient.temperature,
            dt_fd,
            1e-7,
            "pseudo-critical dρ/dT",
        );
        assert_relative(
            state.values.cp_j_kg_k,
            cp_fd,
            1e-7,
            "pseudo-critical cp = ∂h/∂T",
        );
    }
}

#[test]
fn gerg_density_has_no_blend_breakpoints_in_hydrogen() {
    let p = Pressure::from_bar_abs(70.0).unwrap();
    let t = Temperature::from_kelvin(288.15).unwrap();
    let rho = |fraction| {
        Gerg2008
            .evaluate(p, t, &Composition::methane_hydrogen(fraction).unwrap())
            .unwrap()
            .values
            .density_kg_m3
    };
    let dx = 1e-5;
    for i in 1..100 {
        let x = f64::from(i) / 100.0;
        let left = (rho(x) - rho(x - dx)) / dx;
        let right = (rho(x + dx) - rho(x)) / dx;
        assert_relative(
            left,
            right,
            2e-4,
            "left and right derivative in hydrogen fraction",
        );
    }
    assert!(rho(0.0) > rho(dx));
    assert!(rho(1.0 - dx) > rho(1.0));
}

#[test]
fn gerg_acoustic_and_isenthalpic_identities_on_nist_grid() {
    use gazflow_core::thermal::enthalpy::temperature_at_enthalpy;

    let case: Case = serde_json::from_str(NIST_CASE).unwrap();
    assert_eq!(case.input.points.len(), 294);
    let mut peaks = [
        (0.0_f64, String::new()),
        (0.0, String::new()),
        (0.0, String::new()),
        (0.0, String::new()),
    ];
    for point in case.input.points {
        let gas = Composition::from_components(point.mole_fractions).unwrap();
        let p = point.pressure_pa_abs;
        let t = Temperature::from_kelvin(point.temperature_k).unwrap();
        let pressure = |pa| Pressure::from_pascals(pa).unwrap();
        let state = Gerg2008.evaluate(pressure(p), t, &gas).unwrap();
        let v = state.values;
        let rho = v.density_kg_m3;
        let acoustic = v.cp_j_kg_k / (v.cv_j_kg_k * state.density_gradient.pressure);
        let jt = -(1.0 + point.temperature_k * state.density_gradient.temperature / rho)
            / (rho * v.cp_j_kg_k);
        let flash = |pa| {
            temperature_at_enthalpy(&Gerg2008, &gas, pressure(pa), v.enthalpy_j_kg, t)
                .unwrap_or_else(|error| panic!("{} at {pa} Pa: {error}", point.id))
                .kelvin()
        };
        let secant = |dp| (flash(p + dp) - flash(p - dp)) / (2.0 * dp);
        let errors = [
            (v.speed_of_sound_m_s.powi(2) / acoustic - 1.0).abs(),
            1e6 * (v.joule_thomson_k_pa - jt).abs(),
            1e6 * (v.joule_thomson_k_pa - secant(2000.0)).abs(),
            1e6 * (v.joule_thomson_k_pa - secant(1000.0)).abs(),
        ];
        for (peak, error) in peaks.iter_mut().zip(errors) {
            assert!(error.is_finite(), "{}", point.id);
            if error > peak.0 {
                *peak = (error, point.id.clone());
            }
        }
    }
    eprintln!("GERG-IDENTITIES {}", serde_json::to_string(&peaks).unwrap());
    for ((value, id), bound) in peaks.iter().zip([1e-10, 1e-10, 1e-5, 1e-5]) {
        assert!(*value <= bound, "{id}: {value} exceeds {bound}");
    }
}
