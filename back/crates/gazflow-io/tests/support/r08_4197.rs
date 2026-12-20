//! R08 stationary trials. A, B and C remain cold. D, F120 and G read the archived B guesses.

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    network::{Element, Network, RegulationControl, regulation::ServiceControl},
    options::{EosModel, ModelOptions, SolverOptions},
    quality::{QualityInput, SourceGas},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, WarmStart, solve},
    units::{Pressure, Temperature},
};
use gazflow_io::{v2::gaslib::study::all_open_global_gas_case, workspace};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

const REG: &str = "controlValve_116";
pub(super) const SETPOINT: f64 = 141_825.0;
const SCN: &str = "Nominations-4197-v1-20220119/nomination_hot_2476.scn";

fn fingerprint<T: Serialize>(value: &T) -> Fingerprint {
    Fingerprint::from_bytes(&serde_json::to_vec(value).unwrap())
}

// Keep each line short enough for log collectors. Never write into the corpus.
fn emit<T: Serialize>(case: &str, field: &str, values: &BTreeMap<String, T>) {
    for chunk in values.iter().collect::<Vec<_>>().chunks(48) {
        eprintln!(
            "R08-DATA {}",
            json!({"case":case,"field":field,"data":chunk})
        );
    }
}

fn read_seed_chunk<T: serde::de::DeserializeOwned>(
    chunk: serde_json::Value,
    field: &mut BTreeMap<String, T>,
) {
    for (name, value) in serde_json::from_value::<Vec<(String, T)>>(chunk).unwrap() {
        assert!(field.insert(name, value).is_none());
    }
}

fn archived_b() -> (WarmStart, Fingerprint) {
    let bytes = std::fs::read("/evidence/r08.log").expect("mount the R08 A/B log");
    let digest = Fingerprint::from_bytes(&bytes);
    let expected = match std::env::var("R08_FRESH_AB_SHA256") {
        Ok(fresh) => fresh,
        Err(std::env::VarError::NotPresent) => {
            "a786d8a7265d48e47744b56d8c45486d8b36cb8d97f146fa9f5009e02acd3295".to_owned()
        }
        Err(err) => panic!("invalid R08_FRESH_AB_SHA256: {err}"),
    };
    assert_eq!(digest.as_str(), expected.as_str());
    let mut warm = WarmStart::default();
    for row in std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .filter_map(|s| s.strip_prefix("R08-DATA "))
    {
        let mut item: serde_json::Value = serde_json::from_str(row).unwrap();
        if item["case"] != "B" {
            continue;
        }
        let chunk = item["data"].take();
        match item["field"].as_str().unwrap() {
            "p" => read_seed_chunk(chunk, &mut warm.pressure_pa_abs),
            "flow" => read_seed_chunk(chunk, &mut warm.mass_flow_kg_s),
            "internal" => read_seed_chunk(chunk, &mut warm.pipe_internal_pressure_pa_abs),
            _ => {}
        }
    }
    assert_eq!(warm.pressure_pa_abs.len(), 4197);
    assert_eq!(warm.mass_flow_kg_s.len(), 4466);
    assert_eq!(warm.pipe_internal_pressure_pa_abs.len(), 3537);
    assert_eq!(
        warm.pipe_internal_pressure_pa_abs
            .values()
            .map(Vec::len)
            .sum::<usize>(),
        4292 - 3537
    );
    (warm, digest)
}

// Hash every hydraulic guess, in bytewise key order within each complete field.
// The reader independently reconstructs the same order and IEEE 754 bit patterns.
fn seed_digest(warm: &WarmStart) -> Fingerprint {
    let bytes: Vec<_> = warm
        .pressure_pa_abs
        .values()
        .chain(warm.mass_flow_kg_s.values())
        .chain(warm.pipe_internal_pressure_pa_abs.values().flatten())
        .flat_map(|x| x.to_le_bytes())
        .collect();
    Fingerprint::from_bytes(&bytes)
}

