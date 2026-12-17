//! Two independent stationary C05 initializers. A solver refusal is a measured outcome.
//! Only scripts/r08-4197/read.py classifies the result. No transient, fallback or warm start.

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    network::{Element, RegulationControl, regulation::ServiceControl},
    options::{EosModel, ModelOptions, SolverOptions},
    quality::{QualityInput, SourceGas},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, solve},
    units::{Pressure, Temperature},
};
use gazflow_io::{v2::gaslib::study::all_open_global_gas_case, workspace};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeMap;

const REG: &str = "controlValve_116";
const SETPOINT: f64 = 141_825.0;
const SCN: &str = "Nominations-4197-v1-20220119/nomination_hot_2476.scn";

#[test]
#[ignore = "R08, requires external GasLib-4197 corpus and both audit records"]
fn a_open() {
    measure("A", None);
}

#[test]
#[ignore = "R08, requires external GasLib-4197 corpus and both audit records"]
fn b_setpoint() {
    measure("B", Some(SETPOINT));
}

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

fn measure(case: &str, target: Option<f64>) {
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
    let device = study
        .network
        .elements
        .iter()
        .find(|e| e.link().id == REG)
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
    assert_eq!(limits.inlet_loss.pressure_loss_pa, Some(100_000.0));
    assert_eq!(limits.outlet_loss.pressure_loss_pa, Some(100_000.0));
    assert_eq!(differential_bounds_pa.min, Some(0.0));
    assert_eq!(differential_bounds_pa.max, Some(12_000_000.0));
    let command = conditions.regulation.get_mut(REG).unwrap();
    assert_eq!(
        *command,
        RegulationControl::InService(ServiceControl::default())
    );
    if let Some(p) = target {
        *command = RegulationControl::InService(ServiceControl {
            pressure_setpoint_pa_abs: Some(Pressure::from_pascals(p).unwrap()),
            ..Default::default()
        });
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
    eprintln!(
        "\nR08-BEGIN {}",
        json!({
            "case":case, "inputs":inputs, "device":REG, "target_pa":target, "network":network,
            "baseline":fingerprint(&study.conditions), "controls":controls, "gas":fingerprint(&input),
            "continuity":solver.continuity_tolerance, "relative":solver.relative_tolerance,
            "max_cell_m":config.max_cell_length_m, "anchor_audit":"r08-islands/v1"
        })
    );
    match solve(&study.network, &conditions, &config, None, stamp) {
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
