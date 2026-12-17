//! Detailed 24 h replay of the C12 public-demand compression witness.
//! Pass the stationary transcript and either "hold" or "redistribute".
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, BufWriter, Write},
    time::Instant,
};

use anyhow::{Context, Result, ensure};
use gazflow_core::{
    gas::{composition::Preset, eos::Gerg2008},
    network::{Network, SimulationConditions},
    nova::verify::{FuelAllowance, Tolerance, verify_with_fuel},
    options::{Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, WarmStart},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state,
        simulate_observed_with_diagnostics,
    },
    units::{MassFlow, Temperature},
};
use gazflow_io::{v2::gaslib, workspace};
use serde::Serialize;
use serde_json::{Value, json};

const PROTOCOL: &[u8] =
    include_bytes!("../../../../docs/science/validation/nominations/c12-day582/protocol.json");
const SHA: &str = "99689b3e6a4432773c1e8bba62822629ca3cc74f29a50a4b33780e2a8e8a71ee";
const STATION: &str = "compressorStation_5";

fn stamp(
    network: &Network,
    boundaries: &impl Serialize,
    solver: SolverOptions,
) -> Result<ModelStamp> {
    Ok(ModelStamp::new(
        ModelOptions::default(),
        solver,
        Fingerprint::from_bytes(&serde_json::to_vec(network)?),
        Fingerprint::from_bytes(&serde_json::to_vec(boundaries)?),
        EosEvaluation::Direct,
    )?)
}

fn schedule(base: &SimulationConditions, redistribute: bool) -> Result<BoundarySchedule> {
    let mut knots = Vec::new();
    for (hour, shift) in [(0, 0.), (3, 1.), (6, 0.), (9, -1.), (12, 0.), (24, 0.)] {
        let mut conditions = base.clone();
        if redistribute {
            for (id, delta) in [("sink_122", -shift), ("sink_109", shift)] {
                let base = base.mass_injection_kg_s[id].kg_per_second();
                conditions
                    .mass_injection_kg_s
                    .insert(id.into(), MassFlow::from_kg_per_second(base + delta)?);
            }
        }
        knots.push(BoundaryKnot {
            time_s: f64::from(hour) * 3600.0,
            conditions,
            transition: if hour == 0 {
                Transition::Hold
            } else {
                Transition::Linear
            },
        });
    }
    Ok(BoundarySchedule::new(knots)?)
}

