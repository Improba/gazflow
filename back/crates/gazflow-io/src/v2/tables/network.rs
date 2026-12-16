//! Tables de nœuds, d'éléments, d'équipements de station et de gaz vers `Network`.

use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::gas::composition::Component;
use gazflow_core::network::{
    CompressorMeasurement, EnergyConsumptionMeasurement, PowerMeasurement,
    ActiveLimits, Bounds, Compressor, CompressorKind, CompressorStage, Coordinates,
    CvSizing, Drive, DriveKind, Element, GasSource, Link, Node, NodeKind,
    ParallelCompressor, RegulatorLossData, Resistance, StationBypassCharacteristic,
    StationConfiguration, StationEquipment, TerminalLoss,
};
use gazflow_core::network::regulation::{CvFactors, LossReference};
use gazflow_core::units::{Length, MassFlow, Pressure, Temperature, UnitError};
use serde::Deserialize;
use serde::de::IntoDeserializer;

use super::csv::{Row, Table};
use super::units::Quantity as Q;
use super::{Ctx, Kind, TableError};

pub(super) const NO_BOUND: &str = "borne non déclarée : aucune borne appliquée";
pub(super) const NO_DATA: &str = "donnée facultative non fournie : champ absent du modèle";

pub(super) fn unit_err<T>(row: &Row, column: &str, r: Result<T, UnitError>) -> Result<T, TableError> {
    r.map_err(|e| row.err(column, e.to_string()))
}

pub(super) fn opt_pressure(row: &Row, column: &str, meaning: &str) -> Result<Option<Pressure>, TableError> {
    row.opt_num(column, Q::Pressure, meaning)?
        .map(|v| unit_err(row, column, Pressure::from_pascals(v)))
        .transpose()
}

pub(super) fn opt_length(row: &Row, column: &str, meaning: &str) -> Result<Option<Length>, TableError> {
    row.opt_num(column, Q::Length, meaning)?
        .map(|v| unit_err(row, column, Length::from_metres(v)))
        .transpose()
}

fn length(row: &Row, column: &str) -> Result<Length, TableError> {
    unit_err(row, column, Length::from_metres(row.num(column, Q::Length)?))
}

pub(super) fn opt_temperature(row: &Row, column: &str, meaning: &str) -> Result<Option<Temperature>, TableError> {
    row.opt_num(column, Q::Temperature, meaning)?
        .map(|v| unit_err(row, column, Temperature::from_kelvin(v)))
        .transpose()
}

pub(super) fn opt_mass_flow(row: &Row, column: &str, meaning: &str) -> Result<Option<MassFlow>, TableError> {
    row.opt_num(column, Q::MassFlow, meaning)?
        .map(|v| unit_err(row, column, MassFlow::from_kg_per_second(v)))
        .transpose()
}

fn pressure_bounds(row: &Row, min: &str, max: &str) -> Result<Bounds<Pressure>, TableError> {
    Ok(Bounds {
        min: opt_pressure(row, min, NO_BOUND)?,
        max: opt_pressure(row, max, NO_BOUND)?,
    })
}

fn flow_bounds(row: &Row) -> Result<Bounds<MassFlow>, TableError> {
    Ok(Bounds {
        min: opt_mass_flow(row, "flow_min", NO_BOUND)?,
        max: opt_mass_flow(row, "flow_max", NO_BOUND)?,
    })
}

