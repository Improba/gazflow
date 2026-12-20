//! B14. Full GasLib topologies, synthetic fixed commands and a daily demand profile.
//! See docs/science/validation/transient/b14/journee.md for the decision protocol.

#[path = "support/day_profile.rs"]
#[allow(dead_code)]
mod day_profile;

use std::{collections::BTreeMap, fs, time::Instant};

use anyhow::{Context, Result, ensure};
use day_profile::{DAY_SECONDS, IMPOSED_STEP_SECONDS, PROFILE_KNOT_SECONDS};
use gazflow_core::{
    elements::station::law::StationMode,
    gas::{
        composition::{Component, Composition},
        eos::{Eos, IdealGas},
    },
    network::{
        Element, Network, SimulationConditions, StationControl, StationService, StationSetpoint,
    },
    options::{EosModel, FrictionLaw, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig, SteadyResult},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientState, Transition,
        balance::TransientBalance, initial_state, simulate_observed_with_diagnostics,
    },
    units::{MassFlow, Pressure, ReferenceConditions, Temperature},
};
use gazflow_io::{v2::gaslib, workspace};
use serde::Deserialize;
use serde_json::{Value, json};

const DENSITY: f64 = 0.785;
const T_K: f64 = 288.15;
const MAX_CELL_M: f64 = 2_000.;
const CASES: [(usize, usize); 3] = [(11, 11), (40, 45), (135, 170)];
const VARIANTS: [&str; 3] = ["nominal", "peak", "outage"];

#[derive(Deserialize)]
struct Service {
    conditions: SimulationConditions,
    source_sha256: BTreeMap<String, Fingerprint>,
}

fn inputs(n: usize, edges: usize, variant: &str) -> Result<(Network, SimulationConditions)> {
    let dir = workspace::data_dir();
    let file = |suffix| dir.join(format!("GasLib-{n}.{suffix}"));
    let (source, nomination) = gaslib::load_case(&file("net"), Some(&file("cs")), &file("scn"))?;
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(DENSITY),
        ..Default::default()
    };
    let network = source.to_mass_flow_network(&densities)?;
    ensure!(
        network.nodes.len() == n && network.elements.len() == edges,
        "incomplete topology"
    );
    let docs = workspace::docs_dir().join("science/validation/stations");
    let mut base = if n == 11 {
        let study: Service =
            serde_json::from_slice(&fs::read(docs.join("gaslib11-service.json"))?)?;
        for (name, expected) in study.source_sha256 {
            ensure!(
                Fingerprint::from_bytes(&fs::read(dir.join(&name))?) == expected,
                "source changed: {name}"
            );
        }
        study.conditions
    } else {
        let reference: Value = serde_json::from_slice(&fs::read(
            docs.join(format!("v4_gasmodels_gaslib{n}/case.json")),
        )?)?;
        for suffix in ["net", "cs", "scn"] {
            let name = format!("GasLib-{n}.{suffix}");
            let digest = Fingerprint::from_bytes(&fs::read(file(suffix))?);
            ensure!(
                reference["input"]["gaslib"]["source_sha256"][&name] == digest.as_str(),
                "source changed: {name}"
            );
        }
        let mut c = nomination.to_simulation_conditions(
            &network,
            &densities,
            BTreeMap::from([("source_1".into(), Pressure::from_bar_abs(60.)?)]),
        )?;
        c.mass_injection_kg_s.remove("source_1");
        ensure!(c.normal_volume_flow.is_empty(), "unconverted nominations");
        for flow in c.mass_injection_kg_s.values_mut() {
            *flow = MassFlow::from_kg_per_second(0.4 * flow.kg_per_second())?;
        }
        for element in &network.elements {
            if let Element::CompressorStation { link, .. } = element {
                c.stations
                    .insert(link.id.clone(), StationControl::ForcedBypass);
            }
        }
        let (id, rpm) = if n == 40 { (4, 7000.) } else { (2, 5000.) };
        let station = format!("compressorStation_{id}");
        ensure!(c.stations.contains_key(&station), "missing {station}");
        c.stations.insert(
            station,
            StationControl::InService(StationService {
                configuration_id: "config_1".into(),
                setpoint: StationSetpoint::SpeedPerS {
                    machine_id: format!("compressor_{id}"),
                    value: rpm / 60.,
                },
                load_sharing: None,
                ambient_temperature_k: Some(Temperature::from_kelvin(T_K)?),
                fuel_lhv_j_kg: Some(50e6),
                electric_efficiency: BTreeMap::new(),
                fixed_machine_speed_per_s: BTreeMap::new(),
                cooler_setpoint_k: None,
                ramp_fraction: None,
            }),
        );
        c
    };
    if variant == "outage" {
        if n == 11 {
            base.stations
                .insert("CS01_entry03_N01".into(), StationControl::ForcedBypass);
        } else {
            *base
                .mass_injection_kg_s
                .get_mut("source_2")
                .context("missing source_2")? = MassFlow::from_kg_per_second(0.)?;
        }
    }
    network.validate_simulation(&base)?;
    Ok((network, base))
}

