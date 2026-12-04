//! Loads external GasLib topologies through the normal importer before timing the steady solve.

#[path = "support/gaslib4197.rs"]
mod gaslib4197;
#[path = "support/passive_case.rs"]
mod passive_case;

use std::{
    collections::{BTreeMap, BTreeSet},
    hint::black_box,
};

use criterion::{Criterion, criterion_group, criterion_main};
use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Element, Network, NodeKind, SimulationConditions},
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, WarmStart, solve},
    units::{MassFlow, Temperature},
};
use gazflow_io::{v2::validation_case, workspace};

fn pressure_case(name: &str) -> (Network, SimulationConditions) {
    if name == "GasLib-135" {
        let path = workspace::docs_dir()
            .join("science/validation/cases/v4_pandapipes_gaslib135/case.json");
        let file = std::fs::File::open(&path)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let case = serde_json::from_reader(file).unwrap();
        return validation_case::read_simulation(&case)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }
    passive_case::original_passive_case(name)
}

fn stamp(
    network: &Network,
    conditions: &SimulationConditions,
    evaluation: EosEvaluation,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions::default(),
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        evaluation,
    )
    .unwrap()
}

fn run(c: &mut Criterion) {
    let temperature = Temperature::from_kelvin(288.15).unwrap();
    let composition = Composition::pure(Component::Methane);
    let fractions = [1.0];
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: vec![composition],
            simplex_degree: 0,
        },
    )
    .unwrap();
    if let Ok(case) = std::env::var("GAZFLOW_L4_STEADY_DIAGNOSTIC") {
        let anchor_link = match case.as_str() {
            "4197" => None,
            "4197-pipe" => Some("pipe_1708"),
            "4197-resistor" => Some("resistor_20"),
            _ => panic!("unknown steady diagnostic: {case}"),
        };
        diagnose_4197(&composition, temperature, &table, &fractions, anchor_link);
        return;
    }
    if let Ok(case) = std::env::var("GAZFLOW_L6_TRANSIENT_CASE") {
        let cases = ["GasLib-135", "GasLib-582", "GasLib-4197"];
        assert!(
            case == "all" || cases.contains(&case.as_str()),
            "unknown transient benchmark: {case}"
        );
        let mut complete = true;
        for name in cases {
            if case == "all" || case == name {
                complete &= transient_probe(name, &composition, temperature, &table, &fractions);
            }
        }
        assert!(complete, "at least one transient benchmark failed");
        return;
    }
    for name in ["GasLib-135", "GasLib-582", "GasLib-4197"] {
        let bounded =
            (name == "GasLib-4197").then(|| gaslib4197::Case::load(&workspace::data_dir()));
        let original;
        let (network, conditions) = if let Some(case) = &bounded {
            passive_case::check_prescribed_pressure_bounds(&case.network, &case.conditions)
                .unwrap();
            (&case.network, &case.conditions)
        } else {
            original = pressure_case(name);
            (&original.0, &original.1)
        };
        let mut group = c.benchmark_group(name);
        let mut direct = SteadyConfig::new(&Gerg2008, &composition, temperature);
        direct.assembly = AssemblyMode::Parallel;
        let mut tabulated = SteadyConfig::new(&Gerg2008, &composition, temperature);
        tabulated.assembly = AssemblyMode::Parallel;
        tabulated.table = Some((&table, &fractions));
        for (regime, config, evaluation) in [
            ("gerg_direct", &direct, EosEvaluation::Direct),
            ("gerg_pressure_table", &tabulated, table.evaluation()),
        ] {
            let template = stamp(network, conditions, evaluation);
            let cold = solve(network, conditions, config, None, template.clone())
                .unwrap_or_else(|failure| panic!("{name}/{regime}: {failure:?}"));
            let warm = WarmStart::from(cold.values());
            // Perturb withdrawal to time a neighboring solve and not an identical replay.
            let mut perturbed = conditions.clone();
            for injection in perturbed.mass_injection_kg_s.values_mut() {
                *injection =
                    MassFlow::from_kg_per_second(injection.kg_per_second() * 1.01).unwrap();
            }
            let neighboring = stamp(network, &perturbed, evaluation);
            let warm_probe = solve(
                network,
                &perturbed,
                config,
                Some(&warm),
                neighboring.clone(),
            )
            .unwrap_or_else(|failure| panic!("{name}/{regime} warm: {failure:?}"));
            if let Some(case) = &bounded {
                let selected_table = (evaluation != EosEvaluation::Direct).then_some(&table);
                let cold_check = case.verify(
                    conditions,
                    cold.values(),
                    &composition,
                    temperature,
                    selected_table,
                );
                let warm_check = case.verify(
                    &perturbed,
                    warm_probe.values(),
                    &composition,
                    temperature,
                    selected_table,
                );
                eprintln!(
                    "{name}/{regime} independent checks: cold {cold_check:?}; warm {warm_check:?}"
                );
            }
            eprintln!(
                "{name}/{regime}: {} nodes, {} retained/passive links, cold {} iterations, warm {} iterations",
                network.nodes.len(),
                network.elements.len(),
                cold.report().iterations,
                warm_probe.report().iterations
            );
            group.bench_function(format!("{regime}_cold"), |bencher| {
                bencher.iter(|| {
                    black_box(solve(network, conditions, config, None, template.clone()).unwrap())
                });
            });
            group.bench_function(format!("{regime}_warm"), |bencher| {
                bencher.iter(|| {
                    black_box(
                        solve(
                            network,
                            &perturbed,
                            config,
                            Some(&warm),
                            neighboring.clone(),
                        )
                        .unwrap(),
                    )
                });
            });
            if name == "GasLib-135" && evaluation == EosEvaluation::Direct {
                mesh_comparison(
                    network,
                    conditions,
                    cold.values(),
                    &composition,
                    temperature,
                );
            }
        }
        group.finish();
    }
}

