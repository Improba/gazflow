//! Independent replays for the registered precision80 protocol. The delay
//! solution and evaluations between solver endpoints live in score.py.
#[path = "support/acoustics.rs"]
mod acoustics;
use acoustics::{Case, Loads, Pipes, loop_case};
use gazflow_core::{
    network::Network,
    transient::{
        BoundarySchedule, TransientState, Transition,
        adaptation::{Replay, Stop},
        precision::{NestedReplays, Problem},
    },
};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

fn solve(
    network: &Network,
    schedule: &BoundarySchedule,
    duration_s: f64,
    dx: f64,
    dt: f64,
) -> Result<Replay, Stop> {
    acoustics::replay(network, schedule, duration_s, dx, dt, 320)
}

#[test]
fn detects_a_hidden_extremum_and_refuses_unsafe_interpolation() {
    // At rest on both meshes, insert a synthetic sensor peak and trough.
    let case = loop_case();
    let network = case.network();
    let schedule = case.schedule(Transition::Linear);
    let pilot = solve(&network, &schedule, 1., 25., 0.125).unwrap();
    let mut fine = solve(&network, &schedule, 1., 12.5, 0.0625).unwrap();
    let projection = |s: &TransientState| s.pressure_pa_abs.get("s").copied();
    for d in [12., -12.] {
        fine.series.samples[0]
            .values
            .state
            .pressure_pa_abs
            .insert("s".into(), 3e6 + d);
        let pair = NestedReplays::new(&schedule, &pilot, &fine).unwrap();
        let r = pair.probe(projection).unwrap();
        assert_eq!(r.shared.difference, 0.);
        for peak in [r.interior, r.excursion] {
            assert_eq!(peak.time_s, 0.0625);
            assert_eq!(peak.difference, d);
        }
        assert!(matches!(
            pair.probe(|_| None),
            Err(Problem::InvalidValue { .. })
        ));
    }
    assert!(matches!(
        NestedReplays::new(&case.schedule(Transition::Hold), &pilot, &fine),
        Err(Problem::Discontinuous)
    ));
    assert!(matches!(
        NestedReplays::new(&schedule, &pilot, &pilot),
        Err(Problem::NotNested { .. })
    ));
    fine.series.samples[0].values.active_mode_changed = true;
    assert!(matches!(
        NestedReplays::new(&schedule, &pilot, &fine),
        Err(Problem::Discontinuous)
    ));
    fine.series.samples[0].values.active_mode_changed = false;
    fine.series.samples[0].time_s = f64::NAN;
    assert!(matches!(
        NestedReplays::new(&schedule, &pilot, &fine),
        Err(Problem::NotNested { .. })
    ));
    fine.series.samples.pop();
    assert!(matches!(
        NestedReplays::new(&schedule, &pilot, &fine),
        Err(Problem::Incompatible)
    ));
}

fn campaign(id: &str, case: &Case) {
    let network = case.network();
    let schedule = case.schedule(Transition::Linear);
    let duration = case.loads.last().unwrap()[0];
    for dx in [25., 200. / 7.] {
        assert!(matches!(solve(&network, &schedule, duration, dx, 0.0625),
            Err(Stop::TimeFloor { start_s: 0., inverse_cfl_s, .. }) if inverse_cfl_s >= 0.0625));
    }
    let run = |grid, dx, dt| {
        let r = solve(&network, &schedule, duration, dx, dt).unwrap();
        let rows = acoustics::checked_rows(case, &network, &r, dx, dt);
        println!(
            "P80 {}",
            json!({"case":id,"grid":grid,"cells":r.cells,"rows":rows})
        );
        r
    };
    drop(run("B", 12.5, 0.125));
    for (grid, letter, dx) in [("A", "C", 25.), ("D", "E", 200. / 7.)] {
        let pilot = run(grid, dx, 0.125);
        let fine = run(letter, dx / 2., 0.0625);
        let pair = NestedReplays::new(&schedule, &pilot, &fine).unwrap();
        let mut gaps = BTreeMap::new();
        for node in pilot.initial.pressure_pa_abs.keys() {
            gaps.insert(
                node.clone(),
                pair.probe(|s| s.pressure_pa_abs.get(node).copied())
                    .unwrap(),
            );
        }
        for pipe in case.pipes.keys() {
            for i in [0, 1] {
                gaps.insert(
                    format!("{pipe}.{}", &pipe[i..=i]),
                    pair.probe(|s| {
                        let profile = s.pipes.get(pipe)?;
                        Some(
                            if i == 0 {
                                profile.first()?
                            } else {
                                profile.last()?
                            }
                            .mass_flow_kg_s,
                        )
                    })
                    .unwrap(),
                );
            }
        }
        gaps.insert(
            "kg".into(),
            pair.probe(|s| s.linepack_kg(&network)).unwrap(),
        );
        println!("P80 {}", json!({"case":id,"pair":grid,"gaps":gaps}));
    }
}

#[test]
#[ignore = "25 trajectories and 10 inverse CFL refusals, use the validation profile"]
fn registered_grids() {
    #[derive(Deserialize)]
    struct Trees {
        trees: BTreeMap<String, Pipes>,
        nominations: BTreeMap<String, Loads>,
    }
    let old: Trees = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/holdout69/cases.json"
    ))
    .unwrap();
    for (name, pipes) in old.trees {
        for (profile, loads) in &old.nominations {
            campaign(
                &format!("{name}/{profile}"),
                &Case {
                    pipes: pipes.clone(),
                    loads: loads.clone(),
                },
            );
        }
    }
    campaign("loop", &loop_case());
}
