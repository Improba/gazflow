use std::collections::HashMap;

use crate::graph::GasNetwork;
use crate::import::{
    CsvImporter, GeoJsonImporter, ImportRequest, NetworkImporter, test_corpus_root,
    validate_topology,
};
use crate::solver::solve_steady_state;

#[test]
fn test_import_then_solve() {
    let root = test_corpus_root();
    let request = ImportRequest {
        mapping_path: root.join("synthetic/minimal-line/mapping.yaml"),
        nodes_path: None,
        pipes_path: None,
        geojson_paths: vec![
            root.join("synthetic/minimal-line/nodes.geojson"),
            root.join("synthetic/minimal-line/pipes.geojson"),
        ],
        ..Default::default()
    };
    let raw = GeoJsonImporter.import(&request).expect("import");
    validate_topology(&raw).expect("valid");
    let network = GasNetwork::from_raw(raw).expect("graph");
    let mut demands = HashMap::new();
    demands.insert("LVR01".to_string(), -50.0);
    let result = solve_steady_state(&network, &demands, 200, 1e-6);
    assert!(result.is_ok(), "solve failed: {:?}", result.err());
}

#[test]
fn test_import_gravity_corpus_then_solve() {
    let root = test_corpus_root();
    let request = ImportRequest {
        mapping_path: root.join("synthetic/gravity-pipe/mapping.yaml"),
        nodes_path: Some(root.join("synthetic/gravity-pipe/nodes.csv")),
        pipes_path: Some(root.join("synthetic/gravity-pipe/pipes.csv")),
        geojson_paths: vec![],
        ..Default::default()
    };
    let raw = CsvImporter.import(&request).expect("import");
    validate_topology(&raw).expect("valid");
    let network = GasNetwork::from_raw(raw).expect("graph");
    let up = network.nodes().find(|n| n.id == "UP").expect("UP");
    let down = network.nodes().find(|n| n.id == "DOWN").expect("DOWN");
    assert!(down.height_m > up.height_m);

    let mut demands = HashMap::new();
    demands.insert("DOWN".to_string(), -30.0);
    let result = solve_steady_state(&network, &demands, 500, 1e-6).expect("solve");
    assert!(result.pressures["DOWN"] < up.pressure_fixed_bar.unwrap());
}