fn schedule(base: &SimulationConditions, variant: &str) -> Result<BoundarySchedule> {
    schedule_with_anchor(base, variant, |_| None)
}

fn schedule_with_anchor(
    base: &SimulationConditions,
    variant: &str,
    pressure_bar: impl Fn(f64) -> Option<f64>,
) -> Result<BoundarySchedule> {
    let mut knots = Vec::new();
    for h in 0..=24 {
        let time_s = f64::from(h) * PROFILE_KNOT_SECONDS;
        let mut conditions = base.clone();
        let wave = (day_profile::modulation(time_s) - 1.) / day_profile::AMPLITUDE;
        let factor = 1.
            + 0.01 * wave
            + if variant == "peak" {
                0.02 * wave.max(0.)
            } else {
                0.
            };
        for flow in conditions.mass_injection_kg_s.values_mut() {
            if flow.kg_per_second() < 0. {
                *flow = MassFlow::from_kg_per_second(factor * flow.kg_per_second())?;
            }
        }
        if let Some(bar) = pressure_bar(factor) {
            ensure!(
                conditions.pressure_pa_abs.len() == 1,
                "single pressure command required"
            );
            *conditions
                .pressure_pa_abs
                .values_mut()
                .next()
                .context("missing anchor")? = Pressure::from_bar_abs(bar)?;
        }
        knots.push(BoundaryKnot {
            time_s,
            conditions,
            transition: if h == 0 {
                Transition::Hold
            } else {
                Transition::Linear
            },
        });
    }
    Ok(BoundarySchedule::new(knots)?)
}

fn gas() -> Result<IdealGas> {
    let reference = ReferenceConditions::default();
    let r = reference.pressure_pa.pascals() / (DENSITY * reference.temperature_k.kelvin());
    Ok(IdealGas::with_specific_gas_constant(1.3 * r / 0.3, r)?)
}

fn model() -> ModelOptions {
    ModelOptions {
        eos: EosModel::IdealGas,
        friction: FrictionLaw::Nikuradse,
        ..Default::default()
    }
}

fn day_solver() -> SolverOptions {
    SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: StepControl {
            adaptive: false,
            max_seconds: IMPOSED_STEP_SECONDS,
            ..Default::default()
        },
        ..Default::default()
    }
}

// Materialize the exact SI controls once, without reimplementing demand profiles in the browser.
fn profiles(base: &SimulationConditions, plan: &BoundarySchedule) -> Result<Value> {
    let mut flows = BTreeMap::new();
    for (node, q) in &base.mass_injection_kg_s {
        if q.kg_per_second() >= 0. {
            continue;
        }
        let mut points = Vec::new();
        for hour in 0..=24 {
            let time_s = f64::from(hour) * PROFILE_KNOT_SECONDS;
            let value = plan.sample(time_s)?.mass_injection_kg_s[node];
            points.push(json!({"time_s":time_s,"value":value}));
        }
        flows.insert(node, json!({"interpolation":"linear","points":points}));
    }
    Ok(json!({"mass_injection_kg_s": flows}))
}

