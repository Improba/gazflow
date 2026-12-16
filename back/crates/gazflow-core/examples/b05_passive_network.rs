//! GazFlow runner for the B05 passive common model and the independent SciPy trajectory.

use std::{collections::BTreeMap, error::Error, f64::consts::PI, fs, io};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Element, Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, PipeAdjustment, SteadyConfig, WarmStart},
    transient::{
        self, BoundaryKnot, BoundarySchedule, TransientConfig, TransientState, Transition,
    },
    units::{MassFlow, Pressure, Temperature},
};
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Deserialize, Serialize)]
struct Grid {
    name: String,
    max_cell_length_m: f64,
    dt_s: f64,
}

#[derive(Deserialize)]
struct Contract {
    duration_s: u64,
    sample_interval_s: u64,
    temperature_k: f64,
    isothermal_sound_m_s: f64,
    grids: Vec<Grid>,
    limits: Domain,
}

#[derive(Deserialize)]
struct Domain {
    max_mach_isothermal: f64,
}

#[derive(Deserialize)]
struct Case {
    size: u32,
    variant: String,
    contract: Contract,
    network: Network,
    pressure_pa_abs: BTreeMap<String, f64>,
    flow_kg_s: BTreeMap<String, Vec<f64>>,
    aliases: BTreeMap<String, String>,
    source_pressure_pa_abs: BTreeMap<String, f64>,
    seed_pressure_pa_abs: Option<BTreeMap<String, f64>>,
    seed_flow_kg_s: BTreeMap<String, f64>,
    darcy: BTreeMap<String, f64>,
    profile_step_s: u64,
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if !(3..=4).contains(&args.len()) {
        return Err("Usage: b05_passive_network CASE GRID OUTPUT [HORIZON_S]".into());
    }
    let input = fs::read(&args[0])?;
    let case: Case = serde_json::from_slice(&input)?;
    let grid = case
        .contract
        .grids
        .iter()
        .find(|grid| grid.name == args[1])
        .ok_or("Unknown grid")?;
    let horizon = args
        .get(3)
        .map(|arg| arg.parse::<u64>())
        .transpose()?
        .unwrap_or(case.contract.duration_s);
    let output_interval = case.contract.sample_interval_s;
    if horizon == 0
        || horizon > case.contract.duration_s
        || horizon % case.profile_step_s != 0
        || horizon % output_interval != 0
    {
        return Err("Horizon must coincide with the imposed boundary and output grids".into());
    }
    let start = std::time::Instant::now();
    let temperature = Temperature::from_kelvin(case.contract.temperature_k)?;
    let c = case.contract.isothermal_sound_m_s;
    let r = c * c / temperature.kelvin();
    let eos = IdealGas::with_specific_gas_constant(3.5 * r, r)?;
    let composition = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &composition, temperature);
    let lambda_base = case
        .darcy
        .values()
        .copied()
        .reduce(f64::min)
        .ok_or("Missing Darcy factors")?;
    let adjustments: BTreeMap<_, _> = case
        .darcy
        .iter()
        .map(|(id, lambda)| {
            (
                id.clone(),
                PipeAdjustment {
                    roughness_m: None,
                    efficiency: Some((lambda_base / lambda).sqrt()),
                },
            )
        })
        .collect();
    hydraulic.friction = Some(PipeFriction::Constant(lambda_base));
    hydraulic.pipe_adjustments = Some(&adjustments);
    hydraulic.max_cell_length_m = Some(grid.max_cell_length_m);
    let mut config = TransientConfig::new(hydraulic);
    config.output_times_s = Some(
        (output_interval..=horizon)
            .step_by(output_interval as usize)
            .map(|t| t as f64)
            .collect(),
    );
    config.retain_outputs_only = true;
    let pressure: BTreeMap<_, _> = case
        .pressure_pa_abs
        .iter()
        .map(|(id, value)| Ok((id.clone(), Pressure::from_pascals(*value)?)))
        .collect::<Result<_, gazflow_core::units::UnitError>>()?;
    let knots = (0..=horizon / case.profile_step_s)
        .map(|i| {
            let flows = case
                .flow_kg_s
                .iter()
                .map(|(id, values)| {
                    let flow = *values
                        .get(i as usize)
                        .ok_or("Missing boundary profile interval")?;
                    Ok((id.clone(), MassFlow::from_kg_per_second(flow)?))
                })
                .collect::<Result<BTreeMap<_, _>, Box<dyn Error>>>()?;
            Ok(BoundaryKnot {
                time_s: (i * case.profile_step_s) as f64,
                conditions: SimulationConditions {
                    pressure_pa_abs: pressure.clone(),
                    mass_injection_kg_s: flows,
                    ..Default::default()
                },
                transition: if i == 0 {
                    Transition::Hold
                } else {
                    Transition::Linear
                },
            })
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    let initial_conditions = knots[0].conditions.clone();
    let network_sha = fingerprint(&case.network)?;
    let boundary_sha = fingerprint(&knots)?;
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                max_seconds: grid.dt_s,
                ..Default::default()
            },
            ..Default::default()
        },
        network_sha,
        boundary_sha,
        EosEvaluation::Direct,
    )?;
    let seed = WarmStart {
        pressure_pa_abs: case
            .aliases
            .values()
            .map(|id| {
                let source = case
                    .seed_pressure_pa_abs
                    .as_ref()
                    .unwrap_or(&case.source_pressure_pa_abs);
                (id.clone(), source[id])
            })
            .collect(),
        mass_flow_kg_s: case.seed_flow_kg_s.clone(),
        pipe_internal_pressure_pa_abs: BTreeMap::new(),
    };
    let initial_solution = steady::solve(
        &case.network,
        &initial_conditions,
        &config.hydraulic,
        Some(&seed),
        stamp.clone(),
    )?;
    let initial = transient::initial_state(&case.network, &config, &initial_solution)?;
    let geometries: BTreeMap<_, _> = case
        .network
        .elements
        .iter()
        .map(|element| match element {
            Element::Pipe {
                link,
                length_m,
                diameter_m,
                ..
            } => Ok((
                link.id.as_str(),
                (length_m.metres(), PI * diameter_m.metres().powi(2) / 4.0),
            )),
            _ => Err("Passive comparison admits only pipes"),
        })
        .collect::<Result<_, _>>()?;
    let initial_mass = inventory(&initial, &geometries);
    let schedule = BoundarySchedule::new(knots).map_err(|why| io::Error::other(why.to_string()))?;
    let mut readings = vec![reading(
        0.0,
        &initial,
        &geometries,
        c,
        initial_mass,
        initial_mass,
    )];
    let mut accepted = 0usize;
    let mut reductions_factorizations = 0u64;
    let mut last_time = 0.0;
    let mut max_mach_accepted = readings[0]["max_mach_isothermal"].as_f64().unwrap();
    let mach_limit = case.contract.limits.max_mach_isothermal;
    let mut mach_exit_bracket_s = (max_mach_accepted >= mach_limit).then_some([0.0, 0.0]);
    let result = transient::simulate_observed_with_diagnostics(
        &case.network,
        &schedule,
        &config,
        &initial,
        horizon as f64,
        stamp,
        |sample| {
            accepted += 1;
            reductions_factorizations += u64::from(sample.values.numeric_factorizations);
            let state = &sample.values.state;
            let current_mach = mach(state, &geometries, c);
            max_mach_accepted = max_mach_accepted.max(current_mach);
            if mach_exit_bracket_s.is_none() && current_mach >= mach_limit {
                mach_exit_bracket_s = Some([last_time, sample.time_s]);
            }
            last_time = sample.time_s;
            if sample.time_s % output_interval as f64 == 0.0 {
                readings.push(reading(
                    sample.time_s,
                    state,
                    &geometries,
                    c,
                    initial_mass,
                    sample.values.linepack_kg,
                ));
            }
        },
    );
    let (status, error, rejected, reductions) = match &result {
        Ok(series) => (
            "converged",
            None,
            Some(series.rejected_steps),
            &series.step_reductions,
        ),
        Err(failure) => (
            "interrupted",
            Some(format!("{:?}", failure.error)),
            None,
            &failure.diagnostics.step_reductions,
        ),
    };
    let cells: usize = initial.pipes.values().map(|points| points.len() - 1).sum();
    let report = json!({
        "engine": "gazflow-tr-bdf2",
        "status": status,
        "error": error,
        "grid": grid,
        "size": case.size,
        "variant": case.variant,
        "case_sha256": Fingerprint::from_bytes(&input),
        "cells": cells,
        "accepted_steps": accepted,
        "rejected_steps": rejected,
        "step_reductions": reductions,
        "last_accepted_time_s": last_time,
        "numeric_factorizations": reductions_factorizations,
        "max_mach_accepted": max_mach_accepted,
        "mach_domain_exit_bracket_s": mach_exit_bracket_s,
        "wall_seconds": start.elapsed().as_secs_f64(),
        "readings": readings,
    });
    fs::write(&args[2], serde_json::to_vec(&report)?)?;
    println!(
        "GazFlow {} {} : {} pas, t={} s, {} mailles",
        case.size, grid.name, accepted, last_time, cells,
    );
    if let Err(failure) = result {
        return Err(format!(
            "Integration interrupted at {last_time} s: {}",
            failure.error
        )
        .into());
    }
    Ok(())
}

