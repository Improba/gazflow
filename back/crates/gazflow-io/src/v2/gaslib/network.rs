use std::{collections::BTreeMap, path::Path};

use gazflow_core::{
    network::{
        ActiveLimits, Bounds, Coordinates, Element, GasSource, Link, Network, Node, NodeKind,
        Resistance, StationEquipment, TerminalLoss,
    },
    units::{MassFlow, Pressure},
};
use serde::Serialize;

use crate::v2::ImportError;

use super::{
    InletPressureReview, ReadOptions, ReviewedInletPressure, compressors,
    flow::{DeclaredFlow, DensityContext, FlowDensities, check_bounds},
    review,
    units::{
        Quantity::{self, *},
        length, number, optional, pressure, required, temperature,
    },
    xml::{self, Tag},
};

/// Topologie d'une instance GasLib et bornes de débit dans leurs unités source.
#[derive(Debug, Serialize)]
pub struct GasLibNetwork {
    pub network: Network,
    pub declared_flow_bounds: BTreeMap<String, Bounds<DeclaredFlow>>,
}

impl GasLibNetwork {
    /// Assemble un réseau en SI en exigeant les densités nécessaires aux conversions.
    pub fn to_mass_flow_network(&self, densities: &FlowDensities) -> Result<Network, ImportError> {
        let density = DensityContext::new(&self.network, densities);
        let mut network = self.network.clone();
        for node in &mut network.nodes {
            let direction = if node.kind == NodeKind::Exit {
                -1.0
            } else {
                1.0
            };
            if let Some(bounds) = self.declared_flow_bounds.get(&node.id) {
                node.mass_flow_bounds_kg_s = mass_bounds(&node.id, *bounds, direction, &density)?;
            }
        }
        for element in &mut network.elements {
            let link = element.link_mut();
            if let Some(bounds) = self.declared_flow_bounds.get(&link.id) {
                link.mass_flow_bounds_kg_s = mass_bounds(&link.id, *bounds, 1.0, &density)?;
            }
        }
        network.validate()?;
        Ok(network)
    }
}

fn mass_bounds(
    id: &str,
    bounds: Bounds<DeclaredFlow>,
    direction: f64,
    density: &DensityContext<'_>,
) -> Result<Bounds<MassFlow>, ImportError> {
    let min = bounds
        .min
        .map(|flow| flow.to_mass_flow(id, "flowMin", direction, density))
        .transpose()?;
    let max = bounds
        .max
        .map(|flow| flow.to_mass_flow(id, "flowMax", direction, density))
        .transpose()?;
    Ok(if direction > 0.0 {
        Bounds { min, max }
    } else {
        Bounds { min: max, max: min }
    })
}

/// Charge explicitement une topologie `.net` et, lorsqu'elle contient des stations, son `.cs`.
pub fn load_network(net: &Path, cs: Option<&Path>) -> Result<GasLibNetwork, ImportError> {
    load_network_with_options(net, cs, ReadOptions::benchmark())
}

/// Variante avec référence explicite pour les pressions relatives.
pub fn load_network_with_options(
    net: &Path,
    cs: Option<&Path>,
    options: ReadOptions,
) -> Result<GasLibNetwork, ImportError> {
    let net = xml::read(net)?;
    let cs = cs.map(xml::read).transpose()?;
    parse_network_with_options(&net, cs.as_deref(), options)
}

/// Lit une topologie `.net` sans fabriquer de valeurs pour les champs optionnels.
pub fn parse_network(net: &str, cs: Option<&str>) -> Result<GasLibNetwork, ImportError> {
    parse_network_with_options(net, cs, ReadOptions::benchmark())
}

/// Variante en mémoire avec référence explicite pour les pressions relatives.
pub fn parse_network_with_options(
    net: &str,
    cs: Option<&str>,
    options: ReadOptions,
) -> Result<GasLibNetwork, ImportError> {
    let root = xml::parse(net, "network")?;
    parse_network_tree(&root, cs, options, &BTreeMap::new())
}

/// Applies a complete explicit review of zero bar inlet limits without modifying the source.
pub fn parse_network_with_pressure_review(
    net: &str,
    cs: Option<&str>,
    options: ReadOptions,
    inlet_review: &InletPressureReview,
) -> Result<(GasLibNetwork, Vec<ReviewedInletPressure>), ImportError> {
    let root = xml::parse(net.strip_prefix('\u{feff}').unwrap_or(net), "network")?;
    let applied = review::resolved(net, &root, options, inlet_review)?;
    let network = {
        let minima = applied
            .iter()
            .map(|row| (row.object.as_str(), row.minimum_pa_abs))
            .collect();
        parse_network_tree(&root, cs, options, &minima)?
    };
    Ok((network, applied))
}

