//! Format d'import neutre par tables CSV : exemple versionné, aller-retour GasLib et erreurs.

use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::atomic::{AtomicUsize, Ordering},
};

use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Element, Network, SimulationConditions},
    options::{EosModel, FrictionLaw, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, SteadyResult, solve},
    units::{ReferenceConditions, Temperature},
};
use gazflow_io::{
    v2::{
        gaslib, tables::{self, ImportedCase, TableError},
        validation_case,
    },
    workspace,
};

fn example_dir() -> PathBuf {
    workspace::docs_dir().join("testing/corpus/synthetic/tables-three-nodes")
}

fn steady(network: &Network, conditions: &SimulationConditions, r: f64, t: f64) -> SteadyResult {
    let cp = 1.3 * r / 0.3;
    let eos = IdealGas::with_specific_gas_constant(cp, r).unwrap();
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(t).unwrap());
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            friction: FrictionLaw::Nikuradse,
            ..Default::default()
        },
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    solve(network, conditions, &config, None, stamp)
        .unwrap()
        .values()
        .clone()
}

fn assert_same_results(a: &SteadyResult, b: &SteadyResult, relative: f64) {
    assert_eq!(a.pressure_pa_abs.len(), b.pressure_pa_abs.len());
    for (id, p) in &a.pressure_pa_abs {
        let q = b.pressure_pa_abs[id];
        assert!((p - q).abs() <= relative * p.abs(), "pression {id}: {p} contre {q}");
    }
    for (id, m) in &a.mass_flow_kg_s {
        let n = b.mass_flow_kg_s[id];
        assert!((m - n).abs() <= relative * m.abs().max(1e-3), "débit {id}: {m} contre {n}");
    }
}

