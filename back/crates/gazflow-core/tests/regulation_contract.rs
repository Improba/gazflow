use gazflow_core::{
    elements::{
        active::ActiveMode,
        regulator::{PressureBranch, RegulatorMode},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{TransientConfig, initial_state, step_euler},
    units::Temperature,
};
use serde_json::{Value, json};

fn two_nodes(edge: Value) -> Network {
    serde_json::from_value(json!({
        "nodes": [{"id":"u","kind":"entry","elevation_m":0},
                  {"id":"d","kind":"exit","elevation_m":0}],
        "edges":[edge]
    }))
    .unwrap()
}

#[test]
fn operating_command_roundtrips_with_its_physical_units() {
    let source = json!({"pressure_pa_abs":{"u":7000000.0},"mass_injection_kg_s":{"d":-5.0},
        "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":2000000.0,
                            "droop_pa_per_kg_s":500.0}}});
    let conditions: SimulationConditions = serde_json::from_value(source.clone()).unwrap();
    let effective = serde_json::to_value(&conditions).unwrap();
    assert_eq!(effective["regulation"], source["regulation"]);
}

#[test]
fn incompatible_command_names_the_equipment() {
    let network = two_nodes(json!({"id":"r","kind":"regulator","from":"u","to":"d"}));
    let conditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"u":7000000.0},"regulation":{"r":{"command":"effective_cv","cv":20.0}}
    }))
    .unwrap();
    let error = network.validate_simulation(&conditions).unwrap_err();
    assert_eq!(error.object, "r");
}

#[test]
fn native_cv_installation_roundtrips() {
    let sizing = json!({"diameter_mm":100.0,
        "forward":{"x_t":0.5,"x_tp":0.4,"piping_factor":0.8}});
    let network = two_nodes(
        json!({"id":"v","kind":"cv_valve","from":"u","to":"d","cv":100.0,
        "sizing":sizing}),
    );
    let restored = serde_json::to_value(&network).unwrap();
    assert_eq!(restored["edges"][0]["sizing"], sizing);
}

const INLET_LOSS_PA: f64 = 50_000.0;
const OUTLET_LOSS_PA: f64 = 30_000.0;
const INLET_PRESSURE_PA: f64 = 4e6;

fn fixed_loss_regulator(up: &str, down: &str) -> Network {
    fixed_loss_regulator_with(up, down, json!({}))
}

/// Same installation with extra edge fields (for example `differential_bounds_pa`).
fn fixed_loss_regulator_with(up: &str, down: &str, extra: Value) -> Network {
    let mut nodes = [(up, "entry"), (down, "exit")];
    nodes.sort_unstable_by_key(|&(id, _)| id);
    let nodes = nodes.map(|(id, kind)| json!({"id":id,"kind":kind,"elevation_m":0}));
    let mut edge = json!({"id":"r","kind":"regulator","from":up,"to":down,
                  "limits":{"internal_bypass_required":true,
                            "inlet_loss":{"pressure_loss_pa":INLET_LOSS_PA},
                            "outlet_loss":{"pressure_loss_pa":OUTLET_LOSS_PA}}});
    edge.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    serde_json::from_value(json!({"nodes": nodes, "edges":[edge]})).unwrap()
}

fn fixed_loss_conditions(up: &str, down: &str, flow: f64, setpoint: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{(up):INLET_PRESSURE_PA},"mass_injection_kg_s":{(down):-flow},
        "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":setpoint}}
    }))
    .unwrap()
}

fn stamp(network: &Network, conditions: &SimulationConditions) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::ImplicitEuler,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

