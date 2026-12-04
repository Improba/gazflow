//! Manufactured isothermal wave witnesses for the spatial box and Euler time integration.

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};

use gazflow_core::{
    elements::pipe::{IsothermalGas, PipeCell, PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        TransientConfig, initial_state,
        pipe::{PipeHistory, PipePorts, euler_box},
        step_euler, step_tr_bdf2,
    },
    units::Temperature,
};
use serde_json::json;

const LENGTH: f64 = 1_000.0;
const DIAMETER: f64 = 0.8;
const AMPLITUDE: f64 = 1_000.0;
const MEAN_PRESSURE: f64 = 3e6;
const CHI: f64 = 150_000.0;

fn box_cell(length_m: f64) -> PipeCell {
    PipeCell {
        length_m,
        diameter_m: DIAMETER,
        roughness_m: 0.0,
        elevation_change_m: 0.0,
        efficiency: 1.0,
        friction: PipeFriction::Frictionless,
    }
}

#[test]
fn manufactured_box_momentum_has_second_order_spatial_truncation() {
    let area = FRAC_PI_4 * DIAMETER.powi(2);
    let wave_number = FRAC_PI_2 / LENGTH;
    let c = CHI.sqrt();
    let theta = FRAC_PI_2 / 3.0;
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(&eos, &composition, Temperature::from_kelvin(300.0).unwrap());
    let error = |length| {
        let cell = box_cell(length);
        let x = [0.43 * LENGTH - 0.5 * length, 0.43 * LENGTH + 0.5 * length];
        let p = x.map(|x| MEAN_PRESSURE + AMPLITUDE * (wave_number * x).sin() * theta.cos());
        let m = x.map(|x| -area * AMPLITUDE / c * (wave_number * x).cos() * theta.sin());
        let p_dt = x.map(|x| -AMPLITUDE * (wave_number * x).sin() * c * wave_number * theta.sin());
        let m_dt =
            x.map(|x| -area * AMPLITUDE * wave_number * (wave_number * x).cos() * theta.cos());
        let seconds = 1.0;
        // Exact backward temporal difference for this local manufactured spatial check.
        let history = PipeHistory {
            density_kg_m3: std::array::from_fn(|i| (p[i] - seconds * p_dt[i]) / CHI),
            mass_flow_kg_s: std::array::from_fn(|i| m[i] - seconds * m_dt[i]),
        };
        let ports = PipePorts {
            pressure_pa_abs: p,
            mass_flow_kg_s: m,
        };
        let r = euler_box(&cell, ports, history, seconds, &gas, false).unwrap();
        r.momentum_pa_squared.abs() / ((p[0] + p[1]) * length)
    };
    let errors = [100.0, 50.0, 25.0].map(error);
    for two in errors.windows(2) {
        assert!((two[0] / two[1]).log2() >= 1.8, "{errors:?}");
    }
}

#[test]
fn box_characteristic_alternates_only_below_its_reverse_courant_floor() {
    let area = FRAC_PI_4 * DIAMETER.powi(2);
    let length = 200.0;
    let cell = box_cell(length);
    let c = CHI.sqrt();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let gas = IsothermalGas::new(&eos, &composition, Temperature::from_kelvin(300.0).unwrap());
    let previous = PipeHistory {
        density_kg_m3: [MEAN_PRESSURE / CHI; 2],
        mass_flow_kg_s: [0.0; 2],
    };
    let mut variations = Vec::new();
    for courant in [0.25, 0.75] {
        let seconds = courant * length / c;
        // Scalar box recurrence for a right-going characteristic with zero history.
        let factor = (courant - 0.5) / (courant + 0.5);
        let wave: [f64; 5] = std::array::from_fn(|i| AMPLITUDE * factor.powi(i as i32));
        assert_eq!(wave.iter().any(|&value| value < 0.0), courant < 0.5);
        variations.push(wave.windows(2).map(|p| (p[1] - p[0]).abs()).sum::<f64>());
        for pair in wave.windows(2) {
            let ports = PipePorts {
                pressure_pa_abs: [MEAN_PRESSURE + pair[0], MEAN_PRESSURE + pair[1]],
                mass_flow_kg_s: [area * pair[0] / c, area * pair[1] / c],
            };
            let result = euler_box(&cell, ports, previous, seconds, &gas, false).unwrap();
            assert!(result.continuity_kg_s.abs() < 1e-10, "{result:?}");
            assert!(
                result.momentum_pa_squared.abs() / (MEAN_PRESSURE * AMPLITUDE) < 1e-11,
                "{result:?}"
            );
        }
    }
    assert!(variations[0] > AMPLITUDE && variations[1] < AMPLITUDE);
}

