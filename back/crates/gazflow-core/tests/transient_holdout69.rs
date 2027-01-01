//! Frozen network and nomination cross. The analytical scorer is holdout69/score.py.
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
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition,
        adaptation::{RefinementPolicy, RefinementStudy, Replay, Stop},
        posterior::PosteriorPolicy,
    },
    units::Temperature,
};
use serde::Deserialize;
use serde_json::json;

type Tree = BTreeMap<String, (f64, f64)>;

#[derive(Deserialize)]
struct Cases {
    trees: BTreeMap<String, Tree>,
    nominations: BTreeMap<String, Vec<[f64; 4]>>,
}

fn network(tree: &Tree) -> Network {
    let ids: BTreeSet<_> = tree.keys().flat_map(|key| key.chars()).collect();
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
    let edges: Vec<_> = tree
        .iter()
        .map(|(id, (length, diameter))| {
            json!({"id":id,"kind":"pipe","from":&id[..1],"to":&id[1..],
               "length_m":length,"diameter_m":diameter,"roughness_m":0.})
        })
        .collect();
    serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap()
}

fn schedule(knots: &[[f64; 4]]) -> BoundarySchedule {
    BoundarySchedule::new(
        knots
            .iter()
            .map(|&[time_s, a, b, c]| BoundaryKnot {
                time_s,
                transition: Transition::Linear,
                conditions: serde_json::from_value(json!({
                    "pressure_pa_abs":{"s":3e6},
                    "mass_injection_kg_s":{"a":a,"b":b,"c":c}
                }))
                .unwrap(),
            })
            .collect(),
    )
    .unwrap()
}

fn check(id: &str, tree: &Tree, schedule: &BoundarySchedule, replay: &Replay, dx: f64, dt: f64) {
    for (pipe, (length, _)) in tree {
        assert_eq!(replay.cells[pipe] as f64 * dx, *length);
    }
    let series = &replay.series;
    assert!(series.step_reductions.is_empty());
    assert_eq!(series.accepted_steps, series.samples.len());
    assert_eq!(series.accepted_steps as f64 * dt, 20.);
    let mut signs = [false; 2];
    let mut rows = vec![];
    let emit = std::env::var_os("GAZFLOW_HOLDOUT69").is_some();
    for (i, sample) in series.samples.iter().enumerate() {
        let time = (i + 1) as f64 * dt;
        assert_eq!(sample.time_s, time);
        assert_eq!(sample.integrator, Integrator::TrBdf2);
        let v = &sample.values;
        let s = &v.state;
        let conditions = schedule.sample(time).unwrap();
        assert!(v.linepack_balance_error_kg.abs() <= 1e-7);
        assert!(s.cumulative_balance_error_kg.abs() <= 1e-7);
        assert!(v.linepack_kg.is_finite());
        assert_eq!(s.pressure_pa_abs["s"], 3e6);
        let mut balance = BTreeMap::<&str, f64>::new();
        let mut flows = BTreeMap::new();
        for pipe in tree.keys() {
            let line = &s.pipes[pipe];
            let q = [line[0].mass_flow_kg_s, line.last().unwrap().mass_flow_kg_s];
            assert!(q.into_iter().all(f64::is_finite));
            *balance.entry(&pipe[..1]).or_default() += q[0];
            *balance.entry(&pipe[1..]).or_default() -= q[1];
            flows.insert(pipe.as_str(), q);
        }
        for (&node, &sum) in &balance {
            assert!(s.pressure_pa_abs[node].is_finite());
            if node != "s" {
                let imposed = conditions
                    .mass_injection_kg_s
                    .get(node)
                    .map_or(0., |q| q.kg_per_second());
                assert!((sum - imposed).abs() <= 1e-8, "{id} {time} {node}");
            }
        }
        if (5.0..=10.).contains(&time) {
            signs[0] |= flows["ja"][0] < 0.;
            signs[1] |= flows["ja"][0] > 0.;
        }
        if emit {
            rows.push(json!([
                time,
                s.pressure_pa_abs,
                flows,
                v.linepack_kg,
                v.linepack_balance_error_kg,
                s.cumulative_balance_error_kg
            ]));
        }
    }
    assert_eq!(signs, [true, true]);
    if emit {
        println!("H69 {}", json!({"case":id,"dx":dx,"dt":dt,"rows":rows}));
    }
}

#[derive(Clone, Copy)]
enum Grids {
    Smoke,
    Original,
    Followup,
}

