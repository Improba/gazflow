use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Bounds, Network, SimulationConditions},
    nova::verify::{self, NominatedBoundary, Nomination, Reject, Tolerance},
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig, WarmStart},
    units::{MassFlow, Temperature},
};
use serde_json::json;

fn bound(q: f64) -> NominatedBoundary {
    let q = Some(MassFlow::from_kg_per_second(q).unwrap());
    NominatedBoundary {
        injection_kg_s: Bounds { min: q, max: q },
        pressure_pa_abs: Default::default(),
    }
}

#[test]
fn a_converged_replay_must_honour_the_designated_pressure_boundary_and_technical_limits() {
    let network:Network=serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},{"id":"d","kind":"exit","elevation_m":0.0}],
        "edges":[{"id":"p","kind":"pipe","from":"s","to":"d","length_m":1e4,"diameter_m":0.5,"roughness_m":1e-5}]
    })).unwrap();
    let boundary: SimulationConditions = serde_json::from_value(
        json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":-10.0}}),
    )
    .unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(288.).unwrap());
    let tol = Tolerance {
        mass_kg_s: 1e-8,
        pressure_pa: 0.01,
        replay_relative: 1e-6,
    };
    let stamp = |net: &Network| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(net).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&boundary).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let cold = steady::solve(&network, &boundary, &config, None, stamp(&network)).unwrap();
    let candidate = WarmStart::from(cold.values());
    let mut study = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), bound(10.)), ("d".into(), bound(-10.))].into(),
    };
    let run = |net: &Network, study: &Nomination, point: &WarmStart| {
        verify::verify(net, study, &boundary, point, &config, stamp(net), tol)
    };
    let result = run(&network, &study, &candidate).unwrap();
    assert_eq!(result.boundaries()["s"].delivered_injection_kg_s, 10.);
    assert!(result.boundaries()["s"].pressure_anchor);
    let mut ideal = boundary.clone();
    ideal.stations.insert("p".into(), serde_json::from_value(json!({
        "command":"simplified", "configuration_id":"free", "model":{"kind":"free"},
        "setpoint":{"quantity":"pressure_ratio","value":1.2}
    })).unwrap());
    let mut with_compressor = network.clone();
    with_compressor.elements[0] = serde_json::from_value(json!({
        "kind":"compressor_station","id":"p","from":"s","to":"d"
    })).unwrap();
    let verified = verify::verify(&with_compressor, &study, &ideal, &candidate, &config, stamp(&with_compressor), tol);
    assert!(matches!(verified, Err(Reject::Input {ref object, reason})
        if object == "p" && reason.contains("simplified")));
    study.boundaries.insert("s".into(), bound(5.));
    let Err(Reject::Operating {
        margins,
        boundaries,
        ..
    }) = run(&network, &study, &candidate)
    else {
        panic!("free anchor hid a 5 kg/s discrepancy")
    };
    assert_eq!(boundaries["s"].delivered_injection_kg_s, 10.);
    assert!(
        margins
            .iter()
            .any(|m| m.object == "s" && m.quantity == "nominated_injection" && m.value_si == -5.)
    );
    study.boundaries.insert("s".into(), bound(10.));
    let mut limited = network.clone();
    limited.elements[0].link_mut().mass_flow_bounds_kg_s.max =
        Some(MassFlow::from_kg_per_second(8.).unwrap());
    let Err(Reject::Operating { margins, .. }) = run(&limited, &study, &candidate) else {
        panic!("missing pipe bound")
    };
    assert!(
        margins
            .iter()
            .any(|m| m.quantity == "edge_flow" && m.value_si == -2.)
    );
    let mut stale = candidate.clone();
    stale.pressure_pa_abs.insert("d".into(), 4e6);
    let Err(Reject::Operating { margins, .. }) = run(&network, &study, &stale) else {
        panic!("accepted a different pressure point")
    };
    assert!(
        margins
            .iter()
            .any(|m| m.object == "d" && m.quantity == "replay_pressure_error" && m.violated())
    );
    study.anchor_id = "d".into();
    assert!(matches!(
        run(&network, &study, &candidate),
        Err(Reject::Input { .. })
    ));
}

