//! D14 measurements on unmodified GasLib topologies.

#[path = "support/full_network.rs"]
mod full_network;

use std::{collections::BTreeMap, hint::black_box, process::ExitCode, time::Instant};

use anyhow::{Context, Result, ensure};
use full_network::{DATASETS, Dataset, FullNetwork, Scenario};
use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Bounds, Network, NodeKind},
    nova::{
        capacity::{SearchFailure, Verdict},
        contingency::{self, ControlMode, Outcome},
        nlp::NlpOptions,
        verify::{NominatedBoundary, Nomination},
    },
    options::{ErrorEstimator, Integrator, ModelOptions, SolverOptions, StepControl},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, AssemblyMode, SteadyConfig, SteadyResult, WarmStart},
    thermal::ThermalInput,
    transient::{
        BoundaryKnot, BoundarySchedule, NewtonPolicy, TransientConfig, Transition, initial_state, simulate,
    },
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::workspace;
use serde::Serialize;
use serde_json::{Value, json};

const DAY_SECONDS: f64 = 86_400.0;
const COLD_SAMPLES: usize = 5;

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Study {
    Steady,
    ThermalQuality,
    Transient,
    Contingency,
    Nomination,
}

impl Study {
    fn name(self) -> &'static str {
        match self {
            Self::Steady => "steady",
            Self::ThermalQuality => "thermal_quality",
            Self::Transient => "transient",
            Self::Contingency => "n1",
            Self::Nomination => "nova",
        }
    }

    fn budget_ms(self, dataset: Dataset) -> f64 {
        match self {
            Self::Steady => dataset.cold_budget_ms,
            Self::ThermalQuality => 500.0,
            Self::Transient => dataset.transient_budget_ms,
            Self::Contingency => 20_000.0,
            Self::Nomination => 5_000.0,
        }
    }
}

