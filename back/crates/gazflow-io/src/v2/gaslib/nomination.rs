use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use gazflow_core::{
    network::{Bounds, Element, GasSource, Network, SimulationConditions},
    units::{MassFlow, NormalVolumeFlow, Pressure, ReferenceConditions, Temperature},
};
use serde::{Deserialize, Serialize};

use crate::v2::ImportError;

use super::{
    FlowUnit, ReadOptions,
    flow::{DeclaredFlow, DensityContext, FlowDensities, check_bounds},
    network::{optional_pressure, source_gas},
    units::{Quantity, amount, optional, pressure, temperature},
    xml,
};

/// Nominations GasLib, avec consignes de débit distinguées des enveloppes.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Nomination {
    pub id: String,
    /// GasLib Scenario.xsd, scenarioProbabilityType: probability of occurrence in [0,1].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub probability: Option<f64>,
    pub boundaries: BTreeMap<String, BoundaryNomination>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pipes: BTreeMap<String, PipeNomination>,
    /// Recorded scenario metadata, independent of the gas temperature used for a solve.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scenario_temperature_k: Option<Temperature>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambient_temperature_k: Option<Temperature>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soil_temperature_k: Option<Temperature>,
}

/// Données propres à une conduite et fournies par la nomination.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PipeNomination {
    pub soil_temperature_k: Option<Temperature>,
    pub contract_pressure_max_pa_abs: Option<Pressure>,
    pub physical_pressure_max_pa_abs: Option<Pressure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryDirection {
    Entry,
    Exit,
}

