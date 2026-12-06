//! Reproducible, fixed-command studies of the unscaled GasLib-582 mild_618 nomination.
use anyhow::{Context, Result, ensure};
use gazflow_core::{
    gas::{composition::Preset, eos::Gerg2008},
    network::{
        regulation::ServiceControl, Element, RegulationControl, StationControl, StationService, StationSetpoint,
    },
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    units::{Pressure, Temperature},
};
use gazflow_io::{v2::gaslib, workspace};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn main() -> Result<()> {
    let dir = workspace::data_dir();
    let (source, nomination) = gaslib::load_case(
        &dir.join("GasLib-582.net"),
        Some(&dir.join("GasLib-582.cs")),
        &dir.join("Nominations-582-v2-20211129/nomination_mild_618.scn"),
    )?;
    let reference = &source.network.gas_sources["source_14"];
    let normal_density = reference
        .normal_density_kg_m3
        .context("density at source_14")?;
    let densities = gaslib::FlowDensities {
        common_kg_m3: Some(normal_density),
        ..Default::default()
    };
    let network = source.to_mass_flow_network(&densities)?;
    let pressure = network
        .nodes
        .iter()
        .find(|n| n.id == "source_14")
        .and_then(|n| n.pressure_bounds_pa_abs.max)
        .context("anchor source_14")?;
    let boundary_pressure = BTreeMap::from([("source_14".to_owned(), pressure)]);
    let mut conditions =
        nomination.to_simulation_conditions(&network, &densities, boundary_pressure)?;
    let anchor_nomination = conditions
        .mass_injection_kg_s
        .remove("source_14")
        .context("source_14 nomination")?;
    let temp = reference
        .temperature_k
        .context("source_14 gas temperature")?;
    let target = Pressure::from_bar_abs(55.)?;
    let regulator_target = Pressure::from_bar_abs(35.)?;
    let ambient = Temperature::from_celsius(15.)?;
    for element in &network.elements {
        match element {
            Element::CompressorStation {
                link,
                equipment: Some(equipment),
                ..
            } => {
                let configuration = if link.id == "compressorStation_5" {
                    "config_2"
                } else {
                    "config_1"
                };
                ensure!(
                    equipment
                        .configurations
                        .iter()
                        .any(|c| c.id == configuration),
                    "absent {configuration} on {}",
                    link.id
                );
                conditions.stations.insert(
                    link.id.clone(),
                    StationControl::InService(StationService {
                        configuration_id: configuration.to_owned(),
                        load_sharing: None,
                        setpoint: StationSetpoint::OutletPressurePaAbs { value: target },
                        ambient_temperature_k: Some(ambient),
                        fuel_lhv_j_kg: None,
                        electric_efficiency: Default::default(),
                        fixed_machine_speed_per_s: Default::default(),
                        cooler_setpoint_k: None,
                        ramp_fraction: None,
                    }),
                );
            }
            Element::Regulator { link, limits, .. } => {
                let command = if limits.internal_bypass_required == Some(true) {
                    RegulationControl::ForcedBypass
                } else {
                    RegulationControl::InService(ServiceControl {
                        pressure_setpoint_pa_abs: Some(regulator_target),
                        ..Default::default()
                    })
                };
                conditions.regulation.insert(link.id.clone(), command);
            }
            _ => {}
        }
    }
    let mixture = Preset::GazH.composition();
    let config = SteadyConfig::new(&Gerg2008, &mixture, temp);
    let mut trials = BTreeMap::new();
    for (name, stop_uncharacterized, cut_external) in [
        ("open_external_paths", false, false),
        ("regulator_1_closed", true, false),
        ("regulator_1_closed_external_paths_cut", true, true),
    ] {
        let mut selected = conditions.clone();
        if stop_uncharacterized {
            selected
                .regulation
                .insert("controlValve_1".into(), RegulationControl::ForcedClosed);
        }
        if cut_external {
            selected.closed_elements.extend(
                ["valve_1", "valve_9", "valve_10", "valve_20", "valve_25"].map(str::to_owned),
            );
        }
        let stamp = ModelStamp::new(
            ModelOptions::default(),
            SolverOptions::default(),
            Fingerprint::from_bytes(&serde_json::to_vec(&network)?),
            Fingerprint::from_bytes(&serde_json::to_vec(&selected)?),
            EosEvaluation::Direct,
        )?;
        let outcome = match solve(&network, &selected, &config, None, stamp) {
            Ok(solution) => json!({"status":"converged","report":solution.report(),
                "stations":solution.values().compressor_stations,"warnings":solution.values().warnings,
                "anchor_injection_kg_s":solution.values().net_injection_kg_s["source_14"]}),
            Err(reason) => serde_json::to_value(reason)?,
        };
        trials.insert(name, outcome);
    }
    let report: Value = json!({"network_nodes":network.nodes.len(),"network_edges":network.elements.len(),
        "nomination":nomination.id,"density_for_unassigned_terminals_kg_m3":normal_density,
        "anchor":"source_14","anchor_pressure_pa_abs":pressure,"anchor_nomination_kg_s":anchor_nomination,
        "temperature_k":temp,"eos":"GERG-2008","composition":"gaz_h","trials":trials});
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
