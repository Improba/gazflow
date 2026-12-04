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
    let bound = |rate| {
        let v = Some(MassFlow::from_kg_per_second(rate).unwrap());
        NominatedBoundary {
            injection_kg_s: Bounds { min: v, max: v },
            pressure_pa_abs: Default::default(),
        }
    };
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
            boundaries: [("s".into(), bound(2.)), ("d".into(), bound(-2.))].into(),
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
