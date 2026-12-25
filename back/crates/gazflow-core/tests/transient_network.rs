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
    solver_stamp(n, c, SolverOptions { integrator, ..Default::default() })
}

fn solver_stamp(n: &Network, c: &SimulationConditions, options: SolverOptions) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        options,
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
fn four_boxes_end_at_the_prescribed_outlet_pressure_and_cover_one_pipe_length() {
    let (mut network, _) = fixture(false);
    for node in &mut network.nodes {
        node.elevation_m = 0.0;
    }
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs": {"a": 3_000_000.0, "b": 2_998_500.0}
    }))
    .unwrap();
    let gas = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &gas);
    let model = stamp(&network, &conditions);
    let steady = solve(&network, &conditions, &config.hydraulic, None, model.clone()).unwrap();
    let state = initial_state(&network, &config, &steady).unwrap();
    let step = step_euler(&network, &conditions, &config, &state, 300.0, model).unwrap();
    let data = step.values();
    let ports = &data.state.pipes["p"];
    assert_eq!(ports.len(), 5);
    let area = std::f64::consts::PI * 0.8_f64.powi(2) / 4.0;
    let delta_squared = (3_000_000.0_f64 - 2_998_500.0) * (3_000_000.0 + 2_998_500.0);
    let flow = area * (delta_squared * 0.8 / (0.02 * 1_000.0 * 500.0 * 300.0)).sqrt();
    for (index, port) in ports.iter().enumerate() {
        let p = (3_000_000.0_f64.powi(2) - index as f64 * delta_squared / 4.0).sqrt();
        assert!((port.pressure_pa_abs - p).abs() < 0.01);
        assert!((port.mass_flow_kg_s - flow).abs() < 1e-6 * flow);
    }
    assert_eq!(data.hydraulics.pressure_pa_abs["b"], 2_998_500.0);
    assert_eq!(data.state.pressure_pa_abs["b"], 2_998_500.0);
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
    let defaults = SolverOptions::default();
    check_tr_bdf2_ramp(defaults.relative_tolerance, defaults.continuity_tolerance);
    check_tr_bdf2_ramp(1e-14, defaults.continuity_tolerance);
    check_tr_bdf2_ramp(defaults.relative_tolerance, 1e-14);
}

