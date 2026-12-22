//! D02 R12 manufactured solution on three coupled cycles.
//! Protocol: docs/testing/estimation-d02-multiloop.md.
#[path = "multiloop_estimation/recovery.rs"]
mod recovery;

use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::network::Network;
use gazflow_study::measurement_replay::{
    Archive, Event, Provenance, Quality, Replay, SCHEMA_VERSION, Sensor, Unit,
};
use gazflow_study::state_estimation::{
    EstimationMethod, EstimationOptions, Issue, Value,
    mesh::{MeshEstimator, MeshModel, MeshState},
};
use serde_json::json;

const NODES: [&str; 5] = ["A", "B", "C", "D", "E"];
const PIPES: [(&str, usize, usize, f64); 7] = [
    ("ab", 0, 1, 1.0e8),
    ("ac", 2, 0, 1.4e8),
    ("ad", 0, 3, 1.7e8),
    ("bc", 1, 2, 0.8e8),
    ("bd", 3, 1, 1.3e8),
    ("cd", 2, 3, 1.1e8),
    ("de", 4, 3, 1.6e8),
];
const PROFILE: [f64; 16] = [
    -4.0, -3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 4.0, 3.0, 2.0, 1.0, 0.0, -1.0,
];
const STEP: i64 = 300_000;
const SNAPSHOT: EstimationMethod = EstimationMethod::Snapshot;
const WINDOW: EstimationMethod = EstimationMethod::Window {
    lookback_ms: 4 * STEP as u64,
};
const OPTIONS: EstimationOptions = EstimationOptions {
    max_pressure_age_ms: 2 * STEP as u64,
    max_pressure_half_width_pa: 1_000.0,
    pressure_process_stddev_pa_per_minute: 20.0,
};

struct Truth {
    pressures: [f64; 5],
    injections: [f64; 5],
    flows: [f64; 7],
}

fn truth(i: usize, closed: Option<&str>) -> Truth {
    scaled_truth(i, closed, 1.0)
}

fn scaled_truth(i: usize, closed: Option<&str>, factor: f64) -> Truth {
    let s = PROFILE[i];
    let offsets = [0.0, 9.0 + 2.0 * s, 24.0 - 3.0 * s, 32.0 + s, 40.0 + 2.0 * s];
    let inlet = 6_000_000.0 + 600.0 * i as f64;
    let pressures = offsets.map(|offset| (inlet.powi(2) - factor * 1e8 * offset).sqrt());
    let mut flows = [0.0; 7];
    let mut injections = [0.0; 5];
    for (index, (id, from, to, k)) in PIPES.into_iter().enumerate() {
        if closed != Some(id) {
            let loss = 1e8 * (offsets[to] - offsets[from]);
            let q = (loss.abs() / k).sqrt().copysign(loss);
            flows[index] = q;
            injections[from] += q;
            injections[to] -= q;
        }
    }
    Truth {
        pressures,
        injections,
        flows,
    }
}

fn sensor_id(node: &str, unit: Unit) -> String {
    let prefix = if unit == Unit::PaAbs { "p" } else { "q" };
    format!("{prefix}-{node}")
}

fn fixture(reversed: bool, closed: Option<&str>) -> (Network, MeshModel) {
    let mut nodes = NODES.map(|id| json!({"id": id, "kind": "interior", "elevation_m": 0.0}));
    let mut edges = PIPES.map(|(id, from, to, _)| {
        let (from, to) = if reversed { (to, from) } else { (from, to) };
        json!({"kind": "pipe", "id": id, "from": NODES[from], "to": NODES[to],
            "length_m": 20000, "diameter_m": 0.5, "roughness_m": 0.0})
    });
    if reversed {
        nodes.reverse();
        edges.reverse();
    }
    let network = serde_json::from_value(json!({"nodes": nodes, "edges": edges})).unwrap();
    let sensor_map = |nodes: &[&str], unit| -> BTreeMap<String, String> {
        nodes
            .iter()
            .map(|&node| (node.into(), sensor_id(node, unit)))
            .collect()
    };
    let model = MeshModel {
        slack_node: "A".into(),
        zero_injection_nodes: BTreeSet::new(),
        injection_sensors: sensor_map(&NODES[1..], Unit::KgS),
        pressure_sensors: sensor_map(&NODES[..3], Unit::PaAbs),
        pipe_coefficients: PIPES
            .into_iter()
            .map(|(id, _, _, k)| (id.into(), k))
            .collect(),
        out_of_service: closed.into_iter().map(String::from).collect(),
    };
    (network, model)
}