#[test]
fn material_shortage_and_disconnection_have_distinct_constructive_proofs() {
    use gazflow_core::nova::proof::{ProofKind, prove};
    let network: Network = serde_json::from_value(json!({"nodes":[
        {"id":"s","kind":"entry","elevation_m":0},{"id":"d","kind":"exit","elevation_m":0}],
        "edges":[{"id":"v","kind":"valve","from":"s","to":"d"}]}))
    .unwrap();
    let mut study = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), bound(10.)), ("d".into(), bound(-10.))].into(),
    };
    assert!(prove(&network, &study, &Default::default(), 1e-8).is_none());
    let proof = prove(&network, &study, &["v".to_string()].into(), 1e-8).unwrap();
    assert_eq!(proof.kind(), ProofKind::DisconnectedExit);
    assert_eq!(proof.objects(), &["d"]);
    study.boundaries.insert("s".into(), bound(9.));
    assert_eq!(
        prove(&network, &study, &Default::default(), 1e-8)
            .unwrap()
            .kind(),
        ProofKind::MassBalance
    );
    study.boundaries.get_mut("s").unwrap().injection_kg_s.max = None;
    assert!(prove(&network, &study, &Default::default(), 1e-8).is_none());
}

#[test]
fn capacity_keeps_uncertain_trials_and_never_relaxes_the_pipe_bound() {
    use gazflow_core::nova::{
        capacity::{CapacityStatus, Verdict, capacity},
        proof::prove,
    };
    let network: Network = serde_json::from_value(json!({"nodes":[
        {"id":"s","kind":"entry","elevation_m":0},{"id":"d","kind":"exit","elevation_m":0}],
        "edges":[{"id":"p","kind":"pipe","from":"s","to":"d","length_m":1e4,"diameter_m":0.5,
        "roughness_m":1e-5,"mass_flow_bounds_kg_s":{"max":4.}}]}))
    .unwrap();
    let mut study = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), bound(10.)), ("d".into(), bound(-10.))].into(),
    };
    study.boundaries.get_mut("s").unwrap().injection_kg_s.min =
        Some(MassFlow::from_kg_per_second(0.).unwrap());
    let eos = IdealGas::new(2200.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(288.).unwrap());
    let solve_study = |target: &Nomination| {
        if let Some(proof) = prove(&network, target, &Default::default(), 1e-8) {
            return Verdict::Infeasible(proof);
        }
        let q = target.boundaries["d"]
            .injection_kg_s
            .min
            .unwrap()
            .kg_per_second();
        let boundary: SimulationConditions = serde_json::from_value(
            json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":q}}),
        )
        .unwrap();
        let stamp = ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&boundary).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();
        let cold = steady::solve(&network, &boundary, &config, None, stamp.clone()).unwrap();
        let point = WarmStart::from(cold.values());
        match verify::verify(
            &network,
            target,
            &boundary,
            &point,
            &config,
            stamp,
            Tolerance {
                mass_kg_s: 1e-8,
                pressure_pa: 0.01,
                replay_relative: 1e-6,
            },
        ) {
            Ok(witness) => Verdict::Feasible(Box::new(witness)),
            Err(e) => Verdict::NotFound(Box::new(
                gazflow_core::nova::capacity::SearchFailure::from_replay(e),
            )),
        }
    };
    let report = capacity(&study, "d", 1., 0.01, 80, solve_study).unwrap();
    assert_eq!(report.status, CapacityStatus::Unresolved);
    assert!((0.39..=0.4).contains(&report.verified_fraction.unwrap()));
    assert_eq!(report.first_proven_infeasible_fraction, None);
    study.boundaries.get_mut("s").unwrap().injection_kg_s.max =
        Some(MassFlow::from_kg_per_second(4.).unwrap());
    let report = capacity(&study, "d", 1., 0.01, 30, solve_study).unwrap();
    assert_eq!(report.status, CapacityStatus::Bracketed);
    assert!(
        report.first_proven_infeasible_fraction.unwrap() - report.verified_fraction.unwrap()
            <= 0.01
    );
    study.boundaries.insert("s".into(), bound(4.));
    let report = capacity(&study, "d", 0.8, 0.01, 30, solve_study).unwrap();
    assert_eq!(report.status, CapacityStatus::NonMonotone);
    assert_eq!(report.verified_fraction, Some(0.4));
    assert_eq!(report.first_proven_infeasible_fraction, Some(0.0));
}