fn check_tr_bdf2_ramp(relative_tolerance: f64, continuity_tolerance: f64) {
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
        solver_stamp(
            &n,
            &end,
            SolverOptions {
                relative_tolerance,
                continuity_tolerance,
                integrator: Integrator::TrBdf2,
                ..Default::default()
            },
        ),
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

#[test]
fn forced_open_station_bypasses_preserve_balance_when_contracted() {
    use gazflow_core::{
        elements::station::law::StationMode, network::StationBypassDirection,
        transient::TransientStepper,
    };

    let open_station = |id, from, to| {
        json!({
            "kind":"compressor_station", "id":id, "from":from, "to":to,
            "limits":{"internal_bypass_required":true},
            "equipment":{"bypass_characteristic":"gas_lib_open_valve",
                "compressors":[],"drives":[],"configurations":[]}
        })
    };
    let n: Network = serde_json::from_value(json!({
        "nodes":[
            {"id":"entry","kind":"entry","elevation_m":0.0},
            {"id":"mid","kind":"interior","elevation_m":0.0},
            {"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":12.0}
        ],
        "edges":[open_station("s1", "entry", "mid"), open_station("s2", "mid", "a"), pipe()]
    }))
    .unwrap();
    let mut conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"entry":3e6}, "mass_injection_kg_s":{"b":-2.0},
        "stations":{"s1":{"command":"forced_bypass"},"s2":{"command":"forced_bypass"}}
    }))
    .unwrap();
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(
        &n,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&n, &conditions),
    )
    .unwrap();
    let mut previous = initial_state(&n, &config, &stationary).unwrap();
    let mut stepper = TransientStepper::new(&n, &config);
    let mut factors = 0;
    for k in 1..=40 {
        if k == 21 {
            conditions
                .bypass_directions
                .insert("s1".into(), StationBypassDirection::Forward);
        }
        conditions.mass_injection_kg_s.insert(
            "b".into(),
            MassFlow::from_kg_per_second(-2.0 - 0.002 * f64::from(k)).unwrap(),
        );
        let next = stepper
            .euler(&conditions, &previous, 60.0, stamp(&n, &conditions))
            .unwrap();
        let next = next.values();
        if k == 21 {
            assert!(next.numeric_factorizations >= 1);
        }
        assert!(next.linepack_balance_error_kg.abs() < 1e-8);
        assert!((next.hydraulics.pressure_pa_abs["a"] - 3e6).abs() < 1e-8);
        assert_eq!(next.hydraulics.compressor_stations.len(), 2);
        for station in next.hydraulics.compressor_stations.values() {
            assert_eq!(station.mode, StationMode::Bypass);
            assert_eq!(station.m_in_kg_s, station.m_out_kg_s);
            assert_eq!(station.fuel_kg_s, 0.0);
        }
        factors += next.numeric_factorizations;
        previous = next.state.clone();
    }
    assert!(
        (1..12).contains(&factors),
        "{factors} factorizations for 40 nonstationary steps"
    );

    let mut parallel = n.clone();
    parallel
        .elements
        .push(serde_json::from_value(open_station("parallel", "entry", "mid")).unwrap());
    conditions.stations.insert(
        "parallel".into(),
        gazflow_core::network::StationControl::ForcedBypass,
    );
    let result = step_euler(
        &parallel,
        &conditions,
        &config,
        &previous,
        60.0,
        stamp(&parallel, &conditions),
    );
    assert!(
        result.is_err(),
        "parallel lossless bypass flows are indeterminate"
    );
}

#[test]
fn scheduled_valve_event_lands_on_the_break_and_restarts_in_euler() {
    use gazflow_core::transient::{BoundaryKnot, BoundarySchedule, Transition, simulate};
    let (n, c) = fixture(true);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let previous = initial_state(&n, &config, &stationary).unwrap();
    let mut closed = c.clone();
    closed.closed_elements.insert("v".into());
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.0,
            conditions: c.clone(),
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: 15.0,
            conditions: closed,
            transition: Transition::Hold,
        },
    ])
    .unwrap();
    let solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: gazflow_core::options::StepControl {
            adaptive: false,
            min_seconds: 1.0,
            max_seconds: 20.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let provenance = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver,
        Fingerprint::from_bytes(b"fixture"),
        Fingerprint::from_bytes(b"valve at 15"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let series = simulate(&n, &schedule, &config, &previous, 55.0, provenance).unwrap();
    let junction = series
        .samples
        .iter()
        .position(|sample| sample.time_s == 15.0)
        .unwrap();
    assert_eq!(series.samples[junction].integrator, Integrator::TrBdf2);
    assert_eq!(
        series.samples[junction + 1].integrator,
        Integrator::ImplicitEuler
    );
    assert!(series.samples[junction + 1].normalized_error.is_none());
    assert_eq!(series.samples.last().unwrap().time_s, 55.0);
    assert!(
        series
            .samples
            .last()
            .unwrap()
            .values
            .state
            .cumulative_balance_error_kg
            .abs()
            < 1e-8
    );
}

/// Demand at b ramped from 2 to 8 kg/s in 20 s, then held, under the adaptive controller.
fn demand_ramp(
    pipe_storage: gazflow_core::options::PipeStorage,
) -> gazflow_core::transient::TransientSeries {
    use gazflow_core::transient::{BoundaryKnot, BoundarySchedule, Transition, simulate};
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let previous = initial_state(&n, &config, &stationary).unwrap();
    let mut end = c.clone();
    end.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-8.0).unwrap());
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.0,
            conditions: c.clone(),
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: 20.0,
            conditions: end,
            transition: Transition::Linear,
        },
    ])
    .unwrap();
    let mid = schedule.sample(10.0).unwrap();
    assert_eq!(mid.mass_injection_kg_s["b"].kg_per_second(), -5.0);
    let provenance = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            pipe_storage,
            ..Default::default()
        },
        SolverOptions {
            step_control: gazflow_core::options::StepControl {
                adaptive: true,
                min_seconds: 0.7,
                max_seconds: 20.0,
                relative_tolerance: 0.005,
                max_step_ratio: 4.0,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(b"fixture"),
        Fingerprint::from_bytes(b"demand ramp"),
        EosEvaluation::Direct,
    )
    .unwrap();
    simulate(&n, &schedule, &config, &previous, 60.0, provenance).unwrap()
}

