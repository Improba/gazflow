#![cfg(feature = "nlp-ipopt")]
use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Bounds, Network, SimulationConditions},
    nova::{
        capacity::Verdict,
        nlp::NlpOptions,
        search::{SearchReport, StudyOptions, search},
        verify::{NominatedBoundary, Nomination},
    },
    options::{EosModel, ModelOptions},
    result::EosEvaluation,
    steady::SteadyConfig,
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;
use std::collections::BTreeMap;

fn fixed_rate(rate: f64) -> NominatedBoundary {
    let flow = Some(MassFlow::from_kg_per_second(rate).unwrap());
    NominatedBoundary {
        injection_kg_s: Bounds {
            min: flow,
            max: flow,
        },
        pressure_pa_abs: Default::default(),
    }
}

fn split_study(primary: f64, detaching: [f64; 3]) -> SearchReport {
    let mut network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"s1","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":5e6,"max":5e6}},
                 {"id":"d1","kind":"exit","elevation_m":0},
                 {"id":"s2","kind":"entry","elevation_m":0},
                 {"id":"s3","kind":"entry","elevation_m":0},
                 {"id":"d2","kind":"exit","elevation_m":0}],
        "edges":[{"id":"p1","kind":"short_pipe","from":"s1","to":"d1"},
                 {"id":"p2","kind":"short_pipe","from":"s2","to":"d2"},
                 {"id":"p3","kind":"short_pipe","from":"s3","to":"d2"},
                 {"id":"station","kind":"compressor_station","from":"s1","to":"d2"}]
    }))
    .unwrap();
    if detaching == [0.; 3] {
        let pipe = network.elements.iter_mut().find(|e| e.link().id == "p2").unwrap();
        pipe.link_mut().mass_flow_bounds_kg_s.min = Some(MassFlow::from_kg_per_second(1.).unwrap());
    }
    let [small, large, sink] = detaching;
    let nomination = Nomination {
        anchor_id: "s1".into(),
        boundaries: [("s1", primary), ("d1", -5.), ("s2", small), ("s3", large), ("d2", sink)]
            .into_iter()
            .map(|(id, q)| (id.into(), fixed_rate(q)))
            .collect(),
    };
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"s1":5e6},
        "mass_injection_kg_s":{"d1":-5.,"s2":small,"s3":large,"d2":sink},
        "stations":{"station":{"command":"stopped"}}
    }))
    .unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(288.).unwrap());
    let model = ModelOptions {
        eos: EosModel::IdealGas,
        ..Default::default()
    };
    let stamp = gazflow_core::result::ModelStamp::new(
        model,
        Default::default(),
        gazflow_core::result::Fingerprint::from_bytes(b"isolated test network"),
        gazflow_core::result::Fingerprint::from_bytes(b"isolated test conditions"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let Err(gazflow_core::result::SolveError::IllPosed { reason, .. }) =
        gazflow_core::steady::solve(&network, &defaults, &config, None, stamp)
    else {
        panic!("direct simulation must still require references for both components");
    };
    assert!(reason.contains("active component requires an explicit fixed pressure"), "{reason}");
    let options = StudyOptions {
        hydraulic: &config,
        model,
        solver: Default::default(),
        optimizer: NlpOptions {
            starts: 1,
            ..Default::default()
        },
        alternatives: &BTreeMap::new(),
        configuration_budget: 1,
    };
    search(&network, &nomination, &defaults, &options).unwrap()
}

#[test]
fn each_balanced_live_component_has_its_own_verified_reference() {
    let report = split_study(5., [1., 2., -3.]);
    let Verdict::Feasible(point) = report.outcome else {
        panic!("the two balanced operating zones must replay: {report:?}");
    };
    assert_eq!(
        report.replay_references.keys().map(String::as_str).collect::<Vec<_>>(),
        ["s1", "s3"]
    );
    assert_eq!(point.replay_references(), &report.replay_references);
    assert!(report.out_of_service.is_empty());
    assert!(point.boundaries()["s3"].pressure_anchor);
    assert!((point.boundaries()["s3"].delivered_injection_kg_s - 2.).abs() <= 1e-6);
    assert_eq!(report.phase_two_objective_si, Some(0.0));
    for (node, pressure) in &report.replay_references {
        assert_eq!(point.replay().values().pressure_pa_abs[node], *pressure);
        assert!(!point.controls().mass_injection_kg_s.contains_key(node));
    }
    assert_eq!(point.replay().values().mass_flow_kg_s["station"], 0.0);
}

#[test]
fn a_component_mass_deficit_is_reported_before_ipopt() {
    let report = split_study(8., [1., 2., -6.]);
    let Verdict::NotFound(failure) = report.outcome else {
        panic!("a stopped station cannot supply the detached demand: {report:?}");
    };
    let attempt = &report.attempts[0];
    let reason = attempt.reason.as_deref().unwrap();
    assert!(reason.contains("component mass balance at [d2, s2, s3]"), "{reason}");
    assert!(reason.contains("maximum net injection -3"), "{reason}");
    assert!(attempt.scaled_violation_sum.is_none());
    assert!(failure.best_phase_one.is_none());
}

#[test]
fn the_zero_flow_component_is_reported_without_replaying_its_pressures() {
    let report = split_study(5., [0., 0., 0.]);
    let Verdict::Feasible(point) = report.outcome else {
        panic!("the remaining component must replay: {report:?}");
    };
    assert_eq!(report.replay_references.keys().collect::<Vec<_>>(), ["s1"]);
    assert_eq!(report.out_of_service, [["d2", "s2", "s3"]]);
    assert_eq!(report.attempts[0].out_of_service, report.out_of_service);
    assert_eq!(point.out_of_service(), report.out_of_service);
    for node in &report.out_of_service[0] {
        assert!(!point.boundaries().contains_key(node));
        assert!(!point.replay().values().pressure_pa_abs.contains_key(node));
    }
}

#[test]
fn either_designated_terminal_replays_the_same_imposed_physical_point() {
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":5e6,"max":5e6}},
                 {"id":"d","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}}],
        "edges":[{"id":"p","kind":"pipe","from":"s","to":"d","length_m":1e4,"diameter_m":0.5,"roughness_m":1e-5}]
    })).unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(288.).unwrap());
    let alternatives = BTreeMap::new();
    let options = StudyOptions {
        hydraulic: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver: Default::default(),
        optimizer: NlpOptions {
            starts: 1,
            ..Default::default()
        },
        alternatives: &alternatives,
        configuration_budget: 1,
    };
    let mut previous: Option<f64> = None;
    for (anchor, initial_pressure, other, flow) in [("s", 5e6, "d", -2.), ("d", 4.8e6, "s", 2.)] {
        let nomination = Nomination {
            anchor_id: anchor.into(),
            boundaries: [("s".into(), fixed_rate(2.)), ("d".into(), fixed_rate(-2.))].into(),
        };
        let mut defaults = SimulationConditions::default();
        defaults.pressure_pa_abs.insert(
            anchor.into(),
            Pressure::from_pascals(initial_pressure).unwrap(),
        );
        defaults
            .mass_injection_kg_s
            .insert(other.into(), MassFlow::from_kg_per_second(flow).unwrap());
        // A fixed 4.8 MPa outlet leaves the inlet below its 5 MPa minimum.
        // Adjusting that command would conceal the invalid fixed point.
        let fixed = gazflow_core::nova::search::search_fixed_controls(
            &network, &nomination, &defaults, &options,
        ).unwrap();
        assert_eq!(fixed.attempts[0].verified, anchor == "s");
        assert!(fixed.phase_two_solver_status.is_none());
        assert!(fixed.phase_two_objective_si.is_none());
        if anchor == "s" {
            let Verdict::Feasible(point) = fixed.outcome else { panic!("expected fixed point") };
            assert_eq!(point.controls().pressure_pa_abs, defaults.pressure_pa_abs);
        } else {
            let Verdict::NotFound(failure) = fixed.outcome else { panic!("expected pressure rejection") };
            assert!(failure.violations.iter().any(|m| m.object == "s" && m.quantity == "node_pressure"));
        }
        let report = search(&network, &nomination, &defaults, &options).unwrap();
        let Verdict::Feasible(point) = report.outcome else {
            panic!("expected replayed point: {report:?}")
        };
        assert_eq!(report.examined, 1);
        assert_eq!(report.attempts.len(), 1);
        assert!(report.attempts[0].verified && report.attempts[0].reason.is_none());
        assert!(point.boundaries()[anchor].pressure_anchor);
        assert_eq!(
            point.replay().stamp().eos_evaluation(),
            EosEvaluation::Direct
        );
        let delivered = &point.boundaries()["d"];
        assert!((delivered.delivered_injection_kg_s + 2.).abs() < 1e-6);
        if let Some(p) = previous {
            assert!((delivered.pressure_pa_abs - p).abs() < 0.1);
        }
        previous = Some(delivered.pressure_pa_abs);
    }
}