#[test]
fn fixed_terminal_losses_apply_independently_of_node_names() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    // Only the node names are exchanged: this is a renaming check, not a reverse-flow case
    // (see `bypass_with_reverse_flow_does_not_apply_the_terminal_losses`).
    for (up, down) in [("a", "b"), ("b", "a")] {
        let network = fixed_loss_regulator(up, down);
        for flow in [1e-6, 2.0, 5.0] {
            for (setpoint, branch) in [
                (3.8e6, PressureBranch::Regulating),
                (4.1e6, PressureBranch::WideOpen),
            ] {
                let conditions = fixed_loss_conditions(up, down, flow, setpoint);
                let solution = solve(
                    &network,
                    &conditions,
                    &config,
                    None,
                    stamp(&network, &conditions),
                )
                .unwrap();
                let data = solution.values();
                let outlet = data.pressure_pa_abs[down];
                let terminal_loss = INLET_LOSS_PA + OUTLET_LOSS_PA;
                let target = setpoint.min(INLET_PRESSURE_PA - terminal_loss);
                assert!(
                    (outlet - target).abs() <= 1.0,
                    "flow {flow}, outlet {outlet}"
                );
                assert!((data.mass_flow_kg_s["r"] - flow).abs() <= 1e-8);
                assert_eq!(
                    data.element_modes["r"],
                    ActiveMode::Regulator(RegulatorMode::Pressure(branch))
                );
                let regulation_drop = (INLET_PRESSURE_PA - terminal_loss - setpoint).max(0.0);
                assert!(
                    (INLET_PRESSURE_PA - outlet - regulation_drop - terminal_loss).abs() <= 1.0
                );
            }
        }
    }
}

#[test]
fn bypass_with_reverse_flow_does_not_apply_the_terminal_losses() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    // Same installation (regulator from "a" to "b" with 50 kPa and 30 kPa of terminal losses),
    // but the flow goes from "b" to "a" through the internal bypass.
    let network = fixed_loss_regulator_with("a", "b", json!({"mass_flow_bounds_kg_s":{"min":-5.0}}));
    let mut nodes = serde_json::to_value(&network).unwrap();
    nodes["nodes"] = json!([{"id":"a","kind":"exit","elevation_m":0},
                            {"id":"b","kind":"entry","elevation_m":0}]);
    let network: Network = serde_json::from_value(nodes).unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"b":INLET_PRESSURE_PA},"mass_injection_kg_s":{"a":-2.0},
        "regulation":{"r":{"command":"forced_bypass"}}
    }))
    .unwrap();
    let solution = solve(&network, &conditions, &config, None, stamp(&network, &conditions)).unwrap();
    let data = solution.values();
    assert!((data.mass_flow_kg_s["r"] + 2.0).abs() <= 1e-8);
    assert!((data.pressure_pa_abs["a"] - INLET_PRESSURE_PA).abs() <= 1.0);
    assert_eq!(
        data.element_modes["r"],
        ActiveMode::Regulator(RegulatorMode::BypassReverse)
    );
}

#[test]
fn fixed_terminal_losses_vanish_at_zero_flow_and_apply_in_transient_service() {
    let network = fixed_loss_regulator("a", "b");
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &eos,
        &mixture,
        Temperature::from_kelvin(300.0).unwrap(),
    ));
    let rest = fixed_loss_conditions("a", "b", 0.0, INLET_PRESSURE_PA);
    let solution = solve(
        &network,
        &rest,
        &config.hydraulic,
        None,
        stamp(&network, &rest),
    )
    .unwrap();
    let data = solution.values();
    assert_eq!(data.pressure_pa_abs["b"], INLET_PRESSURE_PA);
    assert_eq!(data.mass_flow_kg_s["r"], 0.0);

    let still = initial_state(&network, &config, &solution).unwrap();
    let step = step_euler(
        &network,
        &rest,
        &config,
        &still,
        1.0,
        stamp(&network, &rest),
    )
    .unwrap();
    assert_eq!(
        step.values().hydraulics.pressure_pa_abs["b"],
        INLET_PRESSURE_PA
    );
    assert_eq!(step.values().hydraulics.mass_flow_kg_s["r"], 0.0);

    let settled = fixed_loss_conditions("a", "b", 1.0, INLET_PRESSURE_PA);
    let solution = solve(
        &network,
        &settled,
        &config.hydraulic,
        None,
        stamp(&network, &settled),
    )
    .unwrap();
    let initial = initial_state(&network, &config, &solution).unwrap();
    let operating = fixed_loss_conditions("a", "b", 2.0, INLET_PRESSURE_PA);
    let step = step_euler(
        &network,
        &operating,
        &config,
        &initial,
        1.0,
        stamp(&network, &operating),
    )
    .unwrap();
    let data = &step.values().hydraulics;
    let drop = INLET_PRESSURE_PA - data.pressure_pa_abs["b"];
    assert!((drop - (INLET_LOSS_PA + OUTLET_LOSS_PA)).abs() <= 1.0);
    assert!((data.mass_flow_kg_s["r"] - 2.0).abs() <= 1e-8);
}

