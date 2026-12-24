//! Three-grid B05 comparison against the offline characteristic reference.

use std::{f64::consts::PI, fs};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{TransientConfig, TransientStepper, initial_state},
    units::Temperature,
};
use serde::Deserialize;
use serde_json::{Value, json};

const CASE: &str =
    include_str!("../../../../docs/science/validation/transient/b05/onde-cas.json");
const REFERENCE: &str =
    include_str!("../../../../docs/science/validation/transient/b05/onde-reference.json");
const SIGNALS: [&str; 5] = [
    "pressure_mid_pa_abs",
    "pressure_end_pa_abs",
    "mass_flow_inlet_kg_s",
    "mass_flow_mid_kg_s",
    "linepack_kg",
];

#[derive(Deserialize)]
struct Grid {
    cells: usize,
    steps_per_period: usize,
}

#[derive(Deserialize)]
struct Case {
    length_m: f64,
    diameter_m: f64,
    pressure_pa_abs: f64,
    perturbation_pa: f64,
    temperature_k: f64,
    gas_constant_j_kg_k: f64,
    output_interval_s: f64,
    grids: [Grid; 3],
    max_point_error_over_scale: f64,
    max_phase_error_rad: f64,
    max_amplitude_error_fraction: f64,
    max_refined_error_ratio: f64,
}

#[derive(Deserialize, serde::Serialize)]
struct Reading {
    time_s: f64,
    values: [f64; 5],
}

#[derive(serde::Serialize)]
struct Metrics {
    max_error: f64,
    phase_error_rad: f64,
    amplitude_error_fraction: f64,
}

fn simulate_grid(case: &Case, grid: &Grid, reference: &[Reading]) -> Vec<Reading> {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"line","from":"a","to":"b","length_m":case.length_m,
             "diameter_m":case.diameter_m,"roughness_m":0.0}
        ]
    }))
    .unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":case.pressure_pa_abs},
        "mass_injection_kg_s":{"b":0.0}
    }))
    .unwrap();
    let chi = case.gas_constant_j_kg_k * case.temperature_k;
    let eos = IdealGas::with_specific_gas_constant(
        3.5 * case.gas_constant_j_kg_k,
        case.gas_constant_j_kg_k,
    )
    .unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(case.temperature_k).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &composition, temperature);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(case.length_m / grid.cells as f64);
    let config = TransientConfig::new(hydraulic);
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            // Analytic isothermal reference: the storage law is pinned.
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let stationary = solve(&network, &conditions, &config.hydraulic, None, stamp.clone()).unwrap();
    let mut state = initial_state(&network, &config, &stationary).unwrap();
    let pipe = state.pipes.get_mut("line").unwrap();
    assert_eq!(pipe.len(), grid.cells + 1);
    for (i, point) in pipe.iter_mut().enumerate() {
        let x = i as f64 / grid.cells as f64;
        point.pressure_pa_abs = case.pressure_pa_abs + case.perturbation_pa * (PI * x / 2.0).sin();
        point.density_kg_m3 = point.pressure_pa_abs / chi;
    }
    state
        .pressure_pa_abs
        .insert("b".into(), case.pressure_pa_abs + case.perturbation_pa);

    let dt = 4.0 * case.length_m / chi.sqrt() / grid.steps_per_period as f64;
    let stride = (case.output_interval_s / dt).round() as usize;
    assert!(stride > 0 && (stride as f64 * dt - case.output_interval_s).abs() < 1e-12);
    let mut stepper = TransientStepper::new(&network, &config);
    let mut readings = Vec::with_capacity(reference.len());
    for i in 1..=grid.steps_per_period {
        let accepted = stepper
            .tr_bdf2(&conditions, &conditions, &state, dt, stamp.clone())
            .unwrap_or_else(|error| panic!("{} mailles, pas {i}: {error}", grid.cells));
        let next = accepted.values();
        if i % stride == 0 {
            let profile = &next.state.pipes["line"];
            let mid = &profile[grid.cells / 2];
            readings.push(Reading {
                time_s: i as f64 * dt,
                values: [
                    mid.pressure_pa_abs,
                    next.state.pressure_pa_abs["b"],
                    profile[0].mass_flow_kg_s,
                    mid.mass_flow_kg_s,
                    next.linepack_kg,
                ],
            });
        }
        state = next.state.clone();
    }
    assert_eq!(readings.len(), reference.len(), "série incomplète");
    readings
}

