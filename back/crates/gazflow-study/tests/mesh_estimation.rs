//! D02 mesh protocol. The truth is a closed-form parallel resistance reduction,
//! independent of the estimator's spanning tree, cycle root and pressure fit.
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use gazflow_core::{network::Network, result::Fingerprint};
use gazflow_study::measurement_replay::{
    Archive, Event, Provenance, Quality, Replay, SCHEMA_VERSION, Sensor, Unit,
};
use gazflow_study::state_estimation::{
    EstimationMethod, EstimationOptions, Issue, Value,
    mesh::{MeshEstimator, MeshModel},
};
use serde_json::json;

const PROTOCOL: &[u8] =
    include_bytes!("../../../../docs/testing/estimation-d02-mesh-protocol.json");
const SEAL: &str = "387e562ebb82595f86edba9cf10f29ba92f31e149fdd4595af40d917cd74b71d";
const STEP: i64 = 300_000;
const SNAP: EstimationMethod = EstimationMethod::Snapshot;
const WINDOW: EstimationMethod = EstimationMethod::Window {
    lookback_ms: 1_200_000,
};

struct Truth {
    pressures: [f64; 5],
    d: f64,
    e: f64,
}

fn truth(i: i64) -> Truth {
    let a = std::f64::consts::TAU * (i % 288) as f64 / 288.0;
    let inlet = 6e6 + 40000.0 * a.sin();
    let d = 2.0 + (2.0 * a).sin();
    let e = 8.0 + 2.0 * a.sin();
    let drop = 144e6 * (d + e).powi(2);
    let mid = (inlet.powi(2) - drop / 2.0).sqrt();
    let pd = inlet.powi(2) - drop;
    Truth {
        pressures: [inlet, mid, mid, pd.sqrt(), (pd - 220e6 * e.powi(2)).sqrt()],
        d,
        e,
    }
}

fn archive(samples: i64, disturbed: bool) -> Archive {
    let sensors: Vec<_> = ["A", "B", "C", "D", "E"]
        .into_iter()
        .enumerate()
        .map(|(j, id)| Sensor {
            id: format!("sensor-{id}"),
            location: id.into(),
            unit: if j < 3 { Unit::PaAbs } else { Unit::KgS },
            provenance: Provenance::Synthetic {
                generator: "d02-loop/v1".into(),
                seed: 0,
            },
            cadence: None,
        })
        .collect();
    let mut events = vec![];
    for i in 0..samples {
        let t = truth(i);
        // Neither the pressure at D or E nor any pipe flow enters the archive.
        for (j, site) in sensors.iter().enumerate() {
            if disturbed && (i, j) == (285, 1) {
                continue;
            }
            let mut observed = match j {
                3 => -t.d,
                4 => -t.e,
                _ => t.pressures[j],
            };
            let mut quality = Quality::Good;
            if disturbed {
                if j < 3 {
                    observed += ((17 * i + 11 * j as i64) % 41 - 20) as f64;
                }
                if j == 2 && i >= 432 {
                    observed += 900.0;
                }
                quality = match (i, j) {
                    (310..=313, 0..=2) | (600, 4) => Quality::Missing,
                    (470, 2) | (601, 3) => Quality::Bad,
                    _ => Quality::Good,
                };
            }
            events.push(Event {
                id: format!("{i}-{j}"),
                sensor: site.id.clone(),
                measured_utc_ms: i * STEP,
                received_utc_ms: i * STEP,
                revision: 1,
                quality,
                value: (quality != Quality::Missing).then_some(observed),
                uncertainty_stddev: if j < 3 { 30.0 } else { 0.005 },
                window_start_utc_ms: None,
                civil: None,
            });
        }
    }
    Archive {
        schema_version: SCHEMA_VERSION.into(),
        source: "D02 synthetic mesh".into(),
        window_start_utc_ms: 0,
        window_end_utc_ms: samples * STEP,
        replay_end_utc_ms: samples * STEP,
        civil_clock: None,
        sensors,
        events,
    }
}