#[cfg(feature = "nlp-ipopt")]
#[test]
fn nlp_enforces_the_fixed_terminal_losses_before_replay() {
    use gazflow_core::{
        network::Bounds,
        nova::{
            nlp::{NlpOptions, SearchResult, optimize},
            verify::{NominatedBoundary, Nomination, verify},
        },
        units::{MassFlow, Pressure},
    };

    let network = fixed_loss_regulator("a", "b");
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    let conditions = fixed_loss_conditions("a", "b", 2.0, INLET_PRESSURE_PA);
    let options = NlpOptions {
        starts: 1,
        ..Default::default()
    };
    let nominated = |flow, pressure| {
        let q = Some(MassFlow::from_kg_per_second(flow).unwrap());
        let p = Some(Pressure::from_pascals(pressure).unwrap());
        NominatedBoundary {
            injection_kg_s: Bounds { min: q, max: q },
            pressure_pa_abs: Bounds { min: p, max: p },
        }
    };
    let wide_open = INLET_PRESSURE_PA - INLET_LOSS_PA - OUTLET_LOSS_PA;
    let mut nomination = Nomination {
        anchor_id: "a".into(),
        boundaries: [
            ("a".into(), nominated(2.0, INLET_PRESSURE_PA)),
            ("b".into(), nominated(-2.0, wide_open)),
        ]
        .into(),
    };
    let optimize_at = |nomination: &Nomination| {
        optimize(
            &network,
            nomination,
            &conditions,
            &config,
            stamp(&network, &conditions),
            &options,
        )
        .unwrap()
    };
    let result = optimize_at(&nomination);
    let SearchResult::Candidate(candidate) = result else {
        panic!("fixed-loss wide-open point not found: {result:?}");
    };
    let replay = verify(
        &network,
        &nomination,
        &candidate.conditions,
        &candidate.state,
        &config,
        stamp(&network, &candidate.conditions),
        options.tolerance,
    )
    .unwrap();
    let outlet = replay.replay().values().pressure_pa_abs["b"];
    assert!((outlet - wide_open).abs() <= 1.0);

    nomination
        .boundaries
        .insert("b".into(), nominated(-2.0, wide_open + 10_000.0));
    assert!(matches!(
        optimize_at(&nomination),
        SearchResult::NotFound(_)
    ));
}

/// With `p₁ − Δ < p₂ < p₁` the available difference does not cover the fixed losses Δ:
/// the regulator is closed and publishes `AutomaticClosed`, not `ClosingBoundary`.
#[test]
fn dead_zone_publishes_automatic_closed() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    let network = fixed_loss_regulator("a", "b");
    // Total terminal loss: 80 kPa.
    for drop in [1.0, 40_000.0, 79_000.0] {
        let conditions: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":INLET_PRESSURE_PA,"b":INLET_PRESSURE_PA - drop},
            "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":4.1e6}}
        }))
        .unwrap();
        let solution =
            solve(&network, &conditions, &config, None, stamp(&network, &conditions)).unwrap();
        let data = solution.values();
        assert!(data.mass_flow_kg_s["r"].abs() <= 1e-6, "drop {drop}");
        assert_eq!(
            data.element_modes["r"],
            ActiveMode::Regulator(RegulatorMode::AutomaticClosed),
            "drop {drop}"
        );
    }
}

