use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use gazflow_core::network::{
    Bounds, Compressor, CompressorKind, CompressorMeasurement, CompressorStage, Drive, DriveKind,
    EnergyConsumptionMeasurement, ParallelCompressor, PowerMeasurement, StationConfiguration,
    StationEquipment,
};

use crate::v2::ImportError;

use super::{
    units::{Quantity::*, amount, number, optional, required, temperature},
    xml::{self, Tag},
};

/// Charge les cartes, machines, entraînements et configurations d'un fichier GasLib `.cs`.
pub fn load_compressor_catalog(
    path: &Path,
) -> Result<BTreeMap<String, StationEquipment>, ImportError> {
    parse_catalog(&xml::read(path)?)
}

/// Lit les données `.cs` à partir d'un texte XML.
pub fn parse_catalog(text: &str) -> Result<BTreeMap<String, StationEquipment>, ImportError> {
    let root = xml::parse(text, "compressorStations")?;
    let mut stations = BTreeMap::new();
    for tag in &root.children {
        let id = tag.required_attr(&tag.name, "id")?;
        if tag.name != "compressorStation" {
            return Err(ImportError::new(
                id,
                "kind",
                format!("unknown station kind {}", tag.name),
            ));
        }
        let equipment = station(id, tag)?;
        if stations.insert(id.into(), equipment).is_some() {
            return Err(ImportError::new(id, "id", "duplicate compressor station"));
        }
    }
    Ok(stations)
}

fn station(id: &str, tag: &Tag) -> Result<StationEquipment, ImportError> {
    let compressors = tag
        .required_child(id, "compressors")?
        .children
        .iter()
        .map(compressor)
        .collect::<Result<Vec<_>, _>>()?;
    let drives = tag
        .required_child(id, "drives")?
        .children
        .iter()
        .map(drive)
        .collect::<Result<Vec<_>, _>>()?;
    let configurations = tag
        .required_child(id, "configurations")?
        .children
        .iter()
        .map(|config| configuration(id, config))
        .collect::<Result<Vec<_>, _>>()?;
    check_unique(
        id,
        "compressors",
        compressors.iter().map(|item| item.id.as_str()),
    )?;
    check_unique(id, "drives", drives.iter().map(|item| item.id.as_str()))?;
    check_unique(
        id,
        "configurations",
        configurations.iter().map(|item| item.id.as_str()),
    )?;
    for machine in &compressors {
        if !drives.iter().any(|d| d.id == machine.drive_id) {
            return Err(ImportError::new(
                id,
                "drive",
                format!(
                    "{} references unknown drive {}",
                    machine.id, machine.drive_id
                ),
            ));
        }
    }
    for config in &configurations {
        for unit in config.stages.iter().flat_map(|stage| &stage.parallel_units) {
            if !compressors
                .iter()
                .any(|machine| machine.id == unit.compressor_id)
            {
                return Err(ImportError::new(
                    id,
                    "compressor",
                    format!(
                        "configuration {} references unknown compressor {}",
                        config.id, unit.compressor_id
                    ),
                ));
            }
        }
    }
    Ok(StationEquipment {
        bypass_characteristic: gazflow_core::network::StationBypassCharacteristic::GasLibOpenValve,
        recycle_installed: false,
        compressors,
        drives,
        configurations,
    })
}

fn check_unique<'a>(
    id: &str,
    field: &str,
    values: impl Iterator<Item = &'a str>,
) -> Result<(), ImportError> {
    let mut seen = BTreeSet::new();
    for value in values {
        if !seen.insert(value) {
            return Err(ImportError::new(
                id,
                field,
                format!("duplicate identifier {value}"),
            ));
        }
    }
    Ok(())
}

fn compressor(tag: &Tag) -> Result<Compressor, ImportError> {
    let id = tag.required_attr(&tag.name, "id")?;
    let drive_id = tag.required_attr(id, "drive")?.into();
    let speed_bounds_per_s = Bounds {
        min: optional(id, tag, "speedMin", Speed)?,
        max: optional(id, tag, "speedMax", Speed)?,
    };
    if let (Some(min), Some(max)) = (speed_bounds_per_s.min, speed_bounds_per_s.max)
        && (min < 0.0 || min > max)
    {
        return Err(ImportError::new(
            id,
            "speedMin",
            "invalid compressor speed range",
        ));
    }
    let machine = match tag.name.as_str() {
        "turboCompressor" => CompressorKind::Turbo {
            // Names and ordering from GasLib CompressorStations.xsd; raw polynomial coefficients.
            head_coefficients: coefficients(id, tag, "n_isoline_coeff_")?.map(Box::new),
            efficiency_coefficients: coefficients(id, tag, "eta_ad_isoline_coeff_")?.map(Box::new),
            surge_coefficients: coefficients(id, tag, "surgeline_coeff_")?,
            choke_coefficients: coefficients(id, tag, "chokeline_coeff_")?,
            choke_efficiency: optional(id, tag, "efficiencyOfChokeline", Ratio)?,
            characteristic: measurements(id, tag, "characteristicDiagramMeasurements")?,
            surge_line: measurements(id, tag, "surgelineMeasurements")?,
        },
        "pistonCompressor" => CompressorKind::Piston {
            operating_volume_m3: required(id, tag, "operatingVolume", Volume)?,
            max_torque_nm: required(id, tag, "maximalTorque", Torque)?,
            max_compression_ratio: optional(id, tag, "maximalCompressionRatio", Ratio)?,
            adiabatic_efficiency: optional(id, tag, "adiabaticEfficiency", Ratio)?,
            additional_volume_flow_reduction: optional(
                id,
                tag,
                "additionalReductionVolFlow",
                Ratio,
            )?,
        },
        _ => {
            return Err(ImportError::new(
                id,
                "kind",
                format!("unknown compressor kind {}", tag.name),
            ));
        }
    };
    Ok(Compressor {
        id: id.into(),
        drive_id,
        speed_bounds_per_s,
        machine,
    })
}

