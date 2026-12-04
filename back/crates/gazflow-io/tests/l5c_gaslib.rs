//! Replays the complete station cases with the production SI importer and solver.

use std::{collections::BTreeMap, fs, path::Path};

use gazflow_core::{
    elements::station::law::StationMode,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Element, StationControl},
    options::{EosModel, FrictionLaw, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    units::Temperature,
};
use gazflow_io::{v2::gaslib, workspace};
use serde::Deserialize;

#[derive(Deserialize)]
struct Case {
    id: String,
    input: Input,
    comparisons: Vec<Comparison>,
}

#[derive(Deserialize)]
struct Input {
    gas: TestGas,
    gaslib: GasLibProvenance,
    network: Topology,
    boundary_conditions: Boundaries,
}

#[derive(Deserialize)]
struct TestGas {
    temperature_k: Temperature,
    specific_gas_constant_j_kg_k: f64,
    normal_density_kg_m3: f64,
    cp_over_cv: f64,
}

#[derive(Deserialize)]
struct GasLibProvenance {
    nomination: String,
    source_sha256: BTreeMap<String, Fingerprint>,
}

#[derive(Deserialize)]
struct Topology {
    edges: Vec<CaseEdge>,
}

#[derive(Deserialize)]
struct CaseEdge {
    id: String,
    from: String,
    to: String,
    kind: String,
    mode: Option<String>,
}

#[derive(Deserialize)]
struct Boundaries {
    pressure_pa_abs: BTreeMap<String, gazflow_core::units::Pressure>,
    mass_injection_kg_s: BTreeMap<String, gazflow_core::units::MassFlow>,
}

#[derive(Deserialize)]
struct Comparison {
    path: String,
    absolute_tolerance: f64,
    relative_tolerance: f64,
}

#[derive(Deserialize)]
struct Oracle {
    case_id: String,
    provenance: OracleProvenance,
    results: serde_json::Value,
}