#[test]
fn adjustable_synthetic_cases_replay_the_same_points_in_one_or_four_workers() {
    use gazflow_core::nova::contingency::{self, ControlMode, Outage, Outcome};
    let pipe = |id, length| {
        json!({"id":id,"kind":"pipe","from":"s","to":"d",
        "length_m":length,"diameter_m":0.5,"roughness_m":1e-5})
    };
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":5e6,"max":5e6}},
                 {"id":"d","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}}],
        "edges":[pipe("left",10000),pipe("right",12000)]
    })).unwrap();
    let nomination = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), fixed_rate(2.)), ("d".into(), fixed_rate(-2.))].into(),
    };
    let initial: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":-2.}
    }))
    .unwrap();
    let failures = ["left", "right"].map(|id| Outage::Pipe { id: id.into() });
    let evaluate = |workers| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(workers)
            .build()
            .unwrap()
            .install(|| {
                contingency::run(
                    &network,
                    &nomination,
                    &initial,
                    &failures,
                    ControlMode::AdjustableControls,
                    1e-8,
                    |_, case| {
                        let gas = IdealGas::new(2200.).unwrap();
                        let mix = Composition::pure(Component::Methane);
                        let hydraulic =
                            SteadyConfig::new(&gas, &mix, Temperature::from_kelvin(288.).unwrap());
                        let alternatives = BTreeMap::new();
                        let options = StudyOptions {
                            hydraulic: &hydraulic,
                            model: ModelOptions {
                                eos: EosModel::IdealGas,
                                ..Default::default()
                            },
                            solver: Default::default(),
                            optimizer: NlpOptions {
                                starts: 1,
                                ..Default::default()
                            },
                            alternatives: &alternatives,
                            configuration_budget: 1,
                        };
                        let solved =
                            search(&case.network, &case.nomination, &case.conditions, &options)
                                .unwrap();
                        assert!(solved.phase_two_solver_status.is_some());
                        solved.outcome
                    },
                )
            })
    };
    let sequential = evaluate(1);
    assert!(
        sequential
            .iter()
            .all(|case| matches!(case.outcome, Outcome::Evaluated(Verdict::Feasible(_))))
    );
    assert_eq!(
        serde_json::to_value(sequential).unwrap(),
        serde_json::to_value(evaluate(4)).unwrap()
    );
}

