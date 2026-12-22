//! Rejeu explicite du scénario R08 dérivé sur GasLib-4197.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{Eos, Gerg2008, PseudoCritical, PseudoCriticalForm},
    },
    network::{
        Element, Network, RegulationControl, SimulationConditions, StationControl,
        regulation::ServiceControl,
    },
    options::{EosModel, ModelOptions, SolverOptions},
    quality::{QualityInput, SourceGas},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{AssemblyMode, SteadyConfig, WarmStart, solve},
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::{v2::gaslib::study::all_open_global_gas_case, workspace};
use serde::Deserialize;
use serde_json::{Value, json};

#[path = "../tests/support/day_profile.rs"]
#[allow(dead_code)]
mod day_profile;

const SCENARIO: &str = "Nominations-4197-v1-20220119/nomination_hot_2476.scn";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Commands {
    closed_elements: BTreeSet<String>,
    targets_pa: BTreeMap<String, f64>,
    /// Hold pressure on the supply side of an otherwise floating feeder.
    #[serde(default)]
    inlet_targets_pa: BTreeMap<String, f64>,
    references_pa: BTreeMap<String, f64>,
    #[serde(default)]
    closed_regulators: BTreeSet<String>,
    #[serde(default)]
    stopped_stations: BTreeSet<String>,
    #[serde(default)]
    external_references_pa: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
struct Seed {
    p: BTreeMap<String, f64>,
    flow: BTreeMap<String, f64>,
    internal: BTreeMap<String, Vec<f64>>,
}

fn load_json<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn fingerprint(value: &impl serde::Serialize) -> Fingerprint {
    Fingerprint::from_bytes(&serde_json::to_vec(value).unwrap())
}

fn set_commands(conditions: &mut SimulationConditions, commands: Commands) {
    conditions.closed_elements = commands.closed_elements;
    conditions.pressure_pa_abs = commands
        .references_pa
        .into_iter()
        .map(|(id, p)| (id, Pressure::from_pascals(p).unwrap()))
        .collect();
    conditions.pressure_pa_abs.extend(
        commands
            .external_references_pa
            .into_iter()
            .map(|(id, p)| (id, Pressure::from_pascals(p).unwrap())),
    );
    for (id, p) in commands.inlet_targets_pa {
        assert!(
            !commands.targets_pa.contains_key(&id) && !commands.closed_regulators.contains(&id),
            "conflicting inlet command for {id}"
        );
        *conditions.regulation.get_mut(&id).unwrap() =
            RegulationControl::InService(ServiceControl {
                inlet_pressure_setpoint_pa_abs: Some(Pressure::from_pascals(p).unwrap()),
                ..Default::default()
            });
    }
    for (id, p) in commands.targets_pa {
        *conditions.regulation.get_mut(&id).unwrap() =
            RegulationControl::InService(ServiceControl {
                pressure_setpoint_pa_abs: Some(Pressure::from_pascals(p).unwrap()),
                ..Default::default()
            });
    }
    for id in commands.closed_regulators {
        *conditions.regulation.get_mut(&id).unwrap() = RegulationControl::ForcedClosed;
    }
    for id in commands.stopped_stations {
        *conditions.stations.get_mut(&id).unwrap() = StationControl::Stopped;
    }
}

// Use a single archive entry, never an arbitrary path. Keep the historical
// reference pressure even when another source injects more on the new day.
fn selected_scenario(name: &str) -> Option<PathBuf> {
    let code = name.strip_prefix("nomination_hot_")?.strip_suffix(".scn")?;
    (code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit()))
        .then(|| Path::new(SCENARIO).with_file_name(name))
}

fn keep_reference(anchors: &mut BTreeMap<String, f64>, flows: &mut BTreeMap<String, MassFlow>) {
    assert_eq!(anchors.len(), 1);
    if anchors.contains_key("source_11") {
        return;
    }
    let (old, value) = anchors.pop_first().unwrap();
    let nominated = flows.remove("source_11").expect("missing source_11");
    let previous = flows.insert(old, MassFlow::from_kg_per_second(value).unwrap());
    assert!(previous.is_none());
    anchors.insert("source_11".into(), nominated.kg_per_second());
}

