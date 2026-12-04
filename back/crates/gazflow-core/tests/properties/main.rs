//! Invariants of generated network fixtures, before the hydraulic solver is integrated.

#[path = "../support/testkit.rs"]
mod testkit;

use proptest::prelude::*;
use testkit::{Network, injections, tree_from_parent_choices};

fn trees() -> impl Strategy<Value = (Network, Vec<i64>)> {
    proptest::collection::vec((any::<usize>(), -1000i64..=1000), 2..12).prop_map(|pairs| {
        let (parents, flows): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
        (tree_from_parent_choices(&parents), flows)
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn generated_trees_conserve_mass_under_orientation_and_renumbering((network, flows) in trees()) {
        let expected = injections(&network, &flows);
        prop_assert_eq!(expected.iter().sum::<i64>(), 0);
        let mut reversed = network.clone();
        for edge in &mut reversed.edges { std::mem::swap(&mut edge.from, &mut edge.to); }
        let reversed_flow: Vec<_> = flows.iter().map(|q| -*q).collect();
        prop_assert_eq!(injections(&reversed, &reversed_flow), expected.clone());

        let mut renumbered = network.clone();
        let renumber = |node| network.node_count - 1 - node;
        for edge in &mut renumbered.edges {
            edge.from = renumber(edge.from);
            edge.to = renumber(edge.to);
        }
        prop_assert_eq!(injections(&renumbered, &flows), expected.into_iter().rev().collect::<Vec<_>>());
    }

    #[test]
    fn generated_cycles_can_carry_circulation_without_changing_injections(
        (mut network, mut flows) in trees(), circulation in -1000i64..=1000,
    ) {
        let expected = injections(&network, &flows);
        let tail = network.node_count - 1;
        let mut node = tail;
        while node != 0 {
            let parent_edge = node - 1;
            flows[parent_edge] += circulation;
            node = network.edges[parent_edge].from;
        }
        network.edges.push(testkit::Edge { from: tail, to: 0, kind: testkit::Kind::Pipe });
        flows.push(circulation);
        prop_assert_eq!(injections(&network, &flows), expected);
    }

    #[test]
    fn symmetric_leaf_flows_have_equal_withdrawals(branch in -1000i64..=1000) {
        prop_assert_eq!(injections(&testkit::y(), &[2 * branch, branch, branch]), vec![2 * branch, 0, -branch, -branch]);
    }
}

#[test]
fn school_networks_preserve_the_component_kinds() {
    assert_eq!(testkit::line().edges.len(), 2);
    assert_eq!(testkit::cycle().edges[2].to, 0);
    assert_eq!(
        testkit::station_on_line().edges[0].kind,
        testkit::Kind::Station
    );
}
