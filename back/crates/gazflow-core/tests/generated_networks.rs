//! Generated acoustic networks. The independent physical verdict lives in generated78/score.py.
use std::collections::BTreeMap;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Element, Network},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, NewtonPolicy, TransientConfig, Transition,
        adaptation::{RefinementPolicy, RefinementStudy, Replay},
    },
    units::{Length, Temperature},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const INPUTS: &str = include_str!("../../../../docs/science/validation/generated78/inputs.jsonl");
const REST: f64 = 3e6;

#[derive(Deserialize)]
struct Case {
    id: String,
    network: Network,
    conditions: Vec<Knot>,
}

#[derive(Deserialize)]
struct Knot {
    time_s: f64,
    pressure_pa_abs: BTreeMap<String, f64>,
    mass_injection_kg_s: BTreeMap<String, f64>,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Change {
    Baseline,
    Relabel,
    Reverse,
    Combined,
    Half,
    Double,
    Invert,
}

impl Change {
    fn length(self) -> f64 {
        match self {
            Self::Half => 0.5,
            Self::Double => 2.,
            _ => 1.,
        }
    }

    fn amplitude(self) -> f64 {
        if self == Self::Invert { -1.5 } else { 1. }
    }

    fn reversed(self, i: usize) -> bool {
        self == Self::Combined || (self == Self::Reverse && i % 2 == 0)
    }
}

struct Trial {
    network: Network,
    schedule: BoundarySchedule,
    // Always indexed in original storage order, before any permutation.
    nodes: Vec<String>,
    pipes: Vec<String>,
}

fn transform(case: &Case, change: Change) -> Trial {
    let mut network = case.network.clone();
    let rename = matches!(change, Change::Relabel | Change::Combined);
    let names = |prefix: &str, old: Vec<&str>| {
        let n = old.len();
        old.into_iter()
            .enumerate()
            .map(|(i, id)| {
                if rename {
                    format!("{prefix}-{:02}", n - i)
                } else {
                    id.to_owned()
                }
            })
            .collect::<Vec<_>>()
    };
    let nodes = names(
        "site",
        network.nodes.iter().map(|n| n.id.as_str()).collect(),
    );
    let pipes = names(
        "line",
        network
            .elements
            .iter()
            .map(|e| e.link().id.as_str())
            .collect(),
    );
    let map: BTreeMap<_, _> = case
        .network
        .nodes
        .iter()
        .map(|n| &n.id)
        .zip(&nodes)
        .collect();
    for (node, id) in network.nodes.iter_mut().zip(&nodes) {
        node.id.clone_from(id);
    }
    let scale = change.length();
    for (i, edge) in network.elements.iter_mut().enumerate() {
        let Element::Pipe {
            link,
            length_m,
            diameter_m,
            ..
        } = edge
        else {
            unreachable!()
        };
        link.id.clone_from(&pipes[i]);
        link.from = map[&link.from].clone();
        link.to = map[&link.to].clone();
        if change.reversed(i) {
            std::mem::swap(&mut link.from, &mut link.to);
        }
        for dim in [length_m, diameter_m] {
            *dim = Length::from_metres(dim.metres() * scale).unwrap();
        }
    }
    if rename {
        network.nodes.reverse();
        network.elements.reverse();
    }
    let remap = |values: &BTreeMap<String, f64>, factor: f64| {
        values
            .iter()
            .map(|(id, x)| (map[id], x * factor))
            .collect::<BTreeMap<_, _>>()
    };
    let flow_scale = scale.powi(2) * change.amplitude();
    let knots = case
        .conditions
        .iter()
        .map(|k| {
            let conditions = json!({
                "pressure_pa_abs": remap(&k.pressure_pa_abs, 1.),
                "mass_injection_kg_s": remap(&k.mass_injection_kg_s, flow_scale),
            });
            BoundaryKnot {
                time_s: k.time_s * scale,
                transition: Transition::Linear,
                conditions: serde_json::from_value(conditions).unwrap(),
            }
        })
        .collect();
    Trial {
        network,
        schedule: BoundarySchedule::new(knots).unwrap(),
        nodes,
        pipes,
    }
}

#[derive(Default, Serialize)]
struct Audit {
    step_kg: f64,
    cumulative_kg: f64,
    node_kg_s: f64,
    reversal: bool,
}

struct Run {
    audit: Audit,
    factorizations: u64,
    // All points in canonical order, including time zero.
    pressures: Vec<f64>,
    flows: Vec<f64>,
    masses: Vec<f64>,
    // Only the baseline needs an endpoint trace for the external scorer.
    rows: Vec<Value>,
}

fn integrate(
    network: &Network,
    schedule: &BoundarySchedule,
    change: Change,
    steps: usize,
    relative_tolerance: f64,
    policy: NewtonPolicy,
) -> Result<Replay, String> {
    let dt = change.length() / 8.;
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(25. * change.length());
    let mut config = TransientConfig::new(hydraulic);
    config.newton_policy = policy;
    let study = RefinementStudy {
        network,
        schedule,
        config: &config,
        model: ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        solver: SolverOptions {
            integrator: Integrator::TrBdf2,
            relative_tolerance,
            step_control: StepControl {
                adaptive: false,
                min_seconds: 0.001,
                max_seconds: dt,
                ..Default::default()
            },
            ..Default::default()
        },
        duration_s: dt * steps as f64,
    };
    let mut result = study.run(RefinementPolicy {
        pressure_pa: 5.,
        flow_kg_s: 0.001,
        mole_fraction: 0.01,
        max_cells: 1024,
        max_runs: 1,
        max_steps_per_run: steps,
    });
    let replay = result.runs.pop().ok_or_else(|| result.stop.to_string())?;
    let series = &replay.series;
    if series.accepted_steps != steps
        || series.samples.len() != steps
        || !series.step_reductions.is_empty()
        || series
            .samples
            .iter()
            .enumerate()
            .any(|(i, s)| s.time_s != dt * (i + 1) as f64 || s.integrator != Integrator::TrBdf2)
    {
        return Err("calendar or integrator changed".into());
    }
    Ok(replay)
}

fn solve(
    case: &Case,
    change: Change,
    steps: usize,
    relative_tolerance: f64,
    policy: NewtonPolicy,
) -> Result<Run, String> {
    let Trial {
        network,
        schedule,
        nodes,
        pipes,
    } = transform(case, change);
    let replay = integrate(
        &network,
        &schedule,
        change,
        steps,
        relative_tolerance,
        policy,
    )?;
    let series = &replay.series;
    let initial_mass = replay.initial.linepack_kg(&network).unwrap();
    let states = std::iter::once((0., &replay.initial, initial_mass, 0.)).chain(
        series.samples.iter().map(|s| {
            (
                s.time_s,
                &s.values.state,
                s.values.linepack_kg,
                s.values.linepack_balance_error_kg,
            )
        }),
    );
    let mut audit = Audit::default();
    let mut signs = vec![[false; 2]; pipes.len()];
    let (mut pressures, mut flows, mut masses, mut rows) = (vec![], vec![], vec![], vec![]);
    for (time, state, mass, defect) in states {
        let cumulative = state.cumulative_balance_error_kg;
        if !(mass.is_finite() && mass > 0. && defect.is_finite() && cumulative.is_finite())
            || state.pressure_pa_abs.len() != nodes.len()
            || state.pipes.len() != pipes.len()
            || state.pressure_pa_abs[&nodes[0]] != REST
        {
            return Err(format!("invalid state at {time}"));
        }
        masses.push(mass);
        audit.step_kg = audit.step_kg.max(defect.abs());
        audit.cumulative_kg = audit.cumulative_kg.max(cumulative.abs());
        pressures.extend(nodes.iter().map(|id| state.pressure_pa_abs[id]));
        let mut balance = BTreeMap::<&str, f64>::new();
        let mut endpoints = BTreeMap::new();
        for edge in &network.elements {
            let link = edge.link();
            let line = &state.pipes[&link.id];
            let q = [line[0].mass_flow_kg_s, line.last().unwrap().mass_flow_kg_s];
            *balance.entry(&link.from).or_default() += q[0];
            *balance.entry(&link.to).or_default() -= q[1];
            endpoints.insert(&link.id, q);
        }
        let conditions = schedule.sample(time).unwrap();
        for id in &nodes[1..] {
            let expected = conditions
                .mass_injection_kg_s
                .get(id)
                .map_or(0., |q| q.kg_per_second());
            audit.node_kg_s = audit.node_kg_s.max((balance[id.as_str()] - expected).abs());
        }
        for (i, id) in pipes.iter().enumerate() {
            let line = &state.pipes[id];
            let Element::Pipe { length_m, .. } = case.network.elements[i] else {
                unreachable!()
            };
            if line.len() != replay.cells[id] + 1
                || replay.cells[id] as f64 * 25. != length_m.metres()
            {
                return Err(format!("unexpected mesh on {id}"));
            }
            for j in 0..line.len() {
                let (index, sign) = if change.reversed(i) {
                    (line.len() - 1 - j, -1.)
                } else {
                    (j, 1.)
                };
                let point = line[index];
                let flow = point.mass_flow_kg_s * sign;
                pressures.push(point.pressure_pa_abs);
                flows.push(flow);
                if j == 0 {
                    signs[i][0] |= flow < -1e-8;
                    signs[i][1] |= flow > 1e-8;
                }
            }
        }
        if change == Change::Baseline {
            rows.push(json!([time, state.pressure_pa_abs, endpoints, mass]));
        }
    }
    if !pressures.iter().chain(&flows).all(|x| x.is_finite()) {
        return Err("nonfinite signal".into());
    }
    // The generator appends both terminal links last, pointing away from the junction.
    audit.reversal = signs[pipes.len() - 2..].contains(&[true, true]);
    Ok(Run {
        audit,
        factorizations: series
            .samples
            .iter()
            .map(|s| u64::from(s.values.numeric_factorizations))
            .sum(),
        pressures,
        flows,
        masses,
        rows,
    })
}

fn compare(base: &Run, other: &Run, change: Change) -> [f64; 3] {
    let gap = |a: &[f64], b: &[f64], scale: f64, rest: f64| {
        assert_eq!(a.len(), b.len());
        a.iter()
            .zip(b)
            .map(|(x, y)| ((rest + (x - rest) * change.amplitude()) * scale - y).abs())
            .fold(0., f64::max)
    };
    [
        gap(&base.pressures, &other.pressures, 1., REST),
        gap(&base.flows, &other.flows, change.length().powi(2), 0.),
        gap(
            &base.masses,
            &other.masses,
            change.length().powi(3),
            base.masses[0],
        ),
    ]
}

#[test]
fn combined_change_moves_the_source_and_reverses_the_terminal_links() {
    for line in INPUTS.lines() {
        let case: Case = serde_json::from_str(line).unwrap();
        let trial = transform(&case, Change::Combined);
        let source = &trial.network.nodes.last().unwrap().id;
        assert_ne!(source, "n0");
        assert_eq!(
            trial.schedule.sample(0.).unwrap().pressure_pa_abs[source].pascals(),
            REST
        );
        assert_eq!(&trial.network.elements.last().unwrap().link().to, source);
        let controls = trial.schedule.sample(0.).unwrap().mass_injection_kg_s;
        for pipe in &trial.network.elements[..2] {
            assert!(controls.contains_key(&pipe.link().from));
        }
    }
}

#[test]
fn signed_permutation_preserves_the_first_network() {
    let case = serde_json::from_str(INPUTS.lines().next().unwrap()).unwrap();
    // Exercise the start of the first ramp. The selective experiment checks reversals.
    let base = solve(&case, Change::Baseline, 8, 1e-8, NewtonPolicy::default()).unwrap();
    let other = solve(&case, Change::Combined, 8, 1e-8, NewtonPolicy::default()).unwrap();
    for run in [&base, &other] {
        assert!(run.flows.iter().any(|q| q.abs() > 0.1));
        assert!(run.audit.step_kg <= 1e-7 && run.audit.cumulative_kg <= 1e-7);
        assert!(run.audit.node_kg_s <= 1e-8);
    }
    let [p, q, m] = compare(&base, &other, Change::Combined);
    assert!(p <= 0.001 && q <= 1e-8 && m <= 1e-7, "{p} {q} {m}");
}

#[test]
#[ignore = "emit all 168 solves for generated78/score.py, which owns the campaign verdict"]
fn emit_generated_networks() {
    collect_campaign(1e-8, None);
}

#[test]
#[ignore = "secondary Newton tolerance control for generated78/score.py --tight"]
fn emit_newton_control() {
    collect_campaign(1e-10, None);
}

#[test]
#[ignore = "work package 88, ordinary control with numerical factorization counts"]
fn emit_scaling88_auto() {
    collect_campaign(1e-8, Some(NewtonPolicy::Auto));
}

#[test]
#[ignore = "work package 88, fresh Newton directions and endpoint refinement"]
fn emit_scaling88_refine() {
    collect_campaign(1e-8, Some(NewtonPolicy::Refine));
}

#[test]
#[ignore = "work package 98, verify the current step on each passive acceptance"]
fn emit_verify98() {
    collect_campaign(1e-8, Some(NewtonPolicy::Verify));
}

fn collect_campaign(relative_tolerance: f64, policy: Option<NewtonPolicy>) {
    emit(relative_tolerance, policy, |case, change| {
        solve(
            case,
            change,
            80,
            relative_tolerance,
            policy.unwrap_or_default(),
        )
    });
}

#[path = "support/acoustic99.rs"]
mod acoustic99;

#[test]
#[ignore = "work package 99, lossless waves on the generated graph suite"]
fn emit_characteristics99() {
    emit(1e-8, None, acoustic99::solve);
}

fn emit(
    relative_tolerance: f64,
    policy: Option<NewtonPolicy>,
    simulate: impl Fn(&Case, Change) -> Result<Run, String>,
) {
    for line in INPUTS.lines() {
        let case: Case = serde_json::from_str(line).unwrap();
        let mut base: Option<Run> = None;
        for change in [
            Change::Baseline,
            Change::Relabel,
            Change::Reverse,
            Change::Combined,
            Change::Half,
            Change::Double,
            Change::Invert,
        ] {
            let mut record = json!({"id":case.id, "change":change});
            if let Some(policy) = policy {
                record["newton_policy"] = json!(format!("{policy:?}"));
            }
            if relative_tolerance != 1e-8 || policy.is_some() {
                record["relative_tolerance"] = json!(relative_tolerance);
            }
            match simulate(&case, change) {
                Err(error) => record["error"] = json!(error),
                Ok(mut run) => {
                    record["audit"] = json!(run.audit);
                    if policy.is_some() {
                        record["factorizations"] = json!(run.factorizations);
                    }
                    if change == Change::Baseline {
                        record["rows"] = Value::Array(std::mem::take(&mut run.rows));
                        base = Some(run);
                    } else if let Some(baseline) = &base {
                        record["gap"] = json!(compare(baseline, &run, change));
                    }
                }
            }
            println!("\nG78 {record}");
        }
    }
}
