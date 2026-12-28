use std::collections::BTreeMap;

use gazflow_core::{
    gas::composition::{Component, Composition},
    network::Network,
    quality::{
        Constituents,
        batches::{Batch, BatchColumn},
        transport::{FuelWithdrawal, ParcelReduction, TransportBalance, TransportFlows, TransportState},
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
fn stationary_refinement_follows_signed_flows_and_excludes_idle_pipes() {
    use gazflow_core::{
        quality::transport::ParcelRefinement,
        transient::{TransientQualityState, TransientState},
    };
    let net = network(
        &["a", "b", "c", "d"],
        vec![pipe("p", "a", "b"), pipe("q", "c", "b"), pipe("r", "c", "d")],
    );
    let mut initial = TransientState {
        pressure_pa_abs: [("a", 9.), ("b", 8.), ("c", 3.), ("d", 3.)]
            .map(|(id, p)| (id.into(), p * 1e5))
            .into(),
        element_inlet_flow_kg_s: [("p", 2.), ("q", -2.), ("r", 0.)]
            .map(|(id, q)| (id.into(), q))
            .into(),
        quality: Some(TransientQualityState {
            transport: state(&net, &[("p", 10.), ("q", 4.), ("r", 7.)]),
            flows: Default::default(),
            station_discharge_temperature_k: Default::default(),
            pressure_rates: None,
            pipe_linepack_error_kg: Default::default(),
        }),
        pipes: Default::default(),
        stationary_station_values: Default::default(),
        pipe_cell_density_kg_m3: Default::default(),
        pipe_mass_defect_kg: Default::default(),
        pipe_isentropic_reference_pa_abs: Default::default(),
        pipe_cell_temperature_offset_k: Default::default(),
        modes: None,
        logic_stopped_stations: Default::default(),
        cumulative_boundary_mass_kg: 0.,
        cumulative_balance_error_kg: 0.,
    };
    let select = |s: &TransientState, h: f64| {
        ParcelRefinement::from_stationary(&net, s, 1, h, 10)
    };
    assert_eq!(select(&initial, 2.).unwrap().unwrap().pipes, ["q".into()].into());
    assert_eq!(select(&initial, 3.).unwrap().unwrap().pipes, ["p".into(), "q".into()].into());
    assert!(select(&initial, f64::NAN).is_err());
    initial.element_inlet_flow_kg_s.values_mut().for_each(|q| *q = 0.);
    assert!(select(&initial, 3.).unwrap().is_none());
    initial.element_inlet_flow_kg_s.remove("r");
    assert!(select(&initial, 3.).is_err());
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
fn ordered_columns_keep_idle_pipes_and_skip_direct_links_across_fronts() {
    // Flow goes z -> p_link -> p, against the stored orientation of p.
    // In key order the idle column q separates the two active columns.
    let net = network(
        &["a", "b", "c", "d", "e"],
        vec![
            pipe("z", "a", "b"),
            json!({"id":"p_link","kind":"short_pipe","from":"b","to":"c"}),
            pipe("p", "d", "c"),
            pipe("q", "d", "e"),
        ],
    );
    let mut transport = state(&net, &[("z", 4.0), ("q", 8.0), ("p", 6.0)]);
    let flows = snapshot(
        &[
            ("z", [2.0; 2]),
            ("p", [-2.0; 2]),
            ("q", [0.0; 2]),
            ("p_link", [2.0; 2]),
        ],
        &[("a", 2.0), ("d", -2.0)],
    );
    let injection = feed("a", hydrogen());
    let balance = transport.advance(&flows, &injection, 4.5).unwrap();
    check_balance(&balance);
    let columns = transport.columns();
    assert_eq!(columns["z"].mean_between(0.0, 4.0).unwrap(), hydrogen());
    assert_eq!(columns["q"].mean_between(0.0, 8.0).unwrap(), methane());
    assert_eq!(columns["p"].mean_between(0.0, 1.0).unwrap(), methane());
    assert_eq!(columns["p"].mean_between(1.0, 6.0).unwrap(), hydrogen());

    // A restart with the right number of columns but a wrong key must fail.
    let mut json = serde_json::to_value(&transport).unwrap();
    let columns = json["columns"].as_object_mut().unwrap();
    let idle = columns.remove("q").unwrap();
    columns.insert("r".into(), idle);
    let mut corrupt: TransportState = serde_json::from_value(json).unwrap();
    let before = serde_json::to_value(&corrupt).unwrap();
    let refusal = corrupt.advance(&flows, &injection, 1.0).unwrap_err();
    assert!(refusal.contains("exactly one column per pipe"), "{refusal}");
    assert_eq!(serde_json::to_value(&corrupt).unwrap(), before);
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
                Batch::isothermal(2.0, hydrogen()),
                Batch::isothermal(3.0, methane()),
                Batch::isothermal(3.0, hydrogen()),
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
fn two_feeds_follow_a_front_through_a_reversed_pipe_and_a_diamond() {
    // Two distinct injections keep the mixture heterogeneous. After 2 s
    // the front enters b, then both branches of the storage-free diamond.
    let net = network(
        &["a", "b", "c", "d", "e", "f", "idle"],
        vec![
            pipe("in", "b", "a"),
            json!({"id":"bc","kind":"short_pipe","from":"b","to":"c"}),
            json!({"id":"bd","kind":"short_pipe","from":"b","to":"d"}),
            json!({"id":"cf","kind":"short_pipe","from":"c","to":"f"}),
            json!({"id":"df","kind":"short_pipe","from":"d","to":"f"}),
            json!({"id":"ef","kind":"short_pipe","from":"e","to":"f"}),
        ],
    );
    let mut transport = state(&net, &[("in", 4.)]);
    let flows = snapshot(
        &[
            ("in", [-2.; 2]),
            ("bc", [0.5; 2]),
            ("bd", [1.5; 2]),
            ("cf", [0.5; 2]),
            ("df", [1.5; 2]),
            ("ef", [1.; 2]),
        ],
        &[("a", 2.), ("e", 1.), ("f", -3.)],
    );
    let recipes = [("a".into(), hydrogen()), ("e".into(), methane())].into();
    let balance = transport.advance(&flows, &recipes, 5.).unwrap();
    check_balance(&balance);
    close(
        balance.withdrawn_moles[Component::Hydrogen as usize],
        6. / M_HYDROGEN,
    );
    close(
        balance.withdrawn_moles[Component::Methane as usize],
        9. / M_METHANE,
    );
    close(
        transport.nodes()["f"].fraction(Component::Hydrogen),
        (2. / M_HYDROGEN) / (2. / M_HYDROGEN + 1. / M_METHANE),
    );
    assert_eq!(transport.nodes()["idle"], methane());
    // A new plan must not inherit cached concentrations.
    let swapped = [("a".into(), methane()), ("e".into(), hydrogen())].into();
    let next = transport.advance(&flows, &swapped, 2.).unwrap();
    check_balance(&next);
    close(
        next.withdrawn_moles[Component::Hydrogen as usize],
        6. / M_HYDROGEN,
    );
    close(
        transport.nodes()["f"].fraction(Component::Hydrogen),
        (1. / M_HYDROGEN) / (1. / M_HYDROGEN + 2. / M_METHANE),
    );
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

fn parcel_limit(capacity: usize) -> ParcelReduction {
    ParcelReduction {
        max_parcels_per_pipe: capacity,
        mole_fraction_bin_width: 0.01,
        protected_mole_fractions: [(Component::Hydrogen, vec![0.205])].into(),
    }
}

#[test]
fn local_classes_protect_a_small_front_and_survive_a_restart() {
    use gazflow_core::quality::transport::ParcelRefinement;
    let net = network(
        &["a", "b", "c"],
        vec![pipe("p", "a", "b"), pipe("q", "a", "c")],
    );
    let mut transport = state(&net, &[("p", 8.), ("q", 8.)]);
    let selection = |id: &str, subdivisions| ParcelRefinement {
        pipes: [id.to_owned()].into(),
        subdivisions,
    };
    for bad in [selection("missing", 10), selection("p", 1)] {
        assert!(
            transport
                .enable_refined_parcel_reduction(parcel_limit(4), bad)
                .is_err()
        );
        assert!(transport.parcel_reduction().is_none());
    }
    let local = selection("p", 10);
    transport
        .enable_refined_parcel_reduction(parcel_limit(4), local.clone())
        .unwrap();
    let flows = snapshot(
        &[("p", [1., 1.]), ("q", [1., 1.])],
        &[("a", 2.), ("b", -1.), ("c", -1.)],
    );
    let x = Composition::methane_hydrogen(0.2015).unwrap();
    let y = Composition::methane_hydrogen(0.2035).unwrap();
    for gas in [x, y] {
        check_balance(&transport.advance(&flows, &feed("a", gas), 1.).unwrap());
    }
    assert_eq!(transport.columns()["p"].parcels().count(), 3);
    assert_eq!(transport.columns()["q"].parcels().count(), 2);
    let mut checkpoint = serde_json::to_value(&transport).unwrap();
    let mut resumed: TransportState = serde_json::from_value(checkpoint.clone()).unwrap();
    resumed.validate(&net).unwrap();
    assert_eq!(resumed.parcel_refinement(), Some(&local));
    assert!(resumed.enable_parcel_reduction(parcel_limit(4)).is_err());
    assert!(
        resumed
            .enable_refined_parcel_reduction(parcel_limit(4), selection("q", 10))
            .is_err()
    );
    checkpoint["parcel_refinement"]["pipes"] = json!(["absent"]);
    assert!(
        serde_json::from_value::<TransportState>(checkpoint)
            .unwrap()
            .validate(&net)
            .is_err()
    );
    // At 1 kg/s, the first one-kilogram pulse reaches the outlet at 8 s.
    for state in [&mut transport, &mut resumed] {
        for (dt, expected) in [(6., x), (1., y)] {
            check_balance(&state.advance(&flows, &feed("a", y), dt).unwrap());
            let outlet = state.columns()["p"].parcels().next_back().unwrap().composition;
            // Molar averaging of repeated, identical feeds can round by one ulp.
            for (actual, target) in outlet.fractions().iter().zip(expected.fractions()) {
                assert!((actual - target).abs() <= 2. * f64::EPSILON);
            }
        }
    }
    assert_eq!(
        serde_json::to_value(&resumed).unwrap(),
        serde_json::to_value(&transport).unwrap()
    );
}

#[test]
fn bounded_parcels_preserve_the_front_time_and_reverse_hydrogen_delivery() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let forward = snapshot(&[("p", [1.0; 2])], &[("a", 1.0), ("b", -1.0)]);
    let reverse = snapshot(&[("p", [-1.0; 2])], &[("a", -1.0), ("b", 1.0)]);
    let rich = Composition::methane_hydrogen(0.8).unwrap();
    let mut transport = state(&net, &[("p", 96.0)]);
    transport.enable_parcel_reduction(parcel_limit(2)).unwrap();
    let expected_h2_per_kg = 0.8 / (0.2 * M_METHANE + 0.8 * M_HYDROGEN);
    for elapsed in 1..=97 {
        let step = transport.advance(&forward, &feed("a", rich), 1.0).unwrap();
        let delivered = if elapsed == 97 { expected_h2_per_kg } else { 0.0 };
        close(step.withdrawn_moles[Component::Hydrogen as usize], delivered);
        check_balance(&step);
    }

    let mut transport = state(&net, &[("p", 96.0)]);
    transport.enable_parcel_reduction(parcel_limit(2)).unwrap();
    transport.advance(&forward, &feed("a", rich), 25.0).unwrap();
    let reverse_early = transport.advance(&reverse, &feed("b", methane()), 25.0).unwrap();
    let reverse_late = transport.advance(&reverse, &feed("b", methane()), 15.0).unwrap();
    close(reverse_early.withdrawn_moles[Component::Hydrogen as usize], 25.0 * expected_h2_per_kg);
    close(reverse_late.withdrawn_moles[Component::Hydrogen as usize], 0.0);
    check_balance(&reverse_early);
    check_balance(&reverse_late);
}

#[test]
fn a_protected_threshold_prevents_merging_and_capacity_failure_is_atomic() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let mut transport = state(&net, &[("p", 96.0)]);
    transport.enable_parcel_reduction(parcel_limit(2)).unwrap();
    let filling = snapshot(&[("p", [1.0, 0.0])], &[("a", 1.0)]);
    let low = Composition::methane_hydrogen(0.2049).unwrap();
    let high = Composition::methane_hydrogen(0.2051).unwrap();
    transport.advance(&filling, &feed("a", low), 1.0).unwrap();
    let before = serde_json::to_value(&transport).unwrap();
    let refusal = transport.advance(&filling, &feed("a", high), 1.0).unwrap_err();
    assert!(refusal.contains("p:"), "{refusal}");
    assert!(refusal.contains("2"), "{refusal}");
    assert_eq!(serde_json::to_value(&transport).unwrap(), before);
}

#[test]
fn material_state_stays_bounded_at_doubled_horizons_and_retains_its_policy_on_restart() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let mut exact = state(&net, &[("p", 96.0)]);
    let initial = serde_json::to_value(&exact).unwrap();
    assert!(initial.get("parcel_reduction").is_none());
    let mut bounded = exact.clone();
    bounded.enable_parcel_reduction(parcel_limit(24)).unwrap();
    let filling = snapshot(&[("p", [1.0, 0.0])], &[("a", 1.0)]);

    for second in 1..=512 {
        let x = if second % 2 == 0 { 0.2061 } else { 0.2063 };
        let injection = feed("a", Composition::methane_hydrogen(x).unwrap());
        check_balance(&exact.advance(&filling, &injection, 1.0).unwrap());
        check_balance(&bounded.advance(&filling, &injection, 1.0).unwrap());

        if [128, 256, 512].contains(&second) {
            let exact_count = exact.columns()["p"].parcels().count();
            let bounded_count = bounded.columns()["p"].parcels().count();
            assert_eq!(exact_count, second + 1);
            assert_eq!(bounded_count, 2);
            let exact_bytes = serde_json::to_vec(&exact).unwrap().len();
            let bounded_history = serde_json::to_vec(&bounded).unwrap();
            eprintln!("{second} s: exact {exact_count} parcels ({exact_bytes} bytes), bounded {bounded_count} parcels ({} bytes)", bounded_history.len());
            bounded = serde_json::from_slice(&bounded_history).unwrap();
            assert_eq!(bounded.parcel_reduction(), Some(&parcel_limit(24)));
            bounded.validate(&net).unwrap();
            for (original, reduced) in exact.columns()["p"].component_moles()
                .into_iter().zip(bounded.columns()["p"].component_moles())
            {
                close(original, reduced);
            }
        }
    }
}

#[test]
fn trace_species_survives_reduced_merge_when_the_large_weight_rounds_to_one() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let gas = |h| Composition::from_components([
        (Component::Methane, 0.706),
        (Component::Nitrogen, 0.294 - h),
        (Component::Hydrogen, h),
    ]).unwrap();
    let trace = gas(0.0001);
    let bulk = gas(0.0);
    let small = 1e-18;
    for (m, initial, q, added) in [(small, trace, 1., bulk), (1., bulk, small, trace)] {
        let mut transport = TransportState::new(
            &net,
            [("p".into(), BatchColumn::uniform(m, initial).unwrap())].into(),
            [("a".into(), initial), ("b".into(), initial)].into(),
        ).unwrap();
        transport.enable_parcel_reduction(parcel_limit(1)).unwrap();
        let flows = snapshot(&[("p", [q, 0.0])], &[("a", q)]);
        let balance = transport.advance(&flows, &feed("a", added), 1.).unwrap();
        check_balance(&balance);
        let observed = transport.columns()["p"].component_moles()[Component::Hydrogen as usize];
        let expected = 0.0001 * small / trace.molar_mass_kg_mol();
        assert!((observed / expected - 1.).abs() < 1e-12);
    }
}

#[test]
fn bounded_global_source_transport_conserves_each_pseudo_constituent() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let mut transport = state(&net, &[("p", 8.0)]);
    let mut policy = parcel_limit(2);
    policy.protected_mole_fractions.clear();
    transport.enable_parcel_reduction(policy).unwrap();
    let basis = Constituents::sources(&[0.016, 0.040]);
    let flows = snapshot(&[("p", [1.0, 0.0])], &[("a", 1.0)]);
    let mut expected = [8.0 / 0.016, 0.0];
    for x in [0.2061, 0.2063] {
        let mix = Composition::from_components([
            (Component::ALL[0], 1.0 - x),
            (Component::ALL[1], x),
        ]).unwrap();
        let molar_mass = (1.0 - x) * 0.016 + x * 0.040;
        expected[0] += (1.0 - x) / molar_mass;
        expected[1] += x / molar_mass;
        let result = transport.advance_in(&basis, &flows, &feed("a", mix), 1.0).unwrap();
        check_balance(&result);
    }
    let actual = transport.columns()["p"].component_moles_in(&basis);
    for (quantity, reference) in actual.into_iter().zip(expected) {
        close(quantity, reference);
    }
    assert_eq!(transport.columns()["p"].parcels().count(), 2);

    let mut protected = state(&net, &[("p", 8.0)]);
    protected.enable_parcel_reduction(parcel_limit(2)).unwrap();
    let refusal = protected.advance_in(&basis, &flows, &feed("a", methane()), 1.0).unwrap_err();
    assert!(refusal.contains("species thresholds"), "{refusal}");
    close(protected.columns()["p"].mass_kg(), 8.0);
}