fn main() -> Result<()> {
    let start = Instant::now();
    let mut args = env::args().skip(1);
    let input = fs::read_to_string(args.next().context("missing C12 JSONL")?)?;
    let name = args.next().context("missing trial")?;
    ensure!(
        matches!(name.as_str(), "hold" | "redistribute") && args.next().is_none(),
        "unexpected trial"
    );
    ensure!(
        Fingerprint::from_bytes(PROTOCOL).as_str() == SHA,
        "protocol SHA"
    );
    let protocol: Value = serde_json::from_slice(PROTOCOL)?;
    let row: Value = serde_json::from_str(input.lines().nth(1).context("missing public trial")?)?;
    ensure!(
        row["name"] == "published_demand"
            && row["status"] == "replayed"
            && row["protocol_sha256"] == protocol["steady_protocol_sha256"],
        "wrong proof"
    );
    let dir = workspace::data_dir();
    let (source, raw) = gaslib::load_case(
        &dir.join("GasLib-582-v2-20211129.net"),
        Some(&dir.join("GasLib-582-v2-20211129.cs")),
        &dir.join("Nominations-582-v2-20211129/nomination_cold_3104.scn"),
    )?;
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(0.82),
        ..Default::default()
    };
    let raw_network = source.to_mass_flow_network(&densities)?;
    let (network, nomination) = raw.to_nova_study(&raw_network, &densities, "source_28")?;
    let controls: SimulationConditions = serde_json::from_value(row["controls"].clone())?;
    let source_state = &row["verified"]["state"];
    let seed = WarmStart {
        pressure_pa_abs: serde_json::from_value(source_state["pressure_pa_abs"].clone())?,
        mass_flow_kg_s: serde_json::from_value(source_state["mass_flow_kg_s"].clone())?,
        ..Default::default()
    };
    let mixture = Preset::GazH.composition();
    let hydraulic = SteadyConfig::new(&Gerg2008, &mixture, Temperature::from_kelvin(288.15)?);
    let tol = Tolerance {
        mass_kg_s: 1e-6,
        pressure_pa: 1.0,
        replay_relative: 1e-6,
    };
    let checked = verify_with_fuel(
        &network,
        &nomination,
        &controls,
        &seed,
        &hydraulic,
        serde_json::from_value(row["stamp"].clone())?,
        tol,
        FuelAllowance::AnchorCoversFuel,
    )?;
    let idle: BTreeSet<_> = checked
        .out_of_service()
        .iter()
        .flatten()
        .map(String::as_str)
        .collect();
    ensure!(idle.len() == 14 && idle.contains("sink_21"));
    let mut active = network;
    active.nodes.retain(|n| !idle.contains(n.id.as_str()));
    active
        .elements
        .retain(|e| !idle.contains(e.link().from.as_str()) && !idle.contains(e.link().to.as_str()));
    active.validate()?;
    let mut operating = controls;
    operating.mass_injection_kg_s.remove("sink_21");
    let ids: BTreeSet<_> = active
        .elements
        .iter()
        .map(|e| e.link().id.as_str())
        .collect();
    operating
        .closed_elements
        .retain(|id| ids.contains(id.as_str()));
    operating.stations.retain(|id, _| ids.contains(id.as_str()));
    operating
        .regulation
        .retain(|id, _| ids.contains(id.as_str()));
    let actual = serde_json::to_value(stamp(&active, &operating, SolverOptions::default())?)?;
    ensure!(
        actual["network_sha256"] == protocol["network_sha256"]
            && actual["boundaries_sha256"] == protocol["steady_controls_sha256"]
            && actual == row["stamp"],
        "the active model or commands differ"
    );
    let mut config = TransientConfig::new(hydraulic);
    // No output grid suppresses detail. Stream every accepted step and keep only the last.
    config.retain_outputs_only = true;
    let initial = initial_state(&active, &config, checked.replay())?;
    ensure!(initial.pipes.len() == 278 && initial.pipes.values().all(|pts| pts.len() == 2));
    let schedule = schedule(&operating, name == "redistribute")?;
    let options = SolverOptions {
        integrator: Integrator::ImplicitEuler,
        step_control: StepControl {
            adaptive: false,
            max_seconds: 300.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let stamp = stamp(&active, &schedule, options)?;
    let mut out = BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "{}",
        json!({"event":"initial","protocol_sha256":SHA,"trial":name,
        "steady_transcript_sha256":Fingerprint::from_bytes(input.as_bytes()),
        "stamp":stamp,"steady_stamp":actual,"schedule":schedule,"pipes":initial.pipes,
        "verification":checked.replay().report(),"station":checked.replay().values().compressor_stations[STATION],
        "elapsed_s":start.elapsed().as_secs_f64()})
    )?;
    let run = Instant::now();
    let mut write_error = None;
    let result = simulate_observed_with_diagnostics(
        &active,
        &schedule,
        &config,
        &initial,
        86400.,
        stamp,
        |s| {
            let v = &s.values;
            let h = &v.hydraulics;
            let row = json!({"event":"sample","time_s":s.time_s,"integrator":s.integrator,"detailed":s.detailed,
             "p":h.pressure_pa_abs,"q":h.mass_flow_kg_s,"injections":h.net_injection_kg_s,
             "pipes":v.state.pipes,"station":h.compressor_stations.get(STATION),
             "modes":h.element_modes,"warnings":h.warnings,
             "linepack_kg":v.linepack_kg,"net_kg":v.net_boundary_mass_kg,
             "step_error_kg":v.linepack_balance_error_kg,
             "cumulative_error_kg":v.state.cumulative_balance_error_kg});
            if let Err(error) = writeln!(out, "{row}") {
                write_error = Some(error);
            }
        },
    );
    let runtime = run.elapsed().as_secs_f64();
    if let Some(error) = write_error {
        return Err(error.into());
    }
    let mut end = match result {
        Ok(series) => json!({"event":"complete","initial_equilibrium":series.initial_equilibrium,
           "steps":series.accepted_steps,"rejected":series.rejected_steps,"stages":series.implicit_stages,
           "reductions":series.step_reductions,"restart_euler_steps":series.restart_euler_steps}),
        Err(failure) => {
            json!({"event":"interrupted","error":failure.error,"diagnostics":failure.diagnostics})
        }
    };
    let peak = fs::read_to_string("/proc/self/status").ok().and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("VmHWM:"))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
    });
    end["runtime_s"] = json!(runtime);
    end["peak_kib"] = json!(peak);
    writeln!(out, "{end}")?;
    out.flush()?;
    ensure!(end["event"] == "complete", "interrupted simulation");
    Ok(())
}
