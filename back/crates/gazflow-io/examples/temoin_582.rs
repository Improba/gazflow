//! Témoin synthétique de 12 h. Voir docs/science/validation/benchmarks/temoin-582.
#[allow(dead_code)]
#[path = "../benches/support/full_network.rs"]
mod full_network;

use std::{io::BufWriter, time::Instant};

use anyhow::{Context, Result, ensure};
use full_network::{DATASETS, FullNetwork, Scenario};
use gazflow_core::{
    elements::station::law::StationMode,
    gas::{
        composition::{Component, Composition},
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{
        EnvelopePoint, Network, RegulationControl, SimplifiedModel, SimplifiedStation,
        SimulationConditions, StationControl, StationSetpoint, regulation::ServiceControl,
    },
    options::{Integrator, ModelOptions, SolverOptions, StepControl},
    result::{Fingerprint, ModelStamp},
    steady::{self, AssemblyMode, SteadyConfig, SteadyResult, WarmStart},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state, simulate,
    },
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::workspace;
use serde::Serialize;
use serde_json::{Value, json};

const SINKS: [&str; 6] = [
    "sink_5", "sink_9", "sink_21", "sink_113", "sink_116", "sink_122",
];
const HORIZON: f64 = 43_200.;
const LEVELS: [f64; 7] = [0., 1., -0.5, 0.75, -1., 0.5, 0.];

fn digest(value: &impl Serialize) -> Result<Fingerprint> {
    Ok(Fingerprint::from_bytes(&serde_json::to_vec(value)?))
}

fn command(i: usize, level: f64) -> StationControl {
    let ratio = match i {
        1..=3 => 1.05 + 0.004 * level,
        4 => 1.04 - 0.002 * level,
        5 => 1.01 + 0.001 * level,
        _ => unreachable!(),
    };
    StationControl::Simplified(SimplifiedStation {
        configuration_id: "temoin-582".into(),
        setpoint: StationSetpoint::PressureRatio { value: ratio },
        model: SimplifiedModel::Generic {
            adiabatic_efficiency: 0.8,
            envelope: [1., 1.5]
                .map(|ratio| EnvelopePoint {
                    ratio,
                    min_kg_s: 0.,
                    max_kg_s: 500.,
                    max_power_w: 30e6,
                })
                .to_vec(),
        },
        load_sharing: (i <= 3).then_some(1.0),
    })
}

// Sous-ensemble des consignes C07. Le reste des détentes suit D14.
const REGULATORS: [(usize, f64); 5] = [(7, 38.), (9, 13.), (10, 3.6), (13, 7.), (15, 7.6)];

fn regulate(c: &mut SimulationConditions) -> Result<()> {
    for k in [8, 11] {
        let id = format!("controlValve_{k}");
        c.closed_elements.insert(id.clone());
        c.regulation.insert(id, RegulationControl::ForcedClosed);
    }
    for (k, bar) in REGULATORS {
        c.regulation.insert(
            format!("controlValve_{k}"),
            RegulationControl::InService(ServiceControl {
                pressure_setpoint_pa_abs: Some(Pressure::from_bar_abs(bar)?),
                ..Default::default()
            }),
        );
    }
    Ok(())
}

// Propage les consignes dans les antennes détendues uniquement pour amorcer Newton.
fn seed(n: &Network, c: &SimulationConditions) -> WarmStart {
    use std::collections::BTreeMap;
    let mut warm = WarmStart::default();
    let mut adjacent = BTreeMap::<&str, Vec<&str>>::new();
    for e in &n.elements {
        let link = e.link();
        if c.closed_elements.contains(&link.id) || c.stations.contains_key(&link.id) {
            continue;
        }
        if let Some(RegulationControl::InService(s)) = c.regulation.get(&link.id) {
            if let Some(p) = s.pressure_setpoint_pa_abs {
                warm.pressure_pa_abs.insert(link.to.clone(), p.pascals());
            }
            continue;
        }
        adjacent.entry(&link.from).or_default().push(&link.to);
        adjacent.entry(&link.to).or_default().push(&link.from);
    }
    let mut pending = warm.pressure_pa_abs.keys().cloned().collect::<Vec<_>>();
    while let Some(node) = pending.pop() {
        let p = warm.pressure_pa_abs[&node];
        if let Some(next) = adjacent.get(node.as_str()) {
            for &id in next {
                if !warm.pressure_pa_abs.contains_key(id) {
                    warm.pressure_pa_abs.insert(id.into(), p);
                    pending.push(id.into());
                }
            }
        }
    }
    warm
}

// Chaque réducteur desservant une antenne sans autre alimentation, le débit
// stationnaire requis est la somme algébrique des soutirages en aval.
// Les coupures et les pressions supplémentaires sont limitées à l'amorce.
fn separated_seed(
    n: &Network,
    c: &SimulationConditions,
    hydraulic: &SteadyConfig<'_>,
    stamp: &ModelStamp,
) -> Result<WarmStart> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut cut = c.clone();
    let mut flows = BTreeMap::new();
    for (i, bar) in REGULATORS {
        let id = format!("controlValve_{i}");
        let edge = n
            .elements
            .iter()
            .find(|e| e.link().id == id)
            .context("réducteur absent")?
            .link();
        let mut downstream = BTreeSet::from([edge.to.as_str()]);
        let mut next = vec![edge.to.as_str()];
        while let Some(node) = next.pop() {
            for e in &n.elements {
                let l = e.link();
                if l.id == id || c.closed_elements.contains(&l.id) {
                    continue;
                }
                let other = if l.from == node {
                    l.to.as_str()
                } else if l.to == node {
                    l.from.as_str()
                } else {
                    continue;
                };
                if downstream.insert(other) {
                    next.push(other);
                }
            }
        }
        ensure!(
            !downstream.contains(edge.from.as_str())
                && c.pressure_pa_abs
                    .keys()
                    .all(|n| !downstream.contains(n.as_str())),
            "antenne non isolée {id}"
        );
        let demand = -downstream
            .iter()
            .filter_map(|&node| c.mass_injection_kg_s.get(node))
            .map(|q| q.kg_per_second())
            .sum::<f64>();
        ensure!(
            demand > 0. && !cut.mass_injection_kg_s.contains_key(&edge.from),
            "débit d'antenne invalide"
        );
        cut.closed_elements.insert(id.clone());
        cut.regulation
            .insert(id.clone(), RegulationControl::ForcedClosed);
        cut.pressure_pa_abs
            .insert(edge.to.clone(), Pressure::from_bar_abs(bar)?);
        cut.mass_injection_kg_s
            .insert(edge.from.clone(), MassFlow::from_kg_per_second(-demand)?);
        flows.insert(id, demand);
    }
    let cut_stamp = ModelStamp::new(
        *stamp.model_options(),
        *stamp.solver_options(),
        digest(n)?,
        digest(&cut)?,
        stamp.eos_evaluation(),
    )?;
    let init = steady::solve(n, &cut, hydraulic, None, cut_stamp)
        .inspect_err(|err| eprintln!("Amorce séparée {err:?}"))
        .context("amorçage avec cinq soutirages de tête")?;
    let mut warm = WarmStart::from(init.values());
    warm.mass_flow_kg_s.extend(flows);
    Ok(warm)
}

