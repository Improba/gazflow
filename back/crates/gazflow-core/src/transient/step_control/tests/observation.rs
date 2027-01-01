//! Ordering between conditional event detection, observation and retention.

use super::*;
use crate::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint},
    steady::{SteadyConfig, solve},
    transient::{BoundaryKnot, Transition, initial_state},
    units::Temperature,
};
use serde_json::json;

#[test]
fn an_observer_can_stop_on_an_off_grid_trigger_before_its_delayed_command() {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"interior","elevation_m":0.0},
            {"id":"c","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":1000.0,
             "diameter_m":0.8,"roughness_m":0.0},
            {"kind":"valve","id":"v","from":"b","to":"c"}
        ]
    }))
    .unwrap();
    let knot = |time_s, pressure: f64| BoundaryKnot {
        time_s,
        transition: Transition::Linear,
        conditions: serde_json::from_value(json!({
            "pressure_pa_abs":{"a":pressure},"mass_injection_kg_s":{"c":-2.0}
        }))
        .unwrap(),
    };
    let event = serde_json::from_value(json!({
        "id":"low-a","quantity":{"kind":"node_pressure","node_id":"a"},
        "direction":"below","threshold":4_999_850.0,"time_tolerance_s":15.0,"delay_s":5.0,
        "action":{"kind":"close","element_id":"v"}
    }))
    .unwrap();
    let schedule = BoundarySchedule::new(vec![knot(0., 5e6), knot(60., 4_999_000.)])
        .unwrap()
        .with_conditional_events(vec![event])
        .unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let methane = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(
        &eos,
        &methane,
        Temperature::from_kelvin(300.).unwrap(),
    ));
    config.output_times_s = Some(vec![60.]);
    config.retain_outputs_only = true;
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                max_seconds: 15.,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let steady = solve(
        &network,
        &schedule.sample(0.).unwrap(),
        &config.hydraulic,
        None,
        stamp.clone(),
    )
    .unwrap();
    let initial = initial_state(&network, &config, &steady).unwrap();
    let mut calls = 0;
    let result = simulate_while(
        &network,
        &schedule,
        &config,
        &initial,
        60.,
        stamp,
        |sample, diagnostics| {
            calls += 1;
            assert!(!sample.detailed);
            assert!(sample.values.stage_state.is_none());
            assert_eq!(sample.time_s, 15.);
            assert_eq!(diagnostics.events.len(), 1);
            let trigger = &diagnostics.events[0];
            assert_eq!(trigger.trigger_time_s, sample.time_s);
            assert_eq!(
                trigger.trigger_value,
                sample.values.state.pressure_pa_abs["a"]
            );
            assert_eq!(trigger.action_time_s, 20.);
            false
        },
    )
    .unwrap();
    assert_eq!(calls, 1);
    assert!(result.is_none());
}