pub(super) fn read_nodes(ctx: &mut Ctx, table: &Table) -> Result<Vec<Node>, TableError> {
    let mut nodes: Vec<Node> = Vec::new();
    let mut seen = BTreeSet::new();
    for row in table.rows() {
        let id = row.text("id")?;
        if !seen.insert(id.clone()) {
            return Err(row.err("id", format!("identifiant de nœud en double {id:?}")));
        }
        ctx.locate(Kind::Node, &id, &row);
        let kind = match row.choice("role", &["entry", "exit", "interior"])? {
            "entry" => NodeKind::Entry,
            "exit" => NodeKind::Exit,
            _ => NodeKind::Interior,
        };
        let elevation_m = row.num("elevation", Q::Length)?;
        let coordinates = match (
            row.opt_num("longitude", Q::Angle, "coordonnées non fournies : nœud sans position")?,
            row.opt_num("latitude", Q::Angle, "coordonnées non fournies : nœud sans position")?,
        ) {
            (Some(longitude_deg), Some(latitude_deg)) => Some(Coordinates { longitude_deg, latitude_deg }),
            (None, None) => None,
            _ => return Err(row.err("longitude", "longitude et latitude vont ensemble")),
        };
        nodes.push(Node {
            id,
            kind,
            elevation_m,
            coordinates,
            pressure_bounds_pa_abs: pressure_bounds(&row, "pressure_min", "pressure_max")?,
            mass_flow_bounds_kg_s: flow_bounds_named(&row, "injection_min", "injection_max")?,
        });
    }
    Ok(nodes)
}

fn flow_bounds_named(row: &Row, min: &str, max: &str) -> Result<Bounds<MassFlow>, TableError> {
    Ok(Bounds {
        min: opt_mass_flow(row, min, NO_BOUND)?,
        max: opt_mass_flow(row, max, NO_BOUND)?,
    })
}

struct Ends<'a> {
    nodes: &'a BTreeSet<String>,
}

impl Ends<'_> {
    fn link(&self, ctx: &mut Ctx, row: &Row) -> Result<Link, TableError> {
        let id = row.text("id")?;
        if let Some((file, line)) = ctx.element_ids.get(&id) {
            return Err(row.err(
                "id",
                format!("identifiant d'élément en double {id:?} (déjà défini à {file}:{line})"),
            ));
        }
        ctx.element_ids.insert(id.clone(), (row.file().to_string(), row.line()));
        ctx.locate(Kind::Element, &id, row);
        let end = |column: &str| -> Result<String, TableError> {
            let node = row.text(column)?;
            if self.nodes.contains(&node) {
                Ok(node)
            } else {
                Err(row.err(column, format!("nœud inconnu {node:?} (absent de nodes.csv)")))
            }
        };
        Ok(Link {
            id,
            from: end("from")?,
            to: end("to")?,
            mass_flow_bounds_kg_s: flow_bounds(row)?,
        })
    }
}

fn terminal(row: &Row, prefix: &str) -> Result<TerminalLoss, TableError> {
    let meaning = "perte d'extrémité non fournie : aucune perte déclarée";
    Ok(TerminalLoss {
        diameter_m: opt_length(row, &format!("{prefix}_loss_diameter"), meaning)?,
        drag_factor: row.opt_num(&format!("{prefix}_loss_drag_factor"), Q::Ratio, meaning)?,
        pressure_loss_pa: row.opt_num(&format!("{prefix}_loss_pressure"), Q::PressureDifference, meaning)?,
    })
}

fn limits(row: &Row) -> Result<ActiveLimits, TableError> {
    Ok(ActiveLimits {
        inlet_loss: terminal(row, "inlet")?,
        outlet_loss: terminal(row, "outlet")?,
        inlet_min_pressure_pa_abs: opt_pressure(row, "inlet_min_pressure", NO_BOUND)?,
        outlet_max_pressure_pa_abs: opt_pressure(row, "outlet_max_pressure", NO_BOUND)?,
        internal_bypass_required: row.opt_bool(
            "internal_bypass_required",
            "by-pass interne non déclaré : champ absent (le by-pass forcé sera refusé)",
        )?,
    })
}