fn schedule(base: &SimulationConditions, mode: &str) -> Result<BoundarySchedule> {
    let mut knots = Vec::new();
    let smooth = matches!(mode, "smooth" | "balanced" | "directed");
    let regulated = !matches!(mode, "active" | "passive");
    let intervals = if smooth { 144 } else { 6 };
    for index in 0..=intervals {
        let time_s = HORIZON * index as f64 / intervals as f64;
        let segment = ((time_s / 7200.) as usize).min(5);
        let x = time_s / 7200. - segment as f64;
        let level = (1. - x) * LEVELS[segment] + x * LEVELS[segment + 1];
        let station_level = if smooth {
            (1. - (std::f64::consts::TAU * time_s / HORIZON).cos()) / 2.
        } else {
            level
        };
        let mut c = base.clone();
        c.pressure_pa_abs.insert(
            "source_14".into(),
            Pressure::from_bar_abs(if regulated { 63. } else { 55. })?,
        );
        for flow in c.mass_injection_kg_s.values_mut() {
            *flow = MassFlow::from_kg_per_second(20. * flow.kg_per_second())?;
        }
        for (id, delta) in SINKS.into_iter().zip([0.6, 0.5, -0.3, 0.4, 0.35, 0.25]) {
            *c.mass_injection_kg_s
                .get_mut(id)
                .context("sortie absente")? = MassFlow::from_kg_per_second(-(2. + delta * level))?;
        }
        if regulated {
            regulate(&mut c)?;
        }
        if mode != "passive" {
            // Les trois premières stations relient les mêmes groupes de pression.
            for i in 1..=5 {
                let id = format!("compressorStation_{i}");
                c.closed_elements.remove(&id);
                c.stations.insert(id, command(i, station_level));
            }
            c.closed_elements
                .extend([1, 7, 10, 11, 20, 25].map(|n| format!("valve_{n}")));
        }
        if mode == "directed" {
            // Le collecteur de la station 4 est alimenté depuis la source 10.
            for k in [10, 11] {
                c.closed_elements.remove(&format!("valve_{k}"));
            }
            c.closed_elements
                .extend([2, 9, 26].map(|k| format!("valve_{k}")));
            for (id, q) in [("source_10", 12.), ("source_18", 5.)] {
                c.mass_injection_kg_s
                    .insert(id.into(), MassFlow::from_kg_per_second(q)?);
            }
            // Le régulateur 3 dessert une seule conduite en impasse sans soutirage.
            // Le 6 possède un retour externe par le 23.
            for k in [3, 6] {
                let id = format!("controlValve_{k}");
                c.closed_elements.insert(id.clone());
                c.regulation.insert(id, RegulationControl::ForcedClosed);
            }
            c.pressure_pa_abs
                .insert("innode_26".into(), Pressure::from_bar_abs(10.)?);
        }
        knots.push(BoundaryKnot {
            time_s,
            conditions: c,
            transition: if index == 0 {
                Transition::Hold
            } else {
                Transition::Linear
            },
        });
    }
    Ok(BoundarySchedule::new(knots)?)
}