/// Regulator with fixed terminal losses feeding a 10 km pipe, at rest, then a 0 → 2 kg/s step at
/// the pipe end (formerly the limit of limitations.md, « Newton merit function stalled »).
/// Every 60 s step converges. The regulator stays closed while the linepack supplies the demand,
/// opens when the outlet reaches `min(setpoint, p₁ − Δp_in − Δp_out)`, then holds it to 1 Pa
/// while the flow tends to 2 kg/s.
#[test]
fn zero_to_two_kg_s_step_through_fixed_loss_regulator_holds_the_setpoint() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [{"id":"a","kind":"entry","elevation_m":0},
                  {"id":"b","kind":"interior","elevation_m":0},
                  {"id":"c","kind":"exit","elevation_m":0}],
        "edges": [{"id":"r","kind":"regulator","from":"a","to":"b",
                   "limits":{"internal_bypass_required":true,
                             "inlet_loss":{"pressure_loss_pa":INLET_LOSS_PA},
                             "outlet_loss":{"pressure_loss_pa":OUTLET_LOSS_PA}}},
                  {"kind":"pipe","id":"p","from":"b","to":"c","length_m":10000.0,
                   "diameter_m":0.2,"roughness_m":1e-5}]
    }))
    .unwrap();
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &eos,
        &mixture,
        Temperature::from_kelvin(300.0).unwrap(),
    ));
    let terminal_loss = INLET_LOSS_PA + OUTLET_LOSS_PA;
    for (setpoint, branch) in [
        (3.8e6, PressureBranch::Regulating),
        (INLET_PRESSURE_PA, PressureBranch::WideOpen),
    ] {
        let target = setpoint.min(INLET_PRESSURE_PA - terminal_loss);
        let rest = fixed_loss_conditions("a", "c", 0.0, setpoint);
        let solution =
            solve(&network, &rest, &config.hydraulic, None, stamp(&network, &rest)).unwrap();
        assert_eq!(solution.values().mass_flow_kg_s["r"], 0.0);
        let mut state = initial_state(&network, &config, &solution).unwrap();
        let operating = fixed_loss_conditions("a", "c", 2.0, setpoint);
        let mut opened = false;
        let mut flow = 0.0;
        for step in 0..12 {
            let solution = step_euler(
                &network,
                &operating,
                &config,
                &state,
                60.0,
                stamp(&network, &operating),
            )
            .unwrap_or_else(|error| panic!("setpoint {setpoint}, step {step}: {error:?}"));
            let data = solution.values();
            let outlet = data.hydraulics.pressure_pa_abs["b"];
            flow = data.hydraulics.mass_flow_kg_s["r"];
            let mode = data.hydraulics.element_modes["r"];
            if flow > 1e-6 {
                opened = true;
                assert!(
                    (outlet - target).abs() <= 1.0,
                    "setpoint {setpoint}, step {step}, outlet {outlet}"
                );
                assert_eq!(
                    mode,
                    ActiveMode::Regulator(RegulatorMode::Pressure(branch)),
                    "step {step}"
                );
            } else {
                assert!(!opened, "setpoint {setpoint}: closed again at step {step}");
                assert!(outlet > target, "setpoint {setpoint}, step {step}, outlet {outlet}");
                assert_eq!(
                    mode,
                    ActiveMode::Regulator(RegulatorMode::AutomaticClosed),
                    "step {step}"
                );
            }
            state = data.state.clone();
        }
        assert!(opened, "setpoint {setpoint}: the regulator never opened");
        assert!((flow - 2.0).abs() <= 1e-3, "setpoint {setpoint}, final flow {flow}");
    }
}

/// Zone without storage at the outlet of a regulator in service: the node `b` alone, or `b`
/// and `c` joined by a short pipe (zero geometric volume). The demand is drawn at the sink.
fn zone_without_storage(losses: bool, group: bool) -> (Network, &'static str) {
    let mut limits = json!({"internal_bypass_required":true});
    if losses {
        limits["inlet_loss"] = json!({"pressure_loss_pa":INLET_LOSS_PA});
        limits["outlet_loss"] = json!({"pressure_loss_pa":OUTLET_LOSS_PA});
    }
    // A parallel pipe with a varying demand makes every step need Newton directions.
    let mut nodes = vec![json!({"id":"a","kind":"entry","elevation_m":0}),
                         json!({"id":"d","kind":"exit","elevation_m":0})];
    let mut edges = vec![json!({"id":"r","kind":"regulator","from":"a","to":"b","limits":limits}),
                         json!({"id":"p","kind":"pipe","from":"a","to":"d","length_m":10000.0,
                                "diameter_m":0.2,"roughness_m":1e-5})];
    let sink = if group {
        nodes.push(json!({"id":"b","kind":"interior","elevation_m":0}));
        nodes.push(json!({"id":"c","kind":"exit","elevation_m":0}));
        edges.push(json!({"id":"s","kind":"short_pipe","from":"b","to":"c"}));
        "c"
    } else {
        nodes.push(json!({"id":"b","kind":"exit","elevation_m":0}));
        "b"
    };
    let network = serde_json::from_value(json!({"nodes": nodes, "edges": edges})).unwrap();
    (network, sink)
}