fn scaled_b(begin: &mut serde_json::Value) -> WarmStart {
    let (mut warm, digest) = archived_b();
    // E120 is an isolated tree of four single-cell pipes. No changes to the flow fields.
    let port = warm.pressure_pa_abs["innode_3211"];
    let mut initial_pa = BTreeMap::new();
    for node in [
        "innode_3211",
        "innode_3030",
        "innode_3032",
        "innode_3031",
        "sink_970",
    ] {
        let p = warm.pressure_pa_abs.get_mut(node).unwrap();
        *p = 301_325.0 * (*p / port);
        initial_pa.insert(node, *p);
    }
    assert_eq!(warm.pressure_pa_abs["innode_3211"], 301_325.0);
    begin["warm_start_B_log_sha256"] = json!(digest);
    begin["seed_sha256"] = json!(seed_digest(&warm));
    begin["initial_pa"] = json!(initial_pa);
    warm
}

// Seed each additional service regulator's downstream tree from B. Traverse pipe links
// in both directions. The original 116, the upstream grid and all mass flows stay unchanged.
fn radial_b(
    network: &Network,
    additional: &[(&str, f64)],
    begin: &mut serde_json::Value,
) -> WarmStart {
    let (mut warm, digest) = archived_b();
    let mut pipes: BTreeMap<&str, Vec<(&str, &str)>> = BTreeMap::new();
    for element in &network.elements {
        if let Element::Pipe { link, .. } = element {
            pipes
                .entry(&link.from)
                .or_default()
                .push((&link.to, &link.id));
            pipes
                .entry(&link.to)
                .or_default()
                .push((&link.from, &link.id));
        }
    }
    let mut visited = BTreeSet::new();
    let mut touched = BTreeSet::new();
    let mut interiors = 0;
    for &(device, target) in additional {
        let reg = network
            .elements
            .iter()
            .find(|e| e.link().id == device)
            .unwrap()
            .link();
        let root = reg.to.as_str();
        let port = warm.pressure_pa_abs[root];
        let mut pending = vec![root];
        assert!(visited.insert(root));
        while let Some(node) = pending.pop() {
            assert_ne!(node, reg.from.as_str());
            let p = warm.pressure_pa_abs.get_mut(node).unwrap();
            *p = target * (*p / port);
            for &(other, pipe) in pipes.get(node).into_iter().flatten() {
                if !touched.insert(pipe) {
                    continue;
                }
                assert!(visited.insert(other));
                pending.push(other);
                for inner in warm.pipe_internal_pressure_pa_abs.get_mut(pipe).unwrap() {
                    *inner = target * (*inner / port);
                    interiors += 1;
                }
            }
        }
        assert_eq!(warm.pressure_pa_abs[root], target);
    }
    assert_eq!((visited.len(), touched.len(), interiors), (107, 96, 5));
    begin["warm_start_B_log_sha256"] = json!(digest);
    begin["seed_sha256"] = json!(seed_digest(&warm));
    warm
}