#[test]
fn contingencies_list_pipe_and_regulator_and_report_islands_deterministically() {
    use gazflow_core::nova::{
        capacity::Verdict,
        contingency::{self, ControlMode, Outage, Outcome},
    };
    let network:Network=serde_json::from_value(json!({"nodes":[
        {"id":"s","kind":"entry","elevation_m":0},{"id":"j","kind":"interior","elevation_m":0},{"id":"d","kind":"exit","elevation_m":0}],
        "edges":[{"id":"p","kind":"pipe","from":"s","to":"j","length_m":1e4,"diameter_m":0.5,"roughness_m":1e-5},
        {"id":"v","kind":"valve","from":"j","to":"d"},{"id":"r","kind":"regulator","from":"j","to":"d"}]})).unwrap();
    let study = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), bound(10.)), ("d".into(), bound(-10.))].into(),
    };
    let c: SimulationConditions = serde_json::from_value(
        json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":-10.}}),
    )
    .unwrap();
    let requests = contingency::catalogue(&network);
    assert_eq!(requests.len(), 4);
    assert!(requests.contains(&Outage::Pipe { id: "p".into() }));
    assert!(requests.contains(&Outage::Regulator { id: "r".into() }));
    let go = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| {
                contingency::run(
                    &network,
                    &study,
                    &c,
                    &requests,
                    ControlMode::AdjustableControls,
                    1e-8,
                    |mode, contingent| {
                        assert_eq!(mode, ControlMode::AdjustableControls);
                        assert_eq!(contingent.network.elements.len(), 2);
                        Verdict::NotFound(Box::new(
                            gazflow_core::nova::capacity::SearchFailure::from_reason(
                                "connectivity test only",
                            ),
                        ))
                    },
                )
            })
    };
    let serial = go(1);
    assert_eq!(
        serde_json::to_value(&serial).unwrap(),
        serde_json::to_value(go(4)).unwrap()
    );
    for r in serial {
        if matches!(r.outage, Outage::Entry { .. } | Outage::Pipe { .. }) {
            assert!(matches!(r.outcome, Outcome::Isolated(_)));
        } else {
            assert!(matches!(
                r.outcome,
                Outcome::Evaluated(Verdict::NotFound(_))
            ));
        }
    }
}

#[test]
fn fixed_control_outage_keeps_real_replay_and_machine_failure_preserves_declared_configurations() {
    use gazflow_core::network::{Element, StationControl};
    use gazflow_core::nova::{
        capacity::{SearchFailure, Verdict},
        contingency::{ControlMode, Outage, Outcome, run},
    };
    let pipe = |id: &str| json!({"id":id,"kind":"pipe","from":"s","to":"d","length_m":1e4,"diameter_m":0.5,"roughness_m":1e-5});
    let nodes =
        json!([{"id":"s","kind":"entry","elevation_m":0},{"id":"d","kind":"exit","elevation_m":0}]);
    let network: Network =
        serde_json::from_value(json!({"nodes":nodes,"edges":[pipe("p1"),pipe("p2")]})).unwrap();
    let study = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), bound(10.)), ("d".into(), bound(-10.))].into(),
    };
    let c: SimulationConditions = serde_json::from_value(
        json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":-10.}}),
    )
    .unwrap();
    let result = run(
        &network,
        &study,
        &c,
        &[Outage::Pipe { id: "p1".into() }],
        ControlMode::FixedControls,
        1e-8,
        |_, s| {
            let eos = IdealGas::new(2200.).unwrap();
            let mix = Composition::pure(Component::Methane);
            let config = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(288.).unwrap());
            let stamp = ModelStamp::new(
                ModelOptions {
                    eos: EosModel::IdealGas,
                    ..Default::default()
                },
                SolverOptions::default(),
                Fingerprint::from_bytes(&serde_json::to_vec(&s.network).unwrap()),
                Fingerprint::from_bytes(&serde_json::to_vec(&s.conditions).unwrap()),
                EosEvaluation::Direct,
            )
            .unwrap();
            s.fixed_verdict(
                &config,
                stamp,
                Tolerance {
                    mass_kg_s: 1e-8,
                    pressure_pa: 0.01,
                    replay_relative: 1e-6,
                },
            )
        },
    );
    let Outcome::Evaluated(Verdict::Feasible(w)) = &result[0].outcome else {
        panic!("surviving parallel line should serve the nomination")
    };
    assert_eq!(w.replay().values().mass_flow_kg_s["p2"], 10.);
    assert!(!w.replay().values().mass_flow_kg_s.contains_key("p1"));

    let machine = |id: &str| json!({"id":id,"drive_id":"motor","kind":"piston","speed_bounds_per_s":{"min":1.,"max":100.},"operating_volume_m3":0.1,"max_torque_nm":1e7});
    let configuration = |id: &str, units: Vec<&str>| json!({"id":id,"stages":[{"number":1,"parallel_units":units.into_iter().map(|u|json!({"compressor_id":u})).collect::<Vec<_>>()}]});
    let station = json!({"id":"cs","kind":"compressor_station","from":"s","to":"d","equipment":{
       "compressors":[machine("u1"),machine("u2")],"drives":[{"id":"motor","kind":"electric_motor","max_power_measurements":[],"energy_consumption_measurements":[]}],
       "configurations":[configuration("both",vec!["u1","u2"]),configuration("spare",vec!["u2"])]}});
    let net: Network =
        serde_json::from_value(json!({"nodes":nodes,"edges":[pipe("p"),station]})).unwrap();
    let mut c = c;
    c.stations.insert("cs".into(),serde_json::from_value(json!({"command":"in_service","configuration_id":"both","setpoint":{"quantity":"pressure_ratio","value":1.1}})).unwrap());
    run(
        &net,
        &study,
        &c,
        &[Outage::Machine {
            station_id: "cs".into(),
            id: "u1".into(),
        }],
        ControlMode::AdjustableControls,
        1e-8,
        |_, s| {
            assert_eq!(s.conditions.stations["cs"], StationControl::Stopped);
            let Element::CompressorStation {
                equipment: Some(eq),
                ..
            } = &s.network.elements[1]
            else {
                panic!("station removed")
            };
            assert_eq!(eq.configurations.len(), 1);
            assert_eq!(eq.configurations[0].id, "spare");
            assert_eq!(eq.compressors.len(), 1);
            assert_eq!(eq.compressors[0].id, "u2");
            Verdict::NotFound(Box::new(SearchFailure::from_reason("availability test")))
        },
    );
}