fn compare(
    actual: &[Reading],
    expected: &[Reading],
    period: f64,
    signal: usize,
    baseline: f64,
) -> Metrics {
    let mut max_error: f64 = 0.0;
    let mut actual_harmonic = [0.0, 0.0];
    let mut expected_harmonic = [0.0, 0.0];
    for (actual, expected) in actual.iter().zip(expected) {
        assert!((actual.time_s - expected.time_s).abs() < 1e-12);
        let x = actual.values[signal];
        let y = expected.values[signal];
        assert!(x.is_finite() && y.is_finite());
        max_error = max_error.max((x - y).abs());
        let (sin, cos) = (2.0 * PI * expected.time_s / period).sin_cos();
        actual_harmonic[0] += (x - baseline) * cos;
        actual_harmonic[1] += (x - baseline) * sin;
        expected_harmonic[0] += (y - baseline) * cos;
        expected_harmonic[1] += (y - baseline) * sin;
    }
    let [a, b] = actual_harmonic;
    let [c, d] = expected_harmonic;
    assert!(a.hypot(b) > 0.0 && c.hypot(d) > 0.0, "phase indéfinie");
    Metrics {
        max_error,
        phase_error_rad: (b * c - a * d).atan2(a * c + b * d),
        amplitude_error_fraction: a.hypot(b) / c.hypot(d) - 1.0,
    }
}

#[test]
fn characteristic_pressure_flow_stock_phase_and_amplitude_on_three_grids() {
    let case: Case = serde_json::from_str(CASE).unwrap();
    let reference: Vec<Reading> = serde_json::from_str(REFERENCE).unwrap();
    let chi = case.gas_constant_j_kg_k * case.temperature_k;
    let period = 4.0 * case.length_m / chi.sqrt();
    assert_eq!(reference.len(), (period / case.output_interval_s) as usize);
    assert_eq!(reference.last().unwrap().time_s, period);
    let area = PI * case.diameter_m.powi(2) / 4.0;
    let mass_base = area * case.length_m * case.pressure_pa_abs / chi;
    let baselines = [case.pressure_pa_abs, case.pressure_pa_abs, 0.0, 0.0, mass_base];
    let pressure_scale = case.perturbation_pa;
    let flow_scale = area * pressure_scale / chi.sqrt();
    let mass_scale = 2.0 * area * case.length_m * pressure_scale / (PI * chi);
    let scales = [pressure_scale, pressure_scale, flow_scale, flow_scale, mass_scale];

    let mut report: Vec<Value> = Vec::new();
    let mut previous = [None; 5];
    let mut failures = Vec::new();
    for grid in &case.grids {
        let actual = simulate_grid(&case, grid, &reference);
        let metrics = std::array::from_fn::<_, 5, _>(|i| {
            let measured = compare(&actual, &reference, period, i, baselines[i]);
            eprintln!(
                "B05 {} mailles {} {}: max={:.6e}, phase={:.6e} rad, amplitude={:.6e}",
                grid.cells, grid.steps_per_period, SIGNALS[i], measured.max_error,
                measured.phase_error_rad, measured.amplitude_error_fraction
            );
            if measured.max_error > scales[i] * case.max_point_error_over_scale
                || measured.phase_error_rad.abs() > case.max_phase_error_rad
                || measured.amplitude_error_fraction.abs() > case.max_amplitude_error_fraction
                || previous[i].is_some_and(|coarse| measured.max_error > coarse * case.max_refined_error_ratio)
            {
                failures.push(format!("{} mailles: {}", grid.cells, SIGNALS[i]));
            }
            previous[i] = Some(measured.max_error);
            measured
        });
        report.push(json!({
            "cells": grid.cells, "dt_s": period / grid.steps_per_period as f64,
            "steps": grid.steps_per_period, "last_time_s": actual.last().unwrap().time_s,
            "metrics": metrics, "observed": actual
        }));
    }
    if let Some(path) = std::env::var_os("GAZFLOW_B05_REPORT") {
        fs::write(
            path,
            serde_json::to_string_pretty(&json!({
                "signals": SIGNALS, "reference": reference, "runs": report, "passed": failures.is_empty(),
            }))
            .unwrap(),
        )
        .unwrap();
    }
    assert!(failures.is_empty(), "B05 hors seuils : {failures:?}");
}