pub(super) fn measure(case: &str, target: Option<f64>, additional: &[(&str, f64)]) {
    let dir = workspace::data_dir();
    let mut inputs = BTreeMap::new();
    for file in ["GasLib-4197.net", "GasLib-4197.cs", SCN] {
        let bytes = std::fs::read(dir.join(file)).expect("R08 external input missing");
        inputs.insert(file, Fingerprint::from_bytes(&bytes));
    }
    let study = all_open_global_gas_case(
        &dir.join("GasLib-4197.net"),
        &dir.join("GasLib-4197.cs"),
        &dir.join(SCN),
    )
    .unwrap();
    let mut conditions = study.conditions.clone();
    assert_eq!(study.network.nodes.len(), 4197);
    assert_eq!(study.anchors.len(), 1);
    assert_eq!(study.anchors["source_11"].pascals(), 10_101_325.0);
    assert_eq!(study.injection_gas.len(), 32);
    let mut group = BTreeMap::new();
    let mut predecessor = None;
    let original_control = |id: &str| {
        if case == "M" && matches!(id, "controlValve_3" | "controlValve_11") {
            RegulationControl::ForcedBypass
        } else {
            RegulationControl::InService(ServiceControl::default())
        }
    };
    for (id, pressure, loss) in
        std::iter::once((REG, target, 100_000.0)).chain(additional.iter().map(|&(id, p)| {
            let loss = if id == "controlValve_115" {
                50_000.0
            } else {
                75_000.0
            };
            (id, Some(p), loss)
        }))
    {
        let device = study
            .network
            .elements
            .iter()
            .find(|e| e.link().id == id)
            .unwrap();
        let Element::Regulator {
            limits,
            open_loss,
            pressure_set_pa_abs,
            differential_bounds_pa,
            ..
        } = device
        else {
            panic!("unexpected control device")
        };
        assert!(pressure_set_pa_abs.is_none() && open_loss.is_empty());
        if case == "M" && matches!(id, "controlValve_31" | "controlValve_35") {
            // Exact zero drag in both XML terminals. No replacement fixed drop.
            for terminal in [&limits.inlet_loss, &limits.outlet_loss] {
                assert_eq!(terminal.drag_factor, Some(0.0));
                assert!(terminal.diameter_m.is_some());
                assert!(terminal.pressure_loss_pa.is_none());
            }
        } else {
            assert_eq!(limits.inlet_loss.pressure_loss_pa, Some(loss));
            assert_eq!(limits.outlet_loss.pressure_loss_pa, Some(loss));
        }
        assert_eq!(differential_bounds_pa.min, Some(0.0));
        assert_eq!(differential_bounds_pa.max, Some(12_000_000.0));
        let command = conditions.regulation.get_mut(id).unwrap();
        assert_eq!(*command, original_control(id));
        if let Some(p) = pressure {
            *command = RegulationControl::InService(ServiceControl {
                pressure_setpoint_pa_abs: Some(Pressure::from_pascals(p).unwrap()),
                ..Default::default()
            });
        }
        if id == REG {
            if !additional.is_empty() {
                predecessor = Some(fingerprint(&conditions));
            }
        } else {
            assert!(group.insert(id, pressure.unwrap()).is_none());
        }
    }

    if case == "J" {
        // Recreate I exactly by removing just the three extra setpoints.
        let mut previous = conditions.clone();
        for id in ["controlValve_72", "controlValve_73", "controlValve_74"] {
            assert!(group.contains_key(id));
            previous.regulation.insert(
                id.to_owned(),
                RegulationControl::InService(ServiceControl::default()),
            );
        }
        let parent = fingerprint(&previous);
        assert_eq!(
            parent.as_str(),
            "d679090a2346964640703d7615db87eae9e6f3de1d6414b2a3ad6ed07b4ceefb"
        );
        predecessor = Some(parent);
        assert!(conditions.closed_elements.is_empty());
        for id in ["valve_382", "valve_412"] {
            assert!(conditions.closed_elements.insert(id.to_owned()));
        }
    }

    if matches!(case, "K" | "L" | "M") {
        // The independent XML reader derives the cut and rebuilds this file from its parent.
        let bytes = std::fs::read("/evidence/sector.json").unwrap();
        let item: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let mut previous = conditions.clone();
        previous.closed_elements = serde_json::from_value(item["previous_closed"].clone()).unwrap();
        let ids: BTreeSet<String> = serde_json::from_value(item["new_ports"].clone()).unwrap();
        assert!(!ids.is_empty());
        for id in ids {
            assert!(group.contains_key(id.as_str()));
            let original = original_control(&id);
            previous.regulation.insert(id, original);
        }
        if matches!(case, "L" | "M") {
            // A closed 413 splits off an unserved, zero-flow tree. Its reference
            // pressure is an explicit hypothesis, not a second source of gas.
            if previous.closed_elements.contains("valve_413") {
                previous.pressure_pa_abs.insert(
                    "innode_2274".to_owned(),
                    Pressure::from_pascals(3_550_662.5).unwrap(),
                );
            }
            if case == "L" {
                assert_eq!(
                    fingerprint(&previous).as_str(),
                    "fb4a0d761f610cb1a56a54f71328cb78c2225b4059ed5ffc0130c4d1cebeb2f7"
                );
            }
        }
        let parent = fingerprint(&previous);
        assert_eq!(json!(parent), item["previous_controls"]);
        predecessor = Some(parent);
        conditions.closed_elements =
            serde_json::from_value(item["closed_elements"].clone()).unwrap();
        assert!(
            conditions
                .closed_elements
                .is_superset(&previous.closed_elements)
        );
        assert!(
            conditions
                .closed_elements
                .iter()
                .all(|id| id.starts_with("valve_"))
        );
    }

    if matches!(case, "L" | "M") {
        assert!(conditions.closed_elements.contains("valve_421"));
        assert!(conditions.closed_elements.contains("valve_422"));
        assert!(group.contains_key("controlValve_100") && group.contains_key("controlValve_110"));
        if conditions.closed_elements.contains("valve_413") {
            conditions.pressure_pa_abs.insert(
                "innode_2274".to_owned(),
                Pressure::from_pascals(3_550_662.5).unwrap(),
            );
        }
        // The published dG_43 bypass cannot be forced on this .net in GazFlow.
        let mut bypass = conditions.clone();
        bypass.regulation.insert(
            "controlValve_110".to_owned(),
            RegulationControl::ForcedBypass,
        );
        let error = study.network.validate_simulation(&bypass).unwrap_err();
        assert_eq!(error.object, "controlValve_110");
        assert_eq!(error.field, "forced_bypass");
    }

    // Same gas, discretization, linearization and solver as the C05 steady initializer.
    let nominal = PseudoCritical::new(
        Pressure::from_bar_abs(46.8).unwrap(),
        Temperature::from_kelvin(188.8).unwrap(),
        0.0186,
        2000.0,
        PseudoCriticalForm::Papay,
    )
    .unwrap();
    let composition = Composition::pure(Component::Methane);
    let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
    input.injection_gas = study.injection_gas.clone();
    let gas = SourceGas::for_network(&study.network, &input, &nominal)
        .unwrap()
        .unwrap();
    let mut config =
        SteadyConfig::new(&nominal, &composition, study.temperature).with_source_gas(&gas);
    config.constant_viscosity_pa_s = Some(1.1e-5);
    config.quality = Some(&input);
    config.assembly = AssemblyMode::Parallel;
    config.max_cell_length_m = Some(2000.0);
    let solver = SolverOptions::default();
    let network = fingerprint(&study.network);
    let controls = fingerprint(&conditions);
    let stamp = ModelStamp::new(
        ModelOptions {
            quality: true,
            eos: EosModel::PseudoCriticalPapay,
            ..Default::default()
        },
        solver,
        network.clone(),
        controls.clone(),
        EosEvaluation::Direct,
    )
    .unwrap();
    let mut begin = json!({
        "case":case, "inputs":inputs, "device":REG, "target_pa":target, "network":network,
        "baseline":fingerprint(&study.conditions), "controls":controls, "gas":fingerprint(&input),
        "continuity":solver.continuity_tolerance, "relative":solver.relative_tolerance,
        "max_cell_m":config.max_cell_length_m, "anchor_audit":"r08-islands/v1"
    });
    if let Some(previous) = predecessor {
        begin["previous_controls"] = json!(previous);
        begin["added_targets_pa"] = json!(group);
    }
    if matches!(case, "J" | "K" | "L" | "M") {
        begin["closed_elements"] = json!(conditions.closed_elements);
    }
    if matches!(case, "L" | "M") {
        begin["bypass_110_rejected"] = json!(true);
        begin["isolated_pa"] = json!(
            conditions
                .pressure_pa_abs
                .get("innode_2274")
                .map(|p| p.pascals())
        );
    }
    let guess = if matches!(case, "S" | "J" | "K" | "L" | "M") {
        let bytes = std::fs::read("/evidence/sector.json").unwrap();
        let mut item: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(item["targets"], begin["added_targets_pa"]);
        let warm = WarmStart {
            pressure_pa_abs: serde_json::from_value(item["p"].take()).unwrap(),
            mass_flow_kg_s: serde_json::from_value(item["flow"].take()).unwrap(),
            pipe_internal_pressure_pa_abs: serde_json::from_value(item["internal"].take()).unwrap(),
        };
        assert_eq!(warm.pressure_pa_abs.len(), 4197);
        assert_eq!(warm.mass_flow_kg_s.len(), 4466);
        assert_eq!(warm.pipe_internal_pressure_pa_abs.len(), 3537);
        begin["sector_input_sha256"] = json!(Fingerprint::from_bytes(&bytes));
        begin["seed_sha256"] = json!(seed_digest(&warm));
        Some(warm)
    } else if case == "D" {
        let (warm, digest) = archived_b();
        begin["warm_start_B_log_sha256"] = json!(digest);
        assert_eq!(
            controls.as_str(),
            "59ab1729896164e4c7273a02569ab8305f6dae8822568d990b7060fe124b0001"
        );
        Some(warm)
    } else if case == "F120" {
        assert_eq!(
            controls.as_str(),
            "12cddb95b6814396903261bda9df38e15d9cc9d4bc626cc6ff28099fbedd12f7"
        );
        Some(scaled_b(&mut begin))
    } else if case == "G" {
        Some(radial_b(&study.network, additional, &mut begin))
    } else {
        None
    };
    if guess.is_some() && std::env::var_os("R08_FRESH_AB_SHA256").is_some() {
        begin["fresh_ab"] = json!(true);
    }
    eprintln!("\nR08-BEGIN {begin}");
    match solve(&study.network, &conditions, &config, guess.as_ref(), stamp) {
        Err(err) => eprintln!("R08-END {}", json!({"case":case,"refusal":err})),
        Ok(solution) => {
            let state = solution.values();
            let quality = state.quality.as_ref().unwrap();
            assert!(quality.global_gas.is_some());
            // The one prescribed source does not preclude unreferenced zero-flow islands.
            // Retain every mode and gauge for an independent cut check in the XML reader.
            let gauges = &state.floating_pressure_anchors_pa_abs;
            emit(case, "modes", &state.element_modes);
            emit(case, "p", &state.pressure_pa_abs);
            emit(case, "internal", &state.pipe_internal_pressure_pa_abs);
            emit(case, "flow", &state.mass_flow_kg_s);
            emit(case, "injection", &state.net_injection_kg_s);
            emit(case, "density", &state.normal_density_kg_m3);
            if matches!(case, "J" | "K" | "L" | "M") {
                let rho: BTreeMap<_, _> = quality
                    .global_gas
                    .as_ref()
                    .unwrap()
                    .node_mixtures
                    .iter()
                    .map(|(id, mix)| (id.clone(), mix.normal_density_kg_m3))
                    .collect();
                emit(case, "node_density", &rho);
            }
            eprintln!(
                "R08-END {}",
                json!({
                    "case":case,"report":solution.report(),"mode":state.element_modes[REG],
                    "quality_iterations":quality.iterations,"warnings":state.warnings.len(),
                    "floating_pa":gauges,
                })
            );
            for (id, &gauge) in gauges {
                assert!(gauge.is_finite() && gauge > 0.0);
                assert!((state.pressure_pa_abs[id] - gauge).abs() <= 1.0, "{id}");
            }
        }
    }
}