// Separate controlled diagnostic. The timed fixture keeps its original injections.
fn diagnose_4197(
    composition: &Composition,
    temperature: Temperature,
    table: &GasTable,
    fractions: &[f64],
    anchor_link: Option<&str>,
) {
    let (mut network, mut original) = pressure_case("GasLib-4197");
    if let Some(link) = anchor_link {
        keep_component(&mut network, &mut original, link);
        eprintln!(
            "component of {link}: {} nodes, {} edges",
            network.nodes.len(),
            network.elements.len()
        );
    }
    let mut direct = SteadyConfig::new(&Gerg2008, composition, temperature);
    direct.assembly = AssemblyMode::Parallel;
    let mut tabulated = SteadyConfig::new(&Gerg2008, composition, temperature);
    tabulated.assembly = AssemblyMode::Parallel;
    tabulated.table = Some((table, fractions));
    for (name, config, evaluation) in [
        ("gerg_direct", &direct, EosEvaluation::Direct),
        ("gerg_pressure_table", &tabulated, table.evaluation()),
    ] {
        let mut previous = None;
        for multiplier in [0.0, 0.01, 0.1, 0.25, 0.5, 1.0] {
            let mut conditions = original.clone();
            for injection in conditions.mass_injection_kg_s.values_mut() {
                *injection =
                    MassFlow::from_kg_per_second(injection.kg_per_second() * multiplier).unwrap();
            }
            let template = stamp(&network, &conditions, evaluation);
            let start = std::time::Instant::now();
            let cold = solve(&network, &conditions, config, None, template.clone());
            describe_probe(name, multiplier, "cold", start.elapsed(), &cold);
            let mut warm = None;
            if let Some(state) = previous.as_ref() {
                let start = std::time::Instant::now();
                let result = solve(&network, &conditions, config, Some(state), template);
                describe_probe(name, multiplier, "warm", start.elapsed(), &result);
                warm = Some(result);
            }
            if let Some(converged) = cold.ok().or_else(|| warm.and_then(Result::ok)) {
                previous = Some(WarmStart::from(converged.values()));
            }
        }
    }
}