fn main() -> ExitCode {
    // Cargo also invokes harness-free benches during `test --all-targets`.
    if !std::env::args().any(|arg| arg == "--bench") {
        return ExitCode::SUCCESS;
    }
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<bool> {
    let (rayon_threads, worker_budget) = rayon_threads()?;
    let study_filter = std::env::var("GAZFLOW_D14_STUDY").unwrap_or_else(|_| "all".into());
    let dataset_filter = std::env::var("GAZFLOW_D14_DATASET").unwrap_or_else(|_| "all".into());
    let scenario = match std::env::var("GAZFLOW_D14_SCENARIO")
        .as_deref()
        .unwrap_or("published")
    {
        "published" => Scenario::PublishedFlows,
        "synthetic" => Scenario::SyntheticLightFlow,
        other => anyhow::bail!("unknown D14 scenario {other}"),
    };
    let temperature = Temperature::from_kelvin(288.15)?;
    let composition = Composition::pure(Component::Methane);
    let fractions = [1.0];
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121)?,
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: vec![composition],
            simplex_degree: 0,
        },
    )?;
    let mut hydraulic = SteadyConfig::new(&Gerg2008, &composition, temperature);
    hydraulic.assembly = AssemblyMode::Parallel;
    hydraulic.table = Some((&table, &fractions));
    let mut passed = true;
    let mut executed = 0;
    for dataset in DATASETS
        .into_iter()
        .filter(|dataset| dataset_filter == "all" || dataset.name == dataset_filter)
    {
        let cases = [
            Study::Steady,
            Study::ThermalQuality,
            Study::Transient,
            Study::Contingency,
            Study::Nomination,
        ]
        .into_iter()
        .filter(|&study| {
            (study_filter == "all" || study_filter == study.name())
                && match study {
                    Study::Steady | Study::Transient => true,
                    Study::ThermalQuality => dataset.name == "GasLib-582",
                    Study::Contingency => dataset.name == "GasLib-582",
                    Study::Nomination => {
                        dataset.name == "GasLib-135" && scenario == Scenario::PublishedFlows
                    }
                }
        })
        .collect::<Vec<_>>();
        if cases.is_empty() {
            continue;
        }
        let setup = FullNetwork::load(
            &workspace::data_dir(),
            dataset,
            scenario,
            &composition,
            temperature,
        );
        for study in cases {
            executed += 1;
            let budget_ms = study.budget_ms(dataset);
            let mut record = json!({
                "dataset": dataset.name, "study": study, "scenario": scenario,
                "budget_ms": budget_ms, "rayon_threads": rayon_threads,
                "worker_budget": worker_budget,
            });
            if let Ok(case) = &setup {
                record["input_hashes"] = json!(case.inputs);
                record["before"] = json!(case.before);
                record["after"] = json!(case.after);
                record["nomination"] = json!(case.nomination.as_ref().map(|n| n.id.as_str()));
                record["conditions_hash"] = json!(fingerprint(&case.conditions)?);
                record["network_hash"] = json!(fingerprint(&case.network)?);
                record["station_commands"] = json!(case.conditions.stations);
                record["regulation_commands"] = json!(case.conditions.regulation);
                record["closed_elements"] = json!(case.conditions.closed_elements);
                record["bypass_directions"] = json!(case.conditions.bypass_directions);
                record["pressure_boundaries"] = json!(case.conditions.pressure_pa_abs);
                record["mass_boundaries"] = json!(case.conditions.mass_injection_kg_s.len());
                record["reference_density_kg_m3"] = json!(case.density.common_kg_m3);
                let case_started = Instant::now();
                let result = match study {
                    Study::Steady => measure_steady(case, &hydraulic),
                    Study::ThermalQuality => measure_thermal_quality(case, &hydraulic),
                    Study::Transient => measure_transient(case, hydraulic.clone()),
                    Study::Contingency => measure_contingencies(case, &hydraulic),
                    Study::Nomination => measure_nomination(case, &hydraulic),
                };
                match result {
                    Ok((duration_ms, detail)) => {
                        let qualified = detail
                            .get("qualified")
                            .and_then(Value::as_bool)
                            .unwrap_or(true);
                        record["duration_ms"] = json!(duration_ms);
                        record["detail"] = detail;
                        record["outcome"] = json!(if !qualified {
                            "unresolved"
                        } else if duration_ms < budget_ms {
                            "within_budget"
                        } else {
                            "over_budget"
                        });
                        passed &= qualified && duration_ms < budget_ms;
                    }
                    Err(error) => {
                        record["outcome"] = json!("failed");
                        record["reason"] = json!(format!("{error:#}"));
                        record["elapsed_until_failure_ms"] =
                            json!(case_started.elapsed().as_secs_f64() * 1000.0);
                        passed = false;
                    }
                }
            } else if let Err(error) = &setup {
                record["outcome"] = json!("invalid_fixture");
                record["reason"] = json!(format!("{error:#}"));
                passed = false;
            }
            println!("{}", serde_json::to_string(&record)?);
        }
    }
    ensure!(
        executed > 0,
        "no D14 study matched {dataset_filter}/{study_filter}"
    );
    Ok(passed)
}

// The launcher computes the host reserve before applying a separate cgroup quota.
fn rayon_threads() -> Result<(usize, usize)> {
    let workers = std::env::var("GAZFLOW_D14_WORKERS")
        .context("declare the D14 worker budget")?
        .parse::<usize>()?;
    let threads = std::env::var("RAYON_NUM_THREADS")
        .context("declare RAYON_NUM_THREADS")?
        .parse::<usize>()?;
    ensure!(
        (1..=4).contains(&workers)
            && workers <= std::thread::available_parallelism()?.get()
            && matches!(threads, 1 | 2 | 4)
            && threads <= workers,
        "invalid D14 worker budget or Rayon thread count"
    );
    ensure!(
        std::env::var("OMP_NUM_THREADS").as_deref() == Ok("1"),
        "D14 requires OMP_NUM_THREADS=1"
    );
    let actual = rayon::current_num_threads();
    ensure!(actual == threads, "unexpected Rayon pool size");
    Ok((actual, workers))
}

fn fingerprint<T: Serialize>(value: &T) -> Result<Fingerprint> {
    Ok(Fingerprint::from_bytes(&serde_json::to_vec(value)?))
}

fn stamp(
    network: &Network,
    conditions: &impl Serialize,
    config: &SteadyConfig<'_>,
    solver: SolverOptions,
) -> Result<ModelStamp> {
    Ok(ModelStamp::new(
        ModelOptions {
            quality: config.quality.is_some(),
            thermal: config.thermal.is_some(),
            // GAZFLOW_D14_PIPE_STORAGE=isothermal|thermal_relaxation|isentropic selects the
            // transient pipe storage law (the default law otherwise).
            pipe_storage: match std::env::var("GAZFLOW_D14_PIPE_STORAGE") {
                Ok(law) => serde_json::from_value(serde_json::Value::String(law))?,
                Err(_) => Default::default(),
            },
            ..Default::default()
        },
        solver,
        fingerprint(network)?,
        fingerprint(conditions)?,
        config
            .table
            .map_or(EosEvaluation::Direct, |(table, _)| table.evaluation()),
    )?)
}