fn loss_reference(row: &Row, side: &str) -> Result<Option<LossReference>, TableError> {
    let flow = format!("open_loss_{side}_reference_flow");
    let source = format!("open_loss_{side}_reference_source");
    let meaning = "calibration de perte non fournie : la perte fixe reste fixe";
    match (opt_mass_flow(row, &flow, meaning)?, row.opt_text(&source, meaning)?) {
        (Some(mass_flow_kg_s), Some(source)) => Ok(Some(LossReference { mass_flow_kg_s, source })),
        (None, None) => Ok(None),
        _ => Err(row.err(&flow, "débit de référence et source vont ensemble")),
    }
}

fn factors(row: &Row, prefix: &str) -> Result<Option<CvFactors>, TableError> {
    let meaning = "facteurs de dimensionnement non fournis";
    let x_t = row.opt_num(&format!("sizing_{prefix}_x_t"), Q::Ratio, meaning)?;
    let x_tp = row.opt_num(&format!("sizing_{prefix}_x_tp"), Q::Ratio, meaning)?;
    let piping_factor = row.opt_num(&format!("sizing_{prefix}_piping_factor"), Q::Ratio, meaning)?;
    match (x_t, x_tp, piping_factor) {
        (Some(x_t), Some(x_tp), Some(piping_factor)) => Ok(Some(CvFactors { x_t, x_tp, piping_factor })),
        (None, None, None) => Ok(None),
        _ => Err(row.err(
            &format!("sizing_{prefix}_x_t"),
            "x_t, x_tp et facteur de tuyauterie vont ensemble",
        )),
    }
}

fn sizing(row: &Row) -> Result<Option<CvSizing>, TableError> {
    let diameter = row.opt_num("sizing_diameter", Q::DiameterMm, "dimensionnement non fourni : Cv nominal seul")?;
    let forward = factors(row, "forward")?;
    let reverse = factors(row, "reverse")?;
    match (diameter, forward) {
        (Some(diameter_mm), Some(forward)) => Ok(Some(CvSizing { diameter_mm, forward, reverse })),
        (None, None) if reverse.is_none() => Ok(None),
        _ => Err(row.err(
            "sizing_diameter",
            "dimensionnement incomplet : diamètre et facteurs directs obligatoires ensemble",
        )),
    }
}

#[derive(Default)]
pub(super) struct NetworkTables {
    pub pipes: Option<Table>,
    pub short_pipes: Option<Table>,
    pub resistors: Option<Table>,
    pub valves: Option<Table>,
    pub check_valves: Option<Table>,
    pub regulators: Option<Table>,
    pub cv_valves: Option<Table>,
    pub stations: Option<Table>,
    pub compressors: Option<Table>,
    pub drives: Option<Table>,
    pub compressor_points: Option<Table>,
    pub drive_power: Option<Table>,
    pub drive_consumption: Option<Table>,
    pub configurations: Option<Table>,
    pub gas_sources: Option<Table>,
    pub gas_compositions: Option<Table>,
}