#[test]
fn profiles_keep_the_declared_outages_and_a_running_station() -> Result<()> {
    let output = std::env::var_os("GAZFLOW_B14_OUTPUT");
    let mut studies = Vec::new();
    for (n, edges) in CASES {
        for variant in VARIANTS {
            let (network, base) = inputs(n, edges, variant)?;
            let plan = schedule(&base, variant)?;
            let sink = if n == 11 { "exit01" } else { "sink_1" };
            let q0 = base.mass_injection_kg_s[sink].kg_per_second();
            assert!(q0 < 0.);
            let up = if variant == "peak" { 1.03 } else { 1.01 };
            for (hour, ratio) in [(0, 1.), (6, up), (18, 0.99), (24, 1.)] {
                let current = plan.sample(f64::from(hour) * PROFILE_KNOT_SECONDS)?;
                assert!(
                    (current.mass_injection_kg_s[sink].kg_per_second() / q0 - ratio).abs() < 1e-12
                );
                assert!(
                    current
                        .stations
                        .values()
                        .any(|c| matches!(c, StationControl::InService(_)))
                );
                if n == 11 {
                    assert_eq!(
                        current.stations["CS01_entry03_N01"] == StationControl::ForcedBypass,
                        variant == "outage"
                    );
                } else {
                    assert_eq!(
                        current.mass_injection_kg_s["source_2"].kg_per_second() == 0.,
                        variant == "outage"
                    );
                }
            }
            if output.is_some() {
                let network_sha256 = Fingerprint::from_bytes(&serde_json::to_vec(&network)?);
                studies.push(json!({
                    "variant":variant,"network_sha256":network_sha256,"size":n,
                    "conditions":base,"boundary_profiles":profiles(&base,&plan)?
                }));
            }
        }
    }
    if let Some(path) = output {
        use std::io::Write;
        let file = json!({
            "schema_version":"gazflow-active-day/v1","duration_s":DAY_SECONDS,"studies":studies,
            "model":{"model_options":model(),"solver_options":day_solver(),
             "closure":{"temperature_k":T_K,"max_cell_length_m":MAX_CELL_M,
             "mole_fractions":{"CH4":1.},"eos":gas()?.specification().context("missing gas model")?}}
        });
        let bytes = serde_json::to_vec(&file)?;
        fs::File::create_new(path)?.write_all(&bytes)?;
        println!("B14-SHA256 {}", Fingerprint::from_bytes(&bytes).as_str());
    }
    Ok(())
}

#[derive(Default)]
struct Checks {
    failures: BTreeMap<String, f64>,
    // For every bound: minimum signed SI margin and first time attained, including t=0.
    margins: BTreeMap<String, (f64, f64)>,
}

impl Checks {
    fn require(&mut self, ok: bool, id: String, t: f64) {
        if !ok {
            self.failures.entry(id).or_insert(t);
        }
    }

    fn margin(&mut self, key: String, value: f64, t: f64, tolerance: f64) {
        self.require(value.is_finite() && value >= -tolerance, key.clone(), t);
        let old = self.margins.entry(key).or_insert((value, t));
        if value < old.0 {
            *old = (value, t);
        }
    }

    fn flow(&mut self, id: &str, q: f64, bounds: gazflow_core::network::Bounds<MassFlow>, t: f64) {
        self.require(q.is_finite(), format!("{id}/flow"), t);
        if let Some(lo) = bounds.min {
            self.margin(format!("{id}/min_kg_s"), q - lo.kg_per_second(), t, 1e-6);
        }
        if let Some(hi) = bounds.max {
            self.margin(format!("{id}/max_kg_s"), hi.kg_per_second() - q, t, 1e-6);
        }
    }

