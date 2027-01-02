//! Holdout 97. The independent physical and refinement verdicts belong to score.py.
#[path = "support/acoustics.rs"]
pub mod acoustics;
#[path = "support/holdout97.rs"]
mod holdout97;

use gazflow_core::network::Element;
use holdout97::{INPUTS, Trial};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

#[test]
fn registered_networks_match_travel_distances_and_areas() {
    assert_eq!(
        format!("{:x}", Sha256::digest(INPUTS.as_bytes())),
        "3c514b033359de9051e12976dcca22f60dbf0dce545ca8521fe00335b341f958"
    );
    assert_eq!(INPUTS.lines().count(), 9);
    for line in INPUTS.lines() {
        let trial: Trial = serde_json::from_str(line).unwrap();
        let mut net = BTreeMap::<&str, f64>::new();
        for element in &trial.network.elements {
            let Element::Pipe {
                link,
                length_m,
                diameter_m,
                ..
            } = element
            else {
                panic!("unexpected device")
            };
            let span = trial.x[&link.to] - trial.x[&link.from];
            assert_eq!(length_m.metres(), span as f64 * 12.5);
            let d2 = diameter_m.metres().powi(2);
            *net.entry(&link.from).or_default() += d2;
            *net.entry(&link.to).or_default() -= d2;
        }
        assert_eq!(net.len(), trial.network.nodes.len());
        assert!(net["s"] > 0. && (net["s"] + net["t"]).abs() < 1e-14);
        for (node, residual) in net {
            assert!(matches!(node, "s" | "t") || residual.abs() < 1e-14);
        }
        let schedule = trial.schedule();
        for [time_s, demand] in &trial.knots {
            let conditions = schedule.sample(*time_s).unwrap();
            assert_eq!(conditions.pressure_pa_abs["s"].pascals(), 3e6);
            assert_eq!(conditions.mass_injection_kg_s["t"].kg_per_second(), -demand);
        }
    }
}

#[test]
#[ignore = "18 reserved solves, use the validation profile and holdout97/score.py"]
fn emit_matched_networks() {
    for hz in [16, 32] {
        for line in INPUTS.lines() {
            let trial: Trial = serde_json::from_str(line).unwrap();
            println!("\nH97 {}", trial.record(hz));
        }
    }
}
