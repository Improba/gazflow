use std::collections::BTreeMap;

use gazflow_core::{
    gas::composition::{Component, Composition},
    network::Network,
    quality::{
        batches::{Batch, BatchColumn},
        transport::{FuelWithdrawal, TransportBalance, TransportFlows, TransportState},
    },
};
use serde_json::{Value, json};

const M_METHANE: f64 = 0.016_042_46;
const M_HYDROGEN: f64 = 0.002_015_88;

fn methane() -> Composition {
    Composition::pure(Component::Methane)
}

fn hydrogen() -> Composition {
    Composition::pure(Component::Hydrogen)
}

fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-10 * a.abs().max(b.abs()).max(1.0),
        "{a} ≠ {b}"
    );
}

fn pipe(id: &str, from: &str, to: &str) -> Value {
    json!({"id":id,"kind":"pipe","from":from,"to":to,"length_m":1.0,
        "diameter_m":0.5,"roughness_m":0.00015})
}

fn network(nodes: &[&str], edges: Vec<Value>) -> Network {
    serde_json::from_value(json!({
        "nodes":nodes.iter().map(|&id| json!({"id":id,"kind":"interior","elevation_m":0.0})).collect::<Vec<_>>(),
        "edges":edges
    })).unwrap()
}

fn state(net: &Network, columns: &[(&str, f64)]) -> TransportState {
    TransportState::new(
        net,
        columns
            .iter()
            .map(|&(id, kg)| (id.into(), BatchColumn::uniform(kg, methane()).unwrap()))
            .collect(),
        net.nodes
            .iter()
            .map(|node| (node.id.clone(), methane()))
            .collect(),
    )
    .unwrap()
}

fn snapshot(ports: &[(&str, [f64; 2])], external: &[(&str, f64)]) -> TransportFlows {
    TransportFlows {
        element_ports_kg_s: ports.iter().map(|&(id, q)| (id.into(), q)).collect(),
        external_kg_s: external.iter().map(|&(id, q)| (id.into(), q)).collect(),
        ..Default::default()
    }
}

fn feed(id: &str, mix: Composition) -> BTreeMap<String, Composition> {
    [(id.to_string(), mix)].into()
}

fn check_balance(balance: &TransportBalance) {
    close(balance.mass_residual_kg(), 0.0);
    for value in balance.component_residual_moles() {
        close(value, 0.0);
    }
}

#[test]
fn front_events_cross_multiple_pipes_in_one_step_with_sharp_mass_coordinates() {
    // At 2 kg/s, the 4 kg and 6 kg columns have flight times of 2 and 3 s.
    let net = network(
        &["a", "b", "c"],
        vec![pipe("p", "a", "b"), pipe("q", "b", "c")],
    );
    let mut transport = state(&net, &[("p", 4.0), ("q", 6.0)]);
    let flows = snapshot(
        &[("p", [2.0; 2]), ("q", [2.0; 2])],
        &[("a", 2.0), ("b", 0.0), ("c", -2.0)],
    );
    let balance = transport
        .advance(&flows, &feed("a", hydrogen()), 4.5)
        .unwrap();
    assert_eq!(transport.nodes()["c"], methane());
    let q = &transport.columns()["q"];
    assert_eq!(q.mean_between(0.0, 5.0).unwrap(), hydrogen());
    assert_eq!(q.mean_between(5.0, 6.0).unwrap(), methane());
    assert_eq!(q.parcels().count(), 2);
    close(q.mass_kg(), 6.0);
    check_balance(&balance);

    let balance = transport
        .advance(&flows, &feed("a", hydrogen()), 0.5)
        .unwrap();
    assert_eq!(transport.nodes()["c"], hydrogen());
    close(balance.withdrawn_moles[Component::Hydrogen as usize], 0.0);
    let balance = transport
        .advance(&flows, &feed("a", hydrogen()), 1.0)
        .unwrap();
    close(
        balance.withdrawn_moles[Component::Hydrogen as usize],
        2.0 / M_HYDROGEN,
    );
    check_balance(&balance);
}

#[test]
fn reversal_restitutes_the_unmixed_front() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let mut transport = state(&net, &[("p", 5.0)]);
    let forward = snapshot(&[("p", [1.0; 2])], &[("a", 1.0), ("b", -1.0)]);
    transport
        .advance(&forward, &feed("a", hydrogen()), 2.0)
        .unwrap();
    let reverse = snapshot(&[("p", [-1.0; 2])], &[("a", -1.0), ("b", 1.0)]);
    let balance = transport
        .advance(&reverse, &feed("b", methane()), 3.0)
        .unwrap();
    close(
        balance.withdrawn_moles[Component::Hydrogen as usize],
        2.0 / M_HYDROGEN,
    );
    close(
        balance.withdrawn_moles[Component::Methane as usize],
        1.0 / M_METHANE,
    );
    assert_eq!(transport.columns()["p"].parcels().count(), 1);
    assert_eq!(transport.nodes()["a"], methane());
    check_balance(&balance);
}