fn observe(
    n: &Network,
    h: &SteadyResult,
    time: f64,
    linepack: f64,
    boundary: f64,
    balance: f64,
    cell: f64,
) -> Result<Value> {
    ensure!(
        h.pressure_pa_abs.len() == n.nodes.len()
            && h.mass_flow_kg_s.len() == n.elements.len()
            && h.compressor_stations.len() == 5,
        "résultats incomplets à {time} s"
    );
    let mut pressure = Vec::with_capacity(n.nodes.len());
    for node in &n.nodes {
        pressure.push(h.pressure_pa_abs[&node.id]);
    }
    let flow: Vec<_> = n
        .elements
        .iter()
        .map(|e| h.mass_flow_kg_s[&e.link().id])
        .collect();
    let injections: Vec<_> = n
        .nodes
        .iter()
        .map(|node| h.net_injection_kg_s[&node.id])
        .collect();
    let stations: Vec<_> = h
        .compressor_stations
        .iter()
        .map(|(id, s)| {
            json!({"id": id, "compression": s.mode==StationMode::Compression,
               "inlet_kg_s":s.m_in_kg_s, "violations":s.violated_limits.len(),
               "shaft_power_w":s.simplified_point.map(|p|p.shaft_power_w).unwrap_or(0.)})
        })
        .collect();
    Ok(
        json!({"time_s":time, "pressure_pa":pressure,"flow_kg_s":flow,"injections_kg_s":injections,
          "linepack_kg":linepack, "boundary_kg":boundary, "balance_kg":balance, "cell_kg_s":cell,
          "stations":stations,"sinks_kg_s":SINKS.map(|id|-h.net_injection_kg_s[id])}),
    )
}