fn check_results(network: &Network, result: &SteadyResult) -> Result<()> {
    ensure!(
        network
            .nodes
            .iter()
            .all(|n| result.pressure_pa_abs.contains_key(&n.id))
            && result.pressure_pa_abs.len() == network.nodes.len(),
        "result lost node coverage"
    );
    ensure!(
        network
            .elements
            .iter()
            .all(|e| result.mass_flow_kg_s.contains_key(&e.link().id))
            && result.mass_flow_kg_s.len() == network.elements.len(),
        "result lost element coverage"
    );
    Ok(())
}

fn measure_steady(case: &FullNetwork, config: &SteadyConfig<'_>) -> Result<(f64, Value)> {
    let provenance = stamp(
        &case.network,
        &case.conditions,
        config,
        SolverOptions::default(),
    )?;
    let mut times = Vec::new();
    let mut iterations = Vec::new();
    for _ in 0..COLD_SAMPLES {
        let model = provenance.clone();
        let start = Instant::now();
        let result = steady::solve(&case.network, &case.conditions, config, None, model);
        let duration = start.elapsed().as_secs_f64() * 1000.0;
        let result = result.with_context(|| format!("cold solve failed after {duration:.3} ms"))?;
        check_results(&case.network, result.values())?;
        iterations.push(result.report().iterations);
        times.push(duration);
        black_box(result.values());
    }
    times.sort_by(f64::total_cmp);
    Ok((
        times[times.len() / 2],
        json!({
            "sample_ms": times, "newton_iterations": iterations,
            "eos_evaluation": provenance.eos_evaluation(),
        }),
    ))
}

fn measure_thermal_quality(case: &FullNetwork, base: &SteadyConfig<'_>) -> Result<(f64, Value)> {
    let composition = *base.composition;
    let blend =
        Composition::from_components([(Component::Methane, 0.98), (Component::Hydrogen, 0.02)])?;
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    let mut sources = case
        .network
        .nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Entry)
        .map(|n| n.id.as_str())
        .collect::<Vec<_>>();
    sources.sort_unstable();
    let special = sources
        .iter()
        .copied()
        .find(|&id| {
            case.conditions
                .mass_injection_kg_s
                .get(id)
                .is_some_and(|q| q.kg_per_second() > 0.0)
        })
        .or_else(|| {
            sources
                .iter()
                .copied()
                .find(|&id| case.conditions.pressure_pa_abs.contains_key(id))
        })
        .context("missing active entry for the blend")?;
    for &source in &sources {
        quality.injection_composition.insert(
            source.into(),
            if source == special {
                blend
            } else {
                composition
            },
        );
    }
    let soil = case
        .nomination
        .as_ref()
        .and_then(|n| n.soil_temperature_k)
        .unwrap_or(base.temperature);
    let thermal = ThermalInput {
        dynamic: None,
        ground_temperature_k: Some(soil),
        pipe_ground_temperature_k: case
            .nomination
            .iter()
            .flat_map(|n| &n.pipes)
            .filter_map(|(id, pipe)| pipe.soil_temperature_k.map(|t| (id.clone(), t)))
            .collect(),
        default_heat_transfer_w_m2_k: Some(2.0),
        pipe_heat_transfer_w_m2_k: BTreeMap::new(),
        injection_temperature_k: case
            .conditions
            .pressure_pa_abs
            .keys()
            .chain(case.conditions.mass_injection_kg_s.keys())
            .map(|id| {
                let t = if id == special {
                    Temperature::from_kelvin(293.15).unwrap()
                } else {
                    base.temperature
                };
                (id.clone(), t)
            })
            .collect(),
        max_iterations: 80,
        damping: 0.85,
        temperature_tolerance_k: 1e-6,
        pressure_tolerance_pa: 1e-2,
    };
    let fractions = [1.0, 0.0];
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121)?,
            temperature: TemperatureGrid::Thermal(GridAxis::new(250.0, 350.0, 25)?),
            sources: vec![composition, blend],
            simplex_degree: 4,
        },
    )?;
    let mut config = base.clone();
    config.quality = Some(&quality);
    config.thermal = Some(&thermal);
    config.table = Some((&table, &fractions));
    measure_steady(case, &config)
}

