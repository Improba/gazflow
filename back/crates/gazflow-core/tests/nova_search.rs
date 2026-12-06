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