fn fixture() -> (Network, MeshModel, EstimationOptions) {
    assert_eq!(Fingerprint::from_bytes(PROTOCOL).as_str(), SEAL);
    let data: serde_json::Value = serde_json::from_slice(PROTOCOL).unwrap();
    let network = serde_json::from_value(data["network"].clone()).unwrap();
    let model = MeshModel {
        slack_node: "A".into(),
        zero_injection_nodes: BTreeSet::from(["B".into(), "C".into()]),
        injection_sensors: BTreeMap::from([
            ("D".into(), "sensor-D".into()),
            ("E".into(), "sensor-E".into()),
        ]),
        pressure_sensors: BTreeMap::from([
            ("A".into(), "sensor-A".into()),
            ("B".into(), "sensor-B".into()),
            ("C".into(), "sensor-C".into()),
        ]),
        pipe_coefficients: serde_json::from_value(data["k_pa2_per_kg2_s2"].clone()).unwrap(),
        out_of_service: BTreeSet::new(),
    };
    (
        network,
        model,
        EstimationOptions {
            max_pressure_age_ms: 600_000,
            max_pressure_half_width_pa: 1000.0,
            pressure_process_stddev_pa_per_minute: 20.0,
        },
    )
}

#[test]
fn exact_loop_signed_flows_hidden_nodes_and_pressure_balance() {
    let (mut network, model, opts) = fixture();
    for _ in 0..2 {
        network.elements.reverse();
        let estimator = MeshEstimator::new(&network, model.clone(), opts).unwrap();
        let mut replay = Replay::new(archive(289, false)).unwrap();
        for i in [0, 72, 144, 216, 288] {
            replay.advance_to(i * STEP).unwrap();
            let result = estimator.estimate(&replay, SNAP).unwrap();
            let state = result.state.unwrap();
            let t = truth(i);
            let q = t.d + t.e;
            for (id, expected) in ["A", "B", "C", "D", "E"].into_iter().zip(t.pressures) {
                assert!((state.pressures_pa_abs[id].value - expected).abs() < 1e-5);
            }
            for (id, expected) in [
                ("ab", 0.6 * q),
                ("bd", 0.6 * q),
                ("ca", -0.4 * q),
                ("dc", -0.4 * q),
                ("de", t.e),
            ] {
                assert!((state.flows_kg_s[id].value - expected).abs() < 1e-10);
            }
            assert!(state.max_nodal_residual_kg_s < 1e-10);
            assert!(state.max_pipe_residual_pa2 < 0.1);
        }
    }
}

#[test]
fn missing_anchors_missing_injection_and_unobservable_island() {
    let (network, mut model, opts) = fixture();
    let estimator = MeshEstimator::new(&network, model.clone(), opts).unwrap();
    for blocked in [
        ["sensor-A", "sensor-B", "sensor-C"].as_slice(),
        &["sensor-E"],
    ] {
        let mut data = archive(1, false);
        data.events
            .retain(|e| !blocked.contains(&e.sensor.as_str()));
        let replay = Replay::new(data).unwrap();
        for method in [SNAP, WINDOW] {
            let report = estimator.estimate(&replay, method).unwrap();
            assert!(report.state.is_none());
            assert_eq!(report.excluded_sensors.len(), blocked.len());
        }
    }
    model.out_of_service.insert("de".into());
    assert!(MeshEstimator::new(&network, model.clone(), opts).is_err());
    model.out_of_service = BTreeSet::from(["ca".into()]);
    let tree = MeshEstimator::new(&network, model.clone(), opts).unwrap();
    let replay = Replay::new(archive(1, false)).unwrap();
    let state = tree.estimate(&replay, SNAP).unwrap().state.unwrap();
    assert!(!state.flows_kg_s.contains_key("ca"));
    assert_eq!(state.flows_kg_s["ab"].value, 10.0);
    model.zero_injection_nodes.remove("B");
    assert!(MeshEstimator::new(&network, model, opts).is_err());
}

