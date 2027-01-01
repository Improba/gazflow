//! Invariance under changes of representation, distinct from analytical accuracy.
use super::*;
use gazflow_core::transient::TransientState;
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default)]
struct Change {
    rename: bool,
    reorder: bool,
    reverse: bool,
    scale: bool,
}

impl Change {
    fn factor(self) -> f64 {
        if self.scale { -1.5 } else { 1. }
    }
}

struct Experiment {
    run: Replay,
    nodes: BTreeMap<String, String>,
    pipes: BTreeMap<String, (String, bool)>,
    initial_mass: f64,
}

fn solve(input: &Value, change: Change, tolerance: f64) -> Result<Experiment, Stop> {
    let mut net = input["network"].clone();
    let mut nodes = BTreeMap::new();
    let mut pipes = BTreeMap::new();
    for (i, node) in net["nodes"].as_array_mut().unwrap().iter_mut().enumerate() {
        let id = node["id"].as_str().unwrap().to_owned();
        let name = if change.rename {
            format!("site-{}", 9 * i + 3)
        } else {
            id.clone()
        };
        node["id"] = json!(name);
        nodes.insert(id, name);
    }
    for (i, edge) in net["edges"].as_array_mut().unwrap().iter_mut().enumerate() {
        let id = edge["id"].as_str().unwrap().to_owned();
        let name = if change.rename {
            format!("line-{}", 7 * i + 5)
        } else {
            id.clone()
        };
        let reverse = change.reverse && i % 2 == 0;
        let mut ends = ["from", "to"].map(|k| &nodes[edge[k].as_str().unwrap()]);
        if reverse {
            ends.reverse();
        }
        edge["from"] = json!(ends[0]);
        edge["to"] = json!(ends[1]);
        edge["id"] = json!(name);
        pipes.insert(id, (name, reverse));
    }
    if change.reorder {
        for key in ["nodes", "edges"] {
            net[key].as_array_mut().unwrap().reverse();
        }
    }
    let network: Network = serde_json::from_value(net).unwrap();
    let knots = input["conditions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let remap = |key: &str, factor: f64| {
                row[key]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(node, value)| (&nodes[node], factor * value.as_f64().unwrap()))
                    .collect::<BTreeMap<_, _>>()
            };
            BoundaryKnot {
                time_s: row["time_s"].as_f64().unwrap(),
                transition: Transition::Linear,
                conditions: serde_json::from_value(json!({
                    "pressure_pa_abs":remap("pressure_pa_abs",1.),
                    "mass_injection_kg_s":remap("mass_injection_kg_s", change.factor())
                }))
                .unwrap(),
            }
        })
        .collect();
    let schedule = BoundarySchedule::new(knots).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(25.);
    let config = TransientConfig::new(hydraulic);
    let mut study = acoustic_study(&network, &schedule, &config, 0.125, 10.);
    study.solver.relative_tolerance = tolerance;
    let mut result = study.run(budget(80));
    let run = result.runs.pop().ok_or(result.stop)?;
    assert_eq!(run.series.samples.len(), 80);
    assert_eq!(run.series.accepted_steps, 80);
    assert!(run.series.step_reductions.is_empty());
    let initial_mass = run.initial.linepack_kg(&network).unwrap();
    Ok(Experiment {
        run,
        nodes,
        pipes,
        initial_mass,
    })
}

fn states(e: &Experiment) -> impl Iterator<Item = (f64, &TransientState, f64)> {
    std::iter::once((0., &e.run.initial, e.initial_mass)).chain(
        e.run.series.samples.iter().enumerate().map(|(i, s)| {
            assert_eq!(s.time_s, (i + 1) as f64 / 8.);
            assert_eq!(s.integrator, Integrator::TrBdf2);
            assert!(s.values.linepack_balance_error_kg.abs() <= 1e-7);
            assert!(s.values.state.cumulative_balance_error_kg.abs() <= 1e-7);
            (s.time_s, &s.values.state, s.values.linepack_kg)
        }),
    )
}