#[test]
fn only_an_admissible_non_default_decision_gives_a_verified_point() {
    use gazflow_core::nova::enumerate::{Alternative, Switch};
    // The sink is behind a valve. The first alternative of the group (the default) closes it.
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":5e6,"max":5e6}},
                 {"id":"m","kind":"interior","elevation_m":0},
                 {"id":"d","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}}],
        "edges":[{"id":"p","kind":"pipe","from":"s","to":"m","length_m":1e4,"diameter_m":0.5,"roughness_m":1e-5},
                 {"id":"v","kind":"valve","from":"m","to":"d"}]
    })).unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(288.).unwrap());
    let alternatives: BTreeMap<String, Vec<Alternative>> = [(
        "dG_1".to_owned(),
        [("closed", false), ("open", true)]
            .map(|(id, open)| Alternative {
                id: id.into(),
                switches: [("v".into(), Switch::Valve { open })].into(),
            })
            .to_vec(),
    )]
    .into();
    let options = StudyOptions {
        hydraulic: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver: Default::default(),
        optimizer: NlpOptions {
            starts: 1,
            ..Default::default()
        },
        alternatives: &alternatives,
        configuration_budget: 1,
    };
    let nomination = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), fixed_rate(2.)), ("d".into(), fixed_rate(-2.))].into(),
    };
    let mut defaults = SimulationConditions::default();
    defaults
        .pressure_pa_abs
        .insert("s".into(), Pressure::from_pascals(5e6).unwrap());
    defaults
        .mass_injection_kg_s
        .insert("d".into(), MassFlow::from_kg_per_second(-2.).unwrap());
    let report = search(&network, &nomination, &defaults, &options).unwrap();
    assert!(matches!(report.outcome, Verdict::Feasible(_)), "{report:?}");
    assert_eq!(report.examined, 2);
    assert_eq!(report.nonlinear_attempts, 1);
    assert_eq!(report.verified_choices.unwrap()["dG_1"], "open");
    let [first, second] = &report.attempts[..] else {
        panic!("two attempts expected: {:?}", report.attempts)
    };
    assert!(!first.verified && first.reason.is_some());
    assert_eq!(first.choices["dG_1"], "closed");
    assert!(second.verified);
    assert_eq!(second.choices["dG_1"], "open");
}

