//! C12: C07 reference and active GasLib-582 trials. Emits one JSON record per attempt.
//! Run c12-582/audit.py on the complete transcript before comparing any two variants.
use std::{collections::BTreeMap, fs, time::Instant};

use anyhow::{Context, Result, ensure};
use gazflow_core::{
    elements::station::law::StationMode,
    gas::{composition::Preset, eos::Gerg2008},
    network::{
        Bounds, Element, Network, RegulationControl, SimulationConditions, StationControl,
        StationService, StationSetpoint, regulation::ServiceControl,
    },
    nova::{
        enumerate::enumerate,
        verify::{FuelAllowance, Nomination, Reject, Tolerance, VerifiedPoint, verify_with_fuel},
    },
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig, SteadyResult, WarmStart},
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::{v2::gaslib, workspace};
use serde_json::{Value, json};

const PROTOCOL: &[u8] =
    include_bytes!("../../../../docs/science/validation/nominations/c12-582/protocol.json");
const SHA: &str = "184e4b4b8d2a22c09217c03c8e3d37059722add9d69deb60a1eccd3e0c12898f";
const COMMANDS: &[u8] =
    include_bytes!("../../../../docs/science/validation/nominations/c07/cold-3104-commands.json");
const STATION: &str = "compressorStation_5";
const ANCHOR: &str = "source_28";
const TOL: Tolerance = Tolerance {
    mass_kg_s: 1e-6,
    pressure_pa: 1.0,
    replay_relative: 1e-6,
};
const IDLE: [&str; 14] = [
    "innode_63",
    "sink_21",
    "innode_10",
    "innode_13",
    "innode_389",
    "innode_390",
    "innode_391",
    "innode_9",
    "innode_11",
    "innode_12",
    "innode_392",
    "innode_14",
    "innode_393",
    "innode_53",
];
const SUCTION: &str = "innode_401 innode_414 innode_415 innode_416 sink_113 sink_115 sink_117 sink_22 source_26 source_27";

struct Case {
    network: Network,
    active: Network,
    nomination: Nomination,
    base: SimulationConditions,
}

fn load() -> Result<Case> {
    let dir = workspace::data_dir();
    let protocol: Value = serde_json::from_slice(PROTOCOL)?;
    ensure!(
        Fingerprint::from_bytes(PROTOCOL).as_str() == SHA,
        "protocol hash"
    );
    ensure!(
        protocol["c07_commands_sha256"] == Fingerprint::from_bytes(COMMANDS).as_str(),
        "C07 controls"
    );
    for (name, hash) in protocol["files"].as_object().context("manifest")? {
        ensure!(
            Fingerprint::from_bytes(&fs::read(dir.join(name))?).as_str()
                == hash.as_str().context("digest")?,
            "hash of {name}"
        );
    }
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
    let (network, nomination) = raw.to_nova_study(&raw_network, &densities, ANCHOR)?;
    ensure!(
        network.nodes.len() == 582
            && network.elements.len() == 609
            && nomination.boundaries.len() == 160
    );
    let mut defaults: SimulationConditions =
        serde_json::from_value(serde_json::from_slice::<Value>(COMMANDS)?["conditions"].clone())?;
    for (id, rate) in raw.to_mass_flows(&network, &densities)? {
        if id != ANCHOR {
            defaults
                .mass_injection_kg_s
                .insert(id, rate.fixed_kg_s.context("unfixed nomination")?);
        }
    }
    defaults
        .pressure_pa_abs
        .insert(ANCHOR.into(), Pressure::from_pascals(8_390_000.0)?);
    let cdf = fs::read_to_string(dir.join("GasLib-582-v2-20211129.cdf"))?;
    let priority = BTreeMap::from([
        ("dG_1".into(), vec!["d1".into()]),
        ("dG_2".into(), vec!["d1_3".into()]),
    ]);
    let mut groups = gaslib::decisions::study_alternatives(&network, &cdf, &defaults, &priority)?;
    // Exclude the importer's extra equipment alternatives outside the published CDF.
    groups.retain(|group, _| priority.contains_key(group));
    ensure!(groups.len() == 2);
    for (group, options) in &mut groups {
        options.retain(|option| priority[group].contains(&option.id));
        ensure!(options.len() == 1, "unexpected CDF decision");
    }
    let (_, base) = enumerate(&network, &defaults, &groups, 1, |c| Some(c.clone()))?
        .witness
        .context("C07 choices")?;
    // Only the candidate calculation uses this explicit partition. NoVa rediscovers
    // the components from all 582 nodes at replay. The audit checks the idle islands.
    let mut active = network.clone();
    active
        .nodes
        .retain(|node| !IDLE.contains(&node.id.as_str()));
    active.elements.retain(|e| {
        let link = e.link();
        !IDLE.contains(&link.from.as_str()) && !IDLE.contains(&link.to.as_str())
    });
    ensure!(active.nodes.len() == 568 && active.elements.len() == 586);
    active.validate()?;
    Ok(Case {
        network,
        active,
        nomination,
        base,
    })
}