fn measure_transient(case: &FullNetwork, mut config: SteadyConfig<'_>) -> Result<(f64, Value)> {
    config.max_cell_length_m = Some(2_000.0);
    let stationary_stamp = stamp(
        &case.network,
        &case.conditions,
        &config,
        SolverOptions::default(),
    )?;
    let mut config = TransientConfig::new(config);
    let policy_override = std::env::var("GAZFLOW_D14_NEWTON");
    config.newton_policy = match policy_override.as_deref() {
        Ok("candidate" | "predict") => NewtonPolicy::Predict,
        Ok("auto") => NewtonPolicy::Auto,
        #[cfg(feature = "d14-timings")]
        Ok("refresh") => NewtonPolicy::Refresh,
        #[cfg(not(feature = "d14-timings"))]
        Ok("refresh") => anyhow::bail!("GAZFLOW_D14_NEWTON=refresh requires d14-timings"),
        Ok("base" | "reference") => NewtonPolicy::Reference,
        Err(std::env::VarError::NotPresent) => config.newton_policy,
        _ => anyhow::bail!("unknown GAZFLOW_D14_NEWTON policy"),
    };
    // GAZFLOW_D14_RELAXATION=exact evaluates the thermal relaxation storage correction in its
    // exact form instead of its per-stage expansion, for comparison.
    config.exact_relaxed_storage =
        std::env::var("GAZFLOW_D14_RELAXATION").as_deref() == Ok("exact");
    let setup_start = Instant::now();
    let initial_solution = steady::solve(
        &case.network,
        &case.conditions,
        &config.hydraulic,
        None,
        stationary_stamp,
    )
    .with_context(|| {
        format!(
            "transient stationary initializer failed after {:.3} ms",
            setup_start.elapsed().as_secs_f64() * 1000.0
        )
    })?;
    check_results(&case.network, initial_solution.values())?;
    let initial = initial_state(&case.network, &config, &initial_solution)?;
    let initializer_ms = setup_start.elapsed().as_secs_f64() * 1000.0;
    let mut high = case.conditions.clone();
    for flow in high.mass_injection_kg_s.values_mut() {
        if flow.kg_per_second() < 0.0 {
            *flow = MassFlow::from_kg_per_second(1.0001 * flow.kg_per_second())?;
        }
    }
    let coarse = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.0,
            conditions: case.conditions.clone(),
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: 0.5 * DAY_SECONDS,
            conditions: high,
            transition: Transition::Linear,
        },
        BoundaryKnot {
            time_s: DAY_SECONDS,
            conditions: case.conditions.clone(),
            transition: Transition::Linear,
        },
    ])?;
    // GAZFLOW_D14_OUTPUT_EVERY=<s> computes the detailed results only every <s> seconds
    // (results on demand), with the same demand curve.
    let schedule = match std::env::var("GAZFLOW_D14_OUTPUT_EVERY")
        .ok()
        .and_then(|value| value.parse::<f64>().ok())
    {
        Some(every) if every > 0.0 => {
            let times: Vec<f64> = (1..=(DAY_SECONDS / every).floor() as u32)
                .map(|k| f64::from(k) * every)
                .collect();
            let mut knots = vec![BoundaryKnot {
                time_s: 0.0,
                conditions: case.conditions.clone(),
                transition: Transition::Hold,
            }];
            for &time_s in &times {
                knots.push(BoundaryKnot {
                    time_s,
                    conditions: coarse.sample(time_s)?,
                    transition: Transition::Linear,
                });
            }
            // GAZFLOW_D14_ON_DEMAND=0 keeps the output breakpoints but computes every result.
            if std::env::var("GAZFLOW_D14_ON_DEMAND").as_deref() != Ok("0") {
                config.output_times_s = Some(times);
            }
            BoundarySchedule::new(knots)?
        }
        _ => coarse,
    };
    let provenance = stamp(
        &case.network,
        &schedule,
        &config.hydraulic,
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                // GAZFLOW_D14_ADAPTIVE=0 selects the imposed-step operating mode.
                adaptive: std::env::var("GAZFLOW_D14_ADAPTIVE").as_deref() != Ok("0"),
                min_seconds: 60.0,
                max_seconds: std::env::var("GAZFLOW_D14_MAX_STEP")
                    .ok()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(300.0),
                // GAZFLOW_D14_ESTIMATOR=embedded selects the embedded TR-BDF2 error estimator.
                error_estimator: match std::env::var("GAZFLOW_D14_ESTIMATOR").as_deref() {
                    Ok("embedded") => ErrorEstimator::Embedded,
                    _ => ErrorEstimator::StepDoubling,
                },
                ..Default::default()
            },
            ..Default::default()
        },
    )?;
    #[cfg(feature = "d14-timings")]
    gazflow_core::timings::take();
    #[cfg(feature = "d14-timings")]
    gazflow_core::timings::take_eos_evaluations();
    let start = Instant::now();
    let series = simulate(
        &case.network,
        &schedule,
        &config,
        &initial,
        DAY_SECONDS,
        provenance,
    );
    let duration_ms = start.elapsed().as_secs_f64() * 1000.0;
    let series =
        series.with_context(|| format!("24-hour transient failed after {duration_ms:.3} ms"))?;
    #[cfg(feature = "d14-timings")]
    let timings = {
        let phases = gazflow_core::timings::take();
        let serialization = Instant::now();
        let samples = serde_json::to_vec(&series.samples)?;
        let serialization_ms = serialization.elapsed().as_secs_f64() * 1000.0;
        json!({
            "calls_ns": phases,
            "gerg_evaluations": gazflow_core::timings::take_eos_evaluations(),
            "serialization_ms": serialization_ms,
            "sample_bytes": samples.len(),
            "samples_sha256": Fingerprint::from_bytes(&samples),
        })
    };
    if let Ok(path) = std::env::var("GAZFLOW_D14_DUMP") {
        // Trajectory of every accepted sample, for comparing step controllers.
        let samples: Vec<_> = series
            .samples
            .iter()
            .map(|s| {
                json!({
                    "time_s": s.time_s,
                    "pressure_pa_abs": s.values.hydraulics.pressure_pa_abs,
                    "mass_flow_kg_s": s.values.hydraulics.mass_flow_kg_s,
                    "linepack_kg": s.values.linepack_kg,
                })
            })
            .collect();
        std::fs::write(&path, serde_json::to_vec(&samples)?)
            .with_context(|| format!("cannot write the trajectory dump {path}"))?;
    }
    let last = series
        .samples
        .last()
        .context("transient returned no samples")?;
    ensure!(
        last.time_s == DAY_SECONDS,
        "transient stopped before 24 hours"
    );
    check_results(&case.network, &last.values.hydraulics)?;
    let expected_pipes = case
        .network
        .elements
        .iter()
        .filter(|e| matches!(e, gazflow_core::network::Element::Pipe { .. }))
        .count();
    ensure!(
        last.values.state.pipes.len() == expected_pipes,
        "transient result lost pipe inventories"
    );
    let cells: usize = last.values.state.pipes.values().map(|p| p.len() - 1).sum();
    let max_local_balance_error_kg_s = series
        .samples
        .iter()
        .map(|s| s.values.cell_balance.max_error_kg_s)
        .fold(0.0, f64::max);
    let max_local_relative_imbalance = series
        .samples
        .iter()
        .map(|s| s.values.cell_balance.max_relative_to_dynamic_terms)
        .fold(0.0, f64::max);
    let station_modes_at_end: BTreeMap<_, _> = last
        .values
        .hydraulics
        .compressor_stations
        .iter()
        .map(|(id, station)| (id, station.mode))
        .collect();
    let accepted_mode_changes = series
        .samples
        .iter()
        .filter(|s| s.values.active_mode_changed)
        .count();
    let terminal_state_hash = fingerprint(&(
        &last.values.hydraulics.pressure_pa_abs,
        &last.values.hydraulics.mass_flow_kg_s,
    ))?;
    let mut detail = json!({
        "initializer_ms": initializer_ms,
        "requested_newton_policy": format!("{:?}", config.newton_policy).to_lowercase(),
        "simulated_seconds": last.time_s,
        "accepted_steps": series.samples.len(),
        "rejected_steps": series.rejected_steps,
        "implicit_stages": series.implicit_stages,
        "physical_pipes": last.values.state.pipes.len(),
        "cells": cells,
        "factorizations": series.samples.iter().map(|s| u64::from(s.values.numeric_factorizations)).sum::<u64>(),
        "linepack_balance_error_kg": last.values.state.cumulative_balance_error_kg,
        "max_local_balance_error_kg_s": max_local_balance_error_kg_s,
        "max_local_relative_imbalance": max_local_relative_imbalance,
        "station_modes_at_end": station_modes_at_end,
        "accepted_mode_changes": accepted_mode_changes,
        "terminal_state_hash": terminal_state_hash,
    });
    // Optional parity proof outside the timed interval, even without phase probes.
    if std::env::var("GAZFLOW_D14_PROOF").as_deref() == Ok("1") {
        let control = series.model_stamp.solver_options().step_control;
        detail["proof"] = json!({
            "series_sha256": fingerprint(&series)?,
            "newton_default": policy_override.is_err(),
            "pipe_storage": series.model_stamp.model_options().pipe_storage,
            "estimator": control.error_estimator,
            "adaptive": control.adaptive,
            "max_seconds": control.max_seconds,
        });
    }
    #[cfg(feature = "d14-timings")]
    {
        detail["timing"] = timings;
    }
    Ok((duration_ms, detail))
}

