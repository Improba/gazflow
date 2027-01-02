//! Constant boundary transfer protocol in validation/holdout97/constant-boundaries.md.
#[path = "support/acoustics.rs"]
#[allow(dead_code)]
mod acoustics;

use acoustics::Case;
use gazflow_core::transient::{BoundaryKnot, BoundarySchedule, Transition};
use serde_json::json;

fn check(pressure: f64, edges: &[(&str, f64, f64)]) {
    let dt = 0.125;
    let end = 73. * dt;
    let case = Case {
        pipes: edges
            .iter()
            .map(|&(id, l, d)| (id.to_owned(), (l, d)))
            .collect(),
        loads: vec![vec![0., 0., 0., 0.], vec![end, -0.5, 0.125, -0.25]],
    };
    let network = case.network();
    let knots = case.loads.iter().map(|row| BoundaryKnot {
        time_s: row[0],
        transition: Transition::Linear,
        conditions: serde_json::from_value(json!({
            "pressure_pa_abs": {"s": pressure},
            "mass_injection_kg_s": {"a": row[1], "b": row[2], "c": row[3]}
        }))
        .unwrap(),
    });
    let plan = BoundarySchedule::new(knots.collect()).unwrap();
    let run = acoustics::replay(&network, &plan, end, 25., dt, 73).unwrap();
    acoustics::checked_rows(&case, &network, &run, 25., dt);
    let mut old_misses = 0;
    for sample in &run.series.samples {
        let w = sample.time_s / end;
        let old = (1. - w) * pressure + w * pressure;
        old_misses += usize::from(old != pressure);
        let state = &sample.values.state;
        assert_eq!(state.pressure_pa_abs["s"].to_bits(), pressure.to_bits());
        let qa = state.pipes["ja"].last().unwrap().mass_flow_kg_s;
        assert!((qa - 0.5 * w).abs() <= 1e-8);
    }
    assert!(old_misses > 0);
    println!("fixed {pressure} Pa, previous expression missed {old_misses}/73 endpoints");
}

#[test]
fn asymmetric_tree() {
    check(
        4_121_559.,
        &[
            ("sj", 375., 0.62),
            ("ja", 175., 0.41),
            ("jk", 225., 0.56),
            ("kb", 300., 0.39),
            ("kc", 125., 0.27),
        ],
    );
}

#[test]
fn bridged_mesh() {
    check(
        5_351_111.,
        &[
            ("sj", 225., 0.44),
            ("sk", 400., 0.73),
            ("jk", 175., 0.35),
            ("ja", 150., 0.52),
            ("kb", 325., 0.31),
            ("kc", 250., 0.43),
        ],
    );
}