fn coefficients<const N: usize>(
    id: &str,
    tag: &Tag,
    prefix: &str,
) -> Result<Option<[f64; N]>, ImportError> {
    if !tag
        .children
        .iter()
        .any(|field| field.name.starts_with(prefix))
    {
        return Ok(None);
    }
    let mut values = [0.0; N];
    for (i, coefficient) in values.iter_mut().enumerate() {
        *coefficient = required(id, tag, &format!("{prefix}{}", i + 1), Ratio)?;
    }
    Ok(Some(values))
}

fn measurements(
    id: &str,
    tag: &Tag,
    field: &str,
) -> Result<Vec<CompressorMeasurement>, ImportError> {
    let mut result = Vec::new();
    if let Some(group) = tag.child(id, field)? {
        for child in &group.children {
            match child.name.as_str() {
                "measurement" => result.push(compressor_measurement(id, child, None)?),
                "adiabaticEfficiency" => {
                    let efficiency = amount(id, "adiabaticEfficiency", child, Ratio)?;
                    for point in &child.children {
                        if point.name != "measurement" {
                            return Err(ImportError::new(
                                id,
                                field,
                                format!("unexpected {}", point.name),
                            ));
                        }
                        result.push(compressor_measurement(id, point, Some(efficiency))?);
                    }
                }
                _ => {
                    return Err(ImportError::new(
                        id,
                        field,
                        format!("unexpected {}", child.name),
                    ));
                }
            }
        }
    }
    Ok(result)
}

fn compressor_measurement(
    id: &str,
    tag: &Tag,
    efficiency: Option<f64>,
) -> Result<CompressorMeasurement, ImportError> {
    Ok(CompressorMeasurement {
        speed_per_s: required(id, tag, "speed", Speed)?,
        inlet_flow_m3_s: required(id, tag, "volumetricFlowrate", InletFlow)?,
        adiabatic_head_j_kg: required(id, tag, "adiabaticHead", Head)?,
        efficiency,
    })
}

fn drive(tag: &Tag) -> Result<Drive, ImportError> {
    let id = tag.required_attr(&tag.name, "id")?;
    let (kind, max_power_coefficients) = match tag.name.as_str() {
        "gasTurbine" => (
            DriveKind::GasTurbine,
            coefficients::<9>(id, tag, "power_fun_coeff_")?.map(Vec::from),
        ),
        "gasDrivenMotor" => (
            DriveKind::GasDrivenMotor,
            coefficients::<3>(id, tag, "power_fun_coeff_")?.map(Vec::from),
        ),
        "electricMotor" => {
            const PREFIX: &str = "power_fun_coeff_";
            let temperature_dependent = tag.children.iter().any(|field| {
                field
                    .name
                    .strip_prefix(PREFIX)
                    .and_then(|index| index.parse::<u8>().ok())
                    .is_some_and(|index| (4..=9).contains(&index))
            });
            let power = if temperature_dependent {
                coefficients::<9>(id, tag, PREFIX)?.map(Vec::from)
            } else {
                coefficients::<3>(id, tag, PREFIX)?.map(Vec::from)
            };
            (DriveKind::ElectricMotor, power)
        }
        _ => {
            return Err(ImportError::new(
                id,
                "kind",
                format!("unknown drive kind {}", tag.name),
            ));
        }
    };
    let energy_rate_coefficients =
        coefficients::<3>(id, tag, "energy_rate_fun_coeff_")?.map(Vec::from);
    let mut max_power_measurements = Vec::new();
    if let Some(group) = tag.child(id, "maximalPowerMeasurements")? {
        for child in &group.children {
            match child.name.as_str() {
                "measurement" => max_power_measurements.push(power_measurement(id, child, None)?),
                "ambientTemperature" => {
                    let kelvin = amount(id, "ambientTemperature", child, Temperature)?;
                    let ambient = temperature(id, "ambientTemperature", kelvin)?;
                    for point in &child.children {
                        if point.name != "measurement" {
                            return Err(ImportError::new(
                                id,
                                "maximalPowerMeasurements",
                                format!("unexpected {}", point.name),
                            ));
                        }
                        max_power_measurements.push(power_measurement(id, point, Some(ambient))?);
                    }
                }
                _ => {
                    return Err(ImportError::new(
                        id,
                        "maximalPowerMeasurements",
                        format!("unexpected {}", child.name),
                    ));
                }
            }
        }
    }
    let mut energy_consumption_measurements = Vec::new();
    if let Some(group) = tag.child(id, "specificEnergyConsumptionMeasurements")? {
        for child in &group.children {
            if child.name != "measurement" {
                return Err(ImportError::new(
                    id,
                    "specificEnergyConsumptionMeasurements",
                    format!("unexpected {}", child.name),
                ));
            }
            energy_consumption_measurements.push(EnergyConsumptionMeasurement {
                compressor_power_w: required(id, child, "compressorPower", Power)?,
                fuel_consumption_w: required(id, child, "fuelConsumption", Power)?,
            });
        }
    }
    Ok(Drive {
        id: id.into(),
        kind,
        max_power_coefficients,
        energy_rate_coefficients,
        max_power_measurements,
        energy_consumption_measurements,
    })
}