pub(super) fn read_elements(
    ctx: &mut Ctx,
    nodes: &BTreeSet<String>,
    t: &NetworkTables,
) -> Result<Vec<Element>, TableError> {
    let ends = Ends { nodes };
    let mut out = Vec::new();
    if let Some(table) = &t.pipes {
        for row in table.rows() {
            let link = ends.link(ctx, &row)?;
            out.push(Element::Pipe {
                link,
                length_m: length(&row, "length")?,
                diameter_m: length(&row, "diameter")?,
                roughness_m: length(&row, "roughness")?,
                pressure_max_pa_abs: opt_pressure(&row, "pressure_max", NO_BOUND)?,
                heat_transfer_w_m2_k: row.opt_num(
                    "heat_transfer",
                    Q::HeatTransfer,
                    "coefficient d'échange non fourni : champ absent (le modèle thermique le refusera)",
                )?,
            });
        }
    }
    if let Some(table) = &t.short_pipes {
        for row in table.rows() {
            out.push(Element::ShortPipe { link: ends.link(ctx, &row)? });
        }
    }
    if let Some(table) = &t.resistors {
        for row in table.rows() {
            let link = ends.link(ctx, &row)?;
            let diameter = opt_length(&row, "diameter", "diamètre non fourni")?;
            let zeta = row.opt_num("zeta", Q::Ratio, "coefficient de traînée non fourni")?;
            let loss = row.opt_num("pressure_loss", Q::PressureDifference, "perte fixe non fournie")?;
            let resistance = match row.choice("model", &["drag", "fixed_loss"])? {
                "drag" => match (zeta, diameter, loss) {
                    (Some(zeta), Some(diameter_m), None) => Resistance::Drag { zeta, diameter_m },
                    _ => return Err(row.err("model", "drag : zeta et diameter obligatoires, pressure_loss vide")),
                },
                _ => match (zeta, diameter, loss) {
                    (None, None, Some(pressure_loss_pa)) => Resistance::FixedLoss { pressure_loss_pa },
                    _ => return Err(row.err("model", "fixed_loss : pressure_loss obligatoire, zeta et diameter vides")),
                },
            };
            out.push(Element::Resistor { link, resistance });
        }
    }
    if let Some(table) = &t.valves {
        for row in table.rows() {
            let link = ends.link(ctx, &row)?;
            out.push(Element::Valve {
                link,
                max_differential_pa: row.opt_num("max_differential", Q::PressureDifference, NO_BOUND)?,
            });
        }
    }
    if let Some(table) = &t.check_valves {
        for row in table.rows() {
            out.push(Element::CheckValve { link: ends.link(ctx, &row)? });
        }
    }
    if let Some(table) = &t.regulators {
        for row in table.rows() {
            let link = ends.link(ctx, &row)?;
            out.push(Element::Regulator {
                open_loss: RegulatorLossData {
                    inlet_reference: loss_reference(&row, "inlet")?,
                    outlet_reference: loss_reference(&row, "outlet")?,
                    quadratic_pa_per_kg_s_squared: row.opt_num(
                        "open_loss_quadratic",
                        Q::QuadraticLoss,
                        "loi quadratique grand ouvert non fournie",
                    )?,
                },
                link,
                limits: limits(&row)?,
                differential_bounds_pa: Bounds {
                    min: row.opt_num("differential_min", Q::PressureDifference, NO_BOUND)?,
                    max: row.opt_num("differential_max", Q::PressureDifference, NO_BOUND)?,
                },
                pressure_set_pa_abs: opt_pressure(&row, "pressure_set", "consigne locale non fournie")?,
                gas_preheater_existing: row.opt_bool("gas_preheater_existing", NO_DATA)?,
            });
        }
    }
    if let Some(table) = &t.cv_valves {
        for row in table.rows() {
            let link = ends.link(ctx, &row)?;
            out.push(Element::CvValve {
                sizing: sizing(&row)?,
                link,
                cv: row.num("cv", Q::Cv)?,
            });
        }
    }
    if let Some(table) = &t.stations {
        let mut station_ids = BTreeSet::new();
        for row in table.rows() {
            station_ids.insert(row.text("id")?);
        }
        let mut equipment = read_equipment(t, &station_ids)?;
        for row in table.rows() {
            let link = ends.link(ctx, &row)?;
            let fuel_gas_node = row.opt_text("fuel_gas_node", "nœud de gaz combustible non déclaré")?;
            if let Some(node) = &fuel_gas_node
                && !nodes.contains(node)
            {
                return Err(row.err("fuel_gas_node", format!("nœud inconnu {node:?}")));
            }
            let has_equipment = row.boolean("equipment")?;
            let bypass = row.opt_choice(
                "bypass_characteristic",
                &["native_check_valve", "gaslib_open_valve"],
                "équipement sans caractéristique de by-pass",
            )?;
            let recycle = row.opt_bool("recycle_installed", "équipement sans recyclage déclaré")?;
            let mut station_equipment = equipment.remove(&link.id);
            match (has_equipment, station_equipment.as_mut()) {
                (true, Some(e)) => {
                    let (Some(b), Some(r)) = (bypass, recycle) else {
                        return Err(row.err(
                            "bypass_characteristic",
                            "equipment=true : bypass_characteristic et recycle_installed obligatoires",
                        ));
                    };
                    e.bypass_characteristic = if b == "gaslib_open_valve" {
                        StationBypassCharacteristic::GasLibOpenValve
                    } else {
                        StationBypassCharacteristic::NativeCheckValve
                    };
                    e.recycle_installed = r;
                }
                (true, None) => {
                    return Err(row.err("equipment", "equipment=true mais aucune machine dans compressors.csv"));
                }
                (false, Some(_)) => {
                    return Err(row.err("equipment", "des machines existent pour cette station : equipment=true attendu"));
                }
                (false, None) => {
                    if bypass.is_some() || recycle.is_some() {
                        return Err(row.err("equipment", "equipment=false : bypass_characteristic et recycle_installed doivent être vides"));
                    }
                }
            }
            out.push(Element::CompressorStation {
                link,
                limits: limits(&row)?,
                fuel_gas_node,
                gas_cooler_existing: row.opt_bool("gas_cooler_existing", NO_DATA)?,
                equipment: station_equipment,
            });
        }
        debug_assert!(equipment.is_empty());
    } else if t.compressors.is_some() || t.drives.is_some() || t.configurations.is_some()
        || t.compressor_points.is_some() || t.drive_power.is_some() || t.drive_consumption.is_some()
    {
        return Err(TableError::new(
            "stations.csv",
            1,
            "",
            "fichier d'équipements présent sans stations.csv",
        ));
    }
    Ok(out)
}