#[test]
fn adaptive_demand_ramp_rejects_a_large_step_and_keeps_differential_error_bounded() {
    // The controller mechanism is exercised with the isothermal storage: with the default
    // thermal relaxation, the same ramp is accepted in full steps (test below).
    let series = demand_ramp(gazflow_core::options::PipeStorage::Isothermal);
    assert!(series.rejected_steps > 0);
    let steps: Vec<_> = std::iter::once(0.0)
        .chain(series.samples.iter().map(|sample| sample.time_s))
        .collect::<Vec<_>>()
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .collect();
    eprintln!(
        "Ramp: {} rejected trials, accepted steps in s {steps:?}",
        series.rejected_steps
    );
    assert!(
        steps
            .windows(2)
            .all(|pair| (0.25..=4.0).contains(&(pair[1] / pair[0])))
    );
    assert!(steps.windows(2).any(|pair| pair[1] < pair[0]));
    assert!(steps.windows(2).any(|pair| pair[1] > pair[0]));
    assert!(series.samples.iter().any(|sample| sample.time_s == 20.0));
    assert!(
        series
            .samples
            .iter()
            .all(|sample| sample.normalized_error.is_some_and(|error| error <= 1.0))
    );
    let last = series.samples.last().unwrap();
    assert_eq!(last.time_s, 60.0);
    assert!((last.values.state.pipes["p"].last().unwrap().mass_flow_kg_s - 8.0).abs() < 1e-10);
}

#[test]
fn the_default_storage_takes_the_demand_ramp_in_full_steps() {
    // Measured: three steps of 20 s, each under the error tolerance, and no rejection.
    let series = demand_ramp(gazflow_core::options::PipeStorage::default());
    assert_eq!(series.rejected_steps, 0);
    let times: Vec<_> = series.samples.iter().map(|sample| sample.time_s).collect();
    assert_eq!(times, [20.0, 40.0, 60.0]);
    assert!(
        series
            .samples
            .iter()
            .all(|sample| sample.normalized_error.is_some_and(|error| error <= 1.0))
    );
    let last = series.samples.last().unwrap();
    assert!((last.values.state.pipes["p"].last().unwrap().mass_flow_kg_s - 8.0).abs() < 1e-10);
}