fn zone_conditions(
    sink: &str,
    inlet_pa: f64,
    flow: f64,
    setpoint: Option<f64>,
    parallel_flow: f64,
) -> SimulationConditions {
    let mut command = json!({"command":"in_service"});
    if let Some(setpoint) = setpoint {
        command["pressure_setpoint_pa_abs"] = json!(setpoint);
    }
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":inlet_pa},
        "mass_injection_kg_s":{(sink):-flow,"d":-parallel_flow},
        "regulation":{"r":command}
    }))
    .unwrap()
}

/// A closed regulator, with a positive pressure margin, as the only supply of a zone without
/// storage (formerly a singular generalized Jacobian of the implicit step, limitations.md). In
/// the zero-volume limit of the zone mass balance, the closed and demand-free zone keeps the
/// pressure it had at the start of the step; it follows the upstream pressure when the
/// regulator reaches its opening boundary, keeps that pressure when the upstream pressure falls
/// again, and the regulator reopens when a downstream demand appears. The regulator flow
/// equals the zone demand at the continuity tolerance at every step (no stored mass).
#[test]
fn closed_regulator_feeding_a_zone_without_storage_holds_its_pressure_then_reopens() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = TransientConfig::new(SteadyConfig::new(
        &eos,
        &mixture,
        Temperature::from_kelvin(300.0).unwrap(),
    ));
    let setpoint = 3.8e6;
    for (losses, group) in [(true, false), (false, false), (true, true)] {
        let (network, sink) = zone_without_storage(losses, group);
        let loss = if losses {
            INLET_LOSS_PA + OUTLET_LOSS_PA
        } else {
            0.0
        };
        let case = format!("losses {losses}, group {group}");
        let rest = zone_conditions(sink, INLET_PRESSURE_PA, 0.0, Some(setpoint), 1.0);
        let solution =
            solve(&network, &rest, &config.hydraulic, None, stamp(&network, &rest)).unwrap();
        let mut state = initial_state(&network, &config, &solution).unwrap();
        let held = state.pressure_pa_abs["b"];
        assert!(held > setpoint, "{case}: {held}");
        let mut advance = |conditions: &SimulationConditions, demand: f64| {
            let stamp = stamp(&network, conditions);
            let tolerance = stamp.solver_options().continuity_tolerance;
            let step = step_euler(&network, conditions, &config, &state, 60.0, stamp)
                .unwrap_or_else(|error| panic!("{case}: {error:?}"));
            assert!(step.report().relative_mass_imbalance <= tolerance, "{case}");
            let data = step.values().hydraulics.clone();
            let flow = data.mass_flow_kg_s["r"];
            assert!((flow - demand).abs() <= tolerance * demand.max(1.0), "{case}: {flow}");
            assert!((data.pressure_pa_abs["b"] - data.pressure_pa_abs[sink]).abs() <= 1.0);
            state = step.values().state.clone();
            data
        };
        let closed = ActiveMode::Regulator(RegulatorMode::AutomaticClosed);
        // Closed and demand-free: the zone keeps its pressure.
        let still = zone_conditions(sink, INLET_PRESSURE_PA, 0.0, Some(setpoint), 2.0);
        let data = advance(&still, 0.0);
        assert!((data.pressure_pa_abs["b"] - held).abs() <= 1.0, "{case}");
        assert_eq!(data.element_modes["r"], closed, "{case}");
        // Without a setpoint the regulator is a wide-open anti-return valve: a higher upstream
        // pressure brings the zone to the opening boundary, at zero flow.
        let raised = held + loss + 50_000.0;
        let data = advance(&zone_conditions(sink, raised, 0.0, None, 3.0), 0.0);
        assert!((data.pressure_pa_abs["b"] - (raised - loss)).abs() <= 1.0, "{case}");
        // The upstream pressure falls back: the anti-return law traps the zone pressure.
        let data = advance(&zone_conditions(sink, INLET_PRESSURE_PA, 0.0, None, 4.0), 0.0);
        assert!((data.pressure_pa_abs["b"] - (raised - loss)).abs() <= 1.0, "{case}");
        assert_eq!(data.element_modes["r"], closed, "{case}");
        // A downstream demand reopens the regulator on its pressure setpoint.
        let reopening = zone_conditions(sink, INLET_PRESSURE_PA, 2.0, Some(setpoint), 5.0);
        let data = advance(&reopening, 2.0);
        assert!((data.pressure_pa_abs["b"] - setpoint).abs() <= 1.0, "{case}");
        assert_eq!(
            data.element_modes["r"],
            ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::Regulating)),
            "{case}"
        );
    }
}