    fn observe(
        &mut self,
        network: &Network,
        base: &SimulationConditions,
        state: &TransientState,
        result: &SteadyResult,
        t: f64,
    ) -> f64 {
        for node in &network.nodes {
            let id = &node.id;
            let p = state.pressure_pa_abs[id];
            self.require(p.is_finite() && p > 0., format!("{id}/pressure"), t);
            let bounds = node.pressure_bounds_pa_abs;
            if let Some(lo) = bounds.min {
                self.margin(format!("{id}/min_pa"), p - lo.pascals(), t, 1.);
            }
            if let Some(hi) = bounds.max {
                self.margin(format!("{id}/max_pa"), hi.pascals() - p, t, 1.);
            }
            self.flow(
                id,
                result.net_injection_kg_s[id],
                node.mass_flow_bounds_kg_s,
                t,
            );
        }
        let mut inventory = 0.;
        for element in &network.elements {
            let link = element.link();
            let id = &link.id;
            self.flow(id, result.mass_flow_kg_s[id], link.mass_flow_bounds_kg_s, t);
            if let Element::Pipe {
                length_m,
                diameter_m,
                pressure_max_pa_abs,
                ..
            } = element
            {
                let profile = &state.pipes[id];
                let volume =
                    std::f64::consts::FRAC_PI_4 * diameter_m.metres().powi(2) * length_m.metres();
                let dx_volume = volume / (profile.len() - 1) as f64;
                for pair in profile.windows(2) {
                    inventory += 0.5 * dx_volume * (pair[0].density_kg_m3 + pair[1].density_kg_m3);
                }
                for point in profile {
                    self.flow(id, point.mass_flow_kg_s, link.mass_flow_bounds_kg_s, t);
                    if let Some(limit) = pressure_max_pa_abs {
                        self.margin(
                            format!("{id}/max_pa"),
                            limit.pascals() - point.pressure_pa_abs,
                            t,
                            1.,
                        );
                    }
                }
            }
        }
        for (id, command) in &base.stations {
            let station = &result.compressor_stations[id];
            if matches!(command, StationControl::InService(_)) {
                self.require(
                    station.mode == StationMode::Compression
                        && station.m_out_kg_s > 0.
                        && station.fuel_kg_s > 0.
                        && station.machines.iter().any(|m| m.shaft_power_w > 0.),
                    format!("{id}/inactive"),
                    t,
                );
                let suction_fuel = if station.fuel_node_id.is_none() {
                    station.fuel_kg_s
                } else {
                    0.
                };
                self.require(
                    (station.m_in_kg_s - station.m_out_kg_s - suction_fuel).abs() <= 1e-6,
                    format!("{id}/fuel_balance"),
                    t,
                );
                self.require(!station.margins.is_empty(), format!("{id}/no_limits"), t);
            } else {
                self.require(
                    station.mode == StationMode::Bypass,
                    format!("{id}/bypass"),
                    t,
                );
            }
            for m in &station.violated_limits {
                self.require(false, format!("{id}/{:?}/{:?}", m.equation, m.subject), t);
            }
        }
        for w in &result.warnings {
            self.require(false, w.clone(), t);
        }
        inventory
    }
}

fn run(n: usize, edges: usize, variant: &str) -> Result<Value> {
    let (network, base) = inputs(n, edges, variant)?;
    run_inputs(network, base, variant, day_solver())
}

fn run_inputs(
    network: Network,
    base: SimulationConditions,
    variant: &str,
    solver: SolverOptions,
) -> Result<Value> {
    let schedule = schedule(&base, variant)?;
    run_schedule(network, base, schedule, solver)
}

fn run_schedule(
    network: Network,
    base: SimulationConditions,
    schedule: BoundarySchedule,
    solver: SolverOptions,
) -> Result<Value> {
    run_schedule_observing(network, base, schedule, solver, |_, _, _, _| {})
}

fn run_schedule_observing(
    network: Network,
    base: SimulationConditions,
    schedule: BoundarySchedule,
    solver: SolverOptions,
    observe: impl FnMut(f64, &SteadyResult, &TransientState, f64),
) -> Result<Value> {
    run_on_mesh(network, base, schedule, solver, MAX_CELL_M, observe)
}

