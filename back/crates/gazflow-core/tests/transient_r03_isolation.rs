//! Analytic pressure crossing drives an inlet valve. No trajectory is used to set a threshold.
use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{composition::{Component, Composition}, eos::IdealGas},
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, ConditionalEvent, CrossingDirection, EventAction,
        EventMonitoringStatus, EventQuantity, TransientConfig, TransientSeries, Transition,
        initial_state, simulate,
    },
    units::Temperature,
};
use serde_json::json;
use std::f64::consts::PI;

const LENGTH: f64 = 1600.0;
const AREA: f64 = PI * 0.8 * 0.8 / 4.0;
const SOUND: f64 = 400.0;
const P0: f64 = 3_000_000.0;
const DP: f64 = 1000.0;
const Q: f64 = AREA * DP / SOUND;
const DM: f64 = 3.2;
const CROSSING: f64 = 169.0 / 64.0;
const END: f64 = 4.0;
const GRIDS: [(usize, f64); 3] = [(64, 0.125), (128, 0.0625), (256, 0.03125)];

// Before the command the exact solution is the first standing acoustic mode.
// The pressure at x = L is unchanged by closure for another L/c = 4 s.
fn exact(t: f64) -> [f64; 3] {
    let (sin, cos) = (PI * t / 8.0).sin_cos();
    [P0 + DP * cos, -Q * sin, AREA * LENGTH * P0 / SOUND.powi(2) + DM * cos]
}

fn run(cells: usize, dt: f64, threshold: f64) -> TransientSeries {
    let network: Network = serde_json::from_value(json!({
        "nodes":[
            {"id":"source","kind":"entry","elevation_m":0.0},
            {"id":"inlet","kind":"interior","elevation_m":0.0},
            {"id":"end","kind":"exit","elevation_m":0.0}
        ],
        "edges":[
            {"id":"gate","kind":"valve","from":"source","to":"inlet"},
            {"id":"pipe","kind":"pipe","from":"inlet","to":"end",
             "length_m":LENGTH,"diameter_m":0.8,"roughness_m":0.0}
        ]
    })).unwrap();
    let start: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"source":P0}, "mass_injection_kg_s":{"end":0.0}
    })).unwrap();
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0, conditions: start.clone(), transition: Transition::Hold,
    }]).unwrap().with_conditional_events(vec![ConditionalEvent {
        id: "isolate".into(), quantity: EventQuantity::NodePressure { node_id: "end".into() },
        direction: CrossingDirection::Below, threshold, rearm_threshold: None,
        time_tolerance_s: dt, delay_s: 0.0, action: EventAction::Close { element_id: "gate".into() },
    }]).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(320.0).unwrap());
    hydraulic.max_cell_length_m = Some(LENGTH / cells as f64);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let config = TransientConfig::new(hydraulic);
    let stamp = ModelStamp::new(
        ModelOptions { eos: EosModel::IdealGas, convective_term: false, pipe_storage: PipeStorage::Isothermal, ..Default::default() },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false, min_seconds: dt / 2.0, max_seconds: dt, max_step_ratio: 2.0,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        EosEvaluation::Direct,
    ).unwrap();
    let steady = steady::solve(&network, &start, &config.hydraulic, None, stamp.clone()).unwrap();
    let mut initial = initial_state(&network, &config, &steady).unwrap();
    let points = initial.pipes.get_mut("pipe").unwrap();
    assert_eq!(points.len(), cells + 1);
    for (i, point) in points.iter_mut().enumerate() {
        point.pressure_pa_abs = P0 + DP * (PI * i as f64 / (2.0 * cells as f64)).sin();
        point.density_kg_m3 = point.pressure_pa_abs / SOUND.powi(2);
        point.mass_flow_kg_s = 0.0;
    }
    initial.pressure_pa_abs.insert("end".into(), P0 + DP);
    let series = simulate(&network, &schedule, &config, &initial, END, stamp)
        .unwrap_or_else(|e| panic!("R03 cells={cells}, threshold={threshold}: {e:?}"));
    assert!(!series.initial_equilibrium.is_equilibrium);
    let monitor = series.conditional_monitoring.as_ref().unwrap();
    assert_eq!(monitor.status, EventMonitoringStatus::Sampled);
    assert!(monitor.unresolved_intervals.is_empty());
    let last = series.samples.last().unwrap();
    assert_eq!(last.time_s, END);
    assert!(last.values.state.cumulative_balance_error_kg.abs() <= 1e-11 * last.values.linepack_kg);
    series
}