fn fingerprint(value: &impl Serialize) -> Result<Fingerprint, serde_json::Error> {
    Ok(Fingerprint::from_bytes(&serde_json::to_vec(value)?))
}

fn inventory(state: &TransientState, geometries: &BTreeMap<&str, (f64, f64)>) -> f64 {
    state
        .pipes
        .iter()
        .map(|(id, profile)| {
            let (length, area) = geometries[id.as_str()];
            let volume = length * area / (profile.len() - 1) as f64;
            profile
                .windows(2)
                .map(|p| volume * (p[0].density_kg_m3 + p[1].density_kg_m3) / 2.0)
                .sum::<f64>()
        })
        .sum()
}

fn mach(state: &TransientState, geometries: &BTreeMap<&str, (f64, f64)>, c: f64) -> f64 {
    state
        .pipes
        .iter()
        .flat_map(|(id, profile)| {
            let (_, area) = geometries[id.as_str()];
            profile
                .iter()
                .map(move |p| p.mass_flow_kg_s.abs() / (p.density_kg_m3 * area * c))
        })
        .fold(0.0, f64::max)
}

fn reading(
    time_s: f64,
    state: &TransientState,
    geometries: &BTreeMap<&str, (f64, f64)>,
    c: f64,
    initial_mass: f64,
    stock: f64,
) -> serde_json::Value {
    let inlet: BTreeMap<_, _> = state
        .pipes
        .iter()
        .map(|(name, profile)| (name, profile[0].mass_flow_kg_s))
        .collect();
    let outlet: BTreeMap<_, _> = state
        .pipes
        .iter()
        .map(|(name, profile)| (name, profile.last().unwrap().mass_flow_kg_s))
        .collect();
    json!({
        "time_s": time_s,
        "pressure_pa_abs": state.pressure_pa_abs,
        "inlet_flow_kg_s": inlet,
        "outlet_flow_kg_s": outlet,
        "linepack_kg": stock,
        "cumulative_boundary_mass_kg": state.cumulative_boundary_mass_kg,
        "stock_defect_kg": stock - initial_mass - state.cumulative_boundary_mass_kg,
        "max_mach_isothermal": mach(state, geometries, c),
    })
}