/// The stationary solve is not concerned by the limit above (limitations.md): on the same
/// layouts, with the flow demanded at the node without storage, it converges to the open
/// regulator holding its setpoint and delivering the demand, and at rest it converges too.
#[test]
fn steady_closed_regulator_feeding_a_node_without_storage_converges() {
    let plain: Network = {
        let base = two_nodes(json!({"id":"r","kind":"regulator","from":"a","to":"b",
            "limits":{"internal_bypass_required":true}}));
        let mut value = serde_json::to_value(&base).unwrap();
        value["nodes"] = json!([{"id":"a","kind":"entry","elevation_m":0},
                                {"id":"b","kind":"exit","elevation_m":0}]);
        serde_json::from_value(value).unwrap()
    };
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    for network in [fixed_loss_regulator("a", "b"), plain] {
        for flow in [0.0, 2.0] {
            let conditions = fixed_loss_conditions("a", "b", flow, 3.8e6);
            let solution =
                solve(&network, &conditions, &config, None, stamp(&network, &conditions))
                    .unwrap_or_else(|error| panic!("demand {flow} kg/s: {error:?}"));
            let state = solution.values();
            assert!(
                (state.mass_flow_kg_s["r"] - flow).abs() <= 1e-9,
                "demand {flow} kg/s, regulator flow {}",
                state.mass_flow_kg_s["r"]
            );
            if flow > 0.0 {
                assert!(
                    (state.pressure_pa_abs["b"] - 3.8e6).abs() <= 1.0,
                    "outlet pressure {}",
                    state.pressure_pa_abs["b"]
                );
            }
        }
    }
}

/// Regulator wide open between an imposed inlet pressure and a drag resistor ending at an
/// imposed pressure: `p₁ − p₃ = Δp_in + Δp_out + δ`. For δ > 0 the regulator opens and the
/// resistor takes δ; for δ ≤ 0 the available difference does not cover the fixed losses and the
/// regulator closes (zero flow). Formerly no convergence within about 100 Pa of the total loss.
#[test]
fn imposed_difference_near_the_total_fixed_loss_converges_to_the_expected_mode() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    let network: Network = serde_json::from_value(json!({
        "nodes": [{"id":"a","kind":"entry","elevation_m":0},
                  {"id":"m","kind":"interior","elevation_m":0},
                  {"id":"z","kind":"exit","elevation_m":0}],
        "edges": [{"id":"r","kind":"regulator","from":"a","to":"m",
                   "limits":{"internal_bypass_required":true,
                             "inlet_loss":{"pressure_loss_pa":INLET_LOSS_PA},
                             "outlet_loss":{"pressure_loss_pa":OUTLET_LOSS_PA}}},
                  {"id":"k","kind":"resistor","from":"m","to":"z",
                   "resistance":{"model":"drag","zeta":1.0,"diameter_m":0.1}}]
    }))
    .unwrap();
    let terminal_loss = INLET_LOSS_PA + OUTLET_LOSS_PA;
    for excess in [50.0, 10.0, 0.0, -10.0, -50.0] {
        let outlet = INLET_PRESSURE_PA - terminal_loss - excess;
        let conditions: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":INLET_PRESSURE_PA,"z":outlet},
            "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":4.1e6}}
        }))
        .unwrap();
        let solution = solve(&network, &conditions, &config, None, stamp(&network, &conditions))
            .unwrap_or_else(|error| panic!("excess {excess}: {error:?}"));
        let data = solution.values();
        let flow = data.mass_flow_kg_s["r"];
        let middle = data.pressure_pa_abs["m"];
        let mode = data.element_modes["r"];
        if excess > 0.0 {
            assert!(flow > 1e-3, "excess {excess}, flow {flow}");
            assert!(
                (INLET_PRESSURE_PA - middle - terminal_loss).abs() <= 1.0,
                "excess {excess}, middle {middle}"
            );
            assert_eq!(
                mode,
                ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::WideOpen)),
                "excess {excess}"
            );
        } else {
            assert!(flow.abs() <= 1e-6, "excess {excess}, flow {flow}");
            assert!((middle - outlet).abs() <= 1.0, "excess {excess}, middle {middle}");
            if excess < 0.0 {
                assert_eq!(
                    mode,
                    ActiveMode::Regulator(RegulatorMode::AutomaticClosed),
                    "excess {excess}"
                );
            } else {
                // At δ = 0 the state is the closing boundary itself, read within the tolerance.
                assert!(
                    [
                        ActiveMode::Regulator(RegulatorMode::ClosingBoundary(
                            PressureBranch::WideOpen
                        )),
                        ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::WideOpen)),
                    ]
                    .contains(&mode),
                    "excess {excess}, mode {mode:?}"
                );
            }
        }
    }
}