fn verify(isolate: bool) {
    let threshold = if isolate { exact(CROSSING)[0] } else { P0 - 500.0 };
    let mut previous: Option<[f64; 5]> = None;
    for (cells, dt) in GRIDS {
        let series = run(cells, dt, threshold);
        let at = |t| series.samples.iter().find(|s| s.time_s == t).unwrap();
        let mut errors = [0.0_f64; 5];
        let (action, retained) = if isolate {
            assert_eq!(series.events.len(), 1);
            let event = &series.events[0];
            assert_eq!(event.event_id, "isolate");
            assert!(event.tolerance_met);
            assert_eq!(event.bracket_start_s, (CROSSING / dt).floor() * dt);
            assert_eq!(event.trigger_time_s, (CROSSING / dt).ceil() * dt);
            assert_eq!(event.action_time_s, event.trigger_time_s);
            let hit = &at(event.trigger_time_s).values;
            assert!(at(event.bracket_start_s).values.state.pressure_pa_abs["end"] > threshold);
            assert_eq!(hit.state.pressure_pa_abs["end"], event.trigger_value);
            assert!(event.trigger_value < threshold);
            let after = series.samples.iter().find(|s| s.time_s > event.action_time_s).unwrap();
            assert_eq!(after.integrator, Integrator::ImplicitEuler);
            assert!(series.restart_euler_steps > 0);
            errors[3] = event.action_time_s - CROSSING;
            errors[4] = (hit.linepack_kg - exact(CROSSING)[2]).abs();
            assert!(errors[4] <= 0.0125 * DM + Q * errors[3]);
            (event.action_time_s, hit.linepack_kg)
        } else {
            assert!(series.events.is_empty());
            assert_eq!(series.restart_euler_steps, 0);
            (END, at(END).values.linepack_kg)
        };
        let mut observations = 0;
        for s in &series.samples {
            let t = s.time_s;
            let v = &s.values;
            let pipe = &v.state.pipes["pipe"];
            let gate = v.state.element_inlet_flow_kg_s["gate"];
            let dp = (v.state.pressure_pa_abs["end"] - exact(t)[0]).abs();
            let dm = (v.linepack_kg - exact(t.min(action))[2]).abs();
            assert!(dp <= 0.0125 * DP && dm <= 0.0125 * DM, "t={t} dp={dp}, dm={dm}");
            assert!(v.linepack_balance_error_kg.abs() <= 1e-12 * v.linepack_kg);
            assert!(pipe.last().unwrap().mass_flow_kg_s.abs() < 1e-9);
            if t > action {
                assert!(gate.abs() < 1e-9 && pipe[0].mass_flow_kg_s.abs() < 1e-9);
                assert!((v.linepack_kg - retained).abs() <= 1e-7);
            } else {
                let dq = (gate - exact(t)[1]).abs();
                assert!(gate < 0.0 && dq <= 0.0125 * Q, "t={t} dq={dq}");
                if t <= 2.5 && t % 0.5 == 0.0 {
                    observations += 1;
                    errors[0] = errors[0].max(dp);
                    errors[1] = errors[1].max(dq);
                    errors[2] = errors[2].max(dm);
                }
            }
        }
        assert_eq!(observations, 5);
        eprintln!("R03 {}", json!({
            "cells":cells, "ceiling_s":dt, "threshold_pa":threshold, "events":series.events,
            "steps":series.accepted_steps, "euler":series.restart_euler_steps,
            "end_s":END, "final_kg":at(END).values.linepack_kg,
            "common_max_pa":errors[0], "common_max_kg_s":errors[1], "common_max_kg":errors[2],
            "isolation_error_s":isolate.then_some(errors[3]),
            "isolation_error_kg":isolate.then_some(errors[4])
        }));
        if let Some(coarser) = previous {
            for (i, (err, old)) in errors.iter().zip(coarser).enumerate() {
                assert!(*err <= 0.6 * old, "cells={cells}, observable {i}: {err} vs {old}");
            }
        }
        previous = Some(errors);
    }
}

#[test]
fn calculated_pressure_crossing_isolates_the_predicted_inventory() {
    verify(true);
}

#[test]
fn unreachable_threshold_keeps_the_acoustic_boundary_open() {
    verify(false);
}
