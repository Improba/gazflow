//! Écriture d'un `Network` et de ses conditions au format de tables, en unités SI déclarées.
//!
//! Les nombres sont écrits avec la représentation la plus courte qui se relit à l'identique :
//! `import_dir(export_dir(x))` redonne `x` bit à bit, à l'ordre des éléments près (voir la
//! fiche du format). Ce que le format ne porte pas est refusé, jamais abandonné en silence.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::Path;

use gazflow_core::network::{
    ActiveLimits, CompressorKind, Element, GasSource, Network, NodeKind, RegulationControl,
    Resistance, SimulationConditions, StationBypassCharacteristic, StationControl, StationSetpoint,
    TerminalLoss, DriveKind, StationBypassDirection,
};
use gazflow_core::network::regulation::{CvFactors, LossReference};
use gazflow_core::units::ReferenceConditions;

use super::FORMAT;

#[derive(Debug)]
pub enum ExportError {
    /// Donnée que le format ne porte pas.
    NotCarried { object: String, what: String },
    Io(String),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotCarried { object, what } => {
                write!(f, "{object} : {what} n'est pas porté par le format de tables")
            }
            Self::Io(message) => write!(f, "écriture impossible : {message}"),
        }
    }
}

impl std::error::Error for ExportError {}

fn not_carried<T>(object: &str, what: &str) -> Result<T, ExportError> {
    Err(ExportError::NotCarried { object: object.into(), what: what.into() })
}

struct Writer {
    headers: Vec<&'static str>,
    rows: Vec<Vec<String>>,
}

impl Writer {
    fn new(headers: &[&'static str]) -> Self {
        Self { headers: headers.to_vec(), rows: Vec::new() }
    }

    fn push(&mut self, cells: Vec<String>) {
        debug_assert_eq!(cells.len(), self.headers.len());
        self.rows.push(cells);
    }

    fn save(&self, dir: &Path, name: &str) -> Result<(), ExportError> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let mut text = self.headers.join(",");
        text.push('\n');
        for row in &self.rows {
            let cells: Vec<String> = row.iter().map(|c| quote(c)).collect();
            text.push_str(&cells.join(","));
            text.push('\n');
        }
        fs::write(dir.join(name), text).map_err(|e| ExportError::Io(format!("{name} : {e}")))
    }
}

