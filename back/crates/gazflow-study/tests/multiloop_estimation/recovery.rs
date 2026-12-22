//! Pressure recovery protocol: docs/science/validation/estimation54/protocole.md.
use super::*;
use std::time::Instant;

const FACTOR: f64 = 100.0;
const AVAILABLE: [usize; 4] = [0, 4, 9, 14];

fn setup(reversed: bool, closed: Option<&str>, disturbed: bool) -> (Network, MeshModel, Archive) {
    let (network, mut model) = fixture(reversed, closed);
    for k in model.pipe_coefficients.values_mut() {
        *k *= FACTOR;
    }
    model.pressure_sensors.insert("D".into(), "p-D".into());
    let mut data = archive(closed, false);
    data.sensors.push(Sensor {
        id: "p-D".into(),
        location: "D".into(),
        unit: Unit::PaAbs,
        provenance: Provenance::Synthetic {
            generator: "d02-multiloop/recovery".into(),
            seed: 0,
        },
        cadence: None,
    });
    let template = data
        .events
        .iter()
        .filter(|e| e.sensor == "p-A")
        .cloned()
        .collect::<Vec<_>>();
    data.events.extend(template.into_iter().map(|mut e| {
        e.sensor = "p-D".into();
        e.id = e.id.replace("p-A", "p-D");
        e
    }));
    for e in &mut data.events {
        let i = (e.measured_utc_ms / STEP) as usize;
        let (kind, node) = e.sensor.split_once('-').unwrap();
        let j = NODES.iter().position(|&n| n == node).unwrap();
        let expected = scaled_truth(i, closed, FACTOR);
        let mut measured = if kind == "p" {
            expected.pressures[j]
        } else {
            expected.injections[j]
        };
        if disturbed {
            measured += if kind == "p" {
                ((7 * i + 11 * j) % 25) as f64 - 12.0
            } else {
                0.001 * (((i + 3 * j) % 5) as f64 - 2.0)
            };
            match (e.sensor.as_str(), i) {
                ("p-C", 5) => e.received_utc_ms += 1_000,
                ("p-A", 6) => e.quality = Quality::Suspect,
                ("p-B", 7) => e.window_start_utc_ms = Some(e.measured_utc_ms - 60_000),
                ("p-D", 8) => measured += 900.0,
                _ => {}
            }
        }
        if !disturbed || !AVAILABLE.contains(&i) {
            match e.sensor.as_str() {
                "q-B" => e.quality = Quality::Missing,
                "q-C" if disturbed => e.quality = Quality::Bad,
                "q-C" => e.quality = Quality::Missing,
                _ => {}
            }
        }
        e.value = (e.quality != Quality::Missing).then_some(measured);
    }
    (network, model, data)
}

#[test]
fn recovers_two_injections_on_coupled_loops_and_after_closure() {
    for (reverse, closed) in [(false, None), (true, None), (false, Some("bc"))] {
        let (network, model, data) = setup(reverse, closed, false);
        let estimator = MeshEstimator::new(&network, model, OPTIONS).unwrap();
        let mut replay = Replay::new(data).unwrap();
        for i in 0..PROFILE.len() {
            replay.advance_to(i as i64 * STEP).unwrap();
            let expected = scaled_truth(i, closed, FACTOR);
            let report = estimator.estimate_with_pressure_recovery(&replay).unwrap();
            let state = report
                .estimate
                .state
                .as_ref()
                .unwrap_or_else(|| panic!("step {i}: {report:?}"));
            assert!(report.estimate.issues.contains(&Issue::FlowMissing));
            assert_eq!(report.estimate.excluded_sensors, ["q-B", "q-C"]);
            assert_eq!(report.checked_nodes, BTreeSet::from(["D".into()]));
            assert_eq!(report.recovered_injections_kg_s.len(), 2);
            for (j, node) in NODES.iter().enumerate() {
                assert_close(
                    state.pressures_pa_abs[*node].value,
                    expected.pressures[j],
                    1e-5,
                    node,
                );
                if matches!(*node, "B" | "C") {
                    let recovered = report.recovered_injections_kg_s[*node];
                    assert_close(recovered.value, expected.injections[j], 1e-8, node);
                    assert!(recovered.nominal_95_half_width > 0.0);
                }
            }
            check_hydraulics(state, &expected, reverse, closed, FACTOR);
        }
    }
}

#[derive(Default)]
struct Comparison {
    score: Score,
    baseline_error: f64,
    width: f64,
}