#[test]
fn reversed_pipe_storage_preserves_a_loop_run_through_zero_flow() {
    fn network(reverse: bool) -> Network {
        let (from, to) = if reverse { ("c", "a") } else { ("a", "c") };
        serde_json::from_value(json!({
            "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                     {"id":"b","kind":"entry","elevation_m":12.0},
                     {"id":"c","kind":"interior","elevation_m":16.0}],
            "edges":[
                {"kind":"pipe","id":"p","from":"a","to":"b","length_m":1_000.0,"diameter_m":0.8,"roughness_m":0.0},
                {"kind":"pipe","id":"bc","from":"b","to":"c","length_m":1_250.0,"diameter_m":0.8,"roughness_m":0.0},
                {"kind":"pipe","id":"ac","from":from,"to":to,"length_m":1_250.0,"diameter_m":0.8,"roughness_m":0.0}
            ]
        })).unwrap()
    }
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let c: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6,"b":2.997e6}, "mass_injection_kg_s":{"c":-3.0}
    }))
    .unwrap();
    for method in [Integrator::ImplicitEuler, Integrator::TrBdf2] {
        let n = [network(false), network(true)];
        let tags = n.each_ref().map(|n| integrator_stamp(n, &c, method));
        let mut old = [0, 1].map(|i| {
            let steady = solve(&n[i], &c, &config.hydraulic, None, tags[i].clone()).unwrap();
            initial_state(&n[i], &config, &steady).unwrap()
        });
        let initial_flow = old[0].pipes["ac"][0].mass_flow_kg_s;
        let mut reversed = false;
        for i in 1..=64 {
            let mut forcing = c.clone();
            forcing.mass_injection_kg_s.insert(
                "c".into(),
                MassFlow::from_kg_per_second(-3.0 + 0.4 * i as f64).unwrap(),
            );
            let next = [0, 1].map(|j| {
                let step = match method {
                    Integrator::ImplicitEuler => {
                        step_euler(&n[j], &forcing, &config, &old[j], 20.0, tags[j].clone())
                    }
                    Integrator::TrBdf2 => step_tr_bdf2(
                        &n[j],
                        &forcing,
                        &forcing,
                        &config,
                        &old[j],
                        20.0,
                        tags[j].clone(),
                    ),
                }
                .unwrap();
                assert!(step.values().linepack_balance_error_kg.abs() < 1e-8);
                step.values().state.clone()
            });
            for node in ["a", "b", "c"] {
                assert!(
                    (next[0].pressure_pa_abs[node] - next[1].pressure_pa_abs[node]).abs() < 1e-6
                );
            }
            for (p, q) in next[0].pipes["ac"]
                .iter()
                .zip(next[1].pipes["ac"].iter().rev())
            {
                assert!(p.density_kg_m3.is_finite() && p.mass_flow_kg_s.is_finite());
                assert!((p.mass_flow_kg_s + q.mass_flow_kg_s).abs() < 1e-8);
            }
            reversed |= next[0].pipes["ac"][0].mass_flow_kg_s * initial_flow < 0.0;
            old = next;
        }
        assert!(
            reversed,
            "{method:?}: initial {initial_flow}, final {:?}",
            old[0].pipes["ac"][0]
        );
        assert!(
            old.iter()
                .all(|state| state.cumulative_balance_error_kg.abs() < 1e-7)
        );
    }
}

#[test]
fn an_automatic_check_valve_mode_change_restarts_even_on_the_first_step() {
    use gazflow_core::{
        elements::{active::ActiveMode, check_valve::CheckValveMode},
        transient::{BoundaryKnot, BoundarySchedule, Transition, simulate},
    };
    let n: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0},
                 {"id":"aux","kind":"entry","elevation_m":0.0}],
        "edges":[pipe(),{"kind":"check_valve","id":"check","from":"aux","to":"b"}]
    }))
    .unwrap();
    let c: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6,"aux":2_999_850.0},
        "mass_injection_kg_s":{"b":-2.0}
    }))
    .unwrap();
    let fixture = c.clone();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = config(&eos, &mixture);
    let stationary = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    assert_eq!(
        stationary.values().element_modes["check"],
        ActiveMode::CheckValve(CheckValveMode::Blocked)
    );
    let state = initial_state(&n, &config, &stationary).unwrap();
    let initial = serde_json::from_value(serde_json::to_value(state).unwrap()).unwrap();
    let mut end = c;
    end.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-28.0).unwrap());
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.0,
            conditions: fixture,
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: 20.0,
            conditions: end,
            transition: Transition::Linear,
        },
    ])
    .unwrap();
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: gazflow_core::options::StepControl {
                adaptive: false,
                min_seconds: 2.0,
                max_seconds: 20.0,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(b"fixture"),
        Fingerprint::from_bytes(b"ramp"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let series = simulate(&n, &schedule, &config, &initial, 20.0, stamp).unwrap();
    let first = &series.samples[0];
    assert!(series.rejected_steps > 0);
    assert_eq!(first.integrator, Integrator::ImplicitEuler);
    assert_eq!(first.time_s, 10.0);
    assert_eq!(
        first.values.hydraulics.element_modes["check"],
        ActiveMode::CheckValve(CheckValveMode::Passing)
    );
    assert!(first.normalized_error.is_none());
}

#[test]
fn supplied_history_reports_initial_imbalance_and_advances_it() {
    use gazflow_core::transient::{BoundaryKnot, BoundarySchedule, Transition, simulate};
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let steady = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let equilibrium = initial_state(&n, &config, &steady).unwrap();
    let mut supplied = equilibrium.clone();
    supplied.pipes.get_mut("p").unwrap()[2].mass_flow_kg_s += 0.1;
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        conditions: c,
        transition: Transition::Hold,
    }])
    .unwrap();
    let model = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            step_control: gazflow_core::options::StepControl {
                adaptive: false,
                min_seconds: 1.0,
                max_seconds: 10.0,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(b"fixture"),
        Fingerprint::from_bytes(b"initial history"),
        EosEvaluation::Direct,
    )
    .unwrap();
    assert!(
        simulate(&n, &schedule, &config, &equilibrium, 10.0, model.clone())
            .unwrap()
            .initial_equilibrium
            .is_equilibrium
    );
    let result = simulate(&n, &schedule, &config, &supplied, 10.0, model).unwrap();
    assert!(!result.initial_equilibrium.is_equilibrium);
    assert!(
        result
            .initial_equilibrium
            .report
            .worst_equation
            .contains("continuity in p")
    );
    assert_eq!(result.samples.last().unwrap().time_s, 10.0);
    assert!(
        result
            .samples
            .last()
            .unwrap()
            .values
            .linepack_balance_error_kg
            .abs()
            < 1e-8
    );
}