#[test]
fn opposite_outlets_share_only_the_remaining_middle_parcel() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let mut transport = TransportState::new(
        &net,
        [(
            "p".into(),
            BatchColumn::from_batches([
                Batch {
                    mass_kg: 2.0,
                    composition: hydrogen(),
                },
                Batch {
                    mass_kg: 3.0,
                    composition: methane(),
                },
                Batch {
                    mass_kg: 3.0,
                    composition: hydrogen(),
                },
            ])
            .unwrap(),
        )]
        .into(),
        [("a".into(), methane()), ("b".into(), methane())].into(),
    )
    .unwrap();
    let flows = snapshot(&[("p", [-2.0, 3.0])], &[("a", -2.0), ("b", -3.0)]);
    let balance = transport.advance(&flows, &BTreeMap::new(), 1.4).unwrap();
    close(
        balance.withdrawn_moles[Component::Hydrogen as usize],
        5.0 / M_HYDROGEN,
    );
    close(
        balance.withdrawn_moles[Component::Methane as usize],
        2.0 / M_METHANE,
    );
    close(transport.columns()["p"].mass_kg(), 1.0);
    assert_eq!(transport.columns()["p"].parcels().count(), 1);
    check_balance(&balance);

    let before = serde_json::to_value(&transport).unwrap();
    assert!(transport.advance(&flows, &BTreeMap::new(), 0.21).is_err());
    assert_eq!(serde_json::to_value(&transport).unwrap(), before);
}

#[test]
fn instant_mesh_and_station_split_moles_and_account_for_fuel() {
    let net = network(
        &["a", "b", "j", "out", "tank", "f"],
        vec![
            json!({"id":"a_j","kind":"short_pipe","from":"a","to":"j"}),
            json!({"id":"b_j","kind":"short_pipe","from":"b","to":"j"}),
            json!({"id":"recycle","kind":"short_pipe","from":"out","to":"j"}),
            json!({"id":"drive","kind":"compressor_station","from":"j","to":"out"}),
            json!({"id":"external","kind":"compressor_station","from":"out","to":"tank","fuel_gas_node":"f"}),
        ],
    );
    let mut transport = state(&net, &[]);
    let total = M_METHANE + M_HYDROGEN;
    let mut flows = snapshot(
        &[
            ("a_j", [M_METHANE; 2]),
            ("b_j", [M_HYDROGEN; 2]),
            ("recycle", [total; 2]),
            ("drive", [2.0 * total, 1.5 * total]),
            ("external", [0.5 * total; 2]),
        ],
        &[
            ("a", M_METHANE),
            ("b", M_HYDROGEN),
            ("j", 0.0),
            ("out", 0.0),
            ("tank", -0.5 * total),
            ("f", M_HYDROGEN),
        ],
    );
    flows.fuel_kg_s = [
        (
            "drive".into(),
            FuelWithdrawal {
                node_id: "j".into(),
                mass_flow_kg_s: 0.5 * total,
            },
        ),
        (
            "external".into(),
            FuelWithdrawal {
                node_id: "f".into(),
                mass_flow_kg_s: M_HYDROGEN,
            },
        ),
    ]
    .into();
    let recipes = [
        ("a".into(), methane()),
        ("b".into(), hydrogen()),
        ("f".into(), hydrogen()),
    ]
    .into();
    let balance = transport.advance(&flows, &recipes, 10.0).unwrap();
    close(transport.nodes()["tank"].fraction(Component::Hydrogen), 0.5);
    close(balance.withdrawn_moles[Component::Methane as usize], 5.0);
    close(balance.withdrawn_moles[Component::Hydrogen as usize], 5.0);
    close(balance.fuel_moles[Component::Methane as usize], 5.0);
    close(balance.fuel_moles[Component::Hydrogen as usize], 15.0);
    check_balance(&balance);
}

#[test]
fn nearly_identical_adjacent_parcels_merge_by_conserved_moles() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let first_h2 = 0.3;
    let second_h2 = first_h2 + 5e-13;
    let first = Composition::methane_hydrogen(first_h2).unwrap();
    let second = Composition::methane_hydrogen(second_h2).unwrap();
    let mut transport = TransportState::new(
        &net,
        [("p".into(), BatchColumn::uniform(1.0, first).unwrap())].into(),
        [("a".into(), first), ("b".into(), first)].into(),
    )
    .unwrap();
    let flows = snapshot(&[("p", [1.0, 0.0])], &[("a", 1.0)]);
    let balance = transport.advance(&flows, &feed("a", second), 2.0).unwrap();
    let column = &transport.columns()["p"];
    assert_eq!(column.parcels().count(), 1);
    let first_total = 1.0 / ((1.0 - first_h2) * M_METHANE + first_h2 * M_HYDROGEN);
    let second_total = 2.0 / ((1.0 - second_h2) * M_METHANE + second_h2 * M_HYDROGEN);
    let h2 = first_h2 * first_total + second_h2 * second_total;
    let ch4 = (1.0 - first_h2) * first_total + (1.0 - second_h2) * second_total;
    assert!((column.component_moles()[Component::Hydrogen as usize] - h2).abs() < 5e-13);
    assert!((column.component_moles()[Component::Methane as usize] - ch4).abs() < 5e-13);
    check_balance(&balance);
}

#[test]
fn restart_and_material_errors_are_explicit() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let mut transport = state(&net, &[("p", 5.0)]);
    let flow = snapshot(&[("p", [1.0; 2])], &[("a", 1.0), ("b", -1.0)]);
    assert!(transport.advance(&flow, &BTreeMap::new(), 1.0).is_err());
    let mut bad = flow.clone();
    bad.external_kg_s.insert("b".into(), -0.5);
    assert!(
        transport
            .advance(&bad, &feed("a", hydrogen()), 1.0)
            .is_err()
    );

    let json = serde_json::to_value(&transport).unwrap();
    let resumed: TransportState = serde_json::from_value(json.clone()).unwrap();
    resumed.validate(&net).unwrap();
    let reverse = network(&["a", "b"], vec![pipe("p", "b", "a")]);
    assert!(resumed.validate(&reverse).is_err());
    let mut corrupt = json;
    corrupt["columns"]["p"][0]["mass_kg"] = json!(-1.0);
    assert!(serde_json::from_value::<TransportState>(corrupt).is_err());
}