fn read_equipment(
    t: &NetworkTables,
    stations: &BTreeSet<String>,
) -> Result<BTreeMap<String, StationEquipment>, TableError> {
    let mut map: BTreeMap<String, StationEquipment> = BTreeMap::new();
    if let Some(table) = &t.compressors {
        let mut ids = BTreeSet::new();
        for row in table.rows() {
            let station = known_station(&row, stations)?;
            let id = row.text("id")?;
            if !ids.insert((station.clone(), id.clone())) {
                return Err(row.err("id", format!("machine en double {id:?} dans la station {station:?}")));
            }
            let speed_bounds_per_s = Bounds {
                min: row.opt_num("speed_min", Q::Speed, NO_BOUND)?,
                max: row.opt_num("speed_max", Q::Speed, NO_BOUND)?,
            };
            let drive_id = row.text("drive")?;
            let kind = row.choice("kind", &["turbo", "piston"])?;
            let head = fixed::<9>(&row, "head_coefficients")?;
            let efficiency = fixed::<9>(&row, "efficiency_coefficients")?;
            let surge = fixed::<3>(&row, "surge_coefficients")?;
            let choke = fixed::<3>(&row, "choke_coefficients")?;
            let choke_efficiency = row.opt_num("choke_efficiency", Q::Ratio, "rendement au blocage non fourni")?;
            let volume = row.opt_num("operating_volume", Q::Volume, NO_DATA)?;
            let torque = row.opt_num("max_torque", Q::Torque, NO_DATA)?;
            let max_ratio = row.opt_num("max_compression_ratio", Q::Ratio, NO_BOUND)?;
            let adiabatic = row.opt_num("adiabatic_efficiency", Q::Ratio, NO_DATA)?;
            let reduction = row.opt_num("additional_volume_flow_reduction", Q::Ratio, NO_DATA)?;
            let machine = if kind == "turbo" {
                let foreign = [
                    ("operating_volume", volume.is_some()),
                    ("max_torque", torque.is_some()),
                    ("max_compression_ratio", max_ratio.is_some()),
                    ("adiabatic_efficiency", adiabatic.is_some()),
                    ("additional_volume_flow_reduction", reduction.is_some()),
                ];
                if let Some((column, _)) = foreign.iter().find(|(_, filled)| *filled) {
                    return Err(row.err(column, "colonne de machine à piston sur une ligne turbo"));
                }
                CompressorKind::Turbo {
                    head_coefficients: head.map(Box::new),
                    efficiency_coefficients: efficiency.map(Box::new),
                    surge_coefficients: surge,
                    choke_coefficients: choke,
                    choke_efficiency,
                    characteristic: Vec::new(),
                    surge_line: Vec::new(),
                }
            } else {
                let foreign = [
                    ("head_coefficients", head.is_some()),
                    ("efficiency_coefficients", efficiency.is_some()),
                    ("surge_coefficients", surge.is_some()),
                    ("choke_coefficients", choke.is_some()),
                    ("choke_efficiency", choke_efficiency.is_some()),
                ];
                if let Some((column, _)) = foreign.iter().find(|(_, filled)| *filled) {
                    return Err(row.err(column, "colonne de turbocompresseur sur une ligne piston"));
                }
                CompressorKind::Piston {
                    operating_volume_m3: volume
                        .ok_or_else(|| row.err("operating_volume", "piston : valeur obligatoire absente"))?,
                    max_torque_nm: torque
                        .ok_or_else(|| row.err("max_torque", "piston : valeur obligatoire absente"))?,
                    max_compression_ratio: max_ratio,
                    adiabatic_efficiency: adiabatic,
                    additional_volume_flow_reduction: reduction,
                }
            };
            let compressor = Compressor { id, drive_id, speed_bounds_per_s, machine };
            map.entry(station).or_insert_with(empty_equipment).compressors.push(compressor);
        }
    }
    if let Some(table) = &t.drives {
        let mut ids = BTreeSet::new();
        for row in table.rows() {
            let station = known_station(&row, stations)?;
            let id = row.text("id")?;
            if !ids.insert((station.clone(), id.clone())) {
                return Err(row.err("id", format!("entraînement en double {id:?} dans la station {station:?}")));
            }
            let kind = match row.choice("kind", &["gas_turbine", "gas_driven_motor", "electric_motor"])? {
                "gas_turbine" => DriveKind::GasTurbine,
                "gas_driven_motor" => DriveKind::GasDrivenMotor,
                _ => DriveKind::ElectricMotor,
            };
            let drive = Drive {
                id,
                kind,
                max_power_coefficients: row.opt_list("power_coefficients", "puissance maximale non fournie")?,
                energy_rate_coefficients: row.opt_list("energy_rate_coefficients", "consommation non fournie")?,
                max_power_measurements: Vec::new(),
                energy_consumption_measurements: Vec::new(),
            };
            match map.get_mut(&station) {
                Some(e) => e.drives.push(drive),
                None => {
                    return Err(row.err("station", format!("aucune machine pour la station {station:?}")));
                }
            }
        }
    }
    read_measurements(t, &mut map, stations)?;
    if let Some(table) = &t.configurations {
        for row in table.rows() {
            let station = known_station(&row, stations)?;
            let configuration = row.text("configuration")?;
            let number = row.num("stage", Q::Ratio)?;
            if number < 0.0 || number.fract() != 0.0 {
                return Err(row.err("stage", "numéro d'étage entier positif attendu"));
            }
            let parallel = ParallelCompressor {
                compressor_id: row.text("compressor")?,
                nominal_speed_per_s: row.opt_num("nominal_speed", Q::Speed, "vitesse nominale non fournie")?,
            };
            let Some(e) = map.get_mut(&station) else {
                return Err(row.err("station", format!("aucune machine pour la station {station:?}")));
            };
            let index = match e.configurations.iter().position(|c| c.id == configuration) {
                Some(i) => i,
                None => {
                    e.configurations.push(StationConfiguration { id: configuration, stages: Vec::new() });
                    e.configurations.len() - 1
                }
            };
            let stages = &mut e.configurations[index].stages;
            let number = number as usize;
            match stages.iter_mut().find(|s| s.number == number) {
                Some(stage) => stage.parallel_units.push(parallel),
                None => stages.push(CompressorStage { number, parallel_units: vec![parallel] }),
            }
        }
    }
    Ok(map)
}