#[test]
fn a_connected_capacity_cut_avoids_the_nonlinear_search() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0},
            {"id":"sink","kind":"exit","elevation_m":0}
        ],
        "edges": [
            {"kind":"pipe","id":"bottleneck","from":"source","to":"sink","length_m":1e4,
             "diameter_m":0.5,"roughness_m":1e-5,"mass_flow_bounds_kg_s":{"max":1.0}}
        ]
    })).unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let gas = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(288.).unwrap());
    let options = StudyOptions {
        hydraulic: &config,
        model: ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        solver: Default::default(),
        optimizer: NlpOptions::default(),
        alternatives: &BTreeMap::new(),
        configuration_budget: 1,
    };
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: [("source".into(), fixed_rate(2.)), ("sink".into(), fixed_rate(-2.))].into(),
    };
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":5e6},
        "mass_injection_kg_s":{"sink":-2.0}
    })).unwrap();
    let report = search(&network, &nomination, &conditions, &options).unwrap();
    assert_eq!(report.nonlinear_attempts, 0);
    let [attempt] = &report.attempts[..] else { panic!("expected one cut"); };
    let reason = attempt.reason.as_deref().unwrap();
    assert!(reason.contains("mass balance cut") && reason.contains("bottleneck"), "{reason}");
    assert!(attempt.scaled_violation_sum.is_none());
    assert!(matches!(report.outcome, Verdict::NotFound(_)));
}

#[test]
fn pressure_ranking_finds_the_only_viable_path_with_one_nonlinear_trial() {
    use gazflow_core::nova::enumerate::{Alternative, Switch};
    let mut nodes = vec![
        json!({"id":"source","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"max":5e6}}),
        json!({"id":"sink","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":4.5e6}}),
    ];
    let mut edges = Vec::new();
    let paths = [("a",0.05), ("b",0.07), ("c",0.5), ("d",0.08)];
    for (id, diameter) in paths {
        nodes.push(json!({"id":id,"kind":"interior","elevation_m":0}));
        edges.push(json!({"kind":"pipe","id":format!("pipe-{id}"),"from":"source","to":id,
            "length_m":1e4,"diameter_m":diameter,"roughness_m":1e-5}));
        edges.push(json!({"kind":"valve","id":format!("valve-{id}"),"from":id,"to":"sink"}));
    }
    let network: Network = serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let gas = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(288.).unwrap());
    let alternatives = BTreeMap::from([("paths".into(), paths.iter().map(|(chosen, _)| {
        Alternative { id: (*chosen).into(), switches: paths.iter().map(|(id, _)| {
            (format!("valve-{id}"), Switch::Valve { open: chosen == id })
        }).collect() }
    }).collect())]);
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: [("source".into(), fixed_rate(2.)), ("sink".into(), fixed_rate(-2.))].into(),
    };
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":5e6},
        "mass_injection_kg_s":{"sink":-2.0}
    })).unwrap();
    let report = search(&network, &nomination, &conditions, &StudyOptions {
        hydraulic: &config,
        model: ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        solver: Default::default(),
        optimizer: NlpOptions::default(),
        alternatives: &alternatives,
        configuration_budget: 1,
    }).unwrap();
    assert!(matches!(report.outcome, Verdict::Feasible(_)), "{report:?}");
    assert_eq!(report.examined, 4);
    assert_eq!(report.nonlinear_attempts, 1);
    assert_eq!(report.verified_choices.unwrap()["paths"], "c");
    assert_eq!(report.attempts[0].relaxation_score, Some(0.0));
    assert!(report.configurations_remaining);
}