fn seed() -> WarmStart {
    let mut warm = WarmStart::default();
    // C07 zero-demand regulator branches. These seed pressures are not boundary values.
    for (p, nodes) in [
        (6e6, SUCTION),
        (4.8e6, "innode_386 sink_119 sink_9"),
        (1.5e6, "innode_217 innode_374 sink_71 sink_72"),
        (
            7e5,
            "innode_218 innode_33 innode_34 innode_36 sink_73 sink_74 sink_78",
        ),
        (1e6, "innode_25 innode_26"),
    ] {
        for id in nodes.split_whitespace() {
            warm.pressure_pa_abs.insert(id.into(), p);
        }
    }
    warm
}

#[derive(Clone, Copy)]
enum Trial {
    Reference,
    PublishedDemand,
    Transfer { inlet: f64, anchor: f64 },
}

impl Trial {
    fn apply(
        self,
        case: &Case,
        warm: &mut WarmStart,
    ) -> Result<(SimulationConditions, Nomination)> {
        let mut controls = case.base.clone();
        let mut nomination = case.nomination.clone();
        let q = MassFlow::from_kg_per_second(64.0)?;
        let (inlet, setpoint) = match self {
            Self::Reference => return Ok((controls, nomination)),
            Self::PublishedDemand => {
                controls.regulation.insert(
                    "controlValve_21".into(),
                    RegulationControl::InService(ServiceControl {
                        pressure_setpoint_pa_abs: Some(Pressure::from_pascals(4.8e6)?),
                        ..Default::default()
                    }),
                );
                (4.8e6, StationSetpoint::InletMassFlowKgS { value: q })
            }
            Self::Transfer { inlet, anchor } => {
                controls
                    .pressure_pa_abs
                    .insert(ANCHOR.into(), Pressure::from_pascals(anchor)?);
                controls
                    .regulation
                    .insert("controlValve_21".into(), RegulationControl::ForcedClosed);
                for (id, rate) in [
                    ("source_26", q),
                    ("sink_128", MassFlow::from_kg_per_second(-64.0)?),
                ] {
                    ensure!(controls.mass_injection_kg_s[id].kg_per_second() == 0.0);
                    controls.mass_injection_kg_s.insert(id.into(), rate);
                    nomination
                        .boundaries
                        .get_mut(id)
                        .context("transfer boundary")?
                        .injection_kg_s = Bounds {
                        min: Some(rate),
                        max: Some(rate),
                    };
                }
                (
                    inlet,
                    StationSetpoint::InletPressurePaAbs {
                        value: Pressure::from_pascals(inlet)?,
                    },
                )
            }
        };
        let service = StationService {
            configuration_id: "config_2".into(),
            setpoint,
            ambient_temperature_k: Some(Temperature::from_kelvin(288.15)?),
            load_sharing: None,
            fuel_lhv_j_kg: None,
            electric_efficiency: BTreeMap::new(),
            fixed_machine_speed_per_s: BTreeMap::new(),
            cooler_setpoint_k: None,
            ramp_fraction: None,
        };
        controls
            .stations
            .insert(STATION.into(), StationControl::InService(service));
        for id in SUCTION.split_whitespace() {
            warm.pressure_pa_abs.insert(id.into(), inlet);
        }
        for id in [STATION, "pipe_243", "pipe_244"] {
            warm.mass_flow_kg_s.insert(id.into(), 64.0);
        }
        if matches!(self, Self::Transfer { .. }) {
            warm.mass_flow_kg_s.insert("pipe_269".into(), 64.0);
        }
        Ok((controls, nomination))
    }
}