/// Bound published in docs/science/model/03-elements.md: the service law adds no
/// regularization error to the fixed terminal losses. At any positive flow, down to
/// 10⁻⁶ kg/s, the outlet of a wide-open regulator is `p₁ − Δp_in − Δp_out` to 10⁻³ Pa.
#[test]
fn fixed_terminal_losses_carry_no_regularization_error_at_small_flow() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    let network = fixed_loss_regulator("a", "b");
    let wide_open = INLET_PRESSURE_PA - INLET_LOSS_PA - OUTLET_LOSS_PA;
    for flow in [1e-6, 1e-4, 2.0] {
        let conditions = fixed_loss_conditions("a", "b", flow, 4.1e6);
        let solution =
            solve(&network, &conditions, &config, None, stamp(&network, &conditions)).unwrap();
        let outlet = solution.values().pressure_pa_abs["b"];
        assert!(
            (outlet - wide_open).abs() <= 1e-3,
            "flow {flow}, error {} Pa",
            outlet - wide_open
        );
    }
}

/// The pressure-reduction bounds apply to the valve between its internal pressures, not to
/// `p₁ − p₂`. Here p₁ = 4 MPa, p₂ = 3.9 MPa, Δp_in = 50 kPa, Δp_out = 30 kPa: the total drop is
/// 100 kPa and the internal drop (p₁ − Δp_in) − (p₂ + Δp_out) is 20 kPa.
#[test]
fn pressure_reduction_bounds_apply_to_the_internal_differential() {
    let eos = IdealGas::new(2200.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    let conditions = fixed_loss_conditions("a", "b", 2.0, 3.9e6);
    let internal = 20_000.0;
    let mode_with = |bounds: Value| {
        let network = fixed_loss_regulator_with("a", "b", json!({"differential_bounds_pa": bounds}));
        let solution =
            solve(&network, &conditions, &config, None, stamp(&network, &conditions)).unwrap();
        let data = solution.values();
        let drop = INLET_PRESSURE_PA - INLET_LOSS_PA - data.pressure_pa_abs["b"] - OUTLET_LOSS_PA;
        assert!((drop - internal).abs() <= 1.0, "internal drop {drop}");
        data.element_modes["r"]
    };
    let inside = ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::Regulating));
    let outside = ActiveMode::Regulator(RegulatorMode::OutsideTechnicalLimits);
    // Maximum between the internal (20 kPa) and the total (100 kPa) drop: respected.
    assert_eq!(mode_with(json!({"max": 60_000.0})), inside);
    // Minimum between the two: violated by the internal drop although the total drop passes.
    assert_eq!(mode_with(json!({"min": 90_000.0})), outside);
    // 1 Pa on either side of the internal drop.
    assert_eq!(mode_with(json!({"max": internal + 1.0})), inside);
    assert_eq!(mode_with(json!({"max": internal - 1.0})), outside);
    assert_eq!(mode_with(json!({"min": internal - 1.0})), inside);
    assert_eq!(mode_with(json!({"min": internal + 1.0})), outside);
}