#[test]
fn anchor_covering_the_fuel_turns_a_balanced_nomination_into_a_verified_point() {
    use gazflow_core::nova::verify::FuelAllowance;
    // A gas-driven station burns 0.02 kg/s on a nomination that balances entry and exit without it.
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"source","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":2e6,"max":4e6}},
                 {"id":"a","kind":"interior","elevation_m":0},
                 {"id":"b","kind":"interior","elevation_m":0},
                 {"id":"delivery","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}}],
        "edges":[{"kind":"short_pipe","id":"feed","from":"source","to":"a"},
                 {"kind":"compressor_station","id":"station","from":"a","to":"b",
                  "limits":{"internal_bypass_required":false},
                  "equipment":{
                    "compressors":[{"kind":"piston","id":"unit","drive_id":"drive",
                       "speed_bounds_per_s":{"min":1.0,"max":8.0},"operating_volume_m3":0.1,
                       "max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                    "drives":[{"kind":"gas_driven_motor","id":"drive","max_power_coefficients":[1e4,0,0],
                       "max_power_measurements":[],"energy_consumption_measurements":[],
                       "energy_rate_coefficients":[1000.0,0,0]}],
                    "configurations":[{"id":"one","stages":[{"number":1,
                       "parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]}},
                 {"kind":"short_pipe","id":"out","from":"b","to":"delivery"}]
    })).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(300.).unwrap());
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: [
            ("source".into(), fixed_rate(8.)),
            ("delivery".into(), fixed_rate(-8.)),
        ]
        .into(),
    };
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":3e6},
        "mass_injection_kg_s":{"delivery":-8.},
        "stations":{"station":{"command":"in_service","configuration_id":"one",
            "setpoint":{"quantity":"outlet_pressure_pa_abs","value":3.5e6},
            "fuel_lhv_j_kg":50e6}}
    }))
    .unwrap();
    let alternatives = BTreeMap::new();
    let run = |fuel| {
        let options = StudyOptions {
            hydraulic: &config,
            model: ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            solver: Default::default(),
            optimizer: NlpOptions {
                starts: 1,
                fuel,
                ..Default::default()
            },
            alternatives: &alternatives,
            configuration_budget: 1,
        };
        search(&network, &nomination, &defaults, &options).unwrap()
    };
    let fixed = run(FuelAllowance::Fixed);
    assert!(
        matches!(fixed.outcome, Verdict::NotFound(_) | Verdict::Infeasible(_)),
        "{fixed:?}"
    );
    let covered = run(FuelAllowance::AnchorCoversFuel);
    let Verdict::Feasible(point) = covered.outcome else {
        panic!("expected a verified point: {covered:?}")
    };
    let account = point.fuel();
    assert_eq!(account.allowance, FuelAllowance::AnchorCoversFuel);
    let fuel = 1e6 / 50e6;
    assert!((account.station_fuel_kg_s - fuel).abs() < 1e-6, "{account:?}");
    assert!((account.anchor_excess_kg_s.unwrap() - fuel).abs() < 1e-6, "{account:?}");
    assert!((account.anchor_excess_relative.unwrap() - fuel / 8.).abs() < 1e-6);
    assert!((point.boundaries()["delivery"].delivered_injection_kg_s + 8.).abs() < 1e-6);
    // A ranged exit keeps the bounded row in the search: the excess stays within the fuel.
    let ranged = Nomination {
        boundaries: [
            ("source".into(), fixed_rate(8.)),
            (
                "delivery".into(),
                NominatedBoundary {
                    injection_kg_s: Bounds {
                        min: Some(MassFlow::from_kg_per_second(-9.).unwrap()),
                        max: Some(MassFlow::from_kg_per_second(-8.).unwrap()),
                    },
                    pressure_pa_abs: Default::default(),
                },
            ),
        ]
        .into(),
        ..nomination
    };
    let options = StudyOptions {
        hydraulic: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver: Default::default(),
        optimizer: NlpOptions {
            starts: 1,
            fuel: FuelAllowance::AnchorCoversFuel,
            ..Default::default()
        },
        alternatives: &alternatives,
        configuration_budget: 1,
    };
    let report = search(&network, &ranged, &defaults, &options).unwrap();
    let Verdict::Feasible(point) = report.outcome else {
        panic!("expected a verified point with a ranged exit: {report:?}")
    };
    let excess = point.fuel().anchor_excess_kg_s.unwrap();
    assert!(excess >= -1e-6 && excess <= point.fuel().station_fuel_kg_s + 1e-6);
}