#[test]
fn slowing_a_demand_ramp_brings_the_transient_closer_to_the_steady_sequence() {
    use gazflow_core::transient::TransientStepper;
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let steady = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let errors = [180, 720].map(|count| {
        let mut state = initial.clone();
        let mut stepper = TransientStepper::new(&n, &config);
        let mut forcing = c.clone();
        for index in 1..=count {
            let demand = 2.0 + 14.0 * index as f64 / count as f64;
            forcing
                .mass_injection_kg_s
                .insert("b".into(), MassFlow::from_kg_per_second(-demand).unwrap());
            let next = stepper
                .euler(&forcing, &state, 20.0, stamp(&n, &forcing))
                .unwrap();
            state = next.values().state.clone();
        }
        let stationary = solve(&n, &forcing, &config.hydraulic, None, stamp(&n, &forcing)).unwrap();
        (state.pipes["p"][0].mass_flow_kg_s - stationary.values().mass_flow_kg_s["p"]).abs()
    });
    eprintln!("Inlet flow error at the end of one- and four-hour ramps: {errors:?} kg/s.");
    assert!(errors[0] < 0.02);
    assert!(errors[1] > 0.0 && errors[0] / errors[1] > 3.0);
}

#[test]
fn the_controller_accounts_for_the_half_step_inverse_courant_floor() {
    use gazflow_core::transient::{BoundaryKnot, BoundarySchedule, Transition, simulate};
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let steady = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        conditions: c,
        transition: Transition::Hold,
    }])
    .unwrap();
    let model = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            // Analytic isothermal floor Δx/(2√(R T)): the storage law is pinned.
            pipe_storage: gazflow_core::options::PipeStorage::Isothermal,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(b"fixture"),
        Fingerprint::from_bytes(b"constant"),
        EosEvaluation::Direct,
    )
    .unwrap();
    // The full 0.5 s trial is above the 0.3227 s bound. Its two implicit stages are not.
    let error = simulate(&n, &schedule, &config, &initial, 0.5, model.clone())
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("inverse CFL at p[") && error.contains("0.322748"),
        "{error}"
    );
    let result = simulate(&n, &schedule, &config, &initial, 0.7, model).unwrap();
    assert_eq!(result.samples.len(), 1);
    assert!(
        result.samples[0]
            .normalized_error
            .is_some_and(|error| error <= 1.0)
    );
}