impl BoundaryDirection {
    fn sign(self) -> f64 {
        match self {
            Self::Entry => 1.0,
            Self::Exit => -1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BoundaryNomination {
    pub direction: BoundaryDirection,
    pub flow_bounds: Bounds<DeclaredFlow>,
    /// Présent si la source impose ce débit par deux bornes identiques ou `bound="both"`.
    pub fixed_flow: Option<DeclaredFlow>,
    pub pressure_bounds_pa_abs: Bounds<Pressure>,
    pub contract_pressure_bounds_pa_abs: Bounds<Pressure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gas: Option<GasSource>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct MassFlowNomination {
    pub bounds_kg_s: Bounds<MassFlow>,
    pub fixed_kg_s: Option<MassFlow>,
}

impl Nomination {
    /// Associe la nomination à un réseau explicite, sans sélectionner un fichier ou modifier les ancres.
    pub fn validate_network(&self, network: &Network) -> Result<(), ImportError> {
        let ids: BTreeSet<_> = network.nodes.iter().map(|node| node.id.as_str()).collect();
        for id in self.boundaries.keys() {
            if !ids.contains(id.as_str()) {
                return Err(ImportError::new(
                    id,
                    "nomination",
                    format!("unknown node in scenario {}", self.id),
                ));
            }
        }
        if !self.pipes.is_empty() {
            let pipe_ids: BTreeSet<_> = network
                .elements
                .iter()
                .filter_map(|element| match element {
                    Element::Pipe { link, .. } => Some(link.id.as_str()),
                    _ => None,
                })
                .collect();
            for id in self.pipes.keys() {
                if !pipe_ids.contains(id.as_str()) {
                    return Err(ImportError::new(
                        id,
                        "nomination",
                        format!("unknown pipe in scenario {}", self.id),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Convertit la nomination vers les injections massiques; les soutirages sont négatifs.
    pub fn to_mass_flows(
        &self,
        network: &Network,
        densities: &FlowDensities,
    ) -> Result<BTreeMap<String, MassFlowNomination>, ImportError> {
        self.validate_network(network)?;
        let density = self.density_context(network, densities);
        self.boundaries
            .iter()
            .map(|(id, boundary)| {
                let sign = boundary.direction.sign();
                let convert = |flow: Option<DeclaredFlow>| -> Result<_, ImportError> {
                    flow.map(|flow| flow.to_mass_flow(id, "flow", sign, &density))
                        .transpose()
                };
                let min = convert(boundary.flow_bounds.min)?;
                let max = convert(boundary.flow_bounds.max)?;
                let bounds_kg_s = if sign > 0.0 {
                    Bounds { min, max }
                } else {
                    Bounds { min: max, max: min }
                };
                Ok((
                    id.clone(),
                    MassFlowNomination {
                        bounds_kg_s,
                        fixed_kg_s: convert(boundary.fixed_flow)?,
                    },
                ))
            })
            .collect()
    }

    fn density_context<'a>(
        &'a self,
        network: &'a Network,
        densities: &'a FlowDensities,
    ) -> DensityContext<'a> {
        let given = self
            .boundaries
            .iter()
            .filter_map(|(id, boundary)| {
                boundary
                    .gas
                    .as_ref()
                    .and_then(|gas| gas.normal_density_kg_m3)
                    .map(|rho| (id.as_str(), rho))
            })
            .collect();
        DensityContext::with_nomination(network, densities, given)
    }

    /// Convert the nominated rates and intersect pressure limits on a study-specific network.
    pub fn to_nova_study(
        &self,
        network: &Network,
        densities: &FlowDensities,
        anchor_id: &str,
    ) -> Result<(Network, gazflow_core::nova::verify::Nomination), ImportError> {
        use gazflow_core::nova::verify::{NominatedBoundary, Nomination as Study};

        let flows = self.to_mass_flows(network, densities)?;
        if !self.boundaries.contains_key(anchor_id) {
            return Err(ImportError::new(
                anchor_id,
                "verification_pressure_node",
                "missing nominated boundary",
            ));
        }
        let mut boundaries = BTreeMap::new();
        for (id, source) in &self.boundaries {
            let declared = source.pressure_bounds_pa_abs;
            let contractual = source.contract_pressure_bounds_pa_abs;
            let by_pressure = |a: &Pressure, b: &Pressure| a.pascals().total_cmp(&b.pascals());
            let min = [declared.min, contractual.min]
                .into_iter()
                .flatten()
                .max_by(by_pressure);
            let max = [declared.max, contractual.max]
                .into_iter()
                .flatten()
                .min_by(by_pressure);
            if min
                .zip(max)
                .is_some_and(|(lo, hi)| lo.pascals() > hi.pascals())
            {
                return Err(ImportError::new(
                    id,
                    "pressure",
                    "empty intersection of nominated and contractual pressure bounds",
                ));
            }
            let injection_kg_s = flows[id].bounds_kg_s;
            if injection_kg_s.is_empty() {
                return Err(ImportError::new(
                    id,
                    "flow",
                    "NoVa requires a nominated rate or a rate bound",
                ));
            }
            boundaries.insert(
                id.clone(),
                NominatedBoundary {
                    injection_kg_s,
                    pressure_pa_abs: Bounds { min, max },
                },
            );
        }
        let mut study_network = network.clone();
        for element in &mut study_network.elements {
            if let Element::Pipe {
                link,
                pressure_max_pa_abs,
                ..
            } = element
                && let Some(limits) = self.pipes.get(&link.id)
            {
                *pressure_max_pa_abs = [
                    *pressure_max_pa_abs,
                    limits.contract_pressure_max_pa_abs,
                    limits.physical_pressure_max_pa_abs,
                ]
                .into_iter()
                .flatten()
                .min_by(|a, b| a.pascals().total_cmp(&b.pascals()));
            }
        }
        Ok((
            study_network,
            Study {
                anchor_id: anchor_id.into(),
                boundaries,
            },
        ))
    }

    /// Assemble uniquement les consignes explicites. Un soutirage volumique sans
    /// densité déclarée reste exprimé en volume normal pour le calcul de qualité.
    pub fn to_simulation_conditions(
        &self,
        network: &Network,
        densities: &FlowDensities,
        pressure_pa_abs: BTreeMap<String, Pressure>,
    ) -> Result<SimulationConditions, ImportError> {
        self.validate_network(network)?;
        let density = self.density_context(network, densities);
        let mut conditions = SimulationConditions {
            pressure_pa_abs,
            ..SimulationConditions::default()
        };
        for (id, boundary) in &self.boundaries {
            if let Some(flow) = boundary.fixed_flow {
                if boundary.direction == BoundaryDirection::Exit
                    && let Some(volume) = flow.normal_m3_s()
                    && density.optional(id, "flow")?.is_none()
                {
                    let volume = NormalVolumeFlow::from_cubic_metres_per_second(
                        -volume,
                        ReferenceConditions::default(),
                    )
                    .map_err(|why| ImportError::new(id, "flow", why.to_string()))?;
                    conditions.normal_volume_flow.insert(id.clone(), volume);
                } else {
                    let mass = flow.to_mass_flow(id, "flow", boundary.direction.sign(), &density)?;
                    conditions.mass_injection_kg_s.insert(id.clone(), mass);
                }
            } else if !boundary.flow_bounds.is_empty() {
                return Err(ImportError::new(
                    id,
                    "flow",
                    "simulation requires a fixed flow rather than bounds",
                ));
            }
        }
        network.validate_simulation(&conditions)?;
        Ok(conditions)
    }
}

/// Charge le fichier `.scn` explicitement donné et vérifie les références de nœuds.
pub fn load_nomination(path: &Path, network: &Network) -> Result<Nomination, ImportError> {
    load_nomination_with_options(path, network, ReadOptions::benchmark())
}

/// Variante avec référence explicite pour les pressions relatives.
pub fn load_nomination_with_options(
    path: &Path,
    network: &Network,
    options: ReadOptions,
) -> Result<Nomination, ImportError> {
    let nomination = parse_nomination_with_options(&xml::read(path)?, options)?;
    nomination.validate_network(network)?;
    Ok(nomination)
}

/// Lit une nomination sans créer de pression de référence ou interpoler les bornes.
pub fn parse_nomination(text: &str) -> Result<Nomination, ImportError> {
    parse_nomination_with_options(text, ReadOptions::benchmark())
}

/// Variante en mémoire avec référence explicite pour les pressions relatives.
pub fn parse_nomination_with_options(
    text: &str,
    options: ReadOptions,
) -> Result<Nomination, ImportError> {
    let root = xml::parse(text, "boundaryValue")?;
    let scenario = root.required_child("boundaryValue", "scenario")?;
    let id = scenario.required_attr("scenario", "id")?;
    let mut boundaries = BTreeMap::new();
    let mut pipes = BTreeMap::new();
    let scenario_temperature = |field| {
        optional(id, scenario, field, Quantity::Temperature)?
            .map(|value| temperature(id, field, value))
            .transpose()
    };
    let soil_temperature_k = scenario_temperature("soilTemperature")?;
    let scenario_temperature_k = scenario_temperature("scenarioTemperature")?;
    let ambient_temperature_k = scenario_temperature("ambientTemperature")?;
    let contract_date = scenario
        .child(id, "contractDate")?
        .map(|tag| tag.required_attr(id, "value").map(str::to_owned))
        .transpose()?;
    let probability = optional(id, scenario, "scenarioProbability", Quantity::Ratio)?;
    if probability.is_some_and(|p| !(0.0..=1.0).contains(&p)) {
        return Err(ImportError::new(
            id,
            "scenarioProbability",
            "probability outside [0,1]",
        ));
    }
    for tag in &scenario.children {
        if matches!(
            tag.name.as_str(),
            "soilTemperature"
                | "scenarioProbability"
                | "scenarioTemperature"
                | "ambientTemperature"
                | "contractDate"
        ) {
            continue;
        }
        if tag.name == "pipe" {
            let pipe_id = tag.required_attr(id, "id")?;
            let temperature = |field| -> Result<_, ImportError> {
                optional(pipe_id, tag, field, Quantity::Temperature)?
                    .map(|value| temperature(pipe_id, field, value))
                    .transpose()
            };
            let max_pressure = |field| -> Result<_, ImportError> {
                optional_pressure(pipe_id, tag, field, options)
            };
            for field in &tag.children {
                if !matches!(
                    field.name.as_str(),
                    "soilTemperature" | "contractPressureMax" | "physicalPressureMax"
                ) {
                    return Err(ImportError::new(
                        pipe_id,
                        &field.name,
                        "unsupported pipe scenario quantity",
                    ));
                }
            }
            let nomination = PipeNomination {
                soil_temperature_k: temperature("soilTemperature")?,
                contract_pressure_max_pa_abs: max_pressure("contractPressureMax")?,
                physical_pressure_max_pa_abs: max_pressure("physicalPressureMax")?,
            };
            if pipes.insert(pipe_id.into(), nomination).is_some() {
                return Err(ImportError::new(pipe_id, "id", "duplicate scenario pipe"));
            }
            continue;
        }
        if tag.name != "node" {
            return Err(ImportError::new(
                id,
                "scenario",
                format!("unexpected {}", tag.name),
            ));
        }
        let node = tag.required_attr(id, "id")?;
        let direction = match tag.required_attr(node, "type")? {
            "entry" => BoundaryDirection::Entry,
            "exit" => BoundaryDirection::Exit,
            value => {
                return Err(ImportError::new(
                    node,
                    "type",
                    format!("unknown boundary direction {value:?}"),
                ));
            }
        };
        let mut boundary = BoundaryNomination {
            direction,
            flow_bounds: Bounds::default(),
            fixed_flow: None,
            pressure_bounds_pa_abs: Bounds::default(),
            contract_pressure_bounds_pa_abs: Bounds::default(),
            gas: None,
        };
        let mut gas_properties = false;
        for value in &tag.children {
            let field = &value.name;
            match field.as_str() {
                "flow" | "power" => {
                    let default_unit = if field == "flow" {
                        FlowUnit::CubicMetresPerSecond
                    } else {
                        FlowUnit::Kilowatts
                    };
                    let flow = DeclaredFlow::from_tag(node, field, value, default_unit)?;
                    set_bound(
                        node,
                        field,
                        &mut boundary.flow_bounds,
                        value.required_attr(node, "bound")?,
                        flow,
                    )?;
                }
                "pressure" | "contractPressure" | "contractPressureMin" | "contractPressureMax" => {
                    let bounds = if field == "pressure" {
                        &mut boundary.pressure_bounds_pa_abs
                    } else {
                        &mut boundary.contract_pressure_bounds_pa_abs
                    };
                    let bound = match field.as_str() {
                        "contractPressureMin" => "lower",
                        "contractPressureMax" => "upper",
                        _ => value.required_attr(node, "bound")?,
                    };
                    let pa = pressure(
                        node,
                        field,
                        amount(
                            node,
                            field,
                            value,
                            Quantity::Pressure(options.gauge_atmosphere),
                        )?,
                    )?;
                    set_bound(node, field, bounds, bound, pa)?;
                }
                "gasTemperature"
                | "calorificValue"
                | "normDensity"
                | "coefficient-A-heatCapacity"
                | "coefficient-B-heatCapacity"
                | "coefficient-C-heatCapacity"
                | "molarMass"
                | "pseudocriticalPressure"
                | "pseudocriticalTemperature" => gas_properties = true,
                _ => {
                    return Err(ImportError::new(
                        node,
                        field,
                        "unsupported scenario quantity",
                    ));
                }
            }
        }
        if gas_properties {
            boundary.gas = Some(source_gas(node, tag, options)?);
        }
        check_bounds(node, "flow", boundary.flow_bounds)?;
        for (field, bounds) in [
            ("pressure", boundary.pressure_bounds_pa_abs),
            ("contractPressure", boundary.contract_pressure_bounds_pa_abs),
        ] {
            if let (Some(min), Some(max)) = (bounds.min, bounds.max)
                && min > max
            {
                return Err(ImportError::new(node, field, "minimum exceeds maximum"));
            }
        }
        if let (Some(min), Some(max)) = (boundary.flow_bounds.min, boundary.flow_bounds.max)
            && min.equivalent(max)
        {
            boundary.fixed_flow = Some(min);
        }
        if boundaries.insert(node.into(), boundary).is_some() {
            return Err(ImportError::new(node, "id", "duplicate scenario boundary"));
        }
    }
    Ok(Nomination {
        id: id.into(),
        probability,
        boundaries,
        pipes,
        scenario_temperature_k,
        ambient_temperature_k,
        contract_date,
        soil_temperature_k,
    })
}

fn set_bound<T: Copy>(
    id: &str,
    field: &str,
    bounds: &mut Bounds<T>,
    bound: &str,
    value: T,
) -> Result<(), ImportError> {
    match bound {
        "lower" if bounds.min.is_none() => bounds.min = Some(value),
        "upper" if bounds.max.is_none() => bounds.max = Some(value),
        "both" if bounds.is_empty() => {
            *bounds = Bounds {
                min: Some(value),
                max: Some(value),
            }
        }
        "lower" | "upper" | "both" => {
            return Err(ImportError::new(
                id,
                field,
                format!("duplicate bound {bound}"),
            ));
        }
        _ => {
            return Err(ImportError::new(
                id,
                field,
                format!("unknown bound {bound}"),
            ));
        }
    }
    Ok(())
}