#[test]
fn unchanged_front_count_does_not_hide_a_new_outlet_recipe() {
    // Merging two close compositions changes the outflow at the final
    // sample even though neither the number of parcels nor the flux changes.
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    let first = Composition::methane_hydrogen(0.2061).unwrap();
    let other = Composition::methane_hydrogen(0.2063).unwrap();
    for (source, sink, rate) in [("a", "b", 1.0), ("b", "a", -1.0)] {
        let mut transport = TransportState::new(
            &net,
            [("p".into(), BatchColumn::uniform(8.0, first).unwrap())].into(),
            [("a".into(), first), ("b".into(), first)].into(),
        )
        .unwrap();
        transport.enable_parcel_reduction(parcel_limit(1)).unwrap();
        let flows = snapshot(&[("p", [rate; 2])], &[(source, 1.0), (sink, -1.0)]);
        // Several complete renewals leave the composition unchanged.
        let balance = transport
            .advance(&flows, &feed(source, first), 24.0)
            .unwrap();
        check_balance(&balance);
        assert_eq!(transport.nodes()[sink], first);
        let balance = transport
            .advance(&flows, &feed(source, other), 1.0)
            .unwrap();
        check_balance(&balance);
        let mut parcels = transport.columns()["p"].parcels();
        let merged = parcels.next().unwrap().composition;
        assert!(parcels.next().is_none());
        let x = merged.fraction(Component::Hydrogen);
        assert!(x > 0.2061 && x < 0.2063);
        close(transport.nodes()[sink].fraction(Component::Hydrogen), x);
    }
}