fn archive(closed: Option<&str>, disturbed: bool) -> Archive {
    let channels = [(0..3, Unit::PaAbs), (1..5, Unit::KgS)];
    let mut sensors = Vec::new();
    let mut events = Vec::new();
    for (nodes, unit) in channels {
        for node in nodes {
            let id = sensor_id(NODES[node], unit);
            sensors.push(Sensor {
                id: id.clone(),
                location: NODES[node].into(),
                unit,
                provenance: Provenance::Synthetic {
                    generator: "d02-multiloop/v1".into(),
                    seed: 0,
                },
                cadence: None,
            });
            for i in 0..PROFILE.len() {
                let expected = truth(i, closed);
                let (mut value, uncertainty_stddev) = if unit == Unit::PaAbs {
                    (expected.pressures[node], 30.0)
                } else {
                    (expected.injections[node], 0.005)
                };
                let mut quality = Quality::Good;
                if disturbed {
                    quality = match (unit, i, node) {
                        (Unit::PaAbs, 5..=7, _) | (Unit::KgS, 13, 4) => Quality::Missing,
                        (Unit::PaAbs, 3, 1) | (Unit::KgS, 14, 1) => Quality::Bad,
                        _ => Quality::Good,
                    };
                    if unit == Unit::PaAbs {
                        value += ((7 * i + 11 * node) % 25) as f64 - 12.0;
                        if node == 2 && i >= 8 {
                            value += 900.0;
                        }
                    }
                }
                events.push(Event {
                    id: format!("{id}-{i}"),
                    sensor: id.clone(),
                    measured_utc_ms: i as i64 * STEP,
                    received_utc_ms: i as i64 * STEP,
                    revision: 1,
                    quality,
                    value: (quality != Quality::Missing).then_some(value),
                    uncertainty_stddev,
                    window_start_utc_ms: None,
                    civil: None,
                });
            }
        }
    }
    Archive {
        schema_version: SCHEMA_VERSION.into(),
        source: "D02 synthetic coupled loops".into(),
        window_start_utc_ms: 0,
        window_end_utc_ms: PROFILE.len() as i64 * STEP,
        replay_end_utc_ms: PROFILE.len() as i64 * STEP,
        civil_clock: None,
        sensors,
        events,
    }
}

fn assert_close(actual: f64, expected: f64, tolerance: f64, label: &str) {
    assert!(
        (actual - expected).abs() < tolerance,
        "{label}: expected {expected}, got {actual}, tolerance {tolerance}"
    );
}

fn check_hydraulics(
    state: &MeshState,
    expected: &Truth,
    reversed: bool,
    closed: Option<&str>,
    factor: f64,
) {
    assert_eq!(state.pressures_pa_abs.len(), NODES.len());
    assert_eq!(
        state.flows_kg_s.len(),
        PIPES.len() - usize::from(closed.is_some())
    );
    let mut outflow = [0.0; 5];
    for (index, (id, from, to, k)) in PIPES.into_iter().enumerate() {
        if closed == Some(id) {
            assert!(!state.flows_kg_s.contains_key(id));
            continue;
        }
        let reported = state.flows_kg_s[id].value;
        let q = if reversed { -reported } else { reported };
        assert_close(q, expected.flows[index], 1e-8, id);
        outflow[from] += q;
        outflow[to] -= q;
        let p_from = state.pressures_pa_abs[NODES[from]].value;
        let p_to = state.pressures_pa_abs[NODES[to]].value;
        assert_close(
            p_from.powi(2) - p_to.powi(2),
            factor * k * q * q.abs(),
            0.1,
            id,
        );
    }
    for (node, (q, injection)) in NODES
        .into_iter()
        .zip(outflow.into_iter().zip(expected.injections))
    {
        assert_close(q, injection, 1e-10, node);
    }
    assert_close(
        state.slack_injection_kg_s.value,
        expected.injections[0],
        1e-8,
        "slack A",
    );
    assert_close(
        state.max_nodal_residual_kg_s,
        0.0,
        1e-10,
        "reported nodal residual",
    );
    assert_close(
        state.max_pipe_residual_pa2,
        0.0,
        0.1,
        "reported pipe residual",
    );
}

