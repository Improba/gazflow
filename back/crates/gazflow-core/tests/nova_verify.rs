use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Bounds, Network, SimulationConditions},
    nova::verify::{self, NominatedBoundary, Nomination, Reject, Tolerance},
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig, WarmStart},
    units::{MassFlow, Temperature},
};
use serde_json::json;

fn bound(q: f64) -> NominatedBoundary {
    let q = Some(MassFlow::from_kg_per_second(q).unwrap());
    NominatedBoundary {
        injection_kg_s: Bounds { min: q, max: q },
        pressure_pa_abs: Default::default(),
    }
}

#[test]
fn a_converged_replay_must_honour_the_designated_pressure_boundary_and_technical_limits() {
    let network:Network=serde_json::from_value(json!({
        "nodes":[{"id":"s","kind":"entry","elevation_m":0.0},{"id":"d","kind":"exit","elevation_m":0.0}],
        "edges":[{"id":"p","kind":"pipe","from":"s","to":"d","length_m":1e4,"diameter_m":0.5,"roughness_m":1e-5}]
    })).unwrap();
    let boundary: SimulationConditions = serde_json::from_value(
        json!({"pressure_pa_abs":{"s":5e6},"mass_injection_kg_s":{"d":-10.0}}),
    )
    .unwrap();
    let eos = IdealGas::new(2200.).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(288.).unwrap());
    let tol = Tolerance {
        mass_kg_s: 1e-8,
        pressure_pa: 0.01,
        replay_relative: 1e-6,
    };
    let stamp = |net: &Network| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                ..Default::default()
            },
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(net).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&boundary).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let cold = steady::solve(&network, &boundary, &config, None, stamp(&network)).unwrap();
    let candidate = WarmStart::from(cold.values());
    let mut study = Nomination {
        anchor_id: "s".into(),
        boundaries: [("s".into(), bound(10.)), ("d".into(), bound(-10.))].into(),
    };
    let run = |net: &Network, study: &Nomination, point: &WarmStart| {
        verify::verify(net, study, &boundary, point, &config, stamp(net), tol)
    };
    let result = run(&network, &study, &candidate).unwrap();
    assert_eq!(result.boundaries["s"].delivered_injection_kg_s, 10.);
    assert!(result.boundaries["s"].pressure_anchor);
    study.boundaries.insert("s".into(), bound(5.));
    let Err(Reject::Operating {
        margins,
        boundaries,
        ..
    }) = run(&network, &study, &candidate)
    else {
        panic!("free anchor hid a 5 kg/s discrepancy")
    };
    assert_eq!(boundaries["s"].delivered_injection_kg_s, 10.);
    assert!(
        margins
            .iter()
            .any(|m| m.object == "s" && m.quantity == "nominated_injection" && m.value_si == -5.)
    );
    study.boundaries.insert("s".into(), bound(10.));
    let mut limited = network.clone();
    limited.elements[0].link_mut().mass_flow_bounds_kg_s.max =
        Some(MassFlow::from_kg_per_second(8.).unwrap());
    let Err(Reject::Operating { margins, .. }) = run(&limited, &study, &candidate) else {
        panic!("missing pipe bound")
    };
    assert!(
        margins
            .iter()
            .any(|m| m.quantity == "edge_flow" && m.value_si == -2.)
    );
    let mut stale = candidate.clone();
    stale.pressure_pa_abs.insert("d".into(), 4e6);
    let Err(Reject::Operating { margins, .. }) = run(&network, &study, &stale) else {
        panic!("accepted a different pressure point")
    };
    assert!(
        margins
            .iter()
            .any(|m| m.object == "d" && m.quantity == "replay_pressure_error" && m.violated())
    );
    study.anchor_id = "d".into();
    assert!(matches!(
        run(&network, &study, &candidate),
        Err(Reject::Input { .. })
    ));
}