fn acoustic_study<'a>(
    network: &'a Network,
    schedule: &'a BoundarySchedule,
    config: &'a TransientConfig<'a>,
    dt: f64,
    duration_s: f64,
) -> RefinementStudy<'a> {
    RefinementStudy {
        network,
        schedule,
        config,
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
    }
}

fn budget(max_steps_per_run: usize) -> RefinementPolicy {
    RefinementPolicy {
        pressure_pa: 5.,
        flow_kg_s: 0.001,
        mole_fraction: 0.01,
        max_cells: 1024,
        max_runs: 1,
        max_steps_per_run,
    }
}

fn campaign(id: &str, tree: &Tree, knots: &[[f64; 4]], grids: Grids) {
    let network = network(tree);
    let schedule = schedule(knots);
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let requested: &[(f64, f64)] = match grids {
        Grids::Smoke => &[(50., 0.25)],
        Grids::Followup => &[(6.25, 0.03125)],
        Grids::Original => &[
            (50., 0.25),
            (50., 0.125),
            (50., 0.0625),
            (25., 0.0625),
            (25., 0.25),
        ],
    };
    for &(dx, dt) in requested {
        let mut hydraulic = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(320.).unwrap());
        hydraulic.max_cell_length_m = Some(dx);
        hydraulic.friction = Some(PipeFriction::Frictionless);
        let config = TransientConfig::new(hydraulic);
        let study = acoustic_study(&network, &schedule, &config, dt, 20.);
        assert_eq!(study.solver.relative_tolerance, 1e-8);
        let result = study.run(budget(if matches!(grids, Grids::Followup) {
            640
        } else {
            320
        }));
        let floor = dx / (800. * (1. - std::f64::consts::FRAC_1_SQRT_2));
        if dt <= floor {
            assert!(result.runs.is_empty());
            let Stop::TimeFloor {
                start_s,
                end_s,
                inverse_cfl_s,
                ..
            } = result.stop
            else {
                panic!("{id} {dx} {dt}: {:?}", result.stop);
            };
            assert_eq!((start_s, end_s), (0., 1.));
            assert!((floor - inverse_cfl_s).abs() < 1e-12);
            continue;
        }
        assert!(
            matches!(result.stop, Stop::RunBudget),
            "{id} {dx} {dt}: {:?}",
            result.stop
        );
        check(id, tree, &schedule, &result.runs[0], dx, dt);
        if dx == 25. {
            // Reuse independently solved trajectories from the posterior cross.
            let r = study
                .posterior(PosteriorPolicy {
                    pressure_pa: 5.,
                    flow_kg_s: 0.001,
                    linepack_kg: 0.001,
                    max_cells: 1024,
                    max_steps_per_run: 320,
                })
                .unwrap();
            for (run, x, t) in [
                (r.space.pilot.as_ref().unwrap(), 25., 0.125),
                (r.time.pilot.as_ref().unwrap(), 12.5, 0.25),
                (&r.candidate, 12.5, 0.125),
                (r.time.control.as_ref().unwrap(), 12.5, 0.0625),
                (r.space.control.as_ref().unwrap(), 6.25, 0.125),
            ] {
                check(id, tree, &schedule, run, x, t);
            }
            let space = r.space.indicators.unwrap();
            let time = r.time.indicators.unwrap();
            assert_eq!(space.common_steps, 160);
            assert_eq!(time.common_steps, 80);
            println!(
                "H69 {}",
                json!({"case":id,"status":r.status,"space":space,"time":time})
            );
        }
    }
}

fn inputs() -> Cases {
    serde_json::from_str(include_str!(
        "../../../../docs/science/validation/holdout69/cases.json"
    ))
    .unwrap()
}

#[test]
fn coarse_pulse_balance_and_reversal() {
    let cases = inputs();
    campaign(
        "cascade/pulse",
        &cases.trees["cascade"],
        &cases.nominations["pulse"],
        Grids::Smoke,
    );
}

#[test]
#[ignore = "28 trajectories, run under the validation profile with --ignored"]
fn signed_nominations_on_reserved_trees() {
    run(Grids::Original);
}

#[test]
#[ignore = "four additional uniform refinements after the reserved test"]
fn uniform_halving_followup() {
    run(Grids::Followup);
}

fn run(grids: Grids) {
    let cases = inputs();
    assert_eq!(cases.trees.len() * cases.nominations.len(), 4);
    for (name, tree) in &cases.trees {
        for (profile, knots) in &cases.nominations {
            campaign(&format!("{name}/{profile}"), tree, knots, grids);
        }
    }
}

#[path = "support/acoustic_transfer.rs"]
mod transfer;