#[test]
fn draining_both_ports_updates_the_first_outlet_to_change() {
    let net = network(&["a", "b"], vec![pipe("p", "a", "b")]);
    for (left, right, changed, stable) in [(1.0, 3.0, "a", "b"), (3.0, 1.0, "b", "a")] {
        let column = BatchColumn::from_batches([
            Batch::isothermal(left, methane()),
            Batch::isothermal(2.0, hydrogen()),
            Batch::isothermal(right, methane()),
        ])
        .unwrap();
        let mut transport = TransportState::new(
            &net,
            [("p".into(), column)].into(),
            [("a".into(), methane()), ("b".into(), methane())].into(),
        )
        .unwrap();
        let flows = snapshot(&[("p", [-1.0, 1.0])], &[("a", -1.0), ("b", -1.0)]);
        let balance = transport.advance(&flows, &BTreeMap::new(), 1.5).unwrap();
        check_balance(&balance);
        assert_eq!(transport.nodes()[changed], hydrogen());
        assert_eq!(transport.nodes()[stable], methane());
        close(
            balance.withdrawn_moles[Component::Hydrogen as usize],
            0.5 / M_HYDROGEN,
        );
    }
}

/// Gas slowing down in a dead end reaches flows below the smallest normal floating-point number,
/// where rounding alone exceeds any relative tolerance. A real flow keeps the strict balance.
#[test]
fn a_vanishing_flow_does_not_fail_the_nodal_balance() {
    let net = network(
        &["a", "b", "j", "c"],
        vec![
            pipe("p", "a", "j"),
            pipe("q", "b", "j"),
            json!({"id":"link","kind":"short_pipe","from":"j","to":"c"}),
        ],
    );
    let columns = [("p", methane()), ("q", hydrogen())]
        .map(|(id, gas)| (id.to_owned(), BatchColumn::uniform(4.0, gas).unwrap()));
    let nodes = net.nodes.iter().map(|node| (node.id.clone(), methane())).collect();
    let initial = TransportState::new(&net, columns.into(), nodes).unwrap();
    let recipes = [("a".to_owned(), methane()), ("b".to_owned(), hydrogen())].into();
    for index in 1..100_u64 {
        let [p, q] = [7, 11].map(|step| f64::from_bits(index * step));
        let flows = snapshot(
            &[("p", [p; 2]), ("q", [q; 2]), ("link", [p + q; 2])],
            &[("a", p), ("b", q), ("c", -(p + q))],
        );
        initial.clone().advance(&flows, &recipes, 1.0).unwrap();
    }
}
