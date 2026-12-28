use super::*;
use serde_json::json;
use std::sync::Arc;

fn gas(hydrogen: f64) -> Composition {
    Composition::methane_hydrogen(hydrogen).unwrap()
}

// Two inlets feed a junction and a direct link, then split. Column e
// drains at both ends, f fills at both ends and g is idle.
fn witness(limit: usize) -> TransportState {
    let ids = ["s", "t", "j", "k", "x", "y", "u", "v", "w", "z"];
    let mut edges = Vec::new();
    let mut columns = BTreeMap::new();
    for (id, from, to, kg, h2) in [
        ("a", "s", "j", 1.0, 0.201),
        ("b", "j", "t", 2.0, 0.204),
        ("c", "k", "x", 1.5, 0.210),
        ("d", "k", "y", 2.5, 0.6),
        ("e", "u", "v", 20.0, 0.01),
        ("f", "w", "z", 10.0, 0.01),
        ("g", "x", "y", 5.0, 0.1),
    ] {
        edges.push(json!({"id":id, "kind":"pipe", "from":from, "to":to,
            "length_m":1.0,"diameter_m":0.5,"roughness_m":0.00015}));
        columns.insert(id.into(), BatchColumn::uniform(kg, gas(h2)).unwrap());
    }
    edges.push(json!({"id":"jk","kind":"short_pipe","from":"j","to":"k"}));
    let network = serde_json::from_value(json!({
        "nodes":ids.map(|id| json!({"id":id,"kind":"interior","elevation_m":0.0})),
        "edges":edges
    }))
    .unwrap();
    let mut state = TransportState::new(
        &network,
        columns,
        ids.map(|id| (id.into(), gas(0.0))).into(),
    )
    .unwrap();
    state
        .enable_refined_parcel_reduction(
            ParcelReduction {
                max_parcels_per_pipe: limit,
                mole_fraction_bin_width: 0.01,
                protected_mole_fractions: [(Component::Hydrogen, vec![0.205])].into(),
            },
            ParcelRefinement {
                pipes: ["b".into(), "c".into()].into(),
                subdivisions: 10,
            },
        )
        .unwrap();
    state
}

fn step(
    state: &mut TransportState,
    mode: TransportExecution,
    q: f64,
) -> Result<TransportBalance, String> {
    let flows = TransportFlows {
        element_ports_kg_s: [
            ("a", [q; 2]),
            ("b", [-q; 2]),
            ("jk", [2.0 * q; 2]),
            ("c", [q; 2]),
            ("d", [q; 2]),
            ("e", [-0.5 * q, 0.5 * q]),
            ("f", [0.5 * q, -0.5 * q]),
            ("g", [0.0; 2]),
        ]
        .map(|(id, ports)| (id.into(), ports))
        .into(),
        external_kg_s: [
            ("s", q),
            ("t", q),
            ("x", -q),
            ("y", -q),
            ("u", -0.5 * q),
            ("v", -0.5 * q),
            ("w", 0.5 * q),
            ("z", 0.5 * q),
        ]
        .map(|(id, flow)| (id.into(), flow))
        .into(),
        ..Default::default()
    };
    let recipes = [
        ("s", 0.203),
        ("t", 0.75),
        ("x", 0.05),
        ("y", 0.001),
        ("w", 0.01),
        ("z", 0.5),
        ("u", 0.2),
        ("v", 0.3),
    ]
    .map(|(id, h2)| (id.into(), gas(h2)))
    .into();
    Ok(state
        .advance_with_sources(
            &Constituents::Gerg,
            &flows,
            &recipes,
            4.125,
            None,
            None,
            true,
            mode,
        )?
        .0)
}

fn parallel() -> TransportExecution {
    // Exercise both logical blocks on a small fixture, even on a runner
    // with only one available CPU. Never initialize Rayon's default pool.
    let count = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(2);
    TransportExecution::Parallel(Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(count)
            .build()
            .unwrap(),
    ))
}

