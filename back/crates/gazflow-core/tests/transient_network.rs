//! Network acceptance sentinels using the production implicit-Euler entry point.

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{TransientConfig, initial_state, step_euler, step_tr_bdf2},
    units::{MassFlow, Temperature},
};
use serde_json::json;

fn stamp(n: &Network, c: &SimulationConditions) -> ModelStamp {
    integrator_stamp(n, c, Integrator::ImplicitEuler)
}

fn integrator_stamp(n: &Network, c: &SimulationConditions, integrator: Integrator) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            integrator,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn pipe() -> serde_json::Value {
    json!({"kind":"pipe","id":"p","from":"a","to":"b","length_m":1_000.0,
        "diameter_m":0.8,"roughness_m":0.0})
}

fn fixture(valve: bool) -> (Network, SimulationConditions) {
    let source = if valve { "source" } else { "a" };
    let mut nodes = vec![
        json!({"id":"a","kind":"interior","elevation_m":0.0}),
        json!({"id":"b","kind":"exit","elevation_m":12.0}),
    ];
    let mut elements = vec![pipe()];
    if valve {
        nodes.push(json!({"id":source,"kind":"entry","elevation_m":0.0}));
        elements.push(json!({"kind":"valve","id":"v","from":source,"to":"a"}));
    }
    let network = serde_json::from_value(json!({"nodes":nodes,"edges":elements})).unwrap();
    let conditions = serde_json::from_value(json!({"pressure_pa_abs":{(source):3e6},
        "mass_injection_kg_s":{"b":if valve {0.0} else {-2.0}}}))
    .unwrap();
    (network, conditions)
}

fn config<'a>(eos: &'a IdealGas, composition: &'a Composition) -> TransientConfig<'a> {
    let mut hydraulic =
        SteadyConfig::new(eos, composition, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = Some(250.0);
    TransientConfig::new(hydraulic)
}

#[test]
fn same_mesh_euler_preserves_stationary_state_for_a_full_day() {
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let start = initial_state(&n, &config, &stationary).unwrap();
    let mut state = start.clone();
    for _ in 0..288 {
        let solution = step_euler(&n, &c, &config, &state, 300.0, stamp(&n, &c)).unwrap();
        let data = solution.values();
        assert!(data.linepack_balance_error_kg.abs() <= 1e-8);
        state = data.state.clone();
    }
    for (after, before) in state.pipes["p"].iter().zip(&start.pipes["p"]) {
        assert!(
            ((after.pressure_pa_abs - before.pressure_pa_abs) / before.pressure_pa_abs).abs()
                < 1e-9
        );
        assert!((after.mass_flow_kg_s - before.mass_flow_kg_s).abs() < 2e-9);
    }
}

#[test]
fn demand_change_uses_net_port_flows_and_preserves_the_discrete_mass_balance() {
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let previous = initial_state(&n, &config, &stationary).unwrap();
    let mut next = c;
    next.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-4.0).unwrap());
    let solution = step_euler(&n, &next, &config, &previous, 60.0, stamp(&n, &next)).unwrap();
    let result = solution.values();
    let points = &result.state.pipes["p"];
    assert_eq!(points.len(), 5);
    assert!((points.last().unwrap().mass_flow_kg_s - 4.0).abs() < 1e-11);
    assert!((points[0].mass_flow_kg_s - 4.0).abs() > 1e-4);
    assert!(result.linepack_balance_error_kg.abs() < 1e-8, "{result:?}");
}

#[test]
fn valve_closure_keeps_isolated_physical_pipe_inventory() {
    let (n, c) = fixture(true);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut config = config(&eos, &mixture);
    config.hydraulic.max_cell_length_m = None;
    config.quasi_steady_below_m = Some(1_100.0);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let previous = initial_state(&n, &config, &stationary).unwrap();
    let mut next = c;
    next.closed_elements.insert("v".into());
    let solution = step_euler(&n, &next, &config, &previous, 60.0, stamp(&n, &next)).unwrap();
    let result = solution.values();
    for (after, before) in result.state.pipes["p"].iter().zip(&previous.pipes["p"]) {
        assert!((after.pressure_pa_abs - before.pressure_pa_abs).abs() < 1e-5);
        assert!(after.mass_flow_kg_s.abs() < 1e-11);
    }
    assert!(result.linepack_balance_error_kg.abs() < 1e-8);
    assert!(result.linepack_kg > 0.0);
}

#[test]
fn dynamic_step_below_inverse_cfl_is_rejected_with_pipe_and_seconds() {
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let previous = initial_state(&n, &config, &stationary).unwrap();
    // In the nonconvective ideal gas the characteristic speeds are ±sqrt(Rs T).
    let exact = 250.0 / (2.0 * 150_000.0_f64.sqrt());
    assert!(exact > 0.2 && exact < 0.4);
    let error = step_euler(&n, &c, &config, &previous, 0.2, stamp(&n, &c)).unwrap_err();
    let reason = error.to_string();
    assert!(
        reason.contains("p[") && reason.contains("inverse CFL") && reason.contains("s"),
        "{reason}"
    );
    assert!(step_euler(&n, &c, &config, &previous, 0.4, stamp(&n, &c)).is_ok());
}

#[test]
fn tr_bdf2_closes_its_weighted_mass_ledger_during_a_demand_ramp() {
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let previous = initial_state(&n, &config, &stationary).unwrap();
    let mut middle = c.clone();
    let mut end = c;
    let gamma = 2.0 - 2.0_f64.sqrt();
    middle.mass_injection_kg_s.insert(
        "b".into(),
        MassFlow::from_kg_per_second(-2.0 * (1.0 + gamma)).unwrap(),
    );
    end.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-4.0).unwrap());
    let solution = step_tr_bdf2(
        &n,
        &middle,
        &end,
        &config,
        &previous,
        60.0,
        integrator_stamp(&n, &end, Integrator::TrBdf2),
    )
    .unwrap();
    let result = solution.values();
    assert!(result.linepack_balance_error_kg.abs() < 1e-8, "{result:?}");
    assert!(result.linepack_change_kg.abs() > 1e-3);
    assert_eq!(
        result.state.cumulative_boundary_mass_kg,
        result.net_boundary_mass_kg
    );
    assert_eq!(
        result.state.cumulative_balance_error_kg,
        result.linepack_balance_error_kg
    );
    assert!((result.state.pipes["p"].last().unwrap().mass_flow_kg_s - 4.0).abs() < 1e-12);
}

#[test]
fn slowly_changing_steps_reuse_the_numeric_factorization() {
    use gazflow_core::transient::TransientStepper;

    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let mut previous = initial_state(&n, &config, &stationary).unwrap();
    let mut stepper = TransientStepper::new(&n, &config);
    let mut factor_count = 0;
    for k in 1..=40 {
        let mut conditions = c.clone();
        conditions.mass_injection_kg_s.insert(
            "b".into(),
            MassFlow::from_kg_per_second(-2.0 - 0.002 * k as f64).unwrap(),
        );
        let next = stepper
            .euler(&conditions, &previous, 60.0, stamp(&n, &conditions))
            .unwrap();
        factor_count += next.values().numeric_factorizations;
        assert!(next.values().linepack_balance_error_kg.abs() < 1e-8);
        previous = next.values().state.clone();
    }
    assert!(
        factor_count > 0 && factor_count < 12,
        "{factor_count} factorizations for 40 nonstationary steps"
    );
}