fn study_nomination(case: &FullNetwork) -> Result<(Network, Nomination)> {
    ensure!(
        case.conditions.pressure_pa_abs.len() == 1,
        "requires one designated pressure anchor"
    );
    let anchor = case.conditions.pressure_pa_abs.keys().next().unwrap();
    let Some(source) = &case.nomination else {
        let minimum_injection = MassFlow::from_kg_per_second(0.0)?;
        let supply_capacity = MassFlow::from_kg_per_second(
            -case
                .conditions
                .mass_injection_kg_s
                .values()
                .map(|rate| rate.kg_per_second().min(0.0))
                .sum::<f64>(),
        )?;
        let boundaries = case
            .network
            .nodes
            .iter()
            .filter_map(|node| {
                let injection_kg_s = match node.kind {
                    NodeKind::Entry => Bounds {
                        min: Some(minimum_injection),
                        max: Some(supply_capacity),
                    },
                    NodeKind::Exit => {
                        let flow = *case.conditions.mass_injection_kg_s.get(&node.id)?;
                        Bounds {
                            min: Some(flow),
                            max: Some(flow),
                        }
                    }
                    NodeKind::Interior => return None,
                };
                Some((
                    node.id.clone(),
                    NominatedBoundary {
                        injection_kg_s,
                        pressure_pa_abs: node.pressure_bounds_pa_abs,
                    },
                ))
            })
            .collect();
        return Ok((
            case.network.clone(),
            Nomination {
                anchor_id: anchor.clone(),
                boundaries,
            },
        ));
    };
    let (network, nomination) = source.to_nova_study(&case.network, &case.density, anchor)?;
    ensure!(
        network.elements.iter().map(|e| &e.link().id).eq(case
            .network
            .elements
            .iter()
            .map(|e| &e.link().id))
            && network
                .nodes
                .iter()
                .map(|n| &n.id)
                .eq(case.network.nodes.iter().map(|n| &n.id)),
        "nomination conversion changed topology"
    );
    Ok((network, nomination))
}

