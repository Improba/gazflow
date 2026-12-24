//! E05 / R20. Symmetric delivery under an inlet ramp, including pipe storage.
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
    transient::{TransientConfig, TransientState, initial_state, step_tr_bdf2},
    units::Temperature,
};
use serde_json::json;

const OUTLET_PA: f64 = 103_325.0;
const RT: f64 = 150_000.0;

fn near(value: f64, goal: f64, tolerance: f64) {
    assert!(
        (value - goal).abs() <= tolerance,
        "{value} != {goal} (+/- {tolerance})"
    );
}

fn area(diameter: f64) -> f64 {
    std::f64::consts::PI * diameter.powi(2) / 4.0
}

fn upstream(outlet: f64, diameter: f64, rate: f64) -> f64 {
    (outlet.powi(2) + 0.02 * 100.0 * RT / diameter * (rate / area(diameter)).powi(2)).sqrt()
}

fn inventory(state: &TransientState) -> f64 {
    let mut stock = 0.0;
    for (id, diameter) in [("trunk", 0.09), ("left", 0.075), ("right", 0.075)] {
        let nodes = &state.pipes[id];
        assert_eq!(nodes.len(), 5);
        for pair in nodes.windows(2) {
            let mean = (pair[0].pressure_pa_abs + pair[1].pressure_pa_abs) / 2.0;
            stock += 25.0 * area(diameter) * mean / RT;
        }
    }
    stock
}

fn boundaries(rate: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":OUTLET_PA,"b":OUTLET_PA},
        "mass_injection_kg_s":{"s":rate}
    }))
    .unwrap()
}

fn stamp(n: &Network, c: &SimulationConditions) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            // The stock is checked against the analytic isothermal density p/(R T).
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

#[test]
fn varying_inlet_preserves_symmetry_and_recovers_the_three_stationary_plateaus() {
    let gas = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(25.0);
    hydraulic.constant_viscosity_pa_s = Some(1e-5);
    let config = TransientConfig::new(hydraulic);
    for (from, to, sign) in [("j", "b", 1.0), ("b", "j", -1.0)] {
        let n: Network = serde_json::from_value(json!({
            "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},{"id":"j","kind":"interior","elevation_m":0.0},
                     {"id":"a","kind":"exit","elevation_m":0.0},{"id":"b","kind":"exit","elevation_m":0.0}],
            "edges":[{"kind":"pipe","id":"trunk","from":"s","to":"j","length_m":100,"diameter_m":0.09,"roughness_m":0.0001},
                     {"kind":"pipe","id":"left","from":"j","to":"a","length_m":100,"diameter_m":0.075,"roughness_m":0.0001},
                     {"kind":"pipe","id":"right","from":from,"to":to,"length_m":100,"diameter_m":0.075,"roughness_m":0.0001}]
        })).unwrap();
        let mut start = 0.016;
        let c = boundaries(start);
        let steady = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
        let mut state = initial_state(&n, &config, &steady).unwrap();
        let opening = inventory(&state);
        let mut change: f64 = 0.0;
        for target in [0.024, 0.012, 0.016] {
            for i in 0..60 {
                let ramp = |stage: f64| {
                    boundaries(start + (target - start) * ((f64::from(i) + stage) / 10.0).min(1.0))
                };
                let middle = ramp(2.0 - 2.0_f64.sqrt());
                let end = ramp(1.0);
                let result =
                    step_tr_bdf2(&n, &middle, &end, &config, &state, 2.0, stamp(&n, &end)).unwrap();
                let step = result.values();
                let old = inventory(&state);
                state = step.state.clone();
                let stock = inventory(&state);
                change = change.max((stock - opening).abs());
                near(stock - old, step.net_boundary_mass_kg, 1e-8);
                near(stock - opening, state.cumulative_boundary_mass_kg, 1e-7);
                near(step.linepack_balance_error_kg, 0.0, 1e-8);
                near(state.cumulative_balance_error_kg, 0.0, 1e-7);
                for id in ["a", "b"] {
                    near(state.pressure_pa_abs[id], OUTLET_PA, 0.02);
                }
                for (j, point) in state.pipes["left"].iter().enumerate() {
                    let right = &state.pipes["right"][if sign > 0.0 { j } else { 4 - j }];
                    near(point.pressure_pa_abs, right.pressure_pa_abs, 0.02);
                    near(point.mass_flow_kg_s, sign * right.mass_flow_kg_s, 1e-8);
                }
            }
            let junction = upstream(OUTLET_PA, 0.075, target / 2.0);
            let source = upstream(junction, 0.09, target);
            near(state.pressure_pa_abs["j"], junction, 0.02);
            near(state.pressure_pa_abs["s"], source, 0.02);
            near(state.pipes["left"][4].mass_flow_kg_s, target / 2.0, 1e-8);
            println!("R20 {from}->{to} {target} {junction} {source} {change}");
            start = target;
        }
        assert!(change > 0.0);
    }
}