fn run() -> Result<Value> {
    ensure!(!cfg!(debug_assertions), "utiliser le profil release");
    let mut args = std::env::args().skip(1);
    let dt: u32 = args.next().context("pas en secondes")?.parse()?;
    let mode = args.next().unwrap_or_else(|| "active".into());
    let dx: u32 = args.next().unwrap_or_else(|| "2000".into()).parse()?;
    ensure!(
        matches!(dt, 300 | 150 | 75)
            && matches!(
                mode.as_str(),
                "active" | "passive" | "regulated" | "split" | "smooth" | "balanced" | "directed"
            )
            && matches!(dx, 2000 | 1000)
            && args.next().is_none(),
        "temoin_582 300|150|75 [active|passive|regulated|split|smooth|balanced|directed [2000|1000]]"
    );
    let threads = rayon::current_num_threads();
    ensure!(
        matches!(threads, 1 | 2 | 4) && std::env::var("OMP_NUM_THREADS").as_deref() == Ok("1"),
        "budget de fils"
    );
    let temperature = Temperature::from_kelvin(288.15)?;
    let composition = Composition::pure(Component::Methane);
    let mut case = FullNetwork::load(
        &workspace::data_dir(),
        DATASETS[1],
        Scenario::SyntheticLightFlow,
        &composition,
        temperature,
    )?;
    let n = &case.network;
    if matches!(mode.as_str(), "balanced" | "directed") {
        for node in &n.nodes {
            if node
                .pressure_bounds_pa_abs
                .max
                .is_some_and(|p| p.pascals() < 420_000.)
                && let Some(q) = case.conditions.mass_injection_kg_s.get_mut(&node.id)
            {
                *q = MassFlow::from_kg_per_second(q.kg_per_second() * 0.25)?;
            }
        }
    }
    let schedule = schedule(&case.conditions, &mode)?;
    let base = schedule.sample(0.)?;
    n.validate_simulation(&base)?;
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
    hydraulic.table = Some((&table, &[1.]));
    hydraulic.max_cell_length_m = Some(f64::from(dx));
    let config = TransientConfig::new(hydraulic);
    let digest_network = digest(n)?;
    let stamp = |hash, solver| {
        ModelStamp::new(
            ModelOptions::default(),
            solver,
            digest_network.clone(),
            hash,
            table.evaluation(),
        )
    };
    let init_stamp = stamp(digest(&base)?, SolverOptions::default())?;
    let stamp = stamp(
        digest(&schedule)?,
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                min_seconds: f64::from(dt),
                max_seconds: f64::from(dt),
                ..Default::default()
            },
            ..Default::default()
        },
    )?;
    let start = Instant::now();
    let warm = match mode.as_str() {
        "regulated" => Some(seed(n, &base)),
        "split" | "smooth" | "balanced" | "directed" => {
            Some(separated_seed(n, &base, &config.hydraulic, &init_stamp)?)
        }
        _ => None,
    };
    let steady = steady::solve(n, &base, &config.hydraulic, warm.as_ref(), init_stamp)
        .inspect_err(|err| eprintln!("Stationnaire {err:?}"))
        .context("initialisation stationnaire")?;
    let initial = initial_state(n, &config, &steady)?;
    let init_ms = start.elapsed().as_secs_f64() * 1000.;
    let cells: usize = initial.pipes.values().map(|p| p.len() - 1).sum();
    ensure!(initial.pipes.len() == 278, "conduites absentes");
    let mut samples = vec![observe(
        n,
        steady.values(),
        0.,
        initial.linepack_kg(n).context("stock initial")?,
        0.,
        0.,
        0.,
    )?];
    eprintln!(
        "Initialisation en {init_ms:.2} ms, {cells} cellules, stations {}",
        samples[0]["stations"]
    );
    let start = Instant::now();
    let series = simulate(n, &schedule, &config, &initial, HORIZON, stamp);
    let simulate_ms = start.elapsed().as_secs_f64() * 1000.;
    let series =
        series.with_context(|| format!("transitoire interrompu après {simulate_ms:.2} ms"))?;
    for s in &series.samples {
        let v = &s.values;
        ensure!(v.state.pipes.len() == 278, "conduites absentes");
        samples.push(observe(
            n,
            &v.hydraulics,
            s.time_s,
            v.linepack_kg,
            v.state.cumulative_boundary_mass_kg,
            v.state.cumulative_balance_error_kg,
            v.cell_balance.max_error_kg_s,
        )?);
    }
    let nodes: Vec<_> = n
        .nodes
        .iter()
        .map(|e| {
            json!([
                e.id,
                e.pressure_bounds_pa_abs.min.map(Pressure::pascals),
                e.pressure_bounds_pa_abs.max.map(Pressure::pascals)
            ])
        })
        .collect();
    let links: Vec<_> = n
        .elements
        .iter()
        .map(|e| json!([e.link().id, e.link().from, e.link().to]))
        .collect();
    Ok(
        json!({"protocol":"temoin-582-v1","mode":mode,"dt_s":dt,"dx_m":dx,"threads":threads,
        "inputs":case.inputs,"density_kg_m3":case.density.common_kg_m3,"schedule":digest(&schedule)?,"network":digest_network,
        "cells":cells,"init_ms":init_ms,"simulate_ms":simulate_ms,
        "accepted":series.accepted_steps,"rejected":series.rejected_steps,"stages":series.implicit_stages,
        "restarts":series.restart_euler_steps,"nodes":nodes,"links":links,"samples":samples}),
    )
}

