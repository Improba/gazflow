use std::collections::BTreeMap;

use gazflow_core::{
    network::{Bounds, Element, Link, Network, Node, NodeKind, SimulationConditions},
    units::{Length, Pressure},
};

fn distance(value: f64) -> Length {
    Length::from_metres(value).unwrap()
}

fn node(id: &str, kind: NodeKind) -> Node {
    Node {
        id: id.into(),
        kind,
        elevation_m: 0.0,
        coordinates: None,
        pressure_bounds_pa_abs: Bounds::default(),
        mass_flow_bounds_kg_s: Bounds::default(),
    }
}

fn network() -> Network {
    Network {
        nodes: vec![
            node("source", NodeKind::Entry),
            node("sink", NodeKind::Exit),
        ],
        elements: vec![Element::Pipe {
            link: Link {
                id: "pipe".into(),
                from: "source".into(),
                to: "sink".into(),
                mass_flow_bounds_kg_s: Bounds::default(),
            },
            length_m: distance(500.0),
            diameter_m: distance(0.4),
            roughness_m: distance(0.0002),
            pressure_max_pa_abs: None,
            heat_transfer_w_m2_k: None,
        }],
        gas_sources: BTreeMap::new(),
    }
}

#[test]
fn invalid_lengths_ids_and_endpoints_name_the_exact_object_and_field() {
    let mut invalid = network();
    let Element::Pipe { length_m, .. } = &mut invalid.elements[0] else {
        unreachable!()
    };
    *length_m = distance(0.0);
    let error = invalid.validate().unwrap_err();
    assert_eq!((error.object.as_str(), error.field), ("pipe", "length_m"));

    let mut duplicate = network();
    duplicate.elements[0].link_mut().id = "source".into();
    let error = duplicate.validate().unwrap_err();
    assert_eq!((error.object.as_str(), error.field), ("source", "id"));

    let mut looped = network();
    looped.elements[0].link_mut().to = "source".into();
    let error = looped.validate().unwrap_err();
    assert_eq!((error.object.as_str(), error.field), ("pipe", "to"));
    assert!(error.message.contains("self-loop"));

    let mut unknown = network();
    unknown.elements[0].link_mut().to = "absent".into();
    let error = unknown.validate().unwrap_err();
    assert_eq!((error.object.as_str(), error.field), ("pipe", "to"));
    assert!(error.message.contains("absent"));
}

#[test]
fn pipe_rise_beyond_its_length_is_rejected_at_validation() {
    let mut steep = network();
    let Element::Pipe { length_m, .. } = &mut steep.elements[0] else {
        unreachable!()
    };
    *length_m = distance(10.0);
    steep.nodes[1].elevation_m = 20.0;
    let error = steep.validate().unwrap_err();
    assert_eq!((error.object.as_str(), error.field), ("pipe", "elevation_m"));
    assert!(error.message.contains("exceeds length_m"), "{}", error.message);
    // A vertical pipe, |Δz| = L, remains admissible.
    steep.nodes[1].elevation_m = -10.0;
    assert!(steep.validate().is_ok());
}

#[test]
fn each_active_component_requires_an_explicit_pressure() {
    let network = network();
    let pressure = Pressure::from_bar_abs(40.0).unwrap();
    let mut conditions = SimulationConditions::default();
    assert_eq!(
        network.validate_simulation(&conditions).unwrap_err().object,
        "source"
    );
    conditions.pressure_pa_abs.insert("source".into(), pressure);
    network.validate_simulation(&conditions).unwrap();
    conditions.closed_elements.insert("pipe".into());
    let error = network.validate_simulation(&conditions).unwrap_err();
    assert_eq!(
        (error.object.as_str(), error.field),
        ("sink", "pressure_pa_abs")
    );
    conditions.pressure_pa_abs.insert("sink".into(), pressure);
    network.validate_simulation(&conditions).unwrap();
}
