//! Independent R17 timing and observability checks. No hydraulic solution is used.

use gazflow_core::network::Network;
use gazflow_study::pig_tracking::{BranchObservation, Outcome, SpeedInterval, TrackingPlan, track};
use serde_json::json;

fn network(branch: bool) -> Network {
    // The second pipe points against the itinerary.
    let mut value = json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"junction","kind":"interior","elevation_m":0.0},
            {"id":"receiver","kind":"exit","elevation_m":0.0}
        ],
        "edges":[
            {"id":"first","kind":"pipe","from":"a","to":"junction",
             "length_m":4000.0,"diameter_m":0.5,"roughness_m":0.0},
            {"id":"second","kind":"pipe","from":"receiver","to":"junction",
             "length_m":8000.0,"diameter_m":0.5,"roughness_m":0.0}
        ]
    });
    if branch {
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"other","kind":"exit","elevation_m":0.0}));
        value["edges"].as_array_mut().unwrap().push(
            json!({"id":"branch","kind":"pipe","from":"junction","to":"other",
                "length_m":1000.0,"diameter_m":0.5,"roughness_m":0.0}),
        );
    }
    serde_json::from_value(value).unwrap()
}

fn plan(segments: &[(f64, f64)]) -> TrackingPlan {
    TrackingPlan {
        launch_node: "a".into(),
        first_pipe: "first".into(),
        receiver_node: "receiver".into(),
        speeds: segments
            .iter()
            .map(|&(until_s, speed_m_s)| SpeedInterval { until_s, speed_m_s })
            .collect(),
        observations: vec![],
    }
}

fn passage(time_s: f64, incoming: &str, outgoing: &str) -> BranchObservation {
    BranchObservation {
        time_s,
        node: "junction".into(),
        incoming_pipe: incoming.into(),
        outgoing_pipe: outgoing.into(),
    }
}

#[test]
fn r17_twelve_km_at_two_metres_per_second() {
    let report = track(&network(false), &plan(&[(3400.0, 2.0), (7000.0, 2.0)])).unwrap();
    assert_eq!(report.outcome, Outcome::Received);
    assert_eq!(report.positions.len(), 4);
    for (p, (time, offset, distance)) in report.positions.iter().zip([
        (0.0, 0.0, 0.0),
        (2000.0, 4000.0, 4000.0),
        (3400.0, 5200.0, 6800.0),
        (6000.0, 0.0, 12000.0),
    ]) {
        assert_eq!(
            (p.time_s, p.offset_m, p.distance_m),
            (time, offset, distance)
        );
    }
    assert_eq!(
        report.positions.last().unwrap().node.as_deref(),
        Some("receiver")
    );
}

#[test]
fn pause_and_two_inversions_retrace_without_resetting_distance() {
    let report = track(
        &network(false),
        &plan(&[(2500.0, 2.0), (2600.0, 0.0), (4600.0, -1.0), (10000.0, 2.0)]),
    )
    .unwrap();
    let times: Vec<_> = report.positions.iter().map(|p| p.time_s).collect();
    assert_eq!(
        times,
        [0.0, 2000.0, 2500.0, 2600.0, 3600.0, 4600.0, 5100.0, 9100.0]
    );
    assert_eq!(report.positions[2].offset_m, report.positions[3].offset_m);
    assert_eq!(report.positions[5].offset_m, 3000.0);
    assert_eq!(report.positions.last().unwrap().distance_m, 16000.0);
    assert_eq!(report.outcome, Outcome::Received);
}

#[test]
fn reversal_exactly_at_junction_needs_no_choice() {
    let result = track(
        &network(true),
        &plan(&[(2000.0, 2.0), (2100.0, 0.0), (2125.0, -2.0)]),
    )
    .unwrap();
    assert_eq!(result.outcome, Outcome::Horizon);
    let last = result.positions.last().unwrap();
    assert_eq!(
        (last.pipe.as_str(), last.offset_m, last.distance_m),
        ("first", 3950.0, 4050.0)
    );
}

#[test]
fn destination_and_inexact_or_wrong_direction_observations_do_not_disambiguate() {
    let mut net = network(true);
    for obs in [
        vec![],
        vec![passage(1999.0, "first", "second")],
        vec![passage(2001.0, "first", "second")],
        vec![passage(2000.0, "second", "first")],
    ] {
        net.elements.reverse();
        let mut input = plan(&[(7000.0, 2.0)]);
        input.observations = obs;
        let result = track(&net, &input).unwrap();
        assert_eq!(
            result.outcome,
            Outcome::Ambiguous {
                candidates: vec!["branch".into(), "second".into()]
            }
        );
        assert_eq!(result.positions.last().unwrap().time_s, 2000.0);
        assert!(result.used_observations.is_empty());
    }
}