/// Audit E-08: an injection declared without uncertainty is excluded, like a
/// pressure, instead of silently removing its share of the propagated interval.
#[test]
fn an_injection_without_declared_uncertainty_is_excluded() {
    let (network, model, opts) = fixture();
    let estimator = MeshEstimator::new(&network, model, opts).unwrap();
    let mut data = archive(1, false);
    for event in data.events.iter_mut().filter(|e| e.sensor == "sensor-E") {
        event.uncertainty_stddev = 0.0;
    }
    let replay = Replay::new(data).unwrap();
    for method in [SNAP, WINDOW] {
        let report = estimator.estimate(&replay, method).unwrap();
        assert!(report.state.is_none());
        assert_eq!(report.excluded_sensors, ["sensor-E"]);
        assert!(report.issues.contains(&Issue::FlowMissing));
    }
}

#[test]
fn registry_units_late_data_and_aggregate_values_cannot_anchor_a_state() {
    let (network, model, opts) = fixture();
    let estimator = MeshEstimator::new(&network, model, opts).unwrap();
    let mut data = archive(2, false);
    data.sensors[0].unit = Unit::KgS;
    assert!(
        estimator
            .estimate(&Replay::new(data).unwrap(), SNAP)
            .is_err()
    );
    let mut data = archive(2, false);
    data.events[0].received_utc_ms = STEP;
    data.events[1].quality = Quality::Bad;
    data.events[2].window_start_utc_ms = Some(-1000);
    let replay = Replay::new(data).unwrap();
    assert!(estimator.estimate(&replay, WINDOW).unwrap().state.is_none());
}

#[test]
fn reverse_injections_zero_flow_and_impossible_absolute_pressures() {
    let (network, mut model, opts) = fixture();
    model.pressure_sensors.retain(|node, _| node == "A");
    let estimator = MeshEstimator::new(&network, model, opts).unwrap();
    for sign in [1.0, 0.0] {
        let mut data = archive(1, false);
        data.events[3].value = Some(2.0 * sign);
        data.events[4].value = Some(8.0 * sign);
        let replay = Replay::new(data).unwrap();
        let state = estimator.estimate(&replay, SNAP).unwrap().state.unwrap();
        assert!((state.flows_kg_s["ca"].value - 4.0 * sign).abs() < 1e-10);
        assert!((state.flows_kg_s["ab"].value + 6.0 * sign).abs() < 1e-10);
        let expected = (6e6_f64.powi(2) + (144e6 * 100.0 + 220e6 * 64.0) * sign).sqrt();
        assert!((state.pressures_pa_abs["E"].value - expected).abs() < 1e-5);
    }
    let mut data = archive(1, false);
    data.events[0].value = Some(100_000.0);
    let replay = Replay::new(data).unwrap();
    let result = estimator.estimate(&replay, SNAP).unwrap();
    assert!(result.state.is_none());
    assert!(result.issues.contains(&Issue::InvalidHydraulicState));
}

#[test]
fn rejects_invalid_inventory_and_misplaced_sensor() {
    let (network, model, opts) = fixture();
    let estimator = MeshEstimator::new(&network, model.clone(), opts).unwrap();
    let mut data = archive(1, false);
    data.sensors[3].location = "E".into();
    let replay = Replay::new(data).unwrap();
    assert!(estimator.estimate(&replay, SNAP).is_err());
    let mut invalid = model.clone();
    invalid.out_of_service.insert("absent".into());
    assert!(MeshEstimator::new(&network, invalid, opts).is_err());
    let mut invalid = model.clone();
    invalid.pipe_coefficients.insert("ab".into(), -1.0);
    assert!(MeshEstimator::new(&network, invalid, opts).is_err());
    let mut invalid = model.clone();
    invalid.zero_injection_nodes.insert("E".into());
    assert!(MeshEstimator::new(&network, invalid, opts).is_err());
}