fn parse_network_tree(
    root: &Tag,
    cs: Option<&str>,
    options: ReadOptions,
    inlet_minima: &BTreeMap<&str, Pressure>,
) -> Result<GasLibNetwork, ImportError> {
    let mut catalog = cs
        .map(compressors::parse_catalog)
        .transpose()?
        .unwrap_or_default();
    let mut network = Network {
        nodes: Vec::new(),
        elements: Vec::new(),
        gas_sources: BTreeMap::new(),
    };
    let mut declared_flow_bounds = BTreeMap::new();
    for tag in &root.required_child("network", "nodes")?.children {
        let id = tag.required_attr(&tag.name, "id")?;
        let kind = match tag.name.as_str() {
            "source" => NodeKind::Entry,
            "sink" => NodeKind::Exit,
            "innode" => NodeKind::Interior,
            _ => {
                return Err(ImportError::new(
                    id,
                    "kind",
                    format!("unknown node kind {}", tag.name),
                ));
            }
        };
        let coordinates = match (tag.attr("geoWGS84Long"), tag.attr("geoWGS84Lat")) {
            (Some(lon), Some(lat)) => Some(Coordinates {
                longitude_deg: number(id, "geoWGS84Long", lon)?,
                latitude_deg: number(id, "geoWGS84Lat", lat)?,
            }),
            (None, None) => None,
            _ => {
                return Err(ImportError::new(
                    id,
                    "coordinates",
                    "longitude and latitude must be supplied together",
                ));
            }
        };
        let node = Node {
            id: id.into(),
            kind,
            elevation_m: required(id, tag, "height", Distance)?,
            coordinates,
            pressure_bounds_pa_abs: Bounds {
                min: optional_pressure(id, tag, "pressureMin", options)?,
                max: optional_pressure(id, tag, "pressureMax", options)?,
            },
            mass_flow_bounds_kg_s: Bounds::default(),
        };
        insert_flow_bounds(&mut declared_flow_bounds, id, tag)?;
        if kind == NodeKind::Entry {
            tag.required_child(id, "gasTemperature")?;
            tag.required_child(id, "normDensity")?;
            network
                .gas_sources
                .insert(id.into(), source_gas(id, tag, options)?);
        }
        network.nodes.push(node);
    }
    for tag in &root.required_child("network", "connections")?.children {
        let id = tag.required_attr(&tag.name, "id")?;
        insert_flow_bounds(&mut declared_flow_bounds, id, tag)?;
        network.elements.push(connection(
            id,
            tag,
            &mut catalog,
            options,
            inlet_minima.get(id).copied(),
        )?);
    }
    if let Some(id) = catalog.keys().next() {
        return Err(ImportError::new(
            id,
            "compressorStation",
            "station in .cs is absent from the .net",
        ));
    }
    network.validate()?;
    Ok(GasLibNetwork {
        network,
        declared_flow_bounds,
    })
}

fn insert_flow_bounds(
    table: &mut BTreeMap<String, Bounds<DeclaredFlow>>,
    id: &str,
    tag: &Tag,
) -> Result<(), ImportError> {
    let read = |field| -> Result<_, ImportError> {
        tag.child(id, field)?
            .map(|value| {
                DeclaredFlow::from_tag(
                    id,
                    field,
                    value,
                    super::FlowUnit::ThousandCubicMetresPerHour,
                )
            })
            .transpose()
    };
    let bounds = Bounds {
        min: read("flowMin")?,
        max: read("flowMax")?,
    };
    check_bounds(id, "flow_bounds", bounds)?;
    if !bounds.is_empty() {
        table.insert(id.into(), bounds);
    }
    Ok(())
}

pub(super) fn source_gas(
    id: &str,
    tag: &Tag,
    options: ReadOptions,
) -> Result<GasSource, ImportError> {
    let heat_capacity_coefficients = match [
        optional(id, tag, "coefficient-A-heatCapacity", Ratio)?,
        optional(id, tag, "coefficient-B-heatCapacity", Ratio)?,
        optional(id, tag, "coefficient-C-heatCapacity", Ratio)?,
    ] {
        [Some(a), Some(b), Some(c)] => Some([a, b, c]),
        [None, None, None] => None,
        _ => {
            return Err(ImportError::new(
                id,
                "heat_capacity_coefficients",
                "partially specified A, B, C coefficients",
            ));
        }
    };
    Ok(GasSource {
        temperature_k: optional(id, tag, "gasTemperature", Temperature)?
            .map(|value| temperature(id, "gasTemperature", value))
            .transpose()?,
        normal_density_kg_m3: optional(id, tag, "normDensity", Density)?,
        molar_mass_kg_mol: optional(id, tag, "molarMass", MolarMass)?,
        pseudocritical_pressure_pa_abs: optional_pressure(
            id,
            tag,
            "pseudocriticalPressure",
            options,
        )?,
        pseudocritical_temperature_k: optional(id, tag, "pseudocriticalTemperature", Temperature)?
            .map(|value| temperature(id, "pseudocriticalTemperature", value))
            .transpose()?,
        calorific_value_j_m3: optional(id, tag, "calorificValue", CalorificValue)?,
        heat_capacity_coefficients,
        ..GasSource::default()
    })
}