fn main() -> Result<()> {
    serde_json::to_writer(BufWriter::new(std::io::stdout().lock()), &run()?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> SimulationConditions {
        let mut c = SimulationConditions::default();
        for id in SINKS {
            c.mass_injection_kg_s
                .insert(id.into(), MassFlow::from_kg_per_second(-0.02).unwrap());
        }
        c.mass_injection_kg_s.insert(
            "source_1".into(),
            MassFlow::from_kg_per_second(0.02).unwrap(),
        );
        c.closed_elements
            .extend((1..=4).map(|i| format!("compressorStation_{i}")));
        c
    }

    #[test]
    fn six_withdrawals_and_five_commands_are_interpolated() {
        let profile = schedule(&base(), "active").unwrap();
        let mid = profile.sample(3600.).unwrap();
        let end = profile.sample(HORIZON).unwrap();
        for id in SINKS {
            let at_mid = mid.mass_injection_kg_s[id].kg_per_second();
            assert!(at_mid < 0. && at_mid != -2.);
            assert_eq!(end.mass_injection_kg_s[id].kg_per_second(), -2.);
        }
        assert_eq!(mid.mass_injection_kg_s["source_1"].kg_per_second(), 0.4);
        for i in 1..=5 {
            let id = format!("compressorStation_{i}");
            assert!(!mid.closed_elements.contains(&id));
            assert_ne!(mid.stations[&id], end.stations[&id]);
            assert_eq!(end.stations[&id], command(i, 0.));
        }
        assert_eq!(
            mid.stations["compressorStation_1"],
            mid.stations["compressorStation_3"]
        );
        assert!(!mid.closed_elements.contains("valve_9"));
        assert!(mid.closed_elements.contains("valve_11"));
    }

    #[test]
    fn regulated_case_serves_the_same_flows() {
        let c = base();
        let regulated = schedule(&c, "regulated").unwrap().sample(7200.).unwrap();
        let active = schedule(&c, "active").unwrap().sample(7200.).unwrap();
        assert_eq!(regulated.mass_injection_kg_s, active.mass_injection_kg_s);
        assert_eq!(regulated.stations, active.stations);
        assert_eq!(regulated.regulation.len(), 7);
        assert_eq!(regulated.pressure_pa_abs["source_14"].pascals(), 6_300_000.);
    }

    #[test]
    fn directed_opens_the_negative_side_of_valve_10() {
        let c = schedule(&base(), "directed").unwrap().sample(0.).unwrap();
        assert!(c.closed_elements.contains("valve_9"));
        assert!(!c.closed_elements.contains("valve_10"));
        assert!(c.closed_elements.contains("valve_26"));
        assert!(c.closed_elements.contains("controlValve_6"));
        assert_eq!(c.mass_injection_kg_s["source_10"].kg_per_second(), 12.);
    }

    #[test]
    fn passive_case_changes_only_the_operating_commands() {
        let c = base();
        let passive = schedule(&c, "passive").unwrap().sample(7200.).unwrap();
        let active = schedule(&c, "active").unwrap().sample(7200.).unwrap();
        assert_eq!(passive.mass_injection_kg_s, active.mass_injection_kg_s);
        assert_eq!(passive.pressure_pa_abs, active.pressure_pa_abs);
        assert_eq!(passive.closed_elements, c.closed_elements);
        assert_eq!(passive.stations, c.stations);
    }
}
