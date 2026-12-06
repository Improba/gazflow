//! Tables de cas : conditions aux limites, commandes de stations et de régulateurs, organes fermés.

use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::network::{
    Element, Network, RegulationControl, SimulationConditions, StationBypassDirection,
    StationControl, StationService, StationSetpoint, regulation::ServiceControl,
};
use gazflow_core::units::{NormalVolumeFlow, ReferenceConditions};

use super::csv::{Row, Table};
use super::network::{opt_mass_flow, opt_pressure, opt_temperature, unit_err};
use super::units::Quantity as Q;
use super::{Ctx, Kind, TableError};

const UNSET: &str = "non renseigné : absent du modèle";

#[derive(Default)]
pub(super) struct CaseTables {
    pub boundary: Option<Table>,
    pub station_commands: Option<Table>,
    pub station_fixed_speeds: Option<Table>,
    pub station_electric_efficiency: Option<Table>,
    pub regulator_commands: Option<Table>,
    pub closed_elements: Option<Table>,
}

impl CaseTables {
    pub fn any(&self) -> bool {
        self.boundary.is_some()
            || self.station_commands.is_some()
            || self.station_fixed_speeds.is_some()
            || self.station_electric_efficiency.is_some()
            || self.regulator_commands.is_some()
            || self.closed_elements.is_some()
    }
}

fn direction(word: Option<&str>) -> Option<StationBypassDirection> {
    word.map(|w| {
        if w == "forward" {
            StationBypassDirection::Forward
        } else {
            StationBypassDirection::Backward
        }
    })
}

/// Refuse les cellules renseignées qui ne s'appliquent pas à la commande de la ligne.
fn only(row: &Row, command: &str, filled: &[(&str, bool)], allowed: &[&str]) -> Result<(), TableError> {
    for (column, is_filled) in filled {
        if *is_filled && !allowed.contains(column) {
            return Err(row.err(
                column,
                format!("colonne sans objet pour la commande {command}"),
            ));
        }
    }
    Ok(())
}