fn keep_component(network: &mut Network, conditions: &mut SimulationConditions, link_id: &str) {
    let link = network
        .elements
        .iter()
        .find(|element| element.link().id == link_id)
        .unwrap()
        .link();
    let mut neighbors = BTreeMap::<_, Vec<_>>::new();
    for element in &network.elements {
        let link = element.link();
        neighbors
            .entry(link.from.as_str())
            .or_default()
            .push(link.to.as_str());
        neighbors
            .entry(link.to.as_str())
            .or_default()
            .push(link.from.as_str());
    }
    let mut stack = vec![link.from.as_str()];
    let mut seen = BTreeSet::from([link.from.as_str()]);
    while let Some(node) = stack.pop() {
        for &next in &neighbors[node] {
            if seen.insert(next) {
                stack.push(next);
            }
        }
    }
    let nodes: BTreeSet<_> = seen.into_iter().map(str::to_owned).collect();
    network.nodes.retain(|node| nodes.contains(&node.id));
    network
        .elements
        .retain(|element| nodes.contains(&element.link().from));
    network.gas_sources.retain(|node, _| nodes.contains(node));
    conditions
        .pressure_pa_abs
        .retain(|node, _| nodes.contains(node));
    conditions
        .mass_injection_kg_s
        .retain(|node, _| nodes.contains(node));
}

fn describe_probe(
    name: &str,
    multiplier: f64,
    initialization: &str,
    elapsed: std::time::Duration,
    result: &Result<
        gazflow_core::result::Solution<gazflow_core::steady::SteadyResult>,
        gazflow_core::result::SolveError,
    >,
) {
    match result {
        Ok(solution) => {
            let values = solution.values();
            let minimum = values
                .pressure_pa_abs
                .values()
                .copied()
                .fold(f64::INFINITY, f64::min);
            let maximum = values.pressure_pa_abs.values().copied().fold(0.0, f64::max);
            let maximum_flow = values
                .mass_flow_kg_s
                .values()
                .copied()
                .map(f64::abs)
                .fold(0.0, f64::max);
            eprintln!(
                "{name} factor={multiplier} {initialization}: {elapsed:?}, {} iterations, p=[{minimum:.3e}, {maximum:.3e}] Pa, max |q|={maximum_flow:.3e} kg/s",
                solution.report().iterations
            );
        }
        Err(gazflow_core::result::SolveError::NotConverged { reason, report, .. }) => eprintln!(
            "{name} factor={multiplier} {initialization}: {elapsed:?}, {reason}, {report:?}"
        ),
        Err(error) => {
            eprintln!("{name} factor={multiplier} {initialization}: {elapsed:?}, {error}")
        }
    }
}

fn mesh_comparison(
    network: &Network,
    conditions: &SimulationConditions,
    coarse: &gazflow_core::steady::SteadyResult,
    composition: &Composition,
    temperature: Temperature,
) {
    // Split each pipe into 32 geometrically equal pieces without rounding the
    // target cell size across the many different lengths of this topology.
    let mut fine_network = network.clone();
    fine_network.elements.clear();
    for element in &network.elements {
        let Element::Pipe { link, length_m, .. } = element else {
            fine_network.elements.push(element.clone());
            continue;
        };
        let from = network
            .nodes
            .iter()
            .find(|node| node.id == link.from)
            .unwrap();
        let to = network
            .nodes
            .iter()
            .find(|node| node.id == link.to)
            .unwrap();
        let mut prior = from.id.clone();
        for index in 0..32 {
            let next = if index == 31 {
                to.id.clone()
            } else {
                let mut interior = from.clone();
                interior.id = format!("__mesh_node_{}_{index}", link.id);
                interior.kind = NodeKind::Interior;
                interior.elevation_m = from.elevation_m
                    + (to.elevation_m - from.elevation_m) * f64::from(index + 1) / 32.0;
                interior.coordinates = None;
                interior.pressure_bounds_pa_abs = Default::default();
                interior.mass_flow_bounds_kg_s = Default::default();
                let id = interior.id.clone();
                fine_network.nodes.push(interior);
                id
            };
            let mut segment = element.clone();
            if let Element::Pipe {
                link: child,
                length_m: length,
                ..
            } = &mut segment
            {
                child.id = if index == 0 {
                    link.id.clone()
                } else {
                    format!("__mesh_{}_{index}", link.id)
                };
                child.from = prior;
                child.to = next.clone();
                *length =
                    gazflow_core::units::Length::from_metres(length_m.metres() / 32.0).unwrap();
            }
            fine_network.elements.push(segment);
            prior = next;
        }
    }
    let mut config = SteadyConfig::new(&Gerg2008, composition, temperature);
    config.assembly = AssemblyMode::Parallel;
    let fine = solve(
        &fine_network,
        conditions,
        &config,
        None,
        stamp(&fine_network, conditions, EosEvaluation::Direct),
    )
    .unwrap_or_else(|failure| panic!("GasLib-135, 32 cells: {failure:?}"));
    let p_error = coarse
        .pressure_pa_abs
        .iter()
        .map(|(node, p)| (p / fine.values().pressure_pa_abs[node] - 1.0).abs())
        .fold(0.0, f64::max);
    let flow_error = coarse
        .mass_flow_kg_s
        .iter()
        .map(|(edge, q)| (q - fine.values().mass_flow_kg_s[edge]).abs())
        .fold(0.0, f64::max);
    eprintln!(
        "GasLib-135, 1 vs 32 cells: max relative p error {p_error:.6e}, max absolute flow error {flow_error:.6e} kg/s"
    );
}