fn connection(
    id: &str,
    tag: &Tag,
    catalog: &mut BTreeMap<String, StationEquipment>,
    options: ReadOptions,
    inlet_minimum: Option<Pressure>,
) -> Result<Element, ImportError> {
    let link = Link {
        id: id.into(),
        from: tag.required_attr(id, "from")?.into(),
        to: tag.required_attr(id, "to")?.into(),
        mass_flow_bounds_kg_s: Bounds::default(),
    };
    let required_length = |field| length(id, field, required(id, tag, field, Distance)?);
    let delta = |field| optional(id, tag, field, PressureDifference);
    Ok(match tag.name.as_str() {
        "pipe" => Element::Pipe {
            link,
            length_m: required_length("length")?,
            diameter_m: required_length("diameter")?,
            roughness_m: required_length("roughness")?,
            pressure_max_pa_abs: optional_pressure(id, tag, "pressureMax", options)?,
            heat_transfer_w_m2_k: optional(id, tag, "heatTransferCoefficient", HeatTransfer)?,
        },
        "shortPipe" => Element::ShortPipe { link },
        "valve" => Element::Valve {
            link,
            max_differential_pa: delta("pressureDifferentialMax")?,
        },
        "checkValve" => Element::CheckValve { link },
        "resistor" => {
            let diameter = optional(id, tag, "diameter", Distance)?;
            let zeta = optional(id, tag, "dragFactor", Ratio)?;
            let fixed = delta("pressureLoss")?;
            let resistance = match (zeta, diameter, fixed) {
                (Some(zeta), Some(diameter), None) => Resistance::Drag {
                    zeta,
                    diameter_m: length(id, "diameter", diameter)?,
                },
                (None, None, Some(pressure_loss_pa)) => Resistance::FixedLoss { pressure_loss_pa },
                _ => {
                    return Err(ImportError::new(
                        id,
                        "resistance",
                        "declare dragFactor and diameter, or pressureLoss",
                    ));
                }
            };
            Element::Resistor { link, resistance }
        }
        "controlValve" => Element::Regulator {
            link,
            // GasLib pressureLossIn/Out are fixed terminal drops, without quadratic calibration.
            open_loss: Default::default(),
            limits: active_limits(id, tag, options, inlet_minimum)?,
            differential_bounds_pa: Bounds {
                min: delta("pressureDifferentialMin")?,
                max: delta("pressureDifferentialMax")?,
            },
            pressure_set_pa_abs: optional_pressure(id, tag, "pressureSet", options)?,
            gas_preheater_existing: boolean(id, tag, "gasPreheaterExisting")?,
        },
        "compressorStation" => Element::CompressorStation {
            link,
            limits: active_limits(id, tag, options, inlet_minimum)?,
            fuel_gas_node: tag.attr("fuelGasVertex").map(str::to_owned),
            gas_cooler_existing: boolean(id, tag, "gasCoolerExisting")?,
            equipment: Some(catalog.remove(id).ok_or_else(|| {
                ImportError::new(id, "compressorStation", "matching .cs station is required")
            })?),
        },
        _ => {
            return Err(ImportError::new(
                id,
                "kind",
                format!("unknown connection kind {}", tag.name),
            ));
        }
    })
}

fn active_limits(
    id: &str,
    tag: &Tag,
    options: ReadOptions,
    inlet_minimum: Option<Pressure>,
) -> Result<ActiveLimits, ImportError> {
    let loss = |diameter, drag, fixed| -> Result<_, ImportError> {
        Ok(TerminalLoss {
            diameter_m: optional(id, tag, diameter, Distance)?
                .map(|value| length(id, diameter, value))
                .transpose()?,
            drag_factor: optional(id, tag, drag, Ratio)?,
            pressure_loss_pa: optional(id, tag, fixed, PressureDifference)?,
        })
    };
    Ok(ActiveLimits {
        inlet_loss: loss("diameterIn", "dragFactorIn", "pressureLossIn")?,
        outlet_loss: loss("diameterOut", "dragFactorOut", "pressureLossOut")?,
        inlet_min_pressure_pa_abs: match inlet_minimum {
            Some(minimum) => Some(minimum),
            None => optional_pressure(id, tag, "pressureInMin", options)?,
        },
        outlet_max_pressure_pa_abs: optional_pressure(id, tag, "pressureOutMax", options)?,
        // Gas.xsd controlValveType and compressorStationType default this attribute to 1.
        internal_bypass_required: Some(boolean(id, tag, "internalBypassRequired")?.unwrap_or(true)),
    })
}

pub(super) fn optional_pressure(
    id: &str,
    tag: &Tag,
    field: &str,
    options: ReadOptions,
) -> Result<Option<gazflow_core::units::Pressure>, ImportError> {
    optional(id, tag, field, Quantity::Pressure(options.gauge_atmosphere))?
        .map(|value| pressure(id, field, value))
        .transpose()
}

fn boolean(id: &str, tag: &Tag, field: &str) -> Result<Option<bool>, ImportError> {
    match tag.attr(field) {
        None => Ok(None),
        Some("0" | "false") => Ok(Some(false)),
        Some("1" | "true") => Ok(Some(true)),
        Some(value) => Err(ImportError::new(
            id,
            field,
            format!("invalid boolean {value:?}"),
        )),
    }
}