fn measure_contingencies(case: &FullNetwork, config: &SteadyConfig<'_>) -> Result<(f64, Value)> {
    let (network, nomination) = study_nomination(case)?;
    let list = contingency::catalogue(&network);
    let provenance = stamp(&network, &case.conditions, config, SolverOptions::default())?;
    let setup_start = Instant::now();
    let base = steady::solve(&network, &case.conditions, config, None, provenance);
    let initializer_ms = setup_start.elapsed().as_secs_f64() * 1000.0;
    let warm = base
        .as_ref()
        .ok()
        .map(|result| WarmStart::from(result.values()));
    let fallback_pressure = case.conditions.pressure_pa_abs[&nomination.anchor_id];
    let optimizer = NlpOptions::default();
    let mut hydraulic = config.clone();
    // Rayon's eight workers run independent outages. A case assembles sequentially.
    hydraulic.assembly = AssemblyMode::Sequential;
    let start = Instant::now();
    let result = contingency::run(
        &network,
        &nomination,
        &case.conditions,
        &list,
        ControlMode::FixedControls,
        optimizer.tolerance.mass_kg_s,
        |_, mut study| {
            if study.anchor_unavailable {
                let next_anchor = study
                    .network
                    .nodes
                    .iter()
                    .filter(|n| {
                        n.kind == NodeKind::Entry
                            && n.id != nomination.anchor_id
                            && study.nomination.boundaries.contains_key(&n.id)
                    })
                    .min_by_key(|n| n.id.as_str());
                if let Some(node) = next_anchor {
                    let id = node.id.clone();
                    let pressure = warm
                        .as_ref()
                        .and_then(|state| state.pressure_pa_abs.get(&id).copied())
                        .and_then(|pascal| Pressure::from_pascals(pascal).ok())
                        .unwrap_or(fallback_pressure);
                    if let Err(why) = study.replace_unavailable_anchor(&id, pressure) {
                        return Verdict::NotFound(Box::new(SearchFailure::from_reason(why)));
                    }
                }
            }
            match stamp(
                &study.network,
                &study.conditions,
                &hydraulic,
                SolverOptions::default(),
            ) {
                Ok(value) => study.fixed_verdict_with_warm_start(
                    &hydraulic,
                    value,
                    optimizer.tolerance,
                    warm.as_ref(),
                ),
                Err(error) => {
                    Verdict::NotFound(Box::new(SearchFailure::from_reason(error.to_string())))
                }
            }
        },
    );
    let duration_ms = start.elapsed().as_secs_f64() * 1000.0;
    ensure!(
        result.len() == list.len()
            && result
                .iter()
                .zip(&list)
                .all(|(item, requested)| &item.outage == requested),
        "campaign omitted or reordered cases"
    );
    let mut counts = BTreeMap::<_, usize>::new();
    for item in &result {
        let key = match &item.outcome {
            Outcome::Isolated(_) => "isolated",
            Outcome::Invalid(_) => "invalid",
            Outcome::Evaluated(Verdict::Infeasible(_)) => "infeasible",
            Outcome::Evaluated(Verdict::Feasible(_)) => "feasible",
            Outcome::Evaluated(Verdict::NotFound(_)) => "not_found",
        };
        *counts.entry(key).or_default() += 1;
    }
    let qualified =
        warm.is_some() && !counts.contains_key("not_found") && !counts.contains_key("invalid");
    Ok((
        duration_ms,
        json!({
            "qualified": qualified,
            "requests": list.len(),
            "outcomes": counts,
            "warm_start_available": warm.is_some(),
            "initializer_ms": initializer_ms,
            "initializer_error": base.err().map(|e| e.to_string()),
        }),
    ))
}