fn gas_station_study(
    anchor_rate: f64,
    exit_rate: f64,
    fuel: gazflow_core::nova::verify::FuelAllowance,
) -> SearchReport {
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"source","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":2e6,"max":4e6}},
                 {"id":"a","kind":"interior","elevation_m":0},
                 {"id":"b","kind":"interior","elevation_m":0},
                 {"id":"delivery","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}}],
        "edges":[{"kind":"short_pipe","id":"feed","from":"source","to":"a"},
                 {"kind":"compressor_station","id":"station","from":"a","to":"b",
                  "limits":{"internal_bypass_required":false},
                  "equipment":{
                    "compressors":[{"kind":"piston","id":"unit","drive_id":"drive",
                       "speed_bounds_per_s":{"min":1.0,"max":8.0},"operating_volume_m3":0.1,
                       "max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                    "drives":[{"kind":"gas_driven_motor","id":"drive","max_power_coefficients":[1e4,0,0],
                       "max_power_measurements":[],"energy_consumption_measurements":[],
                       "energy_rate_coefficients":[1000.0,0,0]}],
                    "configurations":[{"id":"one","stages":[{"number":1,
                       "parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]}},
                 {"kind":"short_pipe","id":"out","from":"b","to":"delivery"}]
    })).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(300.).unwrap());
    let nomination = Nomination {
        anchor_id: "source".into(),
        boundaries: [
            ("source".into(), fixed_rate(anchor_rate)),
            ("delivery".into(), fixed_rate(-exit_rate)),
        ]
        .into(),
    };
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":3e6},
        "mass_injection_kg_s":{"delivery":-exit_rate},
        "stations":{"station":{"command":"in_service","configuration_id":"one",
            "setpoint":{"quantity":"outlet_pressure_pa_abs","value":3.5e6},
            "fuel_lhv_j_kg":50e6}}
    }))
    .unwrap();
    let alternatives = BTreeMap::new();
    let options = StudyOptions {
        hydraulic: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver: Default::default(),
        optimizer: NlpOptions {
            starts: 1,
            fuel,
            ..Default::default()
        },
        alternatives: &alternatives,
        configuration_budget: 1,
    };
    search(&network, &nomination, &defaults, &options).unwrap()
}

#[test]
fn a_point_verified_by_the_replay_always_passes_the_balance_filter() {
    use gazflow_core::nova::verify::FuelAllowance;
    // The filter runs before the nonlinear search on every configuration: a verified point
    // reaching the replay proves that the filter did not reject its configuration.
    for rate in [4., 8.] {
        let report = gas_station_study(rate, rate, FuelAllowance::AnchorCoversFuel);
        assert!(matches!(report.outcome, Verdict::Feasible(_)), "{report:?}");
        let attempt = &report.attempts[0];
        assert!(attempt.verified && attempt.reason.is_none(), "{attempt:?}");
        assert_eq!(report.nonlinear_attempts, 1);
    }
}

#[test]
fn the_filter_with_a_fuel_covering_anchor_accepts_a_configuration_needing_the_fuel() {
    use gazflow_core::nova::verify::FuelAllowance;
    // The anchor supplies 8 and the exit takes 8, but the gas-driven station burns 0.02: the
    // anchor must exceed its nomination by the fuel. The filter must not call this a deficit.
    let covered = gas_station_study(8., 8., FuelAllowance::AnchorCoversFuel);
    let attempt = &covered.attempts[0];
    assert!(
        !attempt.reason.as_deref().is_some_and(|r| r.contains("mass balance")),
        "{attempt:?}"
    );
    assert_eq!(covered.nonlinear_attempts, 1);
    assert!(attempt.verified, "{covered:?}");
}