fn run_on_mesh(
    network: Network,
    base: SimulationConditions,
    schedule: BoundarySchedule,
    solver: SolverOptions,
    max_cell_m: f64,
    mut observe: impl FnMut(f64, &SteadyResult, &TransientState, f64),
) -> Result<Value> {
    let eos = gas()?;
    let composition = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(T_K)?);
    hydraulic.max_cell_length_m = Some(max_cell_m);
    let mut config = TransientConfig::new(hydraulic);
    // Keep details at every accepted step for equipment limits, only retain the latest state.
    config.retain_outputs_only = true;
    let stamp = |bytes: Vec<u8>, solver| {
        ModelStamp::new(
            model(),
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&bytes),
            EosEvaluation::Direct,
        )
    };
    let steady = steady::solve(
        &network,
        &base,
        &config.hydraulic,
        None,
        stamp(
            serde_json::to_vec(&base)?,
            SolverOptions {
                relative_tolerance: solver.relative_tolerance,
                continuity_tolerance: solver.continuity_tolerance,
                ..SolverOptions::default()
            },
        )?,
    )
    .context("steady")?;
    let initial = initial_state(&network, &config, &steady)?;
    let mut checks = Checks::default();
    let initial_kg = checks.observe(&network, &base, &initial, steady.values(), 0.);
    observe(0., steady.values(), &initial, initial_kg);
    let mut balance = TransientBalance::new(&network, 0., DAY_SECONDS, &initial, Some(initial_kg))?;
    let mut hours = Vec::new();
    let mut trace = Vec::new();
    let mut final_kg = None;
    let mut boundary_kg = None;
    let mut residual_kg = None;
    let stamp = stamp(serde_json::to_vec(&schedule)?, solver)?;
    let series = simulate_observed_with_diagnostics(
        &network,
        &schedule,
        &config,
        &initial,
        DAY_SECONDS,
        stamp.clone(),
        |sample| {
            let t = sample.time_s;
            let v = &sample.values;
            assert!(sample.detailed);
            balance.observe_accepted(sample).unwrap();
            // The timestamp, accepted state, controllers, flows and machine reports are reproducible.
            let bytes =
                serde_json::to_vec(&(t, &v.state, &v.hydraulics.compressor_stations)).unwrap();
            trace.push(Fingerprint::from_bytes(&bytes));
            let inventory = checks.observe(&network, &base, &v.state, &v.hydraulics, t);
            observe(t, &v.hydraulics, &v.state, inventory);
            checks.require(
                (inventory - v.linepack_kg).abs() <= 1e-10 * inventory,
                "inventory".into(),
                t,
            );
            if t % PROFILE_KNOT_SECONDS == 0. {
                hours.push((t / PROFILE_KNOT_SECONDS) as usize);
            }
            final_kg = Some(v.linepack_kg);
            boundary_kg = Some(v.state.cumulative_boundary_mass_kg);
            residual_kg = Some(v.state.cumulative_balance_error_kg);
        },
    );
    let outcome = match series {
        Ok(s) => {
            json!({"rejected":s.rejected_steps,"reductions":s.step_reductions,"stages":s.implicit_stages,
            "initial_equilibrium":s.initial_equilibrium.is_equilibrium,
            "initial_report":s.initial_equilibrium,"steady_report":steady.report()})
        }
        Err(e) => json!({"error":format!("{:?}",e.error),"diagnostics":e.diagnostics}),
    };
    let pressure_min_pa = checks
        .margins
        .iter()
        .filter(|(k, _)| k.ends_with("_pa"))
        .map(|(_, m)| m.0)
        .reduce(f64::min);
    let trace_sha256 = Fingerprint::from_bytes(&serde_json::to_vec(&trace)?);
    Ok(
        json!({"stamp":stamp,"trace_sha256":trace_sha256,"hours":hours,"initial_kg":initial_kg,"final_kg":final_kg,"boundary_kg":boundary_kg,
        "residual_kg":residual_kg,"balance":balance.summary(),"pressure_min_pa":pressure_min_pa,
        "failures":checks.failures,"margins":checks.margins,"outcome":outcome}),
    )
}

fn accepts_day(row: &Value) -> bool {
    row["outcome"]["initial_equilibrium"].as_bool() == Some(true)
        && row["hours"] == json!((1..=24).collect::<Vec<_>>())
        && row["failures"] == json!({})
        && row["residual_kg"]
            .as_f64()
            .is_some_and(|r| r.abs() <= day_profile::CUMULATIVE_BALANCE_TOLERANCE_KG)
}

