use super::*;

#[test]
fn a_pressure_preference_leaves_phase_one_and_the_physical_objective_unchanged() {
    use crate::gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    };
    use crate::options::{EosModel, ModelOptions, SolverOptions};
    use crate::result::{EosEvaluation, Fingerprint};
    use crate::units::Temperature;
    use serde_json::json;

    let network: Network = serde_json::from_value(json!({
        "nodes": [{"id":"a","kind":"entry","elevation_m":0},
                  {"id":"b","kind":"exit","elevation_m":0},
                  {"id":"c","kind":"entry","elevation_m":0},
                  {"id":"d","kind":"exit","elevation_m":0}],
        "edges": [{"id":"ab","kind":"short_pipe","from":"a","to":"b"},
                  {"id":"cd","kind":"short_pipe","from":"c","to":"d"},
                  {"id":"bc","kind":"valve","from":"b","to":"c"}]
    }))
    .unwrap();
    let defaults: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":4e6},
        "mass_injection_kg_s":{"b":-2.0,"c":3.0,"d":-3.0},
        "closed_elements":["bc"]
    }))
    .unwrap();
    let nomination = Nomination {
        anchor_id: "a".into(),
        boundaries: [("a", 2.0), ("b", -2.0), ("c", 3.0), ("d", -3.0)]
            .into_iter()
            .map(|(id, q)| {
                let q = Some(MassFlow::from_kg_per_second(q).unwrap());
                (
                    id.into(),
                    crate::nova::verify::NominatedBoundary {
                        injection_kg_s: Bounds { min: q, max: q },
                        pressure_pa_abs: Bounds::default(),
                    },
                )
            })
            .collect(),
    };
    let model = ModelOptions {
        eos: EosModel::IdealGas,
        ..Default::default()
    };
    let stamp = ModelStamp::new(
        model,
        SolverOptions::default(),
        Fingerprint::from_bytes(b"detached run"),
        Fingerprint::from_bytes(b"detached controls"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let eos = IdealGas::new(2200.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(288.0).unwrap());
    let options = NlpOptions {
        starts: 1,
        ..Default::default()
    };
    let run = |preference: &[&str]| {
        let result = optimize(
            &network,
            &nomination,
            &defaults,
            &config,
            stamp.clone(),
            &options,
            preference,
        )
        .unwrap();
        let SearchResult::Candidate(candidate) = result else {
            panic!("could not optimize balanced components: {result:?}");
        };
        candidate
    };
    let without = run(&[]);
    let preferred = run(&["c"]);
    assert_eq!(
        preferred.phase_one.normalized_sum,
        without.phase_one.normalized_sum
    );
    assert_eq!(preferred.phase_two_objective_si, Some(0.0));
    for (id, flow) in &without.conditions.mass_injection_kg_s {
        let actual = preferred.conditions.mass_injection_kg_s[id].kg_per_second();
        assert!((actual - flow.kg_per_second()).abs() <= options.tolerance.mass_kg_s);
    }
}

#[test]
fn acceptance_is_never_looser_than_the_replay_envelope_tolerance() {
    let loose = Tolerance {
        mass_kg_s: 1e-3,
        pressure_pa: 1e3,
        replay_relative: 1e-3,
    };
    assert_eq!(acceptance_level(loose, 10.0, 1e6, 1e-8), 1e-8);
    // A declared tolerance already stricter than the replay's keeps governing.
    let strict = Tolerance {
        mass_kg_s: 1e-12,
        pressure_pa: 1e-3,
        replay_relative: 1e-6,
    };
    assert_eq!(acceptance_level(strict, 1.0, 1e6, 1e-8), 1e-12);
}

#[test]
fn relaxation_levels_decrease_to_the_target() {
    for target in [1e-12, 1e-8, 5e-6, 1e-3, 1e-2] {
        let schedule = relaxation_schedule(target, true);
        assert_eq!(*schedule.last().unwrap(), target);
        assert!(schedule.windows(2).all(|w| w[0] > w[1]), "{schedule:?}");
        assert!(schedule.iter().all(|&tau| tau >= target), "{schedule:?}");
    }
    assert_eq!(
        relaxation_schedule(1e-12, true),
        vec![1e-3, 1e-5, 1e-7, 1e-9, 1e-12]
    );
    assert_eq!(relaxation_schedule(1e-12, false), vec![1e-12]);
}

#[test]
fn relaxed_products_are_judged_against_their_own_level() {
    let acceptance = 1e-6;
    let slack = 1e-7;
    let tau = acceptance * acceptance;
    // rows: factor a, factor b, product a*b <= tau
    let bounds = [
        [0.0, f64::INFINITY],
        [0.0, f64::INFINITY],
        [f64::NEG_INFINITY, tau],
    ];
    let judge = |a: f64, b: f64, product: f64| {
        judge_rows(&[a, b, product], &bounds, &[2], acceptance, slack).1
    };
    assert!(judge(0.0, 0.3, 0.0));
    assert!(judge(1e-3, 1e-9, tau));
    // a product below `acceptance` but far above tau, once accepted, is now refused
    assert!(!judge(1e-3, 9e-4, 9e-7));
    // a negative factor within the acceptance is tolerated, beyond it is not
    assert!(judge(-0.5e-6, 0.3, 0.0));
    assert!(!judge(-2e-6, 0.3, 0.0));
    assert!(!judge(0.0, f64::NAN, 0.0));
}