fn main() {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let mut args = &arguments[..];
    let scenario = if let [option, name, rest @ ..] = args
        && option.as_os_str() == "--nomination"
    {
        args = rest;
        name.to_str()
            .and_then(selected_scenario)
            .expect("nomination_hot_NNNN.scn required")
    } else {
        PathBuf::from(SCENARIO)
    };
    assert!(
        (3..=7).contains(&args.len()),
        "echelle40 [--nomination nomination_hot_NNNN.scn] COMMANDES AMORCE|- SORTIE [BORNES|-] [jour|jour-strict [PILOTAGE [ajuster]]]"
    );
    let strict = args.get(4).is_some_and(|p| p.as_os_str() == "jour-strict");
    assert!(
        args.get(4)
            .is_none_or(|p| p.as_os_str() == "jour" || strict)
    );
    assert!(args.get(6).is_none_or(|p| p.as_os_str() == "ajuster"));
    let data = workspace::data_dir();
    let mut study = all_open_global_gas_case(
        &data.join("GasLib-4197.net"),
        &data.join("GasLib-4197.cs"),
        &data.join(&scenario),
    )
    .unwrap();
    let commands: Commands = load_json(&args[0]);
    if args.len() != arguments.len() {
        assert!(commands.references_pa.contains_key("source_11"));
        keep_reference(
            &mut study.anchor_nominated_kg_s,
            &mut study.conditions.mass_injection_kg_s,
        );
    }
    set_commands(&mut study.conditions, commands);
    let original_network = fingerprint(&study.network);
    let adjustments: Vec<BoundEdit> = args
        .get(3)
        .filter(|path| path.as_os_str() != "-")
        .map_or_else(Vec::new, |path| load_json(path));
    apply_bound_edits(&mut study.network, &adjustments);
    let seed = (args[1].as_os_str() != "-").then(|| {
        let Seed { p, flow, internal } = load_json(&args[1]);
        assert_eq!((p.len(), flow.len(), internal.len()), (4197, 4466, 3537));
        WarmStart {
            pressure_pa_abs: p,
            mass_flow_kg_s: flow,
            pipe_internal_pressure_pa_abs: internal,
        }
    });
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
    config.max_cell_length_m = Some(2000.0);
    config.quality = Some(&input);
    config.assembly = AssemblyMode::Parallel;
    let stamp = ModelStamp::new(
        ModelOptions {
            quality: true,
            eos: EosModel::PseudoCriticalPapay,
            ..Default::default()
        },
        SolverOptions::default(),
        fingerprint(&study.network),
        fingerprint(&study.conditions),
        EosEvaluation::Direct,
    )
    .unwrap();
    let bounds_density = Gerg2008
        .evaluate(
            Pressure::from_pascals(101325.0).unwrap(),
            Temperature::from_kelvin(273.15).unwrap(),
            &composition,
        )
        .unwrap()
        .values
        .density_kg_m3;
    let started = Instant::now();
    let result = solve(
        &study.network,
        &study.conditions,
        &config,
        seed.as_ref(),
        stamp.clone(),
    );
    let mut document = json!({
        "original_network": original_network,
        "bounds_density_kg_m3": bounds_density,
        "adjustments": adjustments,
        "stamp": stamp,
        "conditions": study.conditions,
        "temperature_k": study.temperature.kelvin(),
        "elapsed_s": started.elapsed().as_secs_f64(),
        "nominated_reference_kg_s": study.anchor_nominated_kg_s,
    });
    if args.len() != arguments.len() {
        document["nomination"] = json!({
            "path": scenario,
            "sha256": Fingerprint::from_bytes(&fs::read(data.join(&scenario)).unwrap()),
        });
    }
    match result {
        Err(err) => document["refusal"] = json!(err),
        Ok(solution) => {
            let value = solution.values();
            let quality = value.quality.as_ref().unwrap();
            let rho_node: BTreeMap<_, _> = quality
                .global_gas
                .as_ref()
                .unwrap()
                .node_mixtures
                .iter()
                .map(|(id, mix)| (id, mix.normal_density_kg_m3))
                .collect();
            let pipe_density: BTreeMap<_, Vec<_>> = value
                .pipe_cells
                .iter()
                .map(|(id, cells)| (id, cells.iter().map(|cell| cell.density_kg_m3).collect()))
                .collect();
            document["result"] = json!({
                "p": value.pressure_pa_abs, "flow": value.mass_flow_kg_s,
                "internal": value.pipe_internal_pressure_pa_abs, "injection": value.net_injection_kg_s,
                "density": value.normal_density_kg_m3, "node_density": rho_node,
                "modes": value.element_modes, "floating": value.floating_pressure_anchors_pa_abs,
                "stations": value.compressor_stations, "pipe_density": pipe_density,
                "warnings": value.warnings, "report": solution.report(),
                "quality_iterations": quality.iterations,
            });
            if args.get(4).is_some() {
                fs::write(&args[2], serde_json::to_vec(&document).unwrap()).unwrap();
                document["day"] = run_day(
                    &study.network,
                    &study.conditions,
                    &config,
                    &solution,
                    args.get(5).map(|p| load_json(p)),
                    &adjustments,
                    DayOptions {
                        tune: args.len() == 7,
                        strict,
                    },
                );
            }
        }
    }
    fs::write(&args[2], serde_json::to_vec(&document).unwrap()).unwrap();
    eprintln!("{}", serde_json::to_string(&summary(&document)).unwrap());
}