#[test]
fn exact_coupled_cycles_reconstruct_hidden_state_with_signed_flows() {
    let first = truth(0, None);
    let turning = truth(9, None);
    assert_ne!(first.injections[0], turning.injections[0]);
    assert!(first.flows[3] > 0.0 && turning.flows[3] < 0.0);
    assert!(first.flows[5] < 0.0 && turning.flows[5] > 0.0);
    assert_eq!(truth(7, None).flows[3], 0.0);
    assert_eq!(truth(2, None).flows[5], 0.0);
    for (reversed, closed) in [(false, None), (true, None), (false, Some("bc"))] {
        let (network, model) = fixture(reversed, closed);
        let estimator = MeshEstimator::new(&network, model, OPTIONS).unwrap();
        let mut replay = Replay::new(archive(closed, false)).unwrap();
        for i in 0..PROFILE.len() {
            replay.advance_to(i as i64 * STEP).unwrap();
            let result = estimator.estimate(&replay, SNAPSHOT).unwrap();
            let state = result
                .state
                .unwrap_or_else(|| panic!("step {i}: {:?}", result.issues));
            let expected = truth(i, closed);
            assert!(expected.flows[..3].iter().all(|q| q.abs() > 0.5));
            for (node, p) in NODES.into_iter().zip(expected.pressures) {
                assert_close(state.pressures_pa_abs[node].value, p, 1e-5, node);
            }
            check_hydraulics(&state, &expected, reversed, closed, 1.0);
        }
    }
    let (network, model) = fixture(false, Some("de"));
    assert!(MeshEstimator::new(&network, model, OPTIONS).is_err());
}

#[derive(Default)]
struct Score {
    refused: Vec<usize>,
    samples: usize,
    covered: usize,
    max_error: f64,
    common_error: f64,
}

impl Score {
    fn record(&mut self, estimated: Value, expected: f64) {
        let error = (estimated.value - expected).abs();
        let width = estimated.nominal_95_half_width;
        assert!(error.is_finite() && width.is_finite() && width > 0.0);
        self.samples += 1;
        self.covered += usize::from(error <= width);
        self.max_error = self.max_error.max(error);
    }
}

#[test]
fn disturbed_multiloop_replay_retains_gaps_bias_diagnostics_and_hidden_accuracy() {
    let (network, model) = fixture(false, None);
    let estimator = MeshEstimator::new(&network, model, OPTIONS).unwrap();
    let mut replay = Replay::new(archive(None, true)).unwrap();
    let mut scores = [Score::default(), Score::default()];
    let mut previous: Option<[f64; 2]> = None;
    let mut common = 0;
    let mut persistence = 0.0;
    for i in 0..PROFILE.len() {
        replay.advance_to(i as i64 * STEP).unwrap();
        let expected = truth(i, None);
        let targets = [expected.pressures[3], expected.pressures[4]];
        let mut current = [None, None];
        for (index, method) in [SNAPSHOT, WINDOW].into_iter().enumerate() {
            let report = estimator.estimate(&replay, method).unwrap();
            let score = &mut scores[index];
            if i == 3 {
                assert_eq!(report.excluded_sensors, ["p-B"]);
            }
            if method == WINDOW && matches!(i, 5..=7) {
                assert_eq!(report.pressure_age_ms, Some((i - 4) as u64 * STEP as u64));
                let issue = if i == 7 {
                    Issue::PressureStale
                } else {
                    Issue::HistoricalPressure
                };
                assert!(report.issues.contains(&issue));
            }
            if method == SNAPSHOT && matches!(i, 4 | 8) {
                assert_eq!(report.issues.contains(&Issue::PressureConflict), i == 8);
                assert_eq!(report.issues.contains(&Issue::WideInterval), i == 8);
            }
            if matches!(i, 13 | 14) {
                assert!(report.issues.contains(&Issue::FlowMissing));
            }
            let Some(state) = report.state else {
                score.refused.push(i);
                continue;
            };
            check_hydraulics(&state, &expected, false, None, 1.0);
            let hidden = ["D", "E"].map(|node| state.pressures_pa_abs[node]);
            for (estimate, target) in hidden.into_iter().zip(targets) {
                score.record(estimate, target);
            }
            current[index] = Some(hidden.map(|value| value.value));
        }
        if let (Some(last), [Some(snapshot), Some(window)]) = (previous, current) {
            for j in 0..targets.len() {
                common += 1;
                persistence += (last[j] - targets[j]).abs();
                scores[0].common_error += (snapshot[j] - targets[j]).abs();
                scores[1].common_error += (window[j] - targets[j]).abs();
            }
        }
        if current[0].is_some() {
            previous = current[0];
        }
    }
    assert_eq!(scores[0].refused, [5, 6, 7, 13, 14]);
    assert_eq!(scores[1].refused, [7, 13, 14]);
    assert_eq!(common, 20);
    for (score, maximum) in scores.iter().zip([250.0, 350.0]) {
        let coverage = score.covered as f64 / score.samples as f64;
        eprintln!(
            "D02-MULTILOOP samples={} refused={:?} max_error_pa={} coverage={} common_mae_pa={} persistence_mae_pa={}",
            score.samples,
            score.refused,
            score.max_error,
            coverage,
            score.common_error / common as f64,
            persistence / common as f64,
        );
        assert!(score.max_error < maximum);
        assert!(coverage >= 0.90);
        assert!(score.common_error < persistence);
    }
}