#[test]
fn an_alternative_naming_the_failed_equipment_does_not_lose_the_outage_case() {
    use gazflow_core::nova::{
        capacity::{SearchFailure, Verdict},
        contingency::{self, ControlMode, Outage, Outcome},
        enumerate::{Alternative, Switch, enumerate},
    };
    let network: Network = serde_json::from_value(json!({"nodes":[
        {"id":"s","kind":"entry","elevation_m":0},{"id":"d","kind":"exit","elevation_m":0}],
        "edges":[
            {"id":"p","kind":"pipe","from":"s","to":"d","length_m":1e4,"diameter_m":0.5,"roughness_m":1e-5},
            {"id":"v","kind":"valve","from":"s","to":"d"},
            {"id":"w","kind":"valve","from":"s","to":"d"}]}))
    .unwrap();
    let study = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), bound(10.)), ("d".into(), bound(-10.))].into(),
    };
    let c: SimulationConditions = serde_json::from_value(
        json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":-10.}}),
    )
    .unwrap();
    let alternative = |id: &str, switches: &[(&str, bool)]| Alternative {
        id: id.into(),
        switches: switches
            .iter()
            .map(|(equipment, open)| (equipment.to_string(), Switch::Valve { open: *open }))
            .collect(),
    };
    let groups = std::collections::BTreeMap::from([
        (
            "gate".to_string(),
            vec![alternative("open_v", &[("v", true)]), alternative("closed_v", &[("v", false)])],
        ),
        (
            "pair".to_string(),
            vec![alternative("both", &[("v", false), ("w", false)]), alternative("w_open", &[("w", true)])],
        ),
    ]);
    let results = contingency::run(
        &network,
        &study,
        &c,
        &[Outage::Valve { id: "v".into() }],
        ControlMode::AdjustableControls,
        1e-8,
        |_, contingent| {
            let restricted = contingent.restrict_alternatives(&groups);
            let mut seen = Vec::new();
            let found = enumerate(
                &contingent.network,
                &contingent.conditions,
                &restricted.groups,
                8,
                |conditions| {
                    seen.push(conditions.closed_elements.contains("w"));
                    None::<()>
                },
            );
            let enumeration = found.expect("alternatives on the failed valve must not abort the case");
            // The gate group has nothing left and disappears; `pair` keeps the two w choices.
            assert_eq!(restricted.groups.keys().collect::<Vec<_>>(), ["pair"]);
            assert_eq!(enumeration.examined, 2);
            assert_eq!(seen, [true, false]);
            assert_eq!(restricted.dropped.len(), 3, "{:?}", restricted.dropped);
            Verdict::NotFound(Box::new(SearchFailure::from_reason("examined")))
        },
    );
    assert!(matches!(results[0].outcome, Outcome::Evaluated(Verdict::NotFound(_))));
    // The study itself is untouched for another outage.
    let kept = contingency::prepare(&network, &study, &c, &Outage::Valve { id: "w".into() })
        .unwrap()
        .restrict_alternatives(&groups);
    let ids = |group: &str| {
        kept.groups[group]
            .iter()
            .map(|a| (a.id.as_str(), a.switches.keys().cloned().collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    };
    assert_eq!(ids("gate"), [("open_v", vec!["v".to_string()]), ("closed_v", vec!["v".to_string()])]);
    assert_eq!(ids("pair"), [("both", vec!["v".to_string()])]);
    assert_eq!(kept.dropped.len(), 2, "{:?}", kept.dropped);
}