fn summary(document: &Value) -> Value {
    json!({
        "elapsed_s": document["elapsed_s"], "refusal": document.get("refusal"),
        "report": document["result"].get("report"),
        "q_110": document["result"]["flow"].get("controlValve_110"),
    })
}

#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct BoundEdit {
    object: String,
    path: String,
    before: f64,
    after: f64,
}

fn apply_bound_edits(network: &mut Network, adjustments: &[BoundEdit]) {
    let mut edited = BTreeSet::new();
    for edit in adjustments {
        assert!(
            edited.insert((&edit.object, &edit.path)),
            "duplicate bound edit"
        );
        let revised = |before: f64, upper: bool| {
            assert!(
                (before - edit.before).abs() <= 1e-8,
                "{} {}: {before}",
                edit.object,
                edit.path
            );
            assert!(
                edit.after.is_finite()
                    && if upper {
                        edit.after > before
                    } else {
                        edit.after < before
                    }
            );
            edit.after
        };
        match edit.path.as_str() {
            "/pressure_bounds_pa_abs/max" => {
                let node = network
                    .nodes
                    .iter_mut()
                    .find(|node| node.id == edit.object)
                    .unwrap();
                let bound = &mut node.pressure_bounds_pa_abs.max;
                *bound =
                    Some(Pressure::from_pascals(revised(bound.unwrap().pascals(), true)).unwrap());
            }
            "/pressure_max_pa_abs" => {
                let pipe = network
                    .elements
                    .iter_mut()
                    .find(|edge| edge.link().id == edit.object)
                    .unwrap();
                let Element::Pipe {
                    pressure_max_pa_abs: bound,
                    ..
                } = pipe
                else {
                    panic!("{} is not a pipe", edit.object);
                };
                *bound =
                    Some(Pressure::from_pascals(revised(bound.unwrap().pascals(), true)).unwrap());
            }
            "/mass_flow_bounds_kg_s/min" => {
                let edge = network
                    .elements
                    .iter_mut()
                    .find(|edge| edge.link().id == edit.object)
                    .unwrap();
                let bound = &mut edge.link_mut().mass_flow_bounds_kg_s.min;
                *bound = Some(
                    MassFlow::from_kg_per_second(revised(bound.unwrap().kg_per_second(), false))
                        .unwrap(),
                );
            }
            _ => panic!("{}: not an adjustable limit {}", edit.object, edit.path),
        }
    }
    network.validate().unwrap();
}

#[path = "echelle40/pilotage42.rs"]
mod pilotage42;

struct DayOptions {
    tune: bool,
    strict: bool,
}