#[test]
fn the_fuel_of_another_component_does_not_widen_the_anchor_bound() {
    use gazflow_core::nova::verify::FuelAllowance;
    // Two separate components. The anchor's own component has no station and its exit takes
    // 5.02 kg/s against a nominated 5: that excess is no fuel. The gas-driven station of the
    // second component burns 0.02 kg/s, which its own reference balances (its entry is ranged),
    // and must not be credited to the anchor.
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"s1","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":2e6,"max":4e6}},
                 {"id":"d1","kind":"exit","elevation_m":0},
                 {"id":"s2","kind":"entry","elevation_m":0,"pressure_bounds_pa_abs":{"min":2e6,"max":4e6}},
                 {"id":"a","kind":"interior","elevation_m":0},
                 {"id":"b","kind":"interior","elevation_m":0},
                 {"id":"d2","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":3e6,"max":6e6}}],
        "edges":[{"kind":"short_pipe","id":"p1","from":"s1","to":"d1"},
                 {"kind":"short_pipe","id":"feed","from":"s2","to":"a"},
                 {"kind":"compressor_station","id":"station","from":"a","to":"b",
                  "limits":{"internal_bypass_required":false},
                  "equipment":{
                    "compressors":[{"kind":"piston","id":"unit","drive_id":"drive",
                       "speed_bounds_per_s":{"min":1.0,"max":8.0},"operating_volume_m3":0.1,
                       "max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                    "drives":[{"kind":"gas_driven_motor","id":"drive","max_power_coefficients":[1e4,0,0],
                       "max_power_measurements":[],"energy_consumption_measurements":[],
                       "energy_rate_coefficients":[1000.0,0,0]}],
                    "configurations":[{"id":"one","stages":[{"number":1,
                       "parallel_units":[{"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]}},
                 {"kind":"short_pipe","id":"out","from":"b","to":"d2"}]
    })).unwrap();
    let range = |min: f64, max: f64| NominatedBoundary {
        injection_kg_s: Bounds {
            min: Some(MassFlow::from_kg_per_second(min).unwrap()),
            max: Some(MassFlow::from_kg_per_second(max).unwrap()),
        },
        pressure_pa_abs: Default::default(),
    };
    let nomination = Nomination {
        anchor_id: "s1".into(),
        boundaries: [
            ("s1".into(), fixed_rate(5.)),
            ("d1".into(), fixed_rate(-5.02)),
            ("s2".into(), range(2., 2.1)),
            ("d2".into(), fixed_rate(-2.)),
        ]
        .into(),
    };
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"s1":3e6},
        "mass_injection_kg_s":{"d1":-5.02,"s2":2.0,"d2":-2.},
        "stations":{"station":{"command":"in_service","configuration_id":"one",
            "setpoint":{"quantity":"outlet_pressure_pa_abs","value":3.5e6},
            "fuel_lhv_j_kg":50e6}}
    }))
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(300.).unwrap());
    let alternatives = BTreeMap::new();
    let options = StudyOptions {
        hydraulic: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        solver: Default::default(),
        optimizer: NlpOptions {
            starts: 1,
            fuel: FuelAllowance::AnchorCoversFuel,
            ..Default::default()
        },
        alternatives: &alternatives,
        configuration_budget: 1,
    };
    let report = search(&network, &nomination, &defaults, &options).unwrap();
    assert!(!matches!(report.outcome, Verdict::Feasible(_)), "{report:?}");
}

#[test]
fn idle_regulator_outlet_starts_at_its_command_and_still_checks_limits() {
    use gazflow_core::nova::search::search_fixed_controls;
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0},
                 {"id":"d","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"max":1e6}}],
        "edges":[{"id":"r","kind":"regulator","from":"s","to":"d"}]
    })).unwrap();
    let nomination = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), fixed_rate(0.)), ("d".into(), fixed_rate(0.))].into(),
    };
    let eos = IdealGas::new(2200.).unwrap();
    let gas = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(288.).unwrap());
    let options = StudyOptions {
        hydraulic: &config,
        model: ModelOptions { eos: EosModel::IdealGas, ..Default::default() },
        solver: Default::default(),
        optimizer: NlpOptions::default(),
        alternatives: &BTreeMap::new(),
        configuration_budget: 1,
    };
    for pressure in [8e5, 1.5e6] {
        let controls = serde_json::from_value(json!({
            "pressure_pa_abs":{"s":5e6},
            "mass_injection_kg_s":{"d":0.0},
            "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":pressure}}
        })).unwrap();
        let report = search_fixed_controls(&network, &nomination, &controls, &options).unwrap();
        if pressure < 1e6 {
            let Verdict::Feasible(point) = report.outcome else { panic!("{report:?}") };
            assert!((point.boundaries()["d"].pressure_pa_abs - pressure).abs() < 1.);
        } else {
            assert!(matches!(report.outcome, Verdict::NotFound(_)));
        }
    }
}