#[test]
fn returning_through_a_tee_requires_new_evidence() {
    let mut input = plan(&[(2500.0, 2.0), (4000.0, -2.0)]);
    input.observations.push(passage(2000.0, "first", "second"));
    let net = network(true);
    let result = track(&net, &input).unwrap();
    assert_eq!(
        result.outcome,
        Outcome::Ambiguous {
            candidates: vec!["branch".into(), "first".into()]
        }
    );
    assert_eq!(result.positions.last().unwrap().time_s, 3000.0);
    assert_eq!(result.used_observations, [0]);
    input.observations.push(passage(3000.0, "second", "first"));
    let result = track(&net, &input).unwrap();
    assert_eq!(result.outcome, Outcome::Horizon);
    assert_eq!(result.used_observations, [0, 1]);
    assert_eq!(result.positions.last().unwrap().offset_m, 2000.0);
}

#[test]
fn stop_at_unmodelled_equipment_or_a_dead_end() {
    let mut net = network(false);
    net.elements[1] = serde_json::from_value(
        json!({"kind":"valve","id":"valve","from":"junction","to":"receiver"}),
    )
    .unwrap();
    let input = plan(&[(8000.0, 2.0)]);
    assert_eq!(
        track(&net, &input).unwrap().outcome,
        Outcome::Unsupported {
            element: "valve".into()
        }
    );
    let mut other = input;
    other.observations.push(passage(2000.0, "first", "branch"));
    let result = track(&network(true), &other).unwrap();
    assert_eq!(result.outcome, Outcome::DeadEnd);
    assert_eq!(result.positions.last().unwrap().time_s, 2500.0);
}

#[test]
fn invalid_topology_clock_route_or_evidence_are_rejected() {
    let mut net = network(true);
    for speeds in [
        vec![],
        vec![(0.0, 1.0)],
        vec![(3000.0, 2.0), (3000.0, 1.0)],
        vec![(1.0, -1.0)],
        vec![(f64::INFINITY, 1.0)],
        vec![(1.0, f64::NAN)],
        vec![(1.0, 0.0), (2.0, f64::MAX)],
    ] {
        assert!(track(&net, &plan(&speeds)).is_err());
    }
    let input = plan(&[(7000.0, 2.0)]);
    for (incoming, outgoing) in [("first", "first"), ("first", "missing")] {
        let mut bad = input.clone();
        bad.observations.push(passage(2000.0, incoming, outgoing));
        assert!(track(&net, &bad).is_err());
    }
    let mut bad = input.clone();
    bad.first_pipe = "second".into();
    assert!(track(&net, &bad).is_err());
    bad = input.clone();
    bad.observations = vec![
        passage(2000.0, "first", "second"),
        passage(2000.0, "first", "branch"),
    ];
    assert!(track(&net, &bad).is_err());
    net.elements[0].link_mut().id = "second".into();
    assert!(track(&net, &input).is_err());
}

#[test]
fn three_segments_with_a_loop_stop_before_repeated_traversal() {
    let mut net = network(true);
    net.elements.push(
        serde_json::from_value(json!({
            "kind":"pipe","id":"return","from":"receiver","to":"a",
            "length_m":1000.0,"diameter_m":0.5,"roughness_m":0.0
        }))
        .unwrap(),
    );
    let mut input = plan(&[(9000.0, 2.0)]);
    input.receiver_node = "other".into();
    input.observations.push(passage(2000.0, "first", "second"));
    let result = track(&net, &input).unwrap();
    assert_eq!(result.outcome, Outcome::Cycle);
    assert_eq!(result.positions.last().unwrap().time_s, 6500.0);
}

#[test]
fn pressure_interval_and_odometer_mean_are_not_interchangeable() {
    // Lima et al., Sensors 17 (2017), section 6. The odometer and the pressure
    // transducers do not even report the same distance. This is a sensitivity
    // check using their rounded average, not independent validation.
    let mut net = network(false);
    let mut input = plan(&[(14.0, 0.45)]);
    net.elements[0] = serde_json::from_value(json!({
        "kind":"pipe","id":"first","from":"a","to":"junction",
        "length_m":5.90,"diameter_m":0.5,"roughness_m":0.0
    }))
    .unwrap();
    input.receiver_node = "junction".into();
    let result = track(&net, &input).unwrap();
    assert_eq!(result.outcome, Outcome::Received);
    let error = result.positions.last().unwrap().time_s - 13.6;
    assert!((error + 22.0 / 45.0).abs() < 1e-12);
}