impl Comparison {
    fn record(&mut self, estimated: Value, actual: f64, held: f64) {
        self.score.record(estimated, actual);
        self.score.common_error += (estimated.value - actual).abs();
        self.baseline_error += (held - actual).abs();
        self.width += estimated.nominal_95_half_width;
    }

    fn check(&self, unit: &str, count: usize, maximum: f64) {
        let n = self.score.samples as f64;
        let coverage = self.score.covered as f64 / n;
        eprintln!(
            "D02-RECOVERY unit={unit} count={n} mae={} hold_mae={} max={} coverage={coverage} mean_half_width={}",
            self.score.common_error / n,
            self.baseline_error / n,
            self.score.max_error,
            self.width / n
        );
        assert_eq!(self.score.samples, count);
        assert!(self.score.common_error < self.baseline_error);
        assert!(self.score.max_error < maximum);
        assert!(coverage >= 0.9);
    }
}

#[test]
fn disturbed_series_beats_holding_last_available_values_and_rejects_conflict() {
    let (network, model, data) = setup(false, None, true);
    let estimator = MeshEstimator::new(&network, model, OPTIONS).unwrap();
    let mut replay = Replay::new(data).unwrap();
    let mut previous = None;
    let mut injections = Comparison::default();
    let mut pressure = Comparison::default();
    let mut elapsed = std::time::Duration::ZERO;
    for i in 0..PROFILE.len() {
        let now = i as i64 * STEP;
        replay.advance_to(now).unwrap();
        let ordinary = estimator.estimate(&replay, SNAPSHOT).unwrap();
        let start = Instant::now();
        let report = estimator.estimate_with_pressure_recovery(&replay).unwrap();
        elapsed += start.elapsed();
        if AVAILABLE.contains(&i) {
            assert_eq!(report.estimate, ordinary);
            assert!(report.recovered_injections_kg_s.is_empty());
            let measured = ["q-B", "q-C"].map(|id| replay.reading(id, now).unwrap().value.unwrap());
            previous = Some((
                measured,
                ordinary.state.unwrap().pressures_pa_abs["E"].value,
            ));
            continue;
        }
        assert!(ordinary.state.is_none());
        assert!(estimator.estimate(&replay, WINDOW).unwrap().state.is_none());
        if (5..=8).contains(&i) {
            assert!(report.estimate.state.is_none());
            assert!(report.recovered_injections_kg_s.is_empty());
            if i == 8 {
                assert_eq!(report.conflicting_nodes, BTreeSet::from(["D".into()]));
                assert!(report.estimate.issues.contains(&Issue::PressureConflict));
            } else {
                let missing = ["C", "A", "B"][i - 5];
                assert_eq!(report.unanchored_nodes, BTreeSet::from([missing.into()]));
                assert!(
                    report
                        .estimate
                        .issues
                        .contains(&Issue::PressureAnchorMissing)
                );
                assert!(
                    report
                        .estimate
                        .excluded_sensors
                        .contains(&format!("p-{missing}"))
                );
                assert_eq!(
                    report.estimate.issues.contains(&Issue::PressureSuspect),
                    i == 6
                );
            }
            continue;
        }
        let state = report
            .estimate
            .state
            .as_ref()
            .unwrap_or_else(|| panic!("step {i}: {report:?}"));
        let (held_q, held_p) = previous.unwrap();
        let truth = scaled_truth(i, None, FACTOR);
        for (j, node) in ["B", "C"].into_iter().enumerate() {
            let actual = truth.injections[j + 1];
            injections.record(report.recovered_injections_kg_s[node], actual, held_q[j]);
        }
        pressure.record(state.pressures_pa_abs["E"], truth.pressures[4], held_p);
        assert!(state.max_nodal_residual_kg_s < 1e-10);
        assert!(state.max_pipe_residual_pa2 < 0.1);
    }
    eprintln!(
        "D02-RECOVERY mean_us={}",
        elapsed.as_secs_f64() * 1e6 / PROFILE.len() as f64
    );
    injections.check("kg/s", 16, 0.5);
    pressure.check("Pa", 8, 250.0);
}