#[test]
fn shared_parallel_pipe_redistributes_flow_and_outage_restores_original_split() {
    let (mut network, mut model, opts) = fixture();
    let mut extra = network.elements[0].clone();
    assert_eq!(extra.link().id, "ab");
    extra.link_mut().id = "parallel".into();
    network.elements.push(extra);
    model.pipe_coefficients.insert("parallel".into(), 200e6);
    // Keep only A as pressure anchor. B and C from the original topology are stale.
    model.pressure_sensors.retain(|node, _| node == "A");
    let mut replay = Replay::new(archive(1, false)).unwrap();
    replay.advance_to(0).unwrap();
    let estimate = |model| {
        MeshEstimator::new(&network, model, opts)
            .unwrap()
            .estimate(&replay, SNAP)
            .unwrap()
            .state
            .unwrap()
    };
    let state = estimate(model.clone());
    // Two equal pipes in parallel reduce K by four. The paths A-B-D and
    // A-C-D thus have coefficients 250 and 900 million in SI units.
    let bd = 10.0 / (1.0 + (250.0_f64 / 900.0).sqrt());
    for (id, expected) in [
        ("ab", bd / 2.0),
        ("parallel", bd / 2.0),
        ("bd", bd),
        ("dc", bd - 10.0),
    ] {
        assert!((state.flows_kg_s[id].value - expected).abs() < 1e-10);
    }
    assert!(state.max_pipe_residual_pa2 < 0.1);
    assert!(state.max_nodal_residual_kg_s < 1e-10);
    model.out_of_service.insert("parallel".into());
    let restored = estimate(model);
    assert!(!restored.flows_kg_s.contains_key("parallel"));
    assert!((restored.flows_kg_s["ab"].value - 6.0).abs() < 1e-10);
}

#[test]
fn unresolved_coupled_loops_never_publish_the_last_iterate() {
    let (mut network, mut model, opts) = fixture();
    // Two almost lossless parallel chords sharing a highly resistive tree
    // edge make successive coordinate corrections converge very slowly.
    model.pipe_coefficients.insert("ab".into(), 1e14);
    for id in ["parallel1", "parallel2"] {
        let mut extra = network.elements[0].clone();
        extra.link_mut().id = id.into();
        network.elements.push(extra);
        model.pipe_coefficients.insert(id.into(), 1e6);
    }
    let mut replay = Replay::new(archive(1, false)).unwrap();
    replay.advance_to(0).unwrap();
    let estimator = MeshEstimator::new(&network, model, opts).unwrap();
    let result = estimator.estimate(&replay, SNAP).unwrap();
    assert!(result.state.is_none());
    assert!(result.issues.contains(&Issue::InvalidHydraulicState));
}

#[derive(Default)]
struct Score {
    errors: Vec<f64>,
    covered: usize,
    total_half_width: f64,
    max_half_width: f64,
    refused: Vec<i64>,
    common_error: f64,
    max_balance: f64,
    max_physics: f64,
    conflicts: usize,
}

impl Score {
    fn record(&mut self, estimated: Value, truth: f64) {
        let e = (estimated.value - truth).abs();
        self.errors.push(e);
        self.total_half_width += estimated.nominal_95_half_width;
        self.max_half_width = self.max_half_width.max(estimated.nominal_95_half_width);
        self.covered += usize::from(e <= estimated.nominal_95_half_width);
    }
    fn summary(&self) -> serde_json::Value {
        json!({"hidden_node_samples":self.errors.len(),"refused":self.refused,
            "coverage":self.covered as f64/self.errors.len() as f64,
            "mean_half_width_pa":self.total_half_width/self.errors.len() as f64,
            "max_half_width_pa":self.max_half_width,
            "max_error_pa":self.errors.iter().copied().fold(0.0,f64::max),
            "mae_pa":self.errors.iter().sum::<f64>()/self.errors.len() as f64,
            "conflicts":self.conflicts,"max_nodal_residual_kg_s":self.max_balance,
            "max_pipe_residual_pa2":self.max_physics})
    }
}