fn run_day(
    network: &Network,
    conditions: &SimulationConditions,
    hydraulic: &SteadyConfig<'_>,
    stationary: &gazflow_core::result::Solution<gazflow_core::steady::SteadyResult>,
    actions: Option<[pilotage42::Action; 24]>,
    adjustments: &[BoundEdit],
    DayOptions { tune, strict }: DayOptions,
) -> Value {
    use gazflow_core::{
        options::{Integrator, StepControl},
        quality::transport::ParcelReduction,
        transient::{TransientConfig, initial_state, simulate_observed},
    };
    let mut config = TransientConfig::new(hydraulic.clone());
    let mut initial = match initial_state(network, &config, stationary) {
        Ok(state) => state,
        Err(error) => return json!({"initializer_refusal": error.to_string()}),
    };
    let initial_mass = initial.linepack_kg(network).unwrap();
    initial
        .quality
        .as_mut()
        .unwrap()
        .transport
        .enable_parcel_reduction(ParcelReduction {
            max_parcels_per_pipe: 256,
            mole_fraction_bin_width: 0.01,
            protected_mole_fractions: Default::default(),
        })
        .unwrap();
    let (schedule, times) = match &actions {
        Some(a) => pilotage42::controlled_schedule(conditions, a),
        None => day_profile::day_schedule(conditions),
    };
    config.output_times_s = Some(times);
    config.retain_outputs_only = true;
    let mut solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: StepControl {
            adaptive: false,
            max_seconds: 300.0,
            ..Default::default()
        },
        ..Default::default()
    };
    if strict {
        solver.relative_tolerance = 2e-13;
        solver.continuity_tolerance = 1e-14;
    }
    let stamp = ModelStamp::new(
        *stationary.stamp().model_options(),
        solver,
        fingerprint(network),
        fingerprint(&schedule),
        EosEvaluation::Direct,
    )
    .unwrap();
    let started = Instant::now();
    let mut steps = Vec::new();
    let series = simulate_observed(
        network,
        &schedule,
        &config,
        &initial,
        86400.0,
        stamp,
        |sample| {
            let state = &sample.values.state;
            let high_nodes = network
                .nodes
                .iter()
                .filter(|n| {
                    n.pressure_bounds_pa_abs
                        .max
                        .is_some_and(|b| state.pressure_pa_abs[&n.id] > b.pascals() + 1.0)
                })
                .count();
            let low_nodes = network
                .nodes
                .iter()
                .filter(|n| {
                    n.pressure_bounds_pa_abs
                        .min
                        .is_some_and(|b| state.pressure_pa_abs[&n.id] < b.pascals() - 1.0)
                })
                .count();
            let high_pipes = network
                .elements
                .iter()
                .filter(|element| {
                    let gazflow_core::network::Element::Pipe {
                        link,
                        pressure_max_pa_abs: Some(limit),
                        ..
                    } = element
                    else {
                        return false;
                    };
                    state.pipes[&link.id]
                        .iter()
                        .any(|point| point.pressure_pa_abs > limit.pascals() + 1.0)
                })
                .count();
            let mut step = json!({
                "t_s": sample.time_s, "detailed": sample.detailed,
                "linepack_kg": sample.values.linepack_kg,
                "cumulative_balance_kg": state.cumulative_balance_error_kg,
                "step_balance_kg": sample.values.linepack_balance_error_kg,
                "high_nodes": high_nodes, "low_nodes": low_nodes, "high_pipes": high_pipes,
                "net_boundary_kg": state.cumulative_boundary_mass_kg,
                "q_110_kg_s": state.element_inlet_flow_kg_s["controlValve_110"],
            });
            if actions.is_some() {
                pilotage42::annotate(&mut step, network, adjustments, state, high_nodes);
                if adjustments.is_empty() {
                    pilotage42::original_limits(&mut step, network, state);
                }
            }
            if sample.detailed {
                eprintln!("JOUR {step}");
            }
            steps.push(step);
        },
    );
    let mut result = json!({"elapsed_s": started.elapsed().as_secs_f64(), "steps": steps, "initial_mass_kg": initial_mass});
    if strict {
        result["solver"] = json!(solver);
    }
    if actions.is_some() {
        result["peak_rss_kib"] = json!(pilotage42::peak_rss_kib());
        result["actions"] = json!(actions);
        result["schedule_sha256"] = json!(fingerprint(&schedule));
    }
    match series {
        Ok(series) => {
            result["report"] = json!({
                "accepted": series.accepted_steps, "rejected": series.rejected_steps,
                "stages": series.implicit_stages, "reductions": series.step_reductions,
                "last_s": series.samples.last().map(|sample| sample.time_s),
            });
            if tune {
                result["shooting"] =
                    pilotage42::tune_terminal(network, &schedule, &config, &series, initial_mass);
            }
        }
        Err(error) => result["refusal"] = json!(error),
    }
    result
}

#[cfg(test)]
mod nominations {
    use super::*;

    #[test]
    fn restrict_archive_names() {
        assert_eq!(
            selected_scenario("nomination_hot_2476.scn").unwrap(),
            Path::new(SCENARIO)
        );
        for name in [
            "../nomination_hot_2476.scn",
            "nomination_hot_123.scn",
            "nomination_hot_0000.scn/other",
            "nomination_hot_١٢.scn",
        ] {
            assert!(selected_scenario(name).is_none());
        }
    }

    #[test]
    fn restoring_the_reference_keeps_all_nominations() {
        let mut anchors = BTreeMap::from([("source_10".to_owned(), 83.)]);
        let mut flows = BTreeMap::from([(
            "source_11".to_owned(),
            MassFlow::from_kg_per_second(40.).unwrap(),
        )]);
        keep_reference(&mut anchors, &mut flows);
        keep_reference(&mut anchors, &mut flows);
        assert_eq!(flows.len(), 1);
        assert_eq!(flows["source_10"].kg_per_second(), 83.);
        assert_eq!(anchors, BTreeMap::from([("source_11".to_owned(), 40.)]));
    }
}