#[test]
fn the_adaptive_full_and_half_steps_keep_their_own_numeric_factors() {
    use gazflow_core::transient::{BoundaryKnot, BoundarySchedule, Transition, simulate};
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let config = config(&eos, &mixture);
    let steady = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let mut end = c.clone();
    end.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-2.02).unwrap());
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.0,
            conditions: c,
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: 86_400.0,
            conditions: end,
            transition: Transition::Linear,
        },
    ])
    .unwrap();
    let model = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            ..Default::default()
        },
        Fingerprint::from_bytes(b"fixture"),
        Fingerprint::from_bytes(b"24h ramp"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let run = simulate(&n, &schedule, &config, &initial, 86_400.0, model).unwrap();
    let factors: u32 = run
        .samples
        .iter()
        .map(|sample| sample.values.numeric_factorizations)
        .sum();
    assert_eq!(run.rejected_steps, 0);
    assert_eq!(run.samples.len(), 288);
    assert!(
        factors > 0 && (factors as f64) < 0.3 * run.samples.len() as f64,
        "{factors} factorizations"
    );
}

#[test]
fn parallel_box_evaluation_keeps_the_assembled_transient_bit_reproducible() {
    use gazflow_core::steady::AssemblyMode;
    let (n, c) = fixture(false);
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut config = config(&eos, &mixture);
    config.hydraulic.max_cell_length_m = Some(25.0);
    let steady = solve(&n, &c, &config.hydraulic, None, stamp(&n, &c)).unwrap();
    let initial = initial_state(&n, &config, &steady).unwrap();
    let mut forcing = c.clone();
    forcing
        .mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-7.0).unwrap());
    let provenance = integrator_stamp(&n, &forcing, Integrator::TrBdf2);
    let run = |config: &TransientConfig<'_>| {
        step_tr_bdf2(
            &n,
            &forcing,
            &forcing,
            config,
            &initial,
            20.0,
            provenance.clone(),
        )
        .unwrap()
    };
    let sequential = run(&config);
    config.hydraulic.assembly = AssemblyMode::Parallel;
    for threads in [1, 3] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let parallel = pool.install(|| run(&config));
        assert_eq!(sequential.report(), parallel.report());
        let seq = sequential.values();
        let par = parallel.values();
        for (a, b) in seq.state.pipes["p"].iter().zip(&par.state.pipes["p"]) {
            assert_eq!(a.pressure_pa_abs.to_bits(), b.pressure_pa_abs.to_bits());
            assert_eq!(a.density_kg_m3.to_bits(), b.density_kg_m3.to_bits());
            assert_eq!(a.mass_flow_kg_s.to_bits(), b.mass_flow_kg_s.to_bits());
        }
        assert_eq!(
            seq.linepack_balance_error_kg.to_bits(),
            par.linepack_balance_error_kg.to_bits()
        );
    }
}

#[test]
fn uniform_inventory_survives_binary_mesh_refinement_at_rest() {
    let (mut n, mut c) = fixture(false);
    for node in &mut n.nodes {
        node.elevation_m = 0.0;
    }
    c.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(0.0).unwrap());
    let mixture = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    // With no slope or flow, all cells have the same mass. Multiplying
    // by a power of two does not round the single-cell reference.
    let inventory = |cells: usize| {
        let mut cfg = config(&eos, &mixture);
        cfg.hydraulic.max_cell_length_m = Some(1000.0 / cells as f64);
        let stationary = solve(&n, &c, &cfg.hydraulic, None, stamp(&n, &c)).unwrap();
        let start = initial_state(&n, &cfg, &stationary).unwrap();
        assert_eq!(start.pipes["p"].len(), cells + 1);
        let step = step_euler(&n, &c, &cfg, &start, 300.0, stamp(&n, &c)).unwrap();
        [start.linepack_kg(&n).unwrap(), step.values().linepack_kg]
    };
    let reference = inventory(1);
    assert_eq!(reference[0], reference[1]);
    assert_eq!(inventory(128), reference);
}
