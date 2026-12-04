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
    network::{Network, NodeKind, SimulationConditions},
    options::{Integrator, ModelOptions, SolverOptions, StepControl},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, AssemblyMode, SteadyConfig, SteadyResult},
    thermal::ThermalInput,
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state, simulate,
    },
    units::{MassFlow, Temperature},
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
}

impl Study {
    fn name(self) -> &'static str {
        match self {
            Self::Steady => "steady",
            Self::ThermalQuality => "thermal_quality",
            Self::Transient => "transient",
        }
    }

    fn budget_ms(self, dataset: Dataset) -> f64 {
        match self {
            Self::Steady => dataset.cold_budget_ms,
            Self::ThermalQuality => 500.0,
            Self::Transient => dataset.transient_budget_ms,
        }
    }
}

fn main() -> ExitCode {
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
        let cases = [Study::Steady, Study::ThermalQuality, Study::Transient]
            .into_iter()
            .filter(|&study| {
                (study_filter == "all" || study_filter == study.name())
                    && (study != Study::ThermalQuality || dataset.name == "GasLib-582")
            })
            .collect::<Vec<_>>();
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
                "budget_ms": budget_ms, "rayon_threads": rayon_threads()?,
            });
            if let Ok(case) = &setup {
                record["input_hashes"] = json!(case.inputs);
                record["before"] = json!(case.before);
                record["after"] = json!(case.after);
                record["nomination"] = json!(case.nomination.as_ref().map(|n| n.id.as_str()));
                record["conditions_hash"] = json!(fingerprint(&case.conditions)?);
                record["station_commands"] = json!(case.conditions.stations);
                record["regulation_commands"] = json!(case.conditions.regulation);
                record["closed_elements"] = json!(case.conditions.closed_elements);
                record["pressure_boundaries"] = json!(case.conditions.pressure_pa_abs);
                record["mass_boundaries"] = json!(case.conditions.mass_injection_kg_s.len());
                record["reference_density_kg_m3"] = json!(case.density.common_kg_m3);
                let case_started = Instant::now();
                let result = match study {
                    Study::Steady => measure_steady(case, &hydraulic),
                    Study::ThermalQuality => measure_thermal_quality(case, &hydraulic),
                    Study::Transient => measure_transient(case, hydraulic.clone()),
                };
                match result {
                    Ok((duration_ms, detail)) => {
                        record["duration_ms"] = json!(duration_ms);
                        record["detail"] = detail;
                        record["outcome"] = json!(if duration_ms < budget_ms {
                            "within_budget"
                        } else {
                            "over_budget"
                        });
                        passed &= duration_ms < budget_ms;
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

// The benchmark launcher must set and record the explicit Rayon pool size.
fn rayon_threads() -> Result<usize> {
    std::env::var("RAYON_NUM_THREADS")
        .context("declare RAYON_NUM_THREADS (D14 reference: 8)")?
        .parse()
        .context("invalid RAYON_NUM_THREADS")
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
    let special = sources.first().context("missing entry for the blend")?;
    for &source in &sources {
        quality.injection_composition.insert(
            source.into(),
            if source == *special {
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
                let t = if id == *special {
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
    let config = TransientConfig::new(config);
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
    let schedule = BoundarySchedule::new(vec![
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
    let provenance = stamp(
        &case.network,
        &schedule,
        &config.hydraulic,
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                min_seconds: 60.0,
                max_seconds: 300.0,
                ..Default::default()
            },
            ..Default::default()
        },
    )?;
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
    Ok((
        duration_ms,
        json!({
            "initializer_ms": initializer_ms,
            "simulated_seconds": last.time_s,
            "accepted_steps": series.samples.len(),
            "rejected_steps": series.rejected_steps,
            "physical_pipes": last.values.state.pipes.len(),
            "cells": cells,
            "factorizations": series.samples.iter().map(|s| u64::from(s.values.numeric_factorizations)).sum::<u64>(),
            "linepack_balance_error_kg": last.values.state.cumulative_balance_error_kg,
        }),
    ))
}