fn stock(network: &Network, result: &SteadyResult) -> Result<f64> {
    let mut stock = 0.0;
    let mut pipes = 0;
    for element in &network.elements {
        if let Element::Pipe {
            link,
            diameter_m,
            length_m,
            ..
        } = element
        {
            let cells = &result.pipe_cells[&link.id];
            ensure!(!cells.is_empty());
            let rho = cells.iter().map(|c| c.density_kg_m3).sum::<f64>() / cells.len() as f64;
            stock +=
                rho * std::f64::consts::PI * diameter_m.metres().powi(2) * length_m.metres() / 4.0;
            pipes += 1;
        }
    }
    ensure!(pipes == 278 && stock.is_finite() && stock > 0.0);
    Ok(stock)
}

fn rejection(reason: &Reject) -> Value {
    match reason {
        Reject::Operating { margins, modes, .. } => {
            json!({"violations":margins.iter().filter(|m|m.violated()).collect::<Vec<_>>(),"modes":modes})
        }
        Reject::Simulation(error) => json!(error),
        Reject::Input { .. } => json!({"error":reason.to_string()}),
    }
}

struct Accepted {
    stock: f64,
    warm: WarmStart,
}

fn attempt(
    case: &Case,
    config: &SteadyConfig<'_>,
    name: &str,
    trial: Trial,
    seed: &WarmStart,
) -> Result<Option<Accepted>> {
    let start = Instant::now();
    let mut warm = seed.clone();
    let (controls, nomination) = trial.apply(case, &mut warm)?;
    let mut operating = controls.clone();
    operating.mass_injection_kg_s.remove("sink_21");
    let keep = |id: &String| case.active.elements.iter().any(|e| e.link().id == *id);
    operating.closed_elements.retain(keep);
    operating.stations.retain(|id, _| keep(id));
    operating.regulation.retain(|id, _| keep(id));
    let stamp = ModelStamp::new(
        ModelOptions::default(),
        SolverOptions::default(),
        Fingerprint::from_bytes(&serde_json::to_vec(&case.active)?),
        Fingerprint::from_bytes(&serde_json::to_vec(&operating)?),
        EosEvaluation::Direct,
    )?;
    let mut data = json!({"name":name,"protocol_sha256":SHA,"stamp":stamp,
        "controls":controls,"status":"rejected","tolerance":TOL});
    let candidate =
        match steady::solve(&case.active, &operating, config, Some(&warm), stamp.clone()) {
            Ok(value) => value,
            Err(error) => {
                data["solver_error"] = json!(error);
                data["elapsed_s"] = json!(start.elapsed().as_secs_f64());
                println!("{data}");
                return Ok(None);
            }
        };
    let allowance = if matches!(trial, Trial::Reference) {
        FuelAllowance::Fixed
    } else {
        FuelAllowance::AnchorCoversFuel
    };
    let checked = verify_with_fuel(
        &case.network,
        &nomination,
        &controls,
        &WarmStart::from(candidate.values()),
        config,
        stamp,
        TOL,
        allowance,
    );
    let unchanged = checked
        .as_ref()
        .map(VerifiedPoint::replay)
        .unwrap_or(&candidate);
    let values = unchanged.values();
    let stock = stock(&case.active, values)?;
    let record = json!({
        "pressure_pa_abs":values.pressure_pa_abs,"mass_flow_kg_s":values.mass_flow_kg_s,
        "pipe_cells":values.pipe_cells,"station":values.compressor_stations.get(STATION),
        "warnings":values.warnings,"report":unchanged.report(),"stock_kg":stock,
        "floating_pressure_anchors_pa_abs":values.floating_pressure_anchors_pa_abs,
    });
    let accepted = match checked.as_ref() {
        Ok(point) => {
            data["verified"] = json!({"state":record,"boundaries":point.boundaries(),"fuel":point.fuel(),
                "idle":point.out_of_service(),"margin_count":point.margins().len()});
            let active = values.compressor_stations.get(STATION).is_some_and(|s| {
                s.mode == StationMode::Compression
                    && s.m_in_kg_s > 0.0
                    && s.m_out_kg_s > 0.0
                    && s.fuel_kg_s > 0.0
                    && s.machines.len() == 1
                    && s.machines[0].head_j_kg > 0.0
                    && s.machines[0].machine_id == "compressor_1"
            });
            if matches!(trial, Trial::Reference) || active {
                data["status"] = json!("replayed");
                Some(Accepted {
                    stock,
                    warm: WarmStart::from(values),
                })
            } else {
                data["reason"] = json!("compression not established");
                None
            }
        }
        Err(reason) => {
            data["unverified_candidate"] = record;
            data["rejection"] = rejection(reason);
            None
        }
    };
    data["elapsed_s"] = json!(start.elapsed().as_secs_f64());
    println!("{data}");
    Ok(accepted)
}