pub(super) fn read_case(
    ctx: &mut Ctx,
    network: &Network,
    t: &CaseTables,
) -> Result<SimulationConditions, TableError> {
    let nodes: BTreeSet<&str> = network.nodes.iter().map(|n| n.id.as_str()).collect();
    let elements: BTreeMap<&str, &Element> = network
        .elements
        .iter()
        .map(|e| (e.link().id.as_str(), e))
        .collect();
    let mut c = SimulationConditions::default();

    if let Some(table) = &t.boundary {
        let mut seen = BTreeSet::new();
        for row in table.rows() {
            let node = row.text("node")?;
            if !nodes.contains(node.as_str()) {
                return Err(row.err("node", format!("nœud inconnu {node:?} (absent de nodes.csv)")));
            }
            if !seen.insert(node.clone()) {
                return Err(row.err("node", format!("conditions en double pour le nœud {node:?}")));
            }
            ctx.locate(Kind::Condition, &node, &row);
            let pressure = opt_pressure(&row, "pressure", UNSET)?;
            let mass = opt_mass_flow(&row, "mass_injection", UNSET)?;
            let volume = row.opt_num("normal_volume_injection", Q::NormalVolumeFlow, UNSET)?;
            if pressure.is_none() && mass.is_none() && volume.is_none() {
                return Err(row.err("node", "ligne sans aucune condition"));
            }
            if mass.is_some() && volume.is_some() {
                return Err(row.err(
                    "normal_volume_injection",
                    "débit massique et débit volumique normal ensemble pour un même nœud",
                ));
            }
            if let Some(p) = pressure {
                c.pressure_pa_abs.insert(node.clone(), p);
            }
            if let Some(m) = mass {
                c.mass_injection_kg_s.insert(node.clone(), m);
            }
            if let Some(v) = volume {
                ctx.report.notes.push(
                    "débits volumiques normaux : conditions de référence du noyau (0 °C, 101325 Pa)".into(),
                );
                let flow = unit_err(
                    &row,
                    "normal_volume_injection",
                    NormalVolumeFlow::from_cubic_metres_per_second(v, ReferenceConditions::default()),
                )?;
                c.normal_volume_flow.insert(node, flow);
            }
        }
    }

    let mut fixed_speeds: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    if let Some(table) = &t.station_fixed_speeds {
        for row in table.rows() {
            let station = station_id(&row, &elements, "station")?;
            let machine = row.text("machine")?;
            let speed = row.num("speed", Q::Speed)?;
            if fixed_speeds.entry(station).or_default().insert(machine.clone(), speed).is_some() {
                return Err(row.err("machine", format!("vitesse imposée en double pour {machine:?}")));
            }
        }
    }
    let mut efficiencies: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    if let Some(table) = &t.station_electric_efficiency {
        for row in table.rows() {
            let station = station_id(&row, &elements, "station")?;
            let drive = row.text("drive")?;
            let efficiency = row.num("efficiency", Q::Ratio)?;
            if efficiencies.entry(station).or_default().insert(drive.clone(), efficiency).is_some() {
                return Err(row.err("drive", format!("rendement en double pour {drive:?}")));
            }
        }
    }
    if let Some(table) = &t.station_commands {
        let mut seen = BTreeSet::new();
        for row in table.rows() {
            let station = station_id(&row, &elements, "station")?;
            if !seen.insert(station.clone()) {
                return Err(row.err("station", format!("commande en double pour la station {station:?}")));
            }
            ctx.locate(Kind::Condition, &station, &row);
            let bypass = row.opt_choice("bypass_direction", &["forward", "backward"], UNSET)?;
            if let Some(d) = direction(bypass) {
                c.bypass_directions.insert(station.clone(), d);
            }
            let command = row.opt_choice("command", &["stopped", "forced_bypass", "in_service"], UNSET)?;
            let configuration = row.opt_text("configuration", UNSET)?;
            let outlet = opt_pressure(&row, "setpoint_outlet_pressure", UNSET)?;
            let inlet = opt_pressure(&row, "setpoint_inlet_pressure", UNSET)?;
            let flow = opt_mass_flow(&row, "setpoint_inlet_mass_flow", UNSET)?;
            let ratio = row.opt_num("setpoint_pressure_ratio", Q::Ratio, UNSET)?;
            let speed = row.opt_num("setpoint_speed", Q::Speed, UNSET)?;
            let machine = row.opt_text("setpoint_machine", UNSET)?;
            let load_sharing = row.opt_num("load_sharing", Q::Ratio, "répartition de charge non fournie : champ absent")?;
            let ambient = opt_temperature(&row, "ambient_temperature", UNSET)?;
            let fuel = row.opt_num("fuel_lhv", Q::SpecificEnergy, UNSET)?;
            let cooler = opt_temperature(&row, "cooler_setpoint", UNSET)?;
            let ramp = row.opt_num(
                "ramp_fraction",
                Q::Ratio,
                "fraction de rampe non fournie : champ absent, équivalent à 1 (marche pleine)",
            )?;
            let Some(command) = command else {
                let others = [
                    configuration.is_some(), outlet.is_some(), inlet.is_some(), flow.is_some(),
                    ratio.is_some(), speed.is_some(), machine.is_some(), load_sharing.is_some(),
                    ambient.is_some(), fuel.is_some(), cooler.is_some(), ramp.is_some(),
                ];
                if bypass.is_none() {
                    return Err(row.err("command", "ligne sans commande ni sens de by-pass"));
                }
                if others.iter().any(|x| *x) {
                    return Err(row.err("command", "commande absente alors que des paramètres de service sont donnés"));
                }
                continue;
            };
            let control = match command {
                "stopped" | "forced_bypass" => {
                    let filled = [
                        ("configuration", configuration.is_some()),
                        ("setpoint_outlet_pressure", outlet.is_some()),
                        ("setpoint_inlet_pressure", inlet.is_some()),
                        ("setpoint_inlet_mass_flow", flow.is_some()),
                        ("setpoint_pressure_ratio", ratio.is_some()),
                        ("setpoint_speed", speed.is_some()),
                        ("setpoint_machine", machine.is_some()),
                        ("load_sharing", load_sharing.is_some()),
                        ("ambient_temperature", ambient.is_some()),
                        ("fuel_lhv", fuel.is_some()),
                        ("cooler_setpoint", cooler.is_some()),
                        ("ramp_fraction", ramp.is_some()),
                    ];
                    only(&row, command, &filled, &[])?;
                    if command == "stopped" {
                        StationControl::Stopped
                    } else {
                        StationControl::ForcedBypass
                    }
                }
                _ => {
                    let configuration_id = configuration
                        .ok_or_else(|| row.err("configuration", "in_service : configuration obligatoire"))?;
                    let given = [
                        outlet.is_some(), inlet.is_some(), flow.is_some(), ratio.is_some(), speed.is_some(),
                    ];
                    if given.iter().filter(|x| **x).count() != 1 {
                        return Err(row.err(
                            "setpoint_outlet_pressure",
                            "in_service : exactement une consigne parmi setpoint_outlet_pressure, setpoint_inlet_pressure, setpoint_inlet_mass_flow, setpoint_pressure_ratio, setpoint_speed",
                        ));
                    }
                    if machine.is_some() != speed.is_some() {
                        return Err(row.err("setpoint_machine", "setpoint_machine et setpoint_speed vont ensemble"));
                    }
                    let setpoint = if let Some(value) = outlet {
                        StationSetpoint::OutletPressurePaAbs { value }
                    } else if let Some(value) = inlet {
                        StationSetpoint::InletPressurePaAbs { value }
                    } else if let Some(value) = flow {
                        StationSetpoint::InletMassFlowKgS { value }
                    } else if let Some(value) = ratio {
                        StationSetpoint::PressureRatio { value }
                    } else {
                        StationSetpoint::SpeedPerS {
                            machine_id: machine.unwrap_or_default(),
                            value: speed.unwrap_or_default(),
                        }
                    };
                    StationControl::InService(StationService {
                        configuration_id,
                        setpoint,
                        load_sharing,
                        ambient_temperature_k: ambient,
                        fuel_lhv_j_kg: fuel,
                        electric_efficiency: efficiencies.remove(&station).unwrap_or_default(),
                        fixed_machine_speed_per_s: fixed_speeds.remove(&station).unwrap_or_default(),
                        cooler_setpoint_k: cooler,
                        ramp_fraction: ramp,
                    })
                }
            };
            c.stations.insert(station, control);
        }
    }
    for (kind, leftover) in [("vitesses imposées", &fixed_speeds), ("rendements électriques", &efficiencies)] {
        if let Some(station) = leftover.keys().next() {
            return Err(TableError::new(
                "station_commands.csv",
                1,
                "station",
                format!("{kind} donnés pour {station:?}, qui n'a pas de commande in_service"),
            ));
        }
    }

    if let Some(table) = &t.regulator_commands {
        let mut seen = BTreeSet::new();
        for row in table.rows() {
            let id = row.text("regulator")?;
            match elements.get(id.as_str()) {
                Some(Element::Regulator { .. } | Element::CvValve { .. }) => {}
                Some(_) => {
                    return Err(row.err("regulator", format!("{id:?} n'est ni un régulateur ni une vanne Cv")));
                }
                None => return Err(row.err("regulator", format!("organe inconnu {id:?}"))),
            }
            if !seen.insert(id.clone()) {
                return Err(row.err("regulator", format!("commande en double pour {id:?}")));
            }
            ctx.locate(Kind::Condition, &id, &row);
            let command = row.choice(
                "command",
                &["in_service", "forced_bypass", "directed_bypass", "forced_closed", "effective_cv"],
            )?;
            let dir = row.opt_choice("direction", &["forward", "backward"], UNSET)?;
            let pressure_setpoint = opt_pressure(&row, "pressure_setpoint", UNSET)?;
            let flow_setpoint = opt_mass_flow(&row, "flow_setpoint", UNSET)?;
            let max_flow = opt_mass_flow(&row, "max_flow", UNSET)?;
            let droop = row.opt_num(
                "droop",
                Q::Droop,
                "statisme non fourni : 0 Pa/(kg/s) (consigne sans statisme)",
            )?;
            let inlet_setpoint = opt_pressure(&row, "inlet_pressure_setpoint", UNSET)?;
            let min_inlet = opt_pressure(&row, "min_inlet_pressure", UNSET)?;
            let max_outlet = opt_pressure(&row, "max_outlet_pressure", UNSET)?;
            let cv = row.opt_num("cv", Q::Cv, UNSET)?;
            let filled = [
                ("direction", dir.is_some()),
                ("pressure_setpoint", pressure_setpoint.is_some()),
                ("flow_setpoint", flow_setpoint.is_some()),
                ("max_flow", max_flow.is_some()),
                ("droop", droop.is_some()),
                ("inlet_pressure_setpoint", inlet_setpoint.is_some()),
                ("min_inlet_pressure", min_inlet.is_some()),
                ("max_outlet_pressure", max_outlet.is_some()),
                ("cv", cv.is_some()),
            ];
            let control = match command {
                "forced_bypass" | "forced_closed" => {
                    only(&row, command, &filled, &[])?;
                    if command == "forced_bypass" {
                        RegulationControl::ForcedBypass
                    } else {
                        RegulationControl::ForcedClosed
                    }
                }
                "directed_bypass" => {
                    only(&row, command, &filled, &["direction"])?;
                    let direction = direction(dir)
                        .ok_or_else(|| row.err("direction", "directed_bypass : direction obligatoire"))?;
                    RegulationControl::DirectedBypass { direction }
                }
                "effective_cv" => {
                    only(&row, command, &filled, &["cv"])?;
                    RegulationControl::EffectiveCv {
                        cv: cv.ok_or_else(|| row.err("cv", "effective_cv : cv obligatoire"))?,
                    }
                }
                _ => {
                    only(
                        &row,
                        command,
                        &filled,
                        &[
                            "pressure_setpoint", "flow_setpoint", "max_flow", "droop",
                            "inlet_pressure_setpoint", "min_inlet_pressure", "max_outlet_pressure",
                        ],
                    )?;
                    RegulationControl::InService(ServiceControl {
                        pressure_setpoint_pa_abs: pressure_setpoint,
                        flow_setpoint_kg_s: flow_setpoint,
                        max_flow_kg_s: max_flow,
                        droop_pa_per_kg_s: droop.unwrap_or(0.0),
                        inlet_pressure_setpoint_pa_abs: inlet_setpoint,
                        min_inlet_pressure_pa_abs: min_inlet,
                        max_outlet_pressure_pa_abs: max_outlet,
                    })
                }
            };
            c.regulation.insert(id, control);
        }
    }

    if let Some(table) = &t.closed_elements {
        for row in table.rows() {
            let id = row.text("element")?;
            if !elements.contains_key(id.as_str()) {
                return Err(row.err("element", format!("élément inconnu {id:?}")));
            }
            ctx.locate(Kind::Condition, &id, &row);
            if !c.closed_elements.insert(id.clone()) {
                return Err(row.err("element", format!("élément fermé en double {id:?}")));
            }
        }
    }
    Ok(c)
}

fn station_id(row: &Row, elements: &BTreeMap<&str, &Element>, column: &str) -> Result<String, TableError> {
    let id = row.text(column)?;
    match elements.get(id.as_str()) {
        Some(Element::CompressorStation { .. }) => Ok(id),
        Some(_) => Err(row.err(column, format!("{id:?} n'est pas une station de compression"))),
        None => Err(row.err(column, format!("station inconnue {id:?}"))),
    }
}
