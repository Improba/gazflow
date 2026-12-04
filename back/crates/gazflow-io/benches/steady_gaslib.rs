//! Loads external GasLib topologies through the normal importer before timing the steady solve.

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
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::{
    v2::{gaslib, validation_case},
    workspace,
};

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
    let dir = workspace::data_dir();
    let mut network = gaslib::load_network(
        &dir.join(format!("{name}.net")),
        Some(&dir.join(format!("{name}.cs"))),
    )
    .unwrap_or_else(|error| panic!("{name}: {error}"))
    .network;
    // Keep passive physical geometry and remove all active links for this timing fixture.
    network.elements.retain(|element| {
        matches!(
            element,
            Element::Pipe { .. }
                | Element::ShortPipe { .. }
                | Element::Valve { .. }
                | Element::Resistor { .. }
        )
    });
    let node_index: BTreeMap<_, _> = network
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    let mut adjacency = vec![vec![]; network.nodes.len()];
    for element in &network.elements {
        let link = element.link();
        let a = node_index[link.from.as_str()];
        let b = node_index[link.to.as_str()];
        adjacency[a].push(b);
        adjacency[b].push(a);
    }
    let mut visited = vec![false; network.nodes.len()];
    let mut conditions = SimulationConditions::default();
    for index in 0..network.nodes.len() {
        if std::mem::replace(&mut visited[index], true) {
            continue;
        }
        let mut stack = vec![index];
        let mut component = Vec::new();
        while let Some(node) = stack.pop() {
            component.push(node);
            for &next in &adjacency[node] {
                if !std::mem::replace(&mut visited[next], true) {
                    stack.push(next);
                }
            }
        }
        let priority = |&i: &usize| {
            let node = &network.nodes[i];
            (node.kind != NodeKind::Entry, node.id.as_str())
        };
        let anchor = *component.iter().min_by_key(|i| priority(i)).unwrap();
        conditions.pressure_pa_abs.insert(
            network.nodes[anchor].id.clone(),
            Pressure::from_bar_abs(60.0).unwrap(),
        );
        for node in component {
            let terminal = &network.nodes[node];
            if node != anchor && terminal.kind == NodeKind::Exit {
                conditions.mass_injection_kg_s.insert(
                    terminal.id.clone(),
                    MassFlow::from_kg_per_second(-0.02).unwrap(),
                );
            }
        }
    }
    (network, conditions)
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
    for name in ["GasLib-135", "GasLib-582", "GasLib-4197"] {
        let (network, conditions) = pressure_case(name);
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
            let template = stamp(&network, &conditions, evaluation);
            let cold = solve(&network, &conditions, config, None, template.clone())
                .unwrap_or_else(|failure| panic!("{name}/{regime}: {failure:?}"));
            let warm = WarmStart::from(cold.values());
            // Perturb withdrawal to time a neighboring solve and not an identical replay.
            let mut perturbed = conditions.clone();
            for injection in perturbed.mass_injection_kg_s.values_mut() {
                *injection =
                    MassFlow::from_kg_per_second(injection.kg_per_second() * 1.01).unwrap();
            }
            let neighboring = stamp(&network, &perturbed, evaluation);
            let warm_probe = solve(
                &network,
                &perturbed,
                config,
                Some(&warm),
                neighboring.clone(),
            )
            .unwrap_or_else(|failure| panic!("{name}/{regime} warm: {failure:?}"));
            eprintln!(
                "{name}/{regime}: {} nodes, {} retained/passive links, cold {} iterations, warm {} iterations",
                network.nodes.len(),
                network.elements.len(),
                cold.report().iterations,
                warm_probe.report().iterations
            );
            group.bench_function(format!("{regime}_cold"), |bencher| {
                bencher.iter(|| {
                    black_box(solve(&network, &conditions, config, None, template.clone()).unwrap())
                });
            });
            group.bench_function(format!("{regime}_warm"), |bencher| {
                bencher.iter(|| {
                    black_box(
                        solve(
                            &network,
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
                    &network,
                    &conditions,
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