#[test]
fn the_full_euler_network_has_first_order_temporal_accuracy_for_a_standing_wave() {
    check_standing_wave_order(Integrator::ImplicitEuler, 0.9);
}

#[test]
fn the_full_tr_bdf2_network_has_second_order_temporal_accuracy_for_a_standing_wave() {
    check_standing_wave_order(Integrator::TrBdf2, 1.8);
}

fn check_standing_wave_order(integrator: Integrator, required: f64) {
    let n: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"line","from":"a","to":"b","length_m":LENGTH,
                  "diameter_m":DIAMETER,"roughness_m":0.0}]}))
    .unwrap();
    let c: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":MEAN_PRESSURE},"mass_injection_kg_s":{"b":0.0}
    }))
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut steady_config =
        SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(300.0).unwrap());
    steady_config.friction = Some(PipeFriction::Frictionless);
    steady_config.max_cell_length_m = Some(LENGTH / 160.0);
    let config = TransientConfig::new(steady_config);
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            integrator,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let steady = solve(&n, &c, &config.hydraulic, None, stamp.clone()).unwrap();
    let mut initial = initial_state(&n, &config, &steady).unwrap();
    let points = initial.pipes.get_mut("line").unwrap();
    let intervals = points.len() - 1;
    for (i, p) in points.iter_mut().enumerate() {
        p.pressure_pa_abs =
            MEAN_PRESSURE + AMPLITUDE * (FRAC_PI_2 * i as f64 / intervals as f64).sin();
        p.density_kg_m3 = p.pressure_pa_abs / CHI;
    }
    initial
        .pressure_pa_abs
        .insert("b".into(), MEAN_PRESSURE + AMPLITUDE);
    // One eighth of the analytic period 4L/c.
    let seconds = LENGTH / (2.0 * CHI.sqrt());
    let exact = MEAN_PRESSURE + AMPLITUDE * (FRAC_PI_2 * CHI.sqrt() * seconds / LENGTH).cos();
    let mut worst_euler = None;
    let errors = [8, 16, 32].map(|count| {
        let mut state = initial.clone();
        for step_index in 0..count {
            let dt = seconds / count as f64;
            let step = match integrator {
                Integrator::ImplicitEuler => step_euler(&n,&c,&config,&state,dt,stamp.clone()),
                Integrator::TrBdf2 => step_tr_bdf2(&n,&c,&c,&config,&state,dt,stamp.clone()),
            }.unwrap();
            assert!(step.values().linepack_balance_error_kg.abs() < 1e-8);
            if integrator == Integrator::ImplicitEuler {
                let current = &step.values().state.pipes["line"];
                let previous = &state.pipes["line"];
                for (i,(old,next)) in previous.windows(2).zip(current.windows(2)).enumerate() {
                    let before = [old[0].pressure_pa_abs, old[1].pressure_pa_abs];
                    let after = [next[0].pressure_pa_abs, next[1].pressure_pa_abs];
                    let rates = [next[0].mass_flow_kg_s, next[1].mass_flow_kg_s];
                    let length = LENGTH / intervals as f64;
                    let coefficient = FRAC_PI_4 * DIAMETER.powi(2) * length / (2.0 * dt * CHI);
                    let storage = coefficient * ((after[0]-before[0])+(after[1]-before[1]));
                    let error = storage + (rates[1]-rates[0]);
                    let relative = error.abs()/(storage.abs()+rates[0].abs()+rates[1].abs()).max(1e-3);
                    if worst_euler.as_ref().is_none_or(|(last, _)| relative > *last) {
                        worst_euler = Some((relative, json!({
                            "steps":count, "step":step_index+1, "cell":i+1, "dt_s":dt, "length_m":length,
                            "diameter_m":DIAMETER, "rt_j_kg":CHI,
                            "previous_pressure_pa":before, "current_pressure_pa":after,
                            "previous_density_kg_m3":[old[0].density_kg_m3,old[1].density_kg_m3],
                            "mass_kg_s":rates, "defect_kg_s":error, "relative_to_dynamic_terms":relative
                        })));
                    }
                }
            }
            state = step.values().state.clone();
        }
        (state.pressure_pa_abs["b"] - exact).abs()
    });
    eprintln!("{integrator:?} standing-wave pressure errors in Pa: {errors:?}");
    if let Some((_, worst)) = worst_euler {
        eprintln!("Worst Euler density-difference witness {worst}");
    }
    for pair in errors.windows(2) {
        assert!((pair[0] / pair[1]).log2() >= required, "{errors:?}");
    }
}