fn quote(cell: &str) -> String {
    if cell.contains([',', '"']) || cell != cell.trim() {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

fn n(v: f64) -> String {
    format!("{v}")
}

fn measurement_power(drive: &str, column: &str, value: f64) -> Result<String, ExportError> {
    if value.is_finite() && value >= 0.0 {
        Ok(n(value))
    } else {
        not_carried(drive, &format!("{column} hors du domaine des puissances positives ou nulles"))
    }
}

fn on(v: Option<f64>) -> String {
    v.map(n).unwrap_or_default()
}

fn ob(v: Option<bool>) -> String {
    v.map(|b| b.to_string()).unwrap_or_default()
}

fn os(v: &Option<String>) -> String {
    v.clone().unwrap_or_default()
}

fn list(v: &[f64]) -> String {
    v.iter().map(|x| n(*x)).collect::<Vec<_>>().join(" ")
}

fn olist(v: Option<&[f64]>) -> String {
    v.map(list).unwrap_or_default()
}

fn dir_word(d: StationBypassDirection) -> &'static str {
    match d {
        StationBypassDirection::Forward => "forward",
        StationBypassDirection::Backward => "backward",
    }
}

const LINK: [&str; 5] = ["id", "from", "to", "flow_min[kg/s]", "flow_max[kg/s]"];
const LIMITS: [&str; 9] = [
    "inlet_loss_diameter[m]",
    "inlet_loss_drag_factor[1]",
    "inlet_loss_pressure[Pa]",
    "outlet_loss_diameter[m]",
    "outlet_loss_drag_factor[1]",
    "outlet_loss_pressure[Pa]",
    "inlet_min_pressure[Pa]",
    "outlet_max_pressure[Pa]",
    "internal_bypass_required",
];

fn headers(parts: &[&[&'static str]]) -> Writer {
    Writer::new(&parts.concat())
}

fn link_cells(e: &Element) -> Vec<String> {
    let l = e.link();
    vec![
        l.id.clone(),
        l.from.clone(),
        l.to.clone(),
        on(l.mass_flow_bounds_kg_s.min.map(|v| v.kg_per_second())),
        on(l.mass_flow_bounds_kg_s.max.map(|v| v.kg_per_second())),
    ]
}

fn terminal_cells(t: &TerminalLoss) -> Vec<String> {
    vec![on(t.diameter_m.map(|v| v.metres())), on(t.drag_factor), on(t.pressure_loss_pa)]
}

fn limit_cells(l: &ActiveLimits) -> Vec<String> {
    let mut cells = terminal_cells(&l.inlet_loss);
    cells.extend(terminal_cells(&l.outlet_loss));
    cells.push(on(l.inlet_min_pressure_pa_abs.map(|v| v.pascals())));
    cells.push(on(l.outlet_max_pressure_pa_abs.map(|v| v.pascals())));
    cells.push(ob(l.internal_bypass_required));
    cells
}

fn factor_cells(f: Option<&CvFactors>) -> Vec<String> {
    match f {
        Some(f) => vec![n(f.x_t), n(f.x_tp), n(f.piping_factor)],
        None => vec![String::new(); 3],
    }
}

fn cat(parts: Vec<Vec<String>>) -> Vec<String> {
    parts.concat()
}

fn gas_is_composition_only(g: &GasSource) -> bool {
    GasSource { mole_fractions: BTreeMap::new(), ..g.clone() } == GasSource::default()
}

/// Écrit `network` (et `conditions` si fournies) dans le dossier `dir`, qui doit exister.
pub fn export_dir(
    network: &Network,
    conditions: Option<&SimulationConditions>,
    dir: &Path,
) -> Result<(), ExportError> {
    fs::write(
        dir.join("manifest.csv"),
        format!("key,value\nformat,{FORMAT}\nseparator,\",\"\n"),
    )
    .map_err(|e| ExportError::Io(e.to_string()))?;

    let mut nodes = Writer::new(&[
        "id", "role", "elevation[m]", "longitude[deg]", "latitude[deg]", "pressure_min[Pa]",
        "pressure_max[Pa]", "injection_min[kg/s]", "injection_max[kg/s]",
    ]);
    for node in &network.nodes {
        let role = match node.kind {
            NodeKind::Entry => "entry",
            NodeKind::Exit => "exit",
            NodeKind::Interior => "interior",
        };
        nodes.push(vec![
            node.id.clone(),
            role.into(),
            n(node.elevation_m),
            on(node.coordinates.map(|c| c.longitude_deg)),
            on(node.coordinates.map(|c| c.latitude_deg)),
            on(node.pressure_bounds_pa_abs.min.map(|v| v.pascals())),
            on(node.pressure_bounds_pa_abs.max.map(|v| v.pascals())),
            on(node.mass_flow_bounds_kg_s.min.map(|v| v.kg_per_second())),
            on(node.mass_flow_bounds_kg_s.max.map(|v| v.kg_per_second())),
        ]);
    }
    nodes.save(dir, "nodes.csv")?;

    let mut pipes = headers(&[&LINK[..3], &["length[m]", "diameter[m]", "roughness[m]", "pressure_max[Pa]", "heat_transfer[W/m2/K]"], &LINK[3..]]);
    let mut short_pipes = headers(&[&LINK]);
    let mut resistors = headers(&[&LINK[..3], &["model", "zeta[1]", "diameter[m]", "pressure_loss[Pa]"], &LINK[3..]]);
    let mut valves = headers(&[&LINK[..3], &["max_differential[Pa]"], &LINK[3..]]);
    let mut check_valves = headers(&[&LINK]);
    let mut regulators = headers(&[
        &LINK, &LIMITS,
        &["differential_min[Pa]", "differential_max[Pa]", "pressure_set[Pa]", "gas_preheater_existing",
          "open_loss_inlet_reference_flow[kg/s]", "open_loss_inlet_reference_source",
          "open_loss_outlet_reference_flow[kg/s]", "open_loss_outlet_reference_source",
          "open_loss_quadratic[Pa/(kg/s)^2]"],
    ]);
    let mut cv_valves = headers(&[
        &LINK,
        &["cv[Cv]", "sizing_diameter[mm]", "sizing_forward_x_t[1]", "sizing_forward_x_tp[1]",
          "sizing_forward_piping_factor[1]", "sizing_reverse_x_t[1]", "sizing_reverse_x_tp[1]",
          "sizing_reverse_piping_factor[1]"],
    ]);
    let mut stations = headers(&[
        &LINK, &LIMITS,
        &["fuel_gas_node", "gas_cooler_existing", "equipment", "bypass_characteristic", "recycle_installed"],
    ]);
    let mut compressors = Writer::new(&[
        "station", "id", "drive", "kind", "speed_min[1/s]", "speed_max[1/s]", "head_coefficients[gaslib]",
        "efficiency_coefficients[gaslib]", "surge_coefficients[gaslib]", "choke_coefficients[gaslib]",
        "choke_efficiency[1]", "operating_volume[m3]", "max_torque[Nm]", "max_compression_ratio[1]",
        "adiabatic_efficiency[1]", "additional_volume_flow_reduction[1]",
    ]);
    let mut compressor_points = Writer::new(&[
        "station", "compressor", "curve", "speed[1/s]", "inlet_flow[m3/s]", "adiabatic_head[J/kg]", "efficiency[1]",
    ]);
    let mut drive_power = Writer::new(&[
        "station", "drive", "speed[1/s]", "ambient_temperature[K]", "max_power[W]",
    ]);
    let mut drive_consumption = Writer::new(&[
        "station", "drive", "compressor_power[W]", "fuel_consumption[W]",
    ]);
    let mut drives = Writer::new(&[
        "station", "id", "kind", "power_coefficients[gaslib]", "energy_rate_coefficients[gaslib]",
    ]);
    let mut configurations = Writer::new(&["station", "configuration", "stage[1]", "compressor", "nominal_speed[1/s]"]);

    for element in &network.elements {
        let id = element.link().id.clone();
        match element {
            Element::Pipe { length_m, diameter_m, roughness_m, pressure_max_pa_abs, heat_transfer_w_m2_k, .. } => {
                let l = link_cells(element);
                pipes.push(cat(vec![
                    l[..3].to_vec(),
                    vec![
                        n(length_m.metres()), n(diameter_m.metres()), n(roughness_m.metres()),
                        on(pressure_max_pa_abs.map(|v| v.pascals())), on(*heat_transfer_w_m2_k),
                    ],
                    l[3..].to_vec(),
                ]));
            }
            Element::ShortPipe { .. } => short_pipes.push(link_cells(element)),
            Element::CheckValve { .. } => check_valves.push(link_cells(element)),
            Element::Valve { max_differential_pa, .. } => {
                let l = link_cells(element);
                valves.push(cat(vec![l[..3].to_vec(), vec![on(*max_differential_pa)], l[3..].to_vec()]));
            }
            Element::Resistor { resistance, .. } => {
                let l = link_cells(element);
                let own = match resistance {
                    Resistance::Drag { zeta, diameter_m } => {
                        vec!["drag".into(), n(*zeta), n(diameter_m.metres()), String::new()]
                    }
                    Resistance::FixedLoss { pressure_loss_pa } => {
                        vec!["fixed_loss".into(), String::new(), String::new(), n(*pressure_loss_pa)]
                    }
                };
                resistors.push(cat(vec![l[..3].to_vec(), own, l[3..].to_vec()]));
            }
            Element::Regulator { open_loss, limits, differential_bounds_pa, pressure_set_pa_abs, gas_preheater_existing, .. } => {
                let reference = |r: &Option<LossReference>| match r {
                    Some(r) => vec![n(r.mass_flow_kg_s.kg_per_second()), r.source.clone()],
                    None => vec![String::new(); 2],
                };
                regulators.push(cat(vec![
                    link_cells(element),
                    limit_cells(limits),
                    vec![
                        on(differential_bounds_pa.min), on(differential_bounds_pa.max),
                        on(pressure_set_pa_abs.map(|v| v.pascals())), ob(*gas_preheater_existing),
                    ],
                    reference(&open_loss.inlet_reference),
                    reference(&open_loss.outlet_reference),
                    vec![on(open_loss.quadratic_pa_per_kg_s_squared)],
                ]));
            }
            Element::CvValve { sizing, cv, .. } => {
                cv_valves.push(cat(vec![
                    link_cells(element),
                    vec![n(*cv), on(sizing.map(|s| s.diameter_mm))],
                    factor_cells(sizing.as_ref().map(|s| &s.forward)),
                    factor_cells(sizing.as_ref().and_then(|s| s.reverse.as_ref())),
                ]));
            }
            Element::CompressorStation { limits, fuel_gas_node, gas_cooler_existing, equipment, .. } => {
                let (bypass, recycle) = match equipment {
                    Some(e) => (
                        match e.bypass_characteristic {
                            StationBypassCharacteristic::NativeCheckValve => "native_check_valve",
                            StationBypassCharacteristic::GasLibOpenValve => "gaslib_open_valve",
                        }
                        .to_string(),
                        e.recycle_installed.to_string(),
                    ),
                    None => (String::new(), String::new()),
                };
                stations.push(cat(vec![
                    link_cells(element),
                    limit_cells(limits),
                    vec![os(fuel_gas_node), ob(*gas_cooler_existing), equipment.is_some().to_string(), bypass, recycle],
                ]));
                let Some(e) = equipment else { continue };
                for c in &e.compressors {
                    let mut cells = vec![
                        id.clone(), c.id.clone(), c.drive_id.clone(), String::new(),
                        on(c.speed_bounds_per_s.min), on(c.speed_bounds_per_s.max),
                    ];
                    match &c.machine {
                        CompressorKind::Turbo {
                            head_coefficients, efficiency_coefficients, surge_coefficients,
                            choke_coefficients, choke_efficiency, characteristic, surge_line,
                        } => {
                            for (name, points) in [("characteristic", characteristic), ("surge_line", surge_line)] {
                                for point in points {
                                    compressor_points.push(vec![
                                        id.clone(), c.id.clone(), name.into(), n(point.speed_per_s),
                                        n(point.inlet_flow_m3_s), n(point.adiabatic_head_j_kg), on(point.efficiency),
                                    ]);
                                }
                            }
                            cells[3] = "turbo".into();
                            cells.extend([
                                olist(head_coefficients.as_deref().map(|a| &a[..])),
                                olist(efficiency_coefficients.as_deref().map(|a| &a[..])),
                                olist(surge_coefficients.as_ref().map(|a| &a[..])),
                                olist(choke_coefficients.as_ref().map(|a| &a[..])),
                                on(*choke_efficiency),
                            ]);
                            cells.extend(vec![String::new(); 5]);
                        }
                        CompressorKind::Piston {
                            operating_volume_m3, max_torque_nm, max_compression_ratio,
                            adiabatic_efficiency, additional_volume_flow_reduction,
                        } => {
                            cells[3] = "piston".into();
                            cells.extend(vec![String::new(); 5]);
                            cells.extend([
                                n(*operating_volume_m3), n(*max_torque_nm), on(*max_compression_ratio),
                                on(*adiabatic_efficiency), on(*additional_volume_flow_reduction),
                            ]);
                        }
                    }
                    compressors.push(cells);
                }
                for d in &e.drives {
                    for point in &d.max_power_measurements {
                        drive_power.push(vec![
                            id.clone(), d.id.clone(), n(point.speed_per_s),
                            on(point.ambient_temperature_k.map(|t| t.kelvin())),
                            measurement_power(&d.id, "max_power", point.max_power_w)?,
                        ]);
                    }
                    for point in &d.energy_consumption_measurements {
                        drive_consumption.push(vec![
                            id.clone(), d.id.clone(),
                            measurement_power(&d.id, "compressor_power", point.compressor_power_w)?,
                            measurement_power(&d.id, "fuel_consumption", point.fuel_consumption_w)?,
                        ]);
                    }
                    let kind = match d.kind {
                        DriveKind::GasTurbine => "gas_turbine",
                        DriveKind::GasDrivenMotor => "gas_driven_motor",
                        DriveKind::ElectricMotor => "electric_motor",
                    };
                    drives.push(vec![
                        id.clone(), d.id.clone(), kind.into(),
                        olist(d.max_power_coefficients.as_deref()),
                        olist(d.energy_rate_coefficients.as_deref()),
                    ]);
                }
                for configuration in &e.configurations {
                    for stage in &configuration.stages {
                        for unit in &stage.parallel_units {
                            configurations.push(vec![
                                id.clone(), configuration.id.clone(), stage.number.to_string(),
                                unit.compressor_id.clone(), on(unit.nominal_speed_per_s),
                            ]);
                        }
                    }
                }
            }
        }
    }
    pipes.save(dir, "pipes.csv")?;
    short_pipes.save(dir, "short_pipes.csv")?;
    resistors.save(dir, "resistors.csv")?;
    valves.save(dir, "valves.csv")?;
    check_valves.save(dir, "check_valves.csv")?;
    regulators.save(dir, "regulators.csv")?;
    cv_valves.save(dir, "cv_valves.csv")?;
    stations.save(dir, "stations.csv")?;
    compressors.save(dir, "compressors.csv")?;
    drives.save(dir, "drives.csv")?;
    compressor_points.save(dir, "compressor_points.csv")?;
    drive_power.save(dir, "drive_power.csv")?;
    drive_consumption.save(dir, "drive_consumption.csv")?;
    configurations.save(dir, "configurations.csv")?;

    let mut gas = Writer::new(&[
        "node", "temperature[K]", "normal_density[kg/m3]", "molar_mass[kg/mol]", "pseudocritical_pressure[Pa]",
        "pseudocritical_temperature[K]", "calorific_value[J/m3]", "heat_capacity_coefficients[gaslib]",
    ]);
    let mut compositions = Writer::new(&["node", "component", "mole_fraction[1]"]);
    for (node, g) in &network.gas_sources {
        if g.mole_fractions.is_empty() && gas_is_composition_only(g) {
            return not_carried(node, "une source de gaz sans aucune propriété");
        }
        if !gas_is_composition_only(g) {
            gas.push(vec![
                node.clone(),
                on(g.temperature_k.map(|v| v.kelvin())),
                on(g.normal_density_kg_m3),
                on(g.molar_mass_kg_mol),
                on(g.pseudocritical_pressure_pa_abs.map(|v| v.pascals())),
                on(g.pseudocritical_temperature_k.map(|v| v.kelvin())),
                on(g.calorific_value_j_m3),
                olist(g.heat_capacity_coefficients.as_ref().map(|a| &a[..])),
            ]);
        }
        for (component, fraction) in &g.mole_fractions {
            compositions.push(vec![node.clone(), component.clone(), n(*fraction)]);
        }
    }
    gas.save(dir, "gas_sources.csv")?;
    compositions.save(dir, "gas_compositions.csv")?;

    if let Some(conditions) = conditions {
        export_case(conditions, dir)?;
    }
    Ok(())
}

fn export_case(c: &SimulationConditions, dir: &Path) -> Result<(), ExportError> {
    let mut boundary = Writer::new(&["node", "pressure[Pa]", "mass_injection[kg/s]", "normal_volume_injection[Nm3/s]"]);
    let nodes: BTreeSet<&String> = c
        .pressure_pa_abs
        .keys()
        .chain(c.mass_injection_kg_s.keys())
        .chain(c.normal_volume_flow.keys())
        .collect();
    for node in nodes {
        let volume = match c.normal_volume_flow.get(node) {
            Some(v) if v.reference() != ReferenceConditions::default() => {
                return not_carried(node, "un débit volumique à d'autres conditions que les conditions normales du noyau");
            }
            Some(v) => on(Some(v.cubic_metres_per_second())),
            None => String::new(),
        };
        boundary.push(vec![
            node.clone(),
            on(c.pressure_pa_abs.get(node).map(|v| v.pascals())),
            on(c.mass_injection_kg_s.get(node).map(|v| v.kg_per_second())),
            volume,
        ]);
    }
    boundary.save(dir, "boundary.csv")?;

    let mut commands = Writer::new(&[
        "station", "command", "bypass_direction", "configuration", "setpoint_outlet_pressure[Pa]",
        "setpoint_inlet_pressure[Pa]", "setpoint_inlet_mass_flow[kg/s]", "setpoint_pressure_ratio[1]",
        "setpoint_speed[1/s]", "setpoint_machine", "load_sharing[1]", "ambient_temperature[K]",
        "fuel_lhv[J/kg]", "cooler_setpoint[K]", "ramp_fraction[1]",
    ]);
    let mut speeds = Writer::new(&["station", "machine", "speed[1/s]"]);
    let mut efficiency = Writer::new(&["station", "drive", "efficiency[1]"]);
    let stations: BTreeSet<&String> = c.stations.keys().chain(c.bypass_directions.keys()).collect();
    for id in stations {
        let direction = c.bypass_directions.get(id).map(|d| dir_word(*d).to_string()).unwrap_or_default();
        let mut cells = vec![id.clone(), String::new(), direction];
        cells.extend(vec![String::new(); 12]);
        match c.stations.get(id) {
            None => {}
            Some(StationControl::Stopped) => cells[1] = "stopped".into(),
            Some(StationControl::ForcedBypass) => cells[1] = "forced_bypass".into(),
            Some(StationControl::Simplified(_)) => {
                return not_carried(id, "une commande de station simplifiée dans les tables v1");
            }
            Some(StationControl::InService(s)) => {
                cells[1] = "in_service".into();
                cells[3] = s.configuration_id.clone();
                match &s.setpoint {
                    StationSetpoint::OutletPressurePaAbs { value } => cells[4] = n(value.pascals()),
                    StationSetpoint::InletPressurePaAbs { value } => cells[5] = n(value.pascals()),
                    StationSetpoint::InletMassFlowKgS { value } => cells[6] = n(value.kg_per_second()),
                    StationSetpoint::PressureRatio { value } => cells[7] = n(*value),
                    StationSetpoint::SpeedPerS { machine_id, value } => {
                        cells[8] = n(*value);
                        cells[9] = machine_id.clone();
                    }
                }
                cells[10] = on(s.load_sharing);
                cells[11] = on(s.ambient_temperature_k.map(|v| v.kelvin()));
                cells[12] = on(s.fuel_lhv_j_kg);
                cells[13] = on(s.cooler_setpoint_k.map(|v| v.kelvin()));
                cells[14] = on(s.ramp_fraction);
                for (machine, speed) in &s.fixed_machine_speed_per_s {
                    speeds.push(vec![id.clone(), machine.clone(), n(*speed)]);
                }
                for (drive, e) in &s.electric_efficiency {
                    efficiency.push(vec![id.clone(), drive.clone(), n(*e)]);
                }
            }
        }
        commands.push(cells);
    }
    commands.save(dir, "station_commands.csv")?;
    speeds.save(dir, "station_fixed_speeds.csv")?;
    efficiency.save(dir, "station_electric_efficiency.csv")?;

    let mut regulation = Writer::new(&[
        "regulator", "command", "direction", "pressure_setpoint[Pa]", "flow_setpoint[kg/s]", "max_flow[kg/s]",
        "droop[Pa/(kg/s)]", "inlet_pressure_setpoint[Pa]", "min_inlet_pressure[Pa]", "max_outlet_pressure[Pa]",
        "cv[Cv]",
    ]);
    for (id, control) in &c.regulation {
        let mut cells = vec![id.clone()];
        cells.extend(vec![String::new(); 10]);
        match control {
            RegulationControl::ForcedBypass => cells[1] = "forced_bypass".into(),
            RegulationControl::ForcedClosed => cells[1] = "forced_closed".into(),
            RegulationControl::DirectedBypass { direction } => {
                cells[1] = "directed_bypass".into();
                cells[2] = dir_word(*direction).into();
            }
            RegulationControl::EffectiveCv { cv } => {
                cells[1] = "effective_cv".into();
                cells[10] = n(*cv);
            }
            RegulationControl::InService(s) => {
                cells[1] = "in_service".into();
                cells[3] = on(s.pressure_setpoint_pa_abs.map(|v| v.pascals()));
                cells[4] = on(s.flow_setpoint_kg_s.map(|v| v.kg_per_second()));
                cells[5] = on(s.max_flow_kg_s.map(|v| v.kg_per_second()));
                cells[6] = n(s.droop_pa_per_kg_s);
                cells[7] = on(s.inlet_pressure_setpoint_pa_abs.map(|v| v.pascals()));
                cells[8] = on(s.min_inlet_pressure_pa_abs.map(|v| v.pascals()));
                cells[9] = on(s.max_outlet_pressure_pa_abs.map(|v| v.pascals()));
            }
        }
        regulation.push(cells);
    }
    regulation.save(dir, "regulator_commands.csv")?;

    let mut closed = Writer::new(&["element"]);
    for id in &c.closed_elements {
        closed.push(vec![id.clone()]);
    }
    closed.save(dir, "closed_elements.csv")
}