fn main() -> Result<()> {
    let start = Instant::now();
    let case = load()?;
    let mixture = Preset::GazH.composition();
    let config = SteadyConfig::new(&Gerg2008, &mixture, Temperature::from_kelvin(288.15)?);
    let reference = attempt(&case, &config, "cold_3104", Trial::Reference, &seed())?
        .context("C07 control failed")?;
    let _ = attempt(
        &case,
        &config,
        "published_demand",
        Trial::PublishedDemand,
        &reference.warm,
    )?;
    let baseline = attempt(
        &case,
        &config,
        "transfer_a",
        Trial::Transfer {
            inlet: 4.8e6,
            anchor: 8.39e6,
        },
        &reference.warm,
    )?;
    let mut matched = None;
    let mut previous: Option<(f64, f64)> = None;
    let mut anchor = 8.39e6;
    let mut warm = reference.warm.clone();
    for i in 0..6 {
        let latest = attempt(
            &case,
            &config,
            &format!("transfer_b_{i}"),
            Trial::Transfer {
                inlet: 4.9e6,
                anchor,
            },
            &warm,
        )?;
        let (Some(a), Some(b)) = (&baseline, &latest) else {
            break;
        };
        let gap = b.stock - a.stock;
        if gap.abs() <= 1.0 {
            matched = Some(i);
            break;
        }
        let next = if let Some((last, error)) = previous {
            if error == gap {
                break;
            }
            (anchor - gap * (anchor - last) / (gap - error)).clamp(8.36e6, 8.42e6)
        } else {
            8.38e6
        };
        if !next.is_finite() || next == anchor {
            break;
        }
        previous = Some((anchor, gap));
        anchor = next;
        warm = b.warm.clone();
    }
    let peak = fs::read_to_string("/proc/self/status").ok().and_then(|s| {
        s.lines()
            .find(|l| l.starts_with("VmHWM:"))?
            .split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()
    });
    println!(
        "{}",
        json!({"status":"finished","matched_b_index":matched,"elapsed_s":start.elapsed().as_secs_f64(),"peak_kib":peak,"protocol_sha256":SHA})
    );
    Ok(())
}