#[test]
fn acoustic_loop_preserves_physics_under_relabelling_reversal_and_scaling() {
    let data: Value = serde_json::from_str(include_str!(
        "../../../../../docs/science/validation/holdout69/loop75.json"
    ))
    .unwrap();
    let identity = Change::default();
    let combined = Change {
        rename: true,
        reorder: true,
        reverse: true,
        scale: false,
    };
    let baseline = solve(&data, identity, 1e-8).unwrap();
    let emit = std::env::var_os("GAZFLOW_TRANSFER75").is_some();
    if emit {
        println!();
        for (t, s, mass) in states(&baseline) {
            let flows = s
                .pipes
                .iter()
                .map(|(key, line)| {
                    (
                        key,
                        [line[0].mass_flow_kg_s, line.last().unwrap().mass_flow_kg_s],
                    )
                })
                .collect::<BTreeMap<_, _>>();
            println!("A75 {}", json!([t, s.pressure_pa_abs, flows, mass]));
        }
    }
    for change in [
        Change {
            rename: true,
            ..identity
        },
        Change {
            reorder: true,
            ..identity
        },
        Change {
            reverse: true,
            ..identity
        },
        combined,
        Change {
            scale: true,
            ..identity
        },
        Change {
            scale: true,
            ..combined
        },
    ] {
        let maxima = compare(&baseline, &solve(&data, change, 1e-8).unwrap(), change);
        if emit {
            println!(
                "A75_MAX {change:?} 1e-8 {maxima:?} pass={}",
                within_budget(maxima)
            );
        }
        // Both scaling trials are recorded counterexamples at the default
        // tolerance. Detect drift in their classification in either direction.
        assert_eq!(
            within_budget(maxima),
            !change.scale,
            "{change:?} {maxima:?}"
        );
        if change.scale {
            assert!(maxima[0] <= 1e-3 && maxima[1] > 1e-8 && maxima[2] > 1e-7);
        }
    }
    for tolerance in [1e-10, 1e-11] {
        let baseline = solve(&data, identity, tolerance).unwrap();
        let change = Change {
            scale: true,
            ..combined
        };
        let changed = match solve(&data, change, tolerance) {
            Ok(x) => x,
            Err(Stop::StepBudget { time_s }) if tolerance == 1e-11 && time_s < 10. => {
                if emit {
                    println!("A75_STOP {tolerance:e} step_budget {time_s}");
                }
                continue;
            }
            Err(stop) => panic!("unexpected failure at {tolerance:e}: {stop:?}"),
        };
        let maxima = compare(&baseline, &changed, change);
        assert!(within_budget(maxima), "{tolerance:e}: {maxima:?}");
        if emit {
            println!("A75_MAX {change:?} {tolerance:e} {maxima:?}");
        }
    }
}

fn within_budget(maxima: [f64; 3]) -> bool {
    maxima[0] <= 1e-3 && maxima[1] <= 1e-8 && maxima[2] <= 1e-7
}

fn compare(baseline: &Experiment, changed: &Experiment, change: Change) -> [f64; 3] {
    let mut maxima = [0_f64; 3];
    let k = change.factor();
    let scale = |p: f64| 3e6 + k * (p - 3e6);
    for ((time, original, mass), (now, test, stock)) in states(baseline).zip(states(changed)) {
        assert_eq!(time, now);
        let mut observe = |field: usize, error: f64| {
            assert!(error.is_finite());
            maxima[field] = maxima[field].max(error.abs());
        };
        observe(
            2,
            stock - (baseline.initial_mass + k * (mass - baseline.initial_mass)),
        );
        for (id, new) in &changed.nodes {
            observe(
                0,
                test.pressure_pa_abs[new] - scale(original.pressure_pa_abs[id]),
            );
        }
        for (id, (name, reversed)) in &changed.pipes {
            let line = &test.pipes[name];
            assert_eq!(original.pipes[id].len(), line.len());
            for (i, a) in original.pipes[id].iter().enumerate() {
                let b = &line[if *reversed { line.len() - 1 - i } else { i }];
                observe(0, b.pressure_pa_abs - scale(a.pressure_pa_abs));
                let sign = if *reversed { -1. } else { 1. };
                observe(1, b.mass_flow_kg_s - sign * k * a.mass_flow_kg_s);
            }
        }
    }
    maxima
}
