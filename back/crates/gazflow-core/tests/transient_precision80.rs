//! Independent replays for the registered precision80 protocol. The delay
//! solution and evaluations between solver endpoints live in score.py.
use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::Network,
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientState, Transition,
        adaptation::{RefinementPolicy, RefinementStudy, Replay, Stop},
        precision::{NestedReplays, Problem},
    },
    units::Temperature,
};
use serde::Deserialize;
use serde_json::json;

type Pipes = BTreeMap<String, (f64, f64)>;
type Loads = Vec<Vec<f64>>;

#[derive(Deserialize)]
struct Case {
    pipes: Pipes,
    loads: Loads,
}

fn loop_case() -> Case {
    serde_json::from_str(include_str!(
        "../../../../docs/science/validation/precision80/loop.json"
    ))
    .unwrap()
}

impl Case {
    fn network(&self) -> Network {
        let ids: BTreeSet<_> = self.pipes.keys().flat_map(|key| key.chars()).collect();
        let nodes: Vec<_> = ids
            .into_iter()
            .map(|id| {
                let kind = match id {
                    's' => "entry",
                    'a' | 'b' | 'c' => "exit",
                    _ => "interior",
                };
                json!({"id":id, "kind":kind, "elevation_m":0.})
            })
            .collect();
        let edges: Vec<_> = self
            .pipes
            .iter()
            .map(|(id, (length, diameter))| {
                json!({"id":id,"kind":"pipe","from":&id[..1],"to":&id[1..],
                   "length_m":length,"diameter_m":diameter,"roughness_m":0.})
            })
            .collect();
        serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap()
    }

    fn schedule(&self, transition: Transition) -> BoundarySchedule {
        BoundarySchedule::new(
            self.loads
                .iter()
                .map(|row| {
                    let injection: BTreeMap<_, _> = "abc".chars().zip(&row[1..]).collect();
                    BoundaryKnot {
                        time_s: row[0],
                        transition,
                        conditions: serde_json::from_value(json!({
                            "pressure_pa_abs":{"s":3e6},
                            "mass_injection_kg_s":injection
                        }))
                        .unwrap(),
                    }
                })
                .collect(),
        )
        .unwrap()
    }
}

fn solve(
    network: &Network,
    schedule: &BoundarySchedule,
    duration_s: f64,
    dx: f64,
    dt: f64,
) -> Result<Replay, Stop> {
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.max_cell_length_m = Some(dx);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let study = RefinementStudy {
        network,
        schedule,
        config: &TransientConfig::new(hydraulic),
        model: ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        solver: SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                min_seconds: 0.001,
                max_seconds: dt,
                ..Default::default()
            },
            ..Default::default()
        },
        duration_s,
    };
    assert_eq!(study.solver.relative_tolerance, 1e-8);
    let mut campaign = study.run(RefinementPolicy {
        pressure_pa: 5.,
        flow_kg_s: 0.001,
        mole_fraction: 0.01,
        max_cells: 1024,
        max_runs: 1,
        max_steps_per_run: 320,
    });
    campaign.runs.pop().ok_or(campaign.stop)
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

fn trace(network: &Network, state: &TransientState) -> BTreeMap<String, f64> {
    let mut row = state.pressure_pa_abs.clone();
    for (id, pipe) in &state.pipes {
        row.insert(format!("{id}.{}", &id[..1]), pipe[0].mass_flow_kg_s);
        row.insert(
            format!("{id}.{}", &id[1..]),
            pipe.last().unwrap().mass_flow_kg_s,
        );
    }
    row.insert("kg".into(), state.linepack_kg(network).unwrap());
    assert!(row.values().all(|v| v.is_finite()));
    row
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
        for (pipe, &(length, _)) in &case.pipes {
            assert_eq!(r.cells[pipe], (length / dx).ceil() as usize);
        }
        assert_eq!(r.series.accepted_steps, r.series.samples.len());
        assert_eq!(r.series.accepted_steps as f64 * dt, duration);
        assert!(r.series.step_reductions.is_empty());
        let mut rows = vec![json!([0., trace(&network, &r.initial), 0., 0.])];
        for (i, s) in r.series.samples.iter().enumerate() {
            assert_eq!(s.time_s, (i + 1) as f64 * dt);
            assert_eq!(s.integrator, Integrator::TrBdf2);
            let v = &s.values;
            let row = trace(&network, &v.state);
            assert!((row["kg"] - v.linepack_kg).abs() <= 1e-7);
            assert!(v.linepack_balance_error_kg.abs() <= 1e-7);
            assert!(v.state.cumulative_balance_error_kg.abs() <= 1e-7);
            rows.push(json!([
                s.time_s,
                row,
                v.linepack_balance_error_kg,
                v.state.cumulative_balance_error_kg
            ]));
        }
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
