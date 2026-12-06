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
        search::{StudyOptions, search},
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
        configuration_budget: 2,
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
    assert_eq!(report.verified_choices.unwrap()["dG_1"], "open");
    let [first, second] = &report.attempts[..] else {
        panic!("two attempts expected: {:?}", report.attempts)
    };
    assert!(!first.verified && first.reason.is_some());
    assert_eq!(first.choices["dG_1"], "closed");
    assert!(second.verified);
    assert_eq!(second.choices["dG_1"], "open");
}