criterion_group!(benches, run);
criterion_main!(benches);

fn transient_probe(
    name: &str,
    composition: &Composition,
    temperature: Temperature,
    table: &GasTable,
    fractions: &[f64],
) -> bool {
    use gazflow_core::{
        options::{Integrator, StepControl},
        transient::{
            BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state, simulate,
        },
    };
    let (network, conditions) = if name == "GasLib-4197" {
        let case = gaslib4197::Case::load(&workspace::data_dir());
        (case.network, case.conditions)
    } else {
        pressure_case(name)
    };
    let mut hydraulic = SteadyConfig::new(&Gerg2008, composition, temperature);
    hydraulic.assembly = AssemblyMode::Parallel;
    hydraulic.table = Some((table, fractions));
    hydraulic.max_cell_length_m = Some(10_000.0);
    let config = TransientConfig::new(hydraulic);
    let stationary = solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&network, &conditions, table.evaluation()),
    )
    .unwrap_or_else(|error| panic!("{name} stationary setup: {error}"));
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let mut perturbed = conditions.clone();
    for injection in perturbed.mass_injection_kg_s.values_mut() {
        *injection = MassFlow::from_kg_per_second(injection.kg_per_second() * 1.0001).unwrap();
    }
    let duration = 86_400.0;
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.0,
            conditions: conditions.clone(),
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: duration / 2.0,
            conditions: perturbed,
            transition: Transition::Linear,
        },
        BoundaryKnot {
            time_s: duration,
            conditions,
            transition: Transition::Linear,
        },
    ])
    .unwrap();
    let model = ModelStamp::new(
        ModelOptions::default(),
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                min_seconds: 60.0,
                max_seconds: 300.0,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        table.evaluation(),
    )
    .unwrap();
    let t0 = std::time::Instant::now();
    let series = match simulate(&network, &schedule, &config, &initial, duration, model) {
        Ok(series) => series,
        Err(error) => {
            eprintln!(
                "{name}: failed after {:.6} s, {error:?}",
                t0.elapsed().as_secs_f64()
            );
            return false;
        }
    };
    let elapsed = t0.elapsed().as_secs_f64();
    let numeric: u64 = series
        .samples
        .iter()
        .map(|sample| u64::from(sample.values.numeric_factorizations))
        .sum();
    let last = &series.samples.last().unwrap().values.state;
    let cells: usize = last.pipes.values().map(|points| points.len() - 1).sum();
    let max_error = series
        .samples
        .iter()
        .filter_map(|sample| sample.normalized_error)
        .fold(0.0, f64::max);
    eprintln!(
        "{name}: {cells} cells, {elapsed:.6} s, {} accepted, {} rejected, {numeric} numeric, max error {max_error:.6e}, cumulative mass {:.6e} kg",
        series.samples.len(),
        series.rejected_steps,
        last.cumulative_balance_error_kg
    );
    true
}