#[test]
#[ignore = "B14 full 24 h matrix, run in release with corpus and audit the log"]
fn active_day_matrix() {
    let mut errors = Vec::new();
    for (n, edges) in CASES {
        for variant in VARIANTS {
            let start = Instant::now();
            let mut row =
                run(n, edges, variant).unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
            row["size"] = json!(n);
            row["variant"] = json!(variant);
            row["elapsed_s"] = json!(start.elapsed().as_secs_f64());
            println!("B14 {row}");
            let accepted = accepts_day(&row);
            if !accepted {
                errors.push((n, variant));
            }
        }
    }
    assert!(errors.is_empty(), "refused studies: {errors:?}");
}

/// Only one accepted day-profile step is needed to expose the equilibrium check at zero.
fn initial_diagnostic(n: usize, edges: usize, variant: &str) -> Result<Value> {
    let (network, base) = inputs(n, edges, variant)?;
    let schedule = schedule(&base, variant)?;
    let first = schedule.sample(0.0)?;
    ensure!(
        serde_json::to_vec(&first)? == serde_json::to_vec(&base)?,
        "conditions at zero changed"
    );
    let eos = gas()?;
    let composition = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(T_K)?);
    hydraulic.max_cell_length_m = Some(MAX_CELL_M);
    let config = TransientConfig::new(hydraulic);
    let stamp = |bytes: Vec<u8>, solver| {
        ModelStamp::new(
            model(),
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&bytes),
            EosEvaluation::Direct,
        )
    };
    let steady = steady::solve(
        &network,
        &base,
        &config.hydraulic,
        None,
        stamp(serde_json::to_vec(&base)?, SolverOptions::default())?,
    )
    .context("steady")?;
    let initial = initial_state(&network, &config, &steady)?;
    let mut machines = BTreeMap::new();
    for (id, station) in &steady.values().compressor_stations {
        if !station.machines.is_empty() {
            machines.insert(id, json!({
                "control": first.stations[id],
                "active": station.active_equation,
                "mode": station.mode,
                "inlet_kg_s": station.m_in_kg_s,
                "outlet_kg_s": station.m_out_kg_s,
                "fuel_kg_s": station.fuel_kg_s,
                "station_residual": station.max_normalized_residual,
                "speed_per_s": station.machines.iter().map(|m| m.speed_per_s).collect::<Vec<_>>(),
            }));
        }
    }
    let cells: usize = initial.pipes.values().map(|p| p.len() - 1).sum();
    let solver = day_solver();
    let report = gazflow_core::transient::simulate(
        &network,
        &schedule,
        &config,
        &initial,
        IMPOSED_STEP_SECONDS,
        stamp(serde_json::to_vec(&schedule)?, solver)?,
    )?
    .initial_equilibrium;
    Ok(json!({
        "size": n, "variant": variant, "same_conditions": true,
        "initial_input": Fingerprint::from_bytes(&serde_json::to_vec(&first)?),
        "cell_limit_m": MAX_CELL_M, "cells": cells, "stations": machines,
        "relative_tolerance": solver.relative_tolerance,
        "continuity_tolerance": solver.continuity_tolerance,
        "steady": steady.report(), "initial": report
    }))
}

#[test]
#[ignore = "B14 initial-equilibrium diagnostic with the GasLib corpus"]
fn active_day_initial_equilibrium() -> Result<()> {
    for variant in VARIANTS {
        let row = initial_diagnostic(40, 45, variant)?;
        println!("B14-INITIAL {row}");
        ensure!(
            row["initial"]["is_equilibrium"] == true,
            "not at equilibrium"
        );
    }
    Ok(())
}

#[path = "support/b14_calibration.rs"]
mod calibration;

#[path = "support/active135.rs"]
mod active135;
#[path = "support/b14_profiles.rs"]
mod b14_profiles;
#[path = "support/pair40.rs"]
mod pair40;
#[path = "support/pointe11.rs"]
mod pointe11;
