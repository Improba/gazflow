//! A one-node certificate for the rejected, bounded initial GasLib-4197 timing fixture.

#[path = "../benches/support/passive_case.rs"]
mod passive_case;

use gazflow_core::network::Element;
use gazflow_io::{v2::gaslib, workspace};
use passive_case::{check_prescribed_pressure_bounds, original_passive_case};

#[test]
fn original_gaslib4197_is_rejected_before_timing() {
    let dir = workspace::data_dir();
    let raw = gaslib::load_network(
        &dir.join("GasLib-4197.net"),
        Some(&dir.join("GasLib-4197.cs")),
    )
    .unwrap();
    let incident: Vec<_> = raw
        .network
        .elements
        .iter()
        .filter(|edge| edge.link().from == "sink_178" || edge.link().to == "sink_178")
        .collect();
    assert!(
        matches!(incident.as_slice(), [Element::Regulator { link, .. }] if link.id == "controlValve_28")
    );

    let (network, conditions) = original_passive_case("GasLib-4197");
    assert!(!network.elements.iter().any(|edge| {
        let link = edge.link();
        link.from == "sink_178" || link.to == "sink_178"
    }));
    assert!(!conditions.mass_injection_kg_s.contains_key("sink_178"));
    let conflict = check_prescribed_pressure_bounds(&network, &conditions).unwrap_err();
    assert_eq!(conflict.node, "sink_178");
    assert_eq!(conflict.prescribed.pascals(), 6_000_000.0);
    assert!((conflict.bound.pascals() - 4_701_325.0).abs() < 1e-8);
    assert!(conflict.is_maximum);
}