fn power_measurement(
    id: &str,
    tag: &Tag,
    ambient_temperature_k: Option<gazflow_core::units::Temperature>,
) -> Result<PowerMeasurement, ImportError> {
    Ok(PowerMeasurement {
        speed_per_s: required(id, tag, "speed", Speed)?,
        ambient_temperature_k,
        max_power_w: required(id, tag, "maximalPower", Power)?,
    })
}

fn configuration(station: &str, tag: &Tag) -> Result<StationConfiguration, ImportError> {
    let id = tag.required_attr(station, "confId")?;
    let count = positive_integer(id, tag, "nrOfSerialStages")?;
    let mut stages = Vec::new();
    for child in &tag.children {
        if child.name != "stage" {
            return Err(ImportError::new(
                id,
                "stage",
                format!("unexpected {}", child.name),
            ));
        }
        let number_in_series = positive_integer(id, child, "stageNr")?;
        let parallel_count = positive_integer(id, child, "nrOfParallelUnits")?;
        let mut parallel_units = Vec::new();
        for unit in &child.children {
            if unit.name != "compressor" {
                return Err(ImportError::new(
                    id,
                    "compressor",
                    format!("unexpected {}", unit.name),
                ));
            }
            parallel_units.push(ParallelCompressor {
                compressor_id: unit.required_attr(id, "id")?.into(),
                // GasLib configuration nominalSpeed is in revolutions per minute.
                nominal_speed_per_s: unit
                    .attr("nominalSpeed")
                    .map(|raw| number(id, "nominalSpeed", raw).map(|rpm| rpm / 60.0))
                    .transpose()?,
            });
        }
        if parallel_count != parallel_units.len() {
            return Err(ImportError::new(
                id,
                "nrOfParallelUnits",
                format!(
                    "stage {number_in_series} declares {parallel_count} compressors but lists {}",
                    parallel_units.len()
                ),
            ));
        }
        stages.push(CompressorStage {
            number: number_in_series,
            parallel_units,
        });
    }
    stages.sort_by_key(|stage| stage.number);
    if stages.len() != count
        || stages
            .iter()
            .enumerate()
            .any(|(i, stage)| stage.number != i + 1)
    {
        return Err(ImportError::new(
            id,
            "nrOfSerialStages",
            "stages must be numbered consecutively from one, matching the declared count",
        ));
    }
    Ok(StationConfiguration {
        id: id.into(),
        stages,
    })
}

fn positive_integer(id: &str, tag: &Tag, field: &str) -> Result<usize, ImportError> {
    tag.required_attr(id, field)?
        .parse::<usize>()
        .ok()
        .filter(|count| *count > 0)
        .ok_or_else(|| ImportError::new(id, field, "expected positive integer"))
}

#[cfg(test)]
mod drive_tests {
    use super::*;

    fn electric_motor(count: u32) -> Tag {
        let fields = (1..=count)
            .map(|index| format!("<power_fun_coeff_{index} value=\"{index}\"/>"))
            .collect::<String>();
        let xml = format!("<electricMotor id=\"E\">{fields}</electricMotor>");
        xml::parse(&xml, "electricMotor").unwrap()
    }

    #[test]
    fn electric_motor_preserves_both_complete_power_fits_in_catalogue_order() {
        for count in [3, 9] {
            let item = drive(&electric_motor(count)).unwrap();
            assert_eq!(item.kind, DriveKind::ElectricMotor);
            let expected: Vec<_> = (1..=count).map(f64::from).collect();
            assert_eq!(item.max_power_coefficients, Some(expected));
        }
    }

    #[test]
    fn electric_motor_rejects_an_incomplete_biquadratic_fit() {
        let failure = drive(&electric_motor(5)).unwrap_err();
        assert_eq!(failure.object, "E");
        assert!(failure.to_string().contains("power_fun_coeff_"));
    }
}