// Preserve each curve's point order, including repeated speeds at different flows.
// Quantities are converted only once, at the table boundary, before core validation.
fn read_measurements(
    tables: &NetworkTables,
    equipment: &mut BTreeMap<String, StationEquipment>,
    stations: &BTreeSet<String>,
) -> Result<(), TableError> {
    if let Some(points) = &tables.compressor_points {
        for row in points.rows() {
            let station = known_station(&row, stations)?;
            let id = row.text("compressor")?;
            let machine = equipment.get_mut(&station)
                .and_then(|e| e.compressors.iter_mut().find(|c| c.id == id))
                .ok_or_else(|| row.err("compressor", format!("machine {id:?} absente de {station:?}")))?;
            let CompressorKind::Turbo { characteristic, surge_line, .. } = &mut machine.machine else {
                return Err(row.err("compressor", "les points exigent une turbomachine"));
            };
            let curve = match row.choice("curve", &["characteristic", "surge_line"])? {
                "characteristic" => characteristic,
                _ => surge_line,
            };
            let efficiency = row.opt_num("efficiency", Q::Ratio, NO_DATA)?;
            if efficiency.is_some_and(|eta| !(0.0..=1.0).contains(&eta)) {
                return Err(row.err("efficiency", "rendement hors de [0, 1]"));
            }
            curve.push(CompressorMeasurement {
                speed_per_s: row.num("speed", Q::Speed)?,
                inlet_flow_m3_s: row.num("inlet_flow", Q::InletVolumeFlow)?,
                adiabatic_head_j_kg: row.num("adiabatic_head", Q::SpecificEnergy)?,
                efficiency,
            });
        }
    }
    for (table, is_power) in [(&tables.drive_power, true), (&tables.drive_consumption, false)] {
        let Some(table) = table else { continue };
        for row in table.rows() {
            let station = known_station(&row, stations)?;
            let id = row.text("drive")?;
            let drive = equipment.get_mut(&station)
                .and_then(|e| e.drives.iter_mut().find(|d| d.id == id))
                .ok_or_else(|| row.err("drive", format!("entraînement {id:?} absent de {station:?}")))?;
            if is_power {
                drive.max_power_measurements.push(PowerMeasurement {
                    speed_per_s: row.num("speed", Q::Speed)?,
                    ambient_temperature_k: opt_temperature(&row, "ambient_temperature", NO_DATA)?,
                    max_power_w: measurement_magnitude(&row, "max_power", Q::Power)?,
                });
            } else {
                drive.energy_consumption_measurements.push(EnergyConsumptionMeasurement {
                    compressor_power_w: measurement_magnitude(&row, "compressor_power", Q::Power)?,
                    fuel_consumption_w: measurement_magnitude(&row, "fuel_consumption", Q::Power)?,
                });
            }
        }
    }
    Ok(())
}

