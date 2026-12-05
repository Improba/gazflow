use gazflow_core::network::{Network, SimulationConditions};
use serde_json::{Value, json};

fn structure_fixture(
    edges: &[(&str, &str, &str)],
    anchors: &[(&str, f64)],
    injections: &[(&str, f64)],
) -> (Network, SimulationConditions) {
    let ids = edges
        .iter()
        .flat_map(|(_, a, b)| [a, b])
        .collect::<std::collections::BTreeSet<_>>();
    let nodes: Vec<_> = ids
        .into_iter()
        .map(|id| json!({"id":id,"kind":"interior","elevation_m":0.0}))
        .collect();
    let edges: Vec<_> = edges
        .iter()
        .map(|(id, a, b)| json!({"kind":"short_pipe","id":id,"from":a,"to":b}))
        .collect();
    let map = |pairs: &[(&str, f64)]| {
        pairs
            .iter()
            .map(|(id, val)| (id.to_string(), json!(val)))
            .collect::<serde_json::Map<String, Value>>()
    };
    (
        serde_json::from_value(json!({"nodes":nodes,"edges":edges})).unwrap(),
        serde_json::from_value(
            json!({"pressure_pa_abs":map(anchors),"mass_injection_kg_s":map(injections)}),
        )
        .unwrap(),
    )
}

#[test]
fn separate_nodes_connected_by_a_lossless_element_cannot_both_fix_pressure() {
    let (n, c) = structure_fixture(&[("connector", "a", "b")], &[("a", 5e6), ("b", 5e6)], &[]);
    assert!(
        gazflow_core::assembly::structure::build(&n, &c).is_err(),
        "two pressure conditions on one hydraulic group leave their individual supply undetermined"
    );
}

#[test]
fn lossless_cycle_reports_independent_circulation_and_recovers_signed_tree_flows() {
    let (n, c) = structure_fixture(
        &[("ab", "a", "b"), ("bc", "b", "c"), ("ca", "c", "a")],
        &[("a", 5e6)],
        &[("b", -2.0), ("c", -3.0)],
    );
    let s = gazflow_core::assembly::structure::build(&n, &c).unwrap();
    assert_eq!(s.zero_circulation, vec![2]);
    let mut flows = [f64::NAN; 3];
    assert_eq!(
        s.recover_flows(&n, &c, &mut flows).unwrap(),
        [5.0, -2.0, -3.0]
    );
    assert_eq!(flows, [5.0, 3.0, 0.0]);
}

#[test]
fn structural_rank_identifies_both_deficient_blocks() {
    let rank = gazflow_core::assembly::structure::structural_rank(
        &[vec![0], vec![0], vec![1, 2], vec![3]],
        4,
    );
    assert_eq!(rank.rank, 3);
    assert_eq!(rank.overdetermined_rows, [0, 1]);
    assert_eq!(rank.underdetermined_columns, [1, 2]);
    let alternate = gazflow_core::assembly::structure::structural_rank(&[vec![0, 1], vec![0]], 2);
    assert_eq!(alternate.rank, 2);
}

#[test]
fn closing_the_only_valve_reports_the_isolated_withdrawal() {
    let (mut n, mut c) =
        structure_fixture(&[("isolation", "a", "b")], &[("a", 5e6)], &[("b", -2.0)]);
    let link = n.elements[0].link().clone();
    n.elements[0] = gazflow_core::network::Element::Valve {
        link,
        max_differential_pa: None,
    };
    c.closed_elements.insert("isolation".into());
    let error = gazflow_core::assembly::structure::build(&n, &c).unwrap_err();
    assert_eq!(error.objects(), ["b"]);
}

#[test]
fn anchor_supplies_only_the_group_imbalance_after_an_oriented_pipe() {
    let (mut n, c) = structure_fixture(
        &[("binding", "b", "a"), ("delivery", "c", "b")],
        &[("a", 5e6)],
        &[("b", -2.0), ("c", -3.0)],
    );
    let edge = json!({"kind":"pipe","id":"delivery","from":"c","to":"b","length_m":1.0,"diameter_m":0.2,"roughness_m":0.0001});
    n.elements[1] = serde_json::from_value(edge).unwrap();
    let s = gazflow_core::assembly::structure::build(&n, &c).unwrap();
    let mut flows = [f64::NAN, -3.0];
    assert_eq!(
        s.recover_flows(&n, &c, &mut flows).unwrap(),
        [5.0, -2.0, -3.0]
    );
    assert_eq!(flows, [-5.0, -3.0]);
}

#[test]
fn topology_event_freezes_only_a_quiescent_island_at_its_previous_pressure() {
    use gazflow_core::assembly::structure::continue_after_event;
    let (n, mut c) = structure_fixture(&[("a_b", "a", "b"), ("b_c", "b", "c")], &[("a", 5e6)], &[]);
    c.closed_elements.insert("a_b".into());
    let previous = [("b".to_string(), 4.9e6), ("c".to_string(), 4.9e6)]
        .into_iter()
        .collect();
    let (next, frozen) = continue_after_event(&n, &c, &previous).unwrap();
    assert_eq!(frozen, ["b", "c"]);
    assert_eq!(next.pressure_pa_abs["b"].pascals(), 4.9e6);
    assert!(!next.pressure_pa_abs.contains_key("c"));
    c.mass_injection_kg_s.insert(
        "c".into(),
        gazflow_core::units::MassFlow::from_kg_per_second(-1.0).unwrap(),
    );
    assert!(continue_after_event(&n, &c, &previous).is_err());
}

#[test]
fn disconnected_passive_reduction_requires_a_pressure_in_each_component() {
    let (n, mut c) = structure_fixture(
        &[("line1", "a", "b"), ("line2", "c", "d")],
        &[("a", 5e6), ("c", 4e6)],
        &[],
    );
    assert!(n.validate().is_err());
    let s = gazflow_core::assembly::structure::build(&n, &c).unwrap();
    assert_eq!(s.groups.len(), 2);
    c.pressure_pa_abs.remove("c");
    assert!(gazflow_core::assembly::structure::build(&n, &c).is_err());
}

#[test]
fn the_group_balance_residual_does_not_flow_through_an_idle_terminal() {
    let (mut network, conditions) = structure_fixture(
        &[("idle", "b", "a"), ("supply", "source", "b")],
        &[("source", 5e6)],
        &[("b", -2.0)],
    );
    network.elements[1] = serde_json::from_value(json!({
        "kind": "pipe", "id": "supply", "from": "source", "to": "b",
        "length_m": 1.0, "diameter_m": 0.2, "roughness_m": 0.0001
    }))
    .unwrap();
    let structure = gazflow_core::assembly::structure::build(&network, &conditions).unwrap();
    for retained_flow in [2.0 - 1e-10, 2.0 + 1e-10] {
        let mut flows = [f64::NAN, retained_flow];
        let injections = structure
            .recover_flows(&network, &conditions, &mut flows)
            .unwrap();
        assert_eq!(flows, [0.0, retained_flow]);
        assert_eq!(injections, [0.0, -2.0, retained_flow]);
    }
}