#[test]
fn no_substitution_when_a_boundary_is_absent_or_nonphysical() {
    let (network, mut model, mut data) = setup(false, None, false);
    for e in &mut data.events {
        if e.sensor == "p-A" && e.measured_utc_ms == 0 {
            e.uncertainty_stddev = e.value.unwrap();
        }
    }
    let replay = Replay::new(data).unwrap();
    let estimator = MeshEstimator::new(&network, model.clone(), OPTIONS).unwrap();
    let report = estimator.estimate_with_pressure_recovery(&replay).unwrap();
    assert!(
        report
            .estimate
            .issues
            .contains(&Issue::InvalidHydraulicState)
    );
    assert!(report.estimate.state.is_none());
    assert!(report.recovered_injections_kg_s.is_empty());

    model.pressure_sensors.remove("B");
    let estimator = MeshEstimator::new(&network, model, OPTIONS).unwrap();
    let report = estimator.estimate_with_pressure_recovery(&replay).unwrap();
    assert_eq!(report.unanchored_nodes, BTreeSet::from(["B".into()]));
    assert!(
        report
            .estimate
            .issues
            .contains(&Issue::PressureAnchorMissing)
    );
    assert!(report.estimate.state.is_none());
}

#[test]
fn equal_boundary_pressures_preserve_uncertainty_through_reversal() {
    let (mut network, mut model, mut data) = setup(false, None, false);
    network.nodes.truncate(2);
    network.elements.truncate(1);
    model.injection_sensors.retain(|node, _| node == "B");
    model
        .pressure_sensors
        .retain(|node, _| node == "A" || node == "B");
    model.pipe_coefficients.retain(|id, _| id == "ab");
    let p = 6_000_000.0_f64;
    let sigma = 30.0;
    let k = model.pipe_coefficients["ab"];
    for e in &mut data.events {
        if e.sensor == "p-B" && e.measured_utc_ms == 0 {
            e.value = Some(p);
        }
    }
    let estimator = MeshEstimator::new(&network, model, OPTIONS).unwrap();
    let replay = Replay::new(data).unwrap();
    let report = estimator.estimate_with_pressure_recovery(&replay).unwrap();
    assert!(report.checked_nodes.is_empty());
    let state = report.estimate.state.unwrap();
    // The increase of either pressure gives the larger displacement at q=0.
    let width = 1.96 * 2.0 * ((2.0 * p * sigma + sigma * sigma) / k).sqrt();
    for q in [
        state.flows_kg_s["ab"],
        state.slack_injection_kg_s,
        report.recovered_injections_kg_s["B"],
    ] {
        assert_eq!(q.value, 0.0);
        assert_close(q.nominal_95_half_width, width, 1e-12, "zero flow interval");
    }
}

#[test]
fn distant_boundary_recovers_terminal_injection_through_hidden_junction() {
    // Separate case: move D's pressure gauge to E, restore both interior
    // meters, lose the terminal meter and keep D's pressure hidden.
    let (network, mut model, mut data) = setup(false, None, false);
    model.pressure_sensors.remove("D");
    model.pressure_sensors.insert("E".into(), "p-E".into());
    let sensor = data.sensors.iter_mut().find(|s| s.id == "p-D").unwrap();
    sensor.id = "p-E".into();
    sensor.location = "E".into();
    for e in &mut data.events {
        let expected = scaled_truth((e.measured_utc_ms / STEP) as usize, None, FACTOR);
        match e.sensor.as_str() {
            "p-D" => {
                e.sensor = "p-E".into();
                e.id = e.id.replace("p-D", "p-E");
                e.value = Some(expected.pressures[4]);
            }
            "q-B" | "q-C" => {
                e.quality = Quality::Good;
                e.value = Some(expected.injections[if e.sensor == "q-B" { 1 } else { 2 }]);
            }
            "q-E" => {
                e.quality = Quality::Missing;
                e.value = None;
            }
            _ => {}
        }
    }
    let estimator = MeshEstimator::new(&network, model, OPTIONS).unwrap();
    let mut replay = Replay::new(data).unwrap();
    for i in 0..PROFILE.len() {
        replay.advance_to(i as i64 * STEP).unwrap();
        let report = estimator.estimate_with_pressure_recovery(&replay).unwrap();
        let state = report
            .estimate
            .state
            .as_ref()
            .unwrap_or_else(|| panic!("step {i}: {report:?}"));
        let expected = scaled_truth(i, None, FACTOR);
        assert_eq!(
            report.checked_nodes,
            BTreeSet::from(["B".into(), "C".into()])
        );
        assert_eq!(report.recovered_injections_kg_s.len(), 1);
        assert_close(
            report.recovered_injections_kg_s["E"].value,
            expected.injections[4],
            1e-8,
            "q-E",
        );
        assert_close(
            state.pressures_pa_abs["D"].value,
            expected.pressures[3],
            1e-5,
            "p-D",
        );
        check_hydraulics(state, &expected, false, None, FACTOR);
    }
}