#[derive(Deserialize)]
struct OracleProvenance {
    input_sha256: Fingerprint,
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    serde_json::from_slice(&fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn check_station_replay(size: usize, reversed_stations: usize, cold_iteration_budget: u32) {
    let dir = workspace::docs_dir()
        .join("science/validation/stations")
        .join(format!("v4_gasmodels_gaslib{size}"));
    let case_path = dir.join("case.json");
    let case: Case = read_json(&case_path);
    let oracle: Oracle = read_json(&dir.join("oracle.json"));
    assert_eq!(case.id, oracle.case_id);
    assert_eq!(
        oracle.provenance.input_sha256,
        Fingerprint::from_bytes(&fs::read(&case_path).unwrap())
    );

    let dat = workspace::data_dir();
    for (name, expected) in &case.input.gaslib.source_sha256 {
        let bytes = fs::read(dat.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(&Fingerprint::from_bytes(&bytes), expected, "{name}");
    }
    let base = format!("GasLib-{size}");
    let (source, nomination) = gaslib::load_case(
        &dat.join(format!("{base}.net")),
        Some(&dat.join(format!("{base}.cs"))),
        &dat.join(format!("{base}.scn")),
    )
    .unwrap();
    assert_eq!(nomination.id, case.input.gaslib.nomination);
    let gas = case.input.gas;
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(gas.normal_density_kg_m3),
        ..Default::default()
    };
    assert!(
        source
            .network
            .gas_sources
            .values()
            .all(|s| s.normal_density_kg_m3 == densities.common_kg_m3)
    );
    let network = source.to_mass_flow_network(&densities).unwrap();
    let mut conditions = nomination
        .to_simulation_conditions(
            &network,
            &densities,
            case.input.boundary_conditions.pressure_pa_abs,
        )
        .unwrap();
    for key in conditions.pressure_pa_abs.keys() {
        conditions.mass_injection_kg_s.remove(key);
    }
    let oracle_injections = &case.input.boundary_conditions.mass_injection_kg_s;
    assert_eq!(
        conditions.mass_injection_kg_s.len(),
        oracle_injections.len()
    );
    for (id, flow) in &conditions.mass_injection_kg_s {
        let mass = flow.kg_per_second();
        let other = oracle_injections[id].kg_per_second();
        assert!(
            (mass - other).abs() <= 4.0 * f64::EPSILON * mass.abs().max(1.0),
            "different nominated withdrawal at {id}: {mass} versus {other}"
        );
    }
    let case_edges: BTreeMap<_, _> = case
        .input
        .network
        .edges
        .into_iter()
        .map(|edge| (edge.id.clone(), edge))
        .collect();
    assert_eq!(case_edges.len(), network.elements.len());
    for element in &network.elements {
        let link = element.link();
        let edge = &case_edges[&link.id];
        assert_eq!(
            (&link.from, &link.to),
            (&edge.from, &edge.to),
            "orientation of {}",
            link.id
        );
        match element {
            Element::CompressorStation { limits, .. } => {
                assert_eq!(edge.kind, "compressor_station");
                assert_eq!(edge.mode.as_deref(), Some("bypass"));
                assert_eq!(limits.internal_bypass_required, Some(true));
                conditions
                    .stations
                    .insert(link.id.clone(), StationControl::ForcedBypass);
            }
            Element::Pipe { .. } => assert_eq!(edge.kind, "pipe"),
            other => panic!("unexpected element {other:?}"),
        }
    }

    let r = gas.specific_gas_constant_j_kg_k;
    let cp = gas.cp_over_cv * r / (gas.cp_over_cv - 1.0);
    let eos = IdealGas::with_specific_gas_constant(cp, r).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &composition, gas.temperature_k);
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            friction: FrictionLaw::Nikuradse,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let solution = solve(&network, &conditions, &config, None, stamp).unwrap();
    eprintln!(
        "GasLib-{size} {}",
        serde_json::to_string(solution.report()).unwrap()
    );
    let actual = solution.values();
    assert!(
        solution.report().iterations <= cold_iteration_budget,
        "{:?}",
        solution.report()
    );
    assert_eq!(actual.compressor_stations.len(), conditions.stations.len());
    let mut reverse = 0;
    for (id, station) in &actual.compressor_stations {
        assert_eq!(station.mode, StationMode::Bypass, "{id}");
        assert!(
            station.violated_limits.is_empty(),
            "{id}: {:?}",
            station.violated_limits
        );
        assert!(station.machines.is_empty(), "{id}");
        assert_eq!(station.fuel_kg_s, 0.0, "{id}");
        assert_eq!(station.m_in_kg_s, station.m_out_kg_s, "{id}");
        reverse += usize::from(station.m_in_kg_s < 0.0);
    }
    assert_eq!(reverse, reversed_stations);
    for comparison in &case.comparisons {
        let [_, group, id, field] = comparison
            .path
            .split('/')
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let observed = match (group, field) {
            ("nodes", "pressure_pa_abs") => actual.pressure_pa_abs[id],
            ("edges", "mass_flow_kg_s") => actual.mass_flow_kg_s[id],
            _ => panic!("unexpected comparison {}", comparison.path),
        };
        let expected = oracle
            .results
            .pointer(&comparison.path)
            .unwrap()
            .as_f64()
            .unwrap();
        let error = (observed - expected).abs();
        let allowance =
            comparison.absolute_tolerance + comparison.relative_tolerance * expected.abs();
        assert!(
            error <= allowance,
            "{}: GazFlow {observed}, GasModels {expected}, error {error}, tolerance {allowance}",
            comparison.path
        );
    }
}

#[test]
fn complete_gaslib40_matches_the_station_bypass_oracle() {
    check_station_replay(40, 0, 10);
}

#[test]
fn complete_gaslib135_matches_the_signed_station_bypass_oracle() {
    check_station_replay(135, 5, 10);
}