#[test]
fn three_nodes_example_gives_the_same_steady_result_as_the_validation_case() {
    let imported = tables::import_dir(&example_dir()).unwrap();
    assert!(imported.has_case);
    let case: serde_json::Value = serde_json::from_slice(
        &fs::read(
            workspace::docs_dir().join("science/validation/cases/v4_pandapipes_three_nodes/case.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let (network, conditions) = validation_case::read_simulation(&case).unwrap();
    assert_eq!(imported.network, network);
    assert_eq!(imported.conditions, conditions);
    // Même modèle, même cas : résultats identiques à la précision machine.
    let a = steady(&imported.network, &imported.conditions, 500.0, 300.0);
    let b = steady(&network, &conditions, 500.0, 300.0);
    assert_same_results(&a, &b, 1e-14);
    assert!(a.pressure_pa_abs["c"] < 5e6);
    // Les valeurs absentes qui ont un sens pour le modèle sont rapportées.
    let report = &imported.report;
    assert_eq!(report.separator, ";");
    let blank = |file: &str, column: &str| {
        report
            .assumptions
            .iter()
            .find(|a| a.file == file && a.column == column)
            .unwrap_or_else(|| panic!("hypothèse absente : {file} {column}"))
    };
    assert_eq!(blank("pipes.csv", "pressure_max").lines, vec![2, 3]);
    assert_eq!(blank("nodes.csv", "pressure_min").lines, vec![2, 3, 4]);
    assert!(report.files.iter().any(|f| f.file == "boundary.csv" && f.rows == 3));
}

// ---------------------------------------------------------------- erreurs

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Copie l'exemple dans un dossier neuf en appliquant `edit(nom, contenu)`.
fn variant(edit: impl Fn(&str, String) -> String) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "gazflow-tables-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&dir).unwrap();
    for entry in fs::read_dir(example_dir()).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap().to_string();
        fs::write(dir.join(&name), edit(&name, fs::read_to_string(&path).unwrap())).unwrap();
    }
    dir
}

fn fail(file: &str, from: &str, to: &str) -> TableError {
    let dir = variant(|name, text| if name == file { text.replacen(from, to, 1) } else { text });
    let error = tables::import_dir(&dir).unwrap_err();
    fs::remove_dir_all(dir).unwrap();
    error
}

fn assert_at(error: &TableError, file: &str, line: usize, column: &str, contains: &str) {
    assert_eq!((error.file.as_str(), error.line, error.column.as_str()), (file, line, column), "{error}");
    assert!(error.message.contains(contains), "{error}");
    let shown = error.to_string();
    assert!(shown.starts_with(&format!("{file}:{line}")), "{shown}");
}

#[test]
fn unknown_node_is_reported_with_file_line_and_column() {
    let e = fail("pipes.csv", "bc;b;c", "bc;b;zz");
    assert_at(&e, "pipes.csv", 3, "to", "nœud inconnu");
}

#[test]
fn missing_unit_in_header_is_an_error() {
    let e = fail("pipes.csv", "length[km]", "length");
    assert_at(&e, "pipes.csv", 1, "length", "unité absente");
}

#[test]
fn unknown_unit_and_gauge_pressure_are_refused() {
    let e = fail("pipes.csv", "length[km]", "length[ft]");
    assert_at(&e, "pipes.csv", 1, "length", "unité");
    let e = fail("boundary.csv", "pressure[bar]", "pressure[barg]");
    assert_at(&e, "boundary.csv", 1, "pressure", "barg");
}

#[test]
fn value_outside_the_domain_is_located() {
    // Refusé par le type de grandeur (diamètre négatif).
    let e = fail("pipes.csv", ";0.4;", ";-0.4;");
    assert_at(&e, "pipes.csv", 2, "diameter", "");
    // Refusé par le contrôle du noyau (diamètre nul), rattaché à la ligne de la conduite.
    let e = fail("pipes.csv", ";0.32;", ";0;");
    assert_at(&e, "pipes.csv", 3, "diameter", "contrôle du noyau");
    // Fraction de rampe, pression nulle.
    let e = fail("boundary.csv", "a;50;", "a;0;");
    assert_eq!((e.file.as_str(), e.line, e.column.as_str()), ("boundary.csv", 2, "pressure"));
}

#[test]
fn duplicates_are_refused() {
    let e = fail("nodes.csv", "c;exit", "b;exit");
    assert_at(&e, "nodes.csv", 4, "id", "en double");
    let e = fail("pipes.csv", "bc;b;c", "ab;b;c");
    assert_at(&e, "pipes.csv", 3, "id", "en double");
    let e = fail("boundary.csv", "c;;-8", "b;;-8");
    assert_at(&e, "boundary.csv", 4, "node", "en double");
}

#[test]
fn decimal_comma_and_ragged_rows_are_refused() {
    let e = fail("pipes.csv", ";0.4;", ";\"0,4\";");
    assert_at(&e, "pipes.csv", 2, "diameter", "virgule décimale");
    let e = fail("pipes.csv", "ab;a;b;10;", "ab;a;b;");
    assert_eq!((e.file.as_str(), e.line), ("pipes.csv", 2));
    assert!(e.message.contains("cellules"), "{e}");
}

#[test]
fn unknown_column_unknown_file_and_bad_manifest_are_refused() {
    let e = fail("nodes.csv", "elevation[m]", "elevation[m];altitude[m]");
    assert_eq!(e.file, "nodes.csv");
    let dir = variant(|_, text| text);
    fs::write(dir.join("pipe.csv"), "id\n").unwrap();
    let e = tables::import_dir(&dir).unwrap_err();
    assert_eq!(e.file, "pipe.csv");
    fs::remove_dir_all(&dir).unwrap();
    let e = fail("manifest.csv", "gazflow-tables/1", "gazflow-tables/9");
    assert_eq!(e.file, "manifest.csv");
    let e = fail("manifest.csv", "separator,;", "separator,|");
    assert_eq!(e.file, "manifest.csv");
}

#[test]
fn boundary_conditions_are_validated() {
    let e = fail("boundary.csv", "b;;-2", "q;;-2");
    assert_at(&e, "boundary.csv", 3, "node", "nœud inconnu");
    let e = fail("boundary.csv", "b;;-2", "b;;");
    assert_at(&e, "boundary.csv", 3, "node", "aucune condition");
    // Sans pression de référence, le noyau refuse le cas, rattaché au nœud.
    let e = fail("boundary.csv", "a;50;", "a;;1");
    assert_eq!(e.file, "boundary.csv");
}

// --------------------------------------------------------- aller-retour GasLib

fn by_id(mut network: Network) -> Network {
    network.elements.sort_by(|a, b| a.link().id.cmp(&b.link().id));
    network
}

fn roundtrip(network: &Network, conditions: Option<&SimulationConditions>) -> ImportedCase {
    let dir = std::env::temp_dir().join(format!(
        "gazflow-tables-rt-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&dir).unwrap();
    tables::export_dir(network, conditions, &dir).unwrap();
    let imported = tables::import_dir(&dir).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    imported
}

fn gaslib_network(base: &str, density: f64) -> Network {
    let dat = workspace::data_dir();
    let source = gaslib::load_network(
        &dat.join(format!("{base}.net")),
        Some(&dat.join(format!("{base}.cs"))),
    )
    .unwrap();
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(density),
        ..Default::default()
    };
    source.to_mass_flow_network(&densities).unwrap()
}

fn service_case(size: u32) -> (Network, SimulationConditions, f64) {
    #[derive(serde::Deserialize)]
    struct Study {
        gas: Gas,
        conditions: SimulationConditions,
        gaslib_losses: BTreeMap<String, gazflow_core::network::regulation::LossReference>,
    }
    #[derive(serde::Deserialize)]
    struct Gas {
        normal_density_kg_m3: f64,
    }
    let study: Study = serde_json::from_slice(
        &fs::read(
            workspace::docs_dir()
                .join("science/validation/stations")
                .join(format!("gaslib{size}-service.json")),
        )
        .unwrap(),
    )
    .unwrap();
    let mut network = gaslib_network(&format!("GasLib-{size}"), study.gas.normal_density_kg_m3);
    for element in &mut network.elements {
        if let Element::Regulator { link, open_loss, .. } = element {
            let reference = &study.gaslib_losses[&link.id];
            open_loss.inlet_reference = Some(reference.clone());
            open_loss.outlet_reference = Some(reference.clone());
        }
    }
    (network, study.conditions, study.gas.normal_density_kg_m3)
}

fn check_service_roundtrip(size: u32) {
    let (network, conditions, density) = service_case(size);
    let imported = roundtrip(&network, Some(&conditions));
    assert!(imported.has_case);
    assert_eq!(by_id(imported.network.clone()), by_id(network.clone()));
    assert_eq!(imported.conditions, conditions);
    // L'ordre des éléments est celui des fichiers (conduites, puis organes, puis stations) :
    // GasLib-11 range ses éléments dans cet ordre, GasLib-24 non (et ses résultats restent
    // égaux à 1e-9 près, voir plus bas).
    let ids = |n: &Network| n.elements.iter().map(|e| e.link().id.clone()).collect::<Vec<_>>();
    if size == 11 {
        assert_eq!(ids(&imported.network), ids(&network));
    }
    let reference = ReferenceConditions::default();
    let r = reference.pressure_pa.pascals() / (density * reference.temperature_k.kelvin());
    let a = steady(&imported.network, &imported.conditions, r, 288.15);
    let b = steady(&network, &conditions, r, 288.15);
    assert_same_results(&a, &b, 1e-9);
}

#[test]
fn gaslib11_service_case_survives_the_roundtrip() {
    check_service_roundtrip(11);
}

#[test]
fn gaslib24_service_case_with_regulators_survives_the_roundtrip() {
    check_service_roundtrip(24);
}

#[test]
fn gaslib40_and_24_networks_survive_the_roundtrip() {
    for base in ["GasLib-40", "GasLib-24-v1-20211130"] {
        let network = gaslib_network(base, 0.785);
        let imported = roundtrip(&network, None);
        assert!(!imported.has_case);
        assert_eq!(by_id(imported.network), by_id(network), "{base}");
    }
}

#[test]
fn gaslib135_measured_machines_survive_the_roundtrip() {
    let network = gaslib_network("GasLib-135-v1-20211130", 0.785);
    let imported = roundtrip(&network, None);
    assert_eq!(by_id(imported.network), by_id(network));
}

#[test]
fn measured_maps_and_drive_tables_keep_their_si_axes_and_order() {
    use gazflow_core::network::{CompressorKind, CompressorMeasurement, PowerMeasurement, EnergyConsumptionMeasurement};
    let mut network = gaslib_network("GasLib-11", 0.785);
    let station = network.elements.iter_mut().find_map(|e| match e {
        Element::CompressorStation { equipment: Some(eq), .. } => Some(eq),
        _ => None,
    }).unwrap();
    let CompressorKind::Turbo { characteristic, surge_line, .. } = &mut station.compressors[0].machine else {
        panic!("turbo attendu");
    };
    let point=CompressorMeasurement { speed_per_s: 70., inlet_flow_m3_s: 2.,
        adiabatic_head_j_kg: 8000., efficiency: Some(0.82) };
    characteristic.push(point);
    surge_line.push(CompressorMeasurement { inlet_flow_m3_s: 1.5, efficiency: None, ..point });
    station.drives[0].max_power_measurements.push(PowerMeasurement {
        speed_per_s: 70., ambient_temperature_k: Some(Temperature::from_kelvin(298.15).unwrap()), max_power_w: 2e6,
    });
    station.drives[0].energy_consumption_measurements.push(EnergyConsumptionMeasurement {
        compressor_power_w: 1e6, fuel_consumption_w: 3e6,
    });
    let imported=roundtrip(&network,None);
    assert_eq!(by_id(imported.network), by_id(network));
}

// -------------------------------------------- tous les types d'éléments et de commandes

#[test]
fn every_element_kind_and_command_survives_the_roundtrip() {
    let network: Network = serde_json::from_value(serde_json::json!({
        "nodes": [
            {"id": "n1", "kind": "entry", "elevation_m": 12.5,
             "coordinates": {"longitude_deg": 2.35, "latitude_deg": 48.85},
             "pressure_bounds_pa_abs": {"min": 3e6, "max": 7e6},
             "mass_flow_bounds_kg_s": {"min": 0.0, "max": 50.0}},
            {"id": "n2", "kind": "interior", "elevation_m": -3.0},
            {"id": "n3", "kind": "interior", "elevation_m": 0.0},
            {"id": "n4", "kind": "interior", "elevation_m": 0.0},
            {"id": "n5", "kind": "interior", "elevation_m": 0.0},
            {"id": "n6", "kind": "interior", "elevation_m": 0.0},
            {"id": "n7", "kind": "interior", "elevation_m": 0.0},
            {"id": "n8", "kind": "interior", "elevation_m": 0.0},
            {"id": "n9", "kind": "exit", "elevation_m": 0.0},
            {"id": "n10", "kind": "exit", "elevation_m": 0.0}
        ],
        "edges": [
            {"kind": "pipe", "id": "p1", "from": "n1", "to": "n2", "length_m": 1000.0,
             "diameter_m": 0.5, "roughness_m": 1e-5, "pressure_max_pa_abs": 8e6,
             "heat_transfer_w_m2_k": 2.0,
             "mass_flow_bounds_kg_s": {"min": -5.0, "max": 60.0}},
            {"kind": "valve", "id": "v1", "from": "n2", "to": "n3", "max_differential_pa": 2e5},
            {"kind": "resistor", "id": "r1", "from": "n3", "to": "n4", "resistance":
                {"model": "drag", "zeta": 2.5, "diameter_m": 0.4}},
            {"kind": "resistor", "id": "r2", "from": "n4", "to": "n5", "resistance":
                {"model": "fixed_loss", "pressure_loss_pa": 1000.0}},
            {"kind": "check_valve", "id": "c1", "from": "n5", "to": "n6"},
            {"kind": "short_pipe", "id": "s1", "from": "n6", "to": "n7"},
            {"kind": "regulator", "id": "g1", "from": "n7", "to": "n8",
             "open_loss": {"inlet_reference": {"mass_flow_kg_s": 10.0, "source": "perte amont publiée"}},
             "limits": {"inlet_loss": {"pressure_loss_pa": 3000.0},
                        "outlet_loss": {"diameter_m": 0.3, "drag_factor": 1.5},
                        "inlet_min_pressure_pa_abs": 2e6, "outlet_max_pressure_pa_abs": 6e6,
                        "internal_bypass_required": true},
             "pressure_set_pa_abs": 5e6, "gas_preheater_existing": false},
            {"kind": "regulator", "id": "g2", "from": "n2", "to": "n10",
             "open_loss": {"quadratic_pa_per_kg_s_squared": 12.5},
             "differential_bounds_pa": {"min": 1e4, "max": 3e6}},
            {"kind": "cv_valve", "id": "k1", "from": "n8", "to": "n9", "cv": 450.0,
             "sizing": {"diameter_mm": 100.0,
                        "forward": {"x_t": 0.7, "x_tp": 0.65, "piping_factor": 0.95},
                        "reverse": {"x_t": 0.6, "x_tp": 0.55, "piping_factor": 0.9}}},
            {"kind": "compressor_station", "id": "cs", "from": "n2", "to": "n4",
             "limits": {"internal_bypass_required": true},
             "fuel_gas_node": "n2", "gas_cooler_existing": true,
             "equipment": {"bypass_characteristic": "gas_lib_open_valve", "recycle_installed": true,
                "compressors": [
                  {"id": "m1", "drive_id": "d1", "kind": "piston",
                   "speed_bounds_per_s": {"min": 5.0, "max": 25.0},
                   "operating_volume_m3": 0.2, "max_torque_nm": 4000.0,
                   "max_compression_ratio": 3.0, "adiabatic_efficiency": 0.8,
                   "additional_volume_flow_reduction": null},
                  {"id": "m2", "drive_id": "d2", "kind": "turbo",
                   "speed_bounds_per_s": {"min": 50.0, "max": 100.0},
                   "head_coefficients": [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0],
                   "efficiency_coefficients": null,
                   "surge_coefficients": [0.1, 0.2, 0.3],
                   "choke_coefficients": null, "choke_efficiency": 0.7,
                   "characteristic": [], "surge_line": []}],
                "drives": [
                  {"id": "d1", "kind": "electric_motor", "max_power_coefficients": [1.0e6],
                   "energy_rate_coefficients": null, "max_power_measurements": [],
                   "energy_consumption_measurements": []},
                  {"id": "d2", "kind": "gas_turbine", "max_power_coefficients": [1.0, 2.0, 3.0],
                   "energy_rate_coefficients": [4.0, 5.0], "max_power_measurements": [],
                   "energy_consumption_measurements": []}],
                "configurations": [
                  {"id": "1", "stages": [
                     {"number": 1, "parallel_units": [
                        {"compressor_id": "m1", "nominal_speed_per_s": 20.0},
                        {"compressor_id": "m2", "nominal_speed_per_s": null}]}]}]}}
        ],
        "gas_sources": {
            "n1": {"mole_fractions": {"methane": 0.9, "nitrogen": 0.1}, "temperature_k": 285.0,
                   "normal_density_kg_m3": 0.8, "molar_mass_kg_mol": 0.017,
                   "pseudocritical_pressure_pa_abs": 4.6e6, "pseudocritical_temperature_k": 190.0,
                   "calorific_value_j_m3": 3.8e7, "heat_capacity_coefficients": [30.0, 0.01, 1e-6]}
        }
    }))
    .unwrap();
    network.validate().unwrap();
    let conditions: SimulationConditions = serde_json::from_value(serde_json::json!({
        "pressure_pa_abs": {"n1": 6e6},
        "normal_volume_flow": {"n9": {"value": -1.5, "reference":
            {"temperature_k": 273.15, "pressure_pa": 101325.0}}},
        "bypass_directions": {"cs": "forward"},
        "stations": {"cs": {"command": "in_service", "configuration_id": "1",
            "setpoint": {"quantity": "pressure_ratio", "value": 1.4},
            "load_sharing": 2.0, "ambient_temperature_k": 288.15, "fuel_lhv_j_kg": 5e7,
            "electric_efficiency": {"d1": 0.95}, "fixed_machine_speed_per_s": {"m2": 70.0},
            "cooler_setpoint_k": 300.0, "ramp_fraction": 0.5}},
        "regulation": {"g1": {"command": "in_service", "pressure_setpoint_pa_abs": 5e6,
            "droop_pa_per_kg_s": 20.0, "max_flow_kg_s": 40.0}},
        "closed_elements": ["v1"]
    }))
    .unwrap();
    let imported = roundtrip(&network, Some(&conditions));
    assert_eq!(by_id(imported.network), by_id(network.clone()));
    assert_eq!(imported.conditions, conditions);
    // Les autres commandes de régulation et de station.
    for (key, regulation, station) in [
        ("g1", r#"{"command":"forced_bypass"}"#, r#"{"command":"stopped"}"#),
        ("g1", r#"{"command":"directed_bypass","direction":"backward"}"#, r#"{"command":"forced_bypass"}"#),
        ("g1", r#"{"command":"forced_closed"}"#, r#"{"command":"stopped"}"#),
        ("k1", r#"{"command":"effective_cv","cv":120.5}"#, r#"{"command":"stopped"}"#),
    ] {
        let mut c = SimulationConditions {
            pressure_pa_abs: conditions.pressure_pa_abs.clone(),
            ..Default::default()
        };
        c.regulation.insert(key.into(), serde_json::from_str(regulation).unwrap());
        c.stations.insert("cs".into(), serde_json::from_str(station).unwrap());
        let again = roundtrip(&network, Some(&c));
        assert_eq!(again.conditions, c, "{regulation}");
    }
}

// ------------------------------------------------- exemple GasLib-11 (deux stations)

#[test]
fn gaslib11_example_gives_the_same_steady_result_as_the_gaslib_path() {
    let dir = workspace::docs_dir().join("testing/corpus/synthetic/tables-gaslib-11");
    let imported = tables::import_dir(&dir).unwrap();
    let (network, conditions, density) = service_case(11);
    assert_eq!(by_id(imported.network.clone()), by_id(network.clone()));
    assert_eq!(imported.conditions, conditions);
    let reference = ReferenceConditions::default();
    let r = reference.pressure_pa.pascals() / (density * reference.temperature_k.kelvin());
    let a = steady(&imported.network, &imported.conditions, r, 288.15);
    let b = steady(&network, &conditions, r, 288.15);
    assert_same_results(&a, &b, 1e-9);
    assert_eq!(a.compressor_stations.len(), 2);
    // Les cellules vides à sens pour le modèle sont rapportées, ici la rampe des stations.
    assert!(imported
        .report
        .assumptions
        .iter()
        .any(|h| h.file == "station_commands.csv" && h.column == "ramp_fraction"));
}