#[cfg(feature = "nlp-ipopt")]
fn measure_nomination(case: &FullNetwork, config: &SteadyConfig<'_>) -> Result<(f64, Value)> {
    use gazflow_core::nova::search::{StudyOptions, search};
    let (network, nomination) = study_nomination(case)?;
    let alternatives = BTreeMap::new();
    let options = StudyOptions {
        hydraulic: config,
        model: ModelOptions::default(),
        solver: SolverOptions::default(),
        optimizer: NlpOptions::default(),
        alternatives: &alternatives,
        configuration_budget: 1,
    };
    let start = Instant::now();
    let result = search(&network, &nomination, &case.conditions, &options);
    let duration_ms = start.elapsed().as_secs_f64() * 1000.0;
    let result = result.with_context(|| format!("NoVa failed after {duration_ms:.3} ms"))?;
    let (verdict, diagnostics) = match &result.outcome {
        Verdict::Feasible(_) => ("feasible", None),
        Verdict::Infeasible(_) => ("infeasible", None),
        Verdict::NotFound(failure) => ("not_found", Some(&failure.diagnostics)),
    };
    Ok((
        duration_ms,
        json!({
            "qualified": verdict != "not_found",
            "verdict": verdict,
            "diagnostics": diagnostics,
            "configurations_examined": result.examined,
            "configurations_remaining": result.configurations_remaining,
            "optimizer": result.optimizer,
            "phase_two_status": result.phase_two_solver_status,
        }),
    ))
}

#[cfg(not(feature = "nlp-ipopt"))]
fn measure_nomination(_case: &FullNetwork, _config: &SteadyConfig<'_>) -> Result<(f64, Value)> {
    anyhow::bail!("build gazflow-io with --features nlp-ipopt for a timed NoVa study")
}