fn measurement_magnitude(row: &Row, column: &str, quantity: Q) -> Result<f64, TableError> {
    let value = row.num(column, quantity)?;
    if value < 0.0 {
        return Err(row.err(column, "valeur positive ou nulle attendue"));
    }
    Ok(value)
}

fn known_station(row: &Row, stations: &BTreeSet<String>) -> Result<String, TableError> {
    let station = row.text("station")?;
    if stations.contains(&station) {
        Ok(station)
    } else {
        Err(row.err("station", format!("station inconnue {station:?} (absente de stations.csv)")))
    }
}

fn empty_equipment() -> StationEquipment {
    StationEquipment {
        bypass_characteristic: StationBypassCharacteristic::default(),
        recycle_installed: false,
        compressors: Vec::new(),
        drives: Vec::new(),
        configurations: Vec::new(),
    }
}

fn fixed<const N: usize>(row: &Row, column: &str) -> Result<Option<[f64; N]>, TableError> {
    match row.opt_list(column, "coefficients non fournis")? {
        None => Ok(None),
        Some(values) => <[f64; N]>::try_from(values.as_slice())
            .map(Some)
            .map_err(|_| row.err(column, format!("{N} coefficients attendus, {} lus", values.len()))),
    }
}

pub(super) fn read_gas(
    ctx: &mut Ctx,
    nodes: &[Node],
    t: &NetworkTables,
) -> Result<BTreeMap<String, GasSource>, TableError> {
    let entries: BTreeSet<&str> = nodes
        .iter()
        .filter(|n| n.kind == NodeKind::Entry)
        .map(|n| n.id.as_str())
        .collect();
    let mut gas: BTreeMap<String, GasSource> = BTreeMap::new();
    let check = |row: &Row, node: &str| -> Result<(), TableError> {
        if entries.contains(node) {
            Ok(())
        } else if nodes.iter().any(|n| n.id == node) {
            Err(row.err("node", format!("le nœud {node:?} n'a pas le rôle entry")))
        } else {
            Err(row.err("node", format!("nœud inconnu {node:?} (absent de nodes.csv)")))
        }
    };
    if let Some(table) = &t.gas_sources {
        for row in table.rows() {
            let node = row.text("node")?;
            check(&row, &node)?;
            if gas.contains_key(&node) {
                return Err(row.err("node", format!("gaz en double pour le nœud {node:?}")));
            }
            ctx.locate(Kind::Gas, &node, &row);
            let heat = row.opt_list("heat_capacity_coefficients", "capacité calorifique non fournie")?;
            let source = GasSource {
                mole_fractions: BTreeMap::new(),
                temperature_k: opt_temperature(&row, "temperature", "température du gaz non fournie")?,
                normal_density_kg_m3: row.opt_num("normal_density", Q::Density, NO_DATA)?,
                molar_mass_kg_mol: row.opt_num("molar_mass", Q::MolarMass, NO_DATA)?,
                pseudocritical_pressure_pa_abs: opt_pressure(&row, "pseudocritical_pressure", NO_DATA)?,
                pseudocritical_temperature_k: opt_temperature(&row, "pseudocritical_temperature", NO_DATA)?,
                calorific_value_j_m3: row.opt_num("calorific_value", Q::CalorificValue, NO_DATA)?,
                heat_capacity_coefficients: heat
                    .map(|v| {
                        <[f64; 3]>::try_from(v.as_slice())
                            .map_err(|_| row.err("heat_capacity_coefficients", "3 coefficients (A, B, C) attendus"))
                    })
                    .transpose()?,
            };
            if source == GasSource::default() {
                return Err(row.err("node", "ligne sans aucune propriété de gaz"));
            }
            gas.insert(node, source);
        }
    }
    if let Some(table) = &t.gas_compositions {
        let mut seen = BTreeSet::new();
        for row in table.rows() {
            let node = row.text("node")?;
            check(&row, &node)?;
            let component = row.text("component")?;
            if Component::deserialize(IntoDeserializer::<serde::de::value::Error>::into_deserializer(
                component.as_str(),
            ))
            .is_err()
            {
                return Err(row.err("component", format!("constituant inconnu {component:?}")));
            }
            if !seen.insert((node.clone(), component.clone())) {
                return Err(row.err("component", format!("constituant {component:?} en double pour {node:?}")));
            }
            let fraction = row.num("mole_fraction", Q::Ratio)?;
            if !(0.0..=1.0).contains(&fraction) {
                return Err(row.err("mole_fraction", "fraction molaire attendue dans [0, 1]"));
            }
            ctx.locate(Kind::Gas, &node, &row);
            gas.entry(node).or_default().mole_fractions.insert(component, fraction);
        }
    }
    Ok(gas)
}