#[test]
fn runtime_policy_is_cloned_but_not_checkpointed() {
    let mut state = witness(64);
    assert!(matches!(state.execution, TransportExecution::Reference));
    let initial = serde_json::to_string(&state).unwrap();
    state.set_execution(parallel());
    let saved = serde_json::to_string(&state).unwrap();
    assert_eq!(saved, initial);
    let clone = state.clone();
    let (TransportExecution::Parallel(a), TransportExecution::Parallel(b)) =
        (&state.execution, &clone.execution)
    else {
        panic!("missing runtime policy")
    };
    assert!(Arc::ptr_eq(a, b));
    let resumed: TransportState = serde_json::from_str(&saved).unwrap();
    assert!(matches!(resumed.execution, TransportExecution::Reference));
}

#[test]
fn split_requires_two_supplied_workers_without_nesting() {
    let mode = parallel();
    let TransportExecution::Parallel(pool) = &mode else {
        unreachable!()
    };
    assert!(matches!(mode.configured(511), TransportExecution::Serial));
    assert_eq!(
        matches!(mode.configured(512), TransportExecution::Parallel(_)),
        pool.current_num_threads() == 2
    );
    assert!(pool.install(|| matches!(mode.configured(512), TransportExecution::Serial)));
    let serial = TransportExecution::Parallel(Arc::new(
        rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap(),
    ));
    assert!(matches!(serial.configured(512), TransportExecution::Serial));
}

#[test]
fn identical_fronts_and_ledgers_through_restart_and_reversal() {
    let mut reference = witness(64);
    let mut indexed = reference.clone();
    let mut split = reference.clone();
    for q in [1.0, -1.0, 1.0] {
        let expected = step(&mut reference, TransportExecution::Reference, q).unwrap();
        for (state, mode) in [
            (&mut indexed, TransportExecution::Serial),
            (&mut split, parallel()),
        ] {
            let actual = step(state, mode, q).unwrap();
            assert_eq!(
                serde_json::to_string(&actual).unwrap(),
                serde_json::to_string(&expected).unwrap()
            );
            let saved = serde_json::to_string(state).unwrap();
            assert_eq!(saved, serde_json::to_string(&reference).unwrap());
            *state = serde_json::from_str(&saved).unwrap();
        }
    }
}

#[test]
fn simultaneous_capacity_errors_keep_first_pipe_and_roll_back() {
    let mut state = witness(1);
    let before = serde_json::to_string(&state).unwrap();
    let error = step(&mut state, TransportExecution::Reference, 1.0).unwrap_err();
    assert!(error.starts_with("b:"), "{error}");
    for mode in [TransportExecution::Serial, parallel()] {
        assert_eq!(step(&mut state, mode, 1.0).unwrap_err(), error);
        assert_eq!(serde_json::to_string(&state).unwrap(), before);
    }
}

#[test]
fn single_inlet_overflow_still_refuses_the_whole_phase() {
    // The junction receives about 121 mol of methane per pair of kg,
    // but inlet t carries 136 mol of hydrogen per kg. At this rate only
    // the latter exceeds f64::MAX at the start of the phase.
    let mut state = witness(64);
    let before = serde_json::to_string(&state).unwrap();
    let error = step(&mut state, TransportExecution::Reference, 1.4e306).unwrap_err();
    assert_eq!(error, "t: nodal constituent balance failed");
    for mode in [TransportExecution::Serial, parallel()] {
        assert_eq!(step(&mut state, mode, 1.4e306).unwrap_err(), error);
        assert_eq!(serde_json::to_string(&state).unwrap(), before);
    }
}

#[test]
fn equal_inlet_preserves_stored_zero_sign_and_detects_mass_overflow() {
    let source = gas(0.0);
    let mut fractions = *source.fractions();
    fractions[1] = -0.0;
    let mut column = BatchColumn::uniform(1.0, Composition::new(fractions).unwrap()).unwrap();
    let mut feed = || {
        column.feed_isothermal(
            End::Left,
            f64::MAX,
            &source,
            MERGE_MOLE_FRACTION_TOLERANCE,
            None,
            &Constituents::Gerg,
        )
    };
    assert!(!feed().unwrap());
    assert_eq!(feed().unwrap_err(), "nonfinite merged parcel mass");
    let stored = column.at(End::Right).unwrap();
    assert_eq!(stored.mass_kg, f64::MAX);
    assert!(stored.composition.fractions()[1].is_sign_negative());
}