#[test]
fn frozen_three_day_replay_has_no_hidden_inputs_or_future_substitution() {
    let (network, model, opts) = fixture();
    let estimator = MeshEstimator::new(&network, model, opts).unwrap();
    let mut replay = Replay::new(archive(864, true)).unwrap();
    let mut scores = [Score::default(), Score::default()];
    let mut previous: Option<[f64; 2]> = None;
    let mut persistence = 0.0;
    let mut common = 0;
    let start = Instant::now();
    for i in 0..864 {
        replay.advance_to(i * STEP).unwrap();
        let t = truth(i);
        if i >= 288 {
            assert_eq!(t.pressures, truth(i - 288).pressures);
        }
        let targets = [t.pressures[3], t.pressures[4]];
        let mut current = [None, None];
        for (index, method) in [SNAP, WINDOW].into_iter().enumerate() {
            let estimate = estimator.estimate(&replay, method).unwrap();
            let score = &mut scores[index];
            if estimate.issues.contains(&Issue::PressureConflict) {
                score.conflicts += 1;
            }
            if i == 285 || i == 470 {
                let missing = if i == 285 { "sensor-B" } else { "sensor-C" };
                assert_eq!(estimate.excluded_sensors, [missing]);
            }
            if index == 1 && matches!(i, 312 | 313) {
                assert!(estimate.issues.contains(&Issue::PressureStale));
            }
            if index == 1 && matches!(i, 310 | 311) {
                assert_eq!(estimate.pressure_age_ms, Some(((i - 309) * STEP) as u64));
                assert!(estimate.issues.contains(&Issue::HistoricalPressure));
            }
            if matches!(i, 600 | 601) {
                assert!(estimate.issues.contains(&Issue::FlowMissing));
            }
            let Some(state) = estimate.state else {
                score.refused.push(i);
                continue;
            };
            assert!((state.slack_injection_kg_s.value - (t.d + t.e)).abs() < 1e-10);
            let f = |id: &str| state.flows_kg_s[id].value;
            assert!((f("bd") - f("dc") - f("de") - t.d).abs() < 1e-10);
            assert!((f("de") - t.e).abs() < 1e-10);
            let hidden = ["D", "E"].map(|id| state.pressures_pa_abs[id]);
            for (prediction, expected) in hidden.into_iter().zip(targets) {
                score.record(prediction, expected);
            }
            score.max_balance = score.max_balance.max(state.max_nodal_residual_kg_s);
            score.max_physics = score.max_physics.max(state.max_pipe_residual_pa2);
            current[index] = Some(hidden.map(|x| x.value));
        }
        if let (Some(last), [Some(a), Some(b)]) = (previous, current) {
            for j in 0..2 {
                common += 1;
                persistence += (last[j] - targets[j]).abs();
                scores[0].common_error += (a[j] - targets[j]).abs();
                scores[1].common_error += (b[j] - targets[j]).abs();
            }
        }
        if current[0].is_some() {
            previous = current[0];
        }
    }
    let timing = start.elapsed().as_secs_f64();
    let report = json!({
        "protocol_sha256":SEAL,"elapsed_s":timing,
        "snapshot":scores[0].summary(),"window":scores[1].summary(),
        "common_hidden_samples":common,"previous_mae_pa":persistence/common as f64,
        "snapshot_common_mae_pa":scores[0].common_error/common as f64,
        "window_common_mae_pa":scores[1].common_error/common as f64
    });
    eprintln!("D02-MESH {report}");
    assert_eq!(scores[0].refused, [310, 311, 312, 313, 600, 601]);
    assert_eq!(scores[1].refused, [312, 313, 600, 601]);
    assert_eq!(common, 1714);
    for (score, maximum) in scores.iter().zip([250.0, 350.0]) {
        assert!(score.common_error < persistence);
        assert!(score.conflicts > 0);
        assert!(score.max_balance < 1e-10 && score.max_physics < 0.1);
        assert!(score.errors.iter().all(|e| *e < maximum));
        assert!(score.covered as f64 / score.errors.len() as f64 >= 0.90);
    }
}
