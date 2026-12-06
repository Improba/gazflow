//! Full topology preparation and deterministic benchmark commands.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use anyhow::{Context, Result, ensure};
use gazflow_core::{
    gas::{
        composition::Composition,
        eos::{Eos, Gerg2008},
    },
    network::{
        Element, Network, Node, NodeKind, RegulationControl, SimulationConditions,
        StationBypassDirection, StationControl, StationService, StationSetpoint,
        regulation::{LossReference, ServiceControl},
    },
    result::Fingerprint,
    units::{MassFlow, Pressure, ReferenceConditions, Temperature},
};
use gazflow_io::v2::gaslib::{self, FlowDensities, Nomination};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    PublishedFlows,
    SyntheticLightFlow,
}

#[derive(Clone, Copy)]
pub struct Dataset {
    pub name: &'static str,
    nodes: usize,
    /// Pipes, short pipes, valves, resistors, stations, regulators.
    elements: [usize; 6],
    pub cold_budget_ms: f64,
    pub transient_budget_ms: f64,
}

pub const DATASETS: [Dataset; 3] = [
    Dataset {
        name: "GasLib-135",
        nodes: 135,
        elements: [141, 0, 0, 0, 29, 0],
        cold_budget_ms: 10.0,
        transient_budget_ms: 2_000.0,
    },
    Dataset {
        name: "GasLib-582",
        nodes: 582,
        elements: [278, 269, 26, 8, 5, 23],
        cold_budget_ms: 50.0,
        transient_budget_ms: 10_000.0,
    },
    Dataset {
        name: "GasLib-4197",
        nodes: 4197,
        elements: [3537, 343, 426, 28, 12, 120],
        cold_budget_ms: 300.0,
        transient_budget_ms: 120_000.0,
    },
];

#[derive(Debug, Serialize)]
pub struct Inventory {
    pub nodes: usize,
    pub elements: usize,
    pipes: usize,
    short_pipes: usize,
    valves: usize,
    resistors: usize,
    compressor_stations: usize,
    regulators: usize,
}

impl Dataset {
    fn check(&self, network: &Network) -> Result<Inventory> {
        let mut counts = [0; 6];
        for element in &network.elements {
            counts[match element {
                Element::Pipe { .. } => 0,
                Element::ShortPipe { .. } => 1,
                Element::Valve { .. } => 2,
                Element::Resistor { .. } => 3,
                Element::CompressorStation { .. } => 4,
                Element::Regulator { .. } => 5,
                _ => anyhow::bail!("{}: unexpected element {}", self.name, element.link().id),
            }] += 1;
        }
        ensure!(
            network.nodes.len() == self.nodes && counts == self.elements,
            "{}: incomplete topology ({} nodes, counts {:?}, expected {} nodes and {:?})",
            self.name,
            network.nodes.len(),
            counts,
            self.nodes,
            self.elements
        );
        let [
            pipes,
            short_pipes,
            valves,
            resistors,
            compressor_stations,
            regulators,
        ] = counts;
        Ok(Inventory {
            nodes: network.nodes.len(),
            elements: network.elements.len(),
            pipes,
            short_pipes,
            valves,
            resistors,
            compressor_stations,
            regulators,
        })
    }
}

pub struct FullNetwork {
    pub network: Network,
    pub nomination: Option<Nomination>,
    pub conditions: SimulationConditions,
    pub before: Inventory,
    pub after: Inventory,
    pub inputs: BTreeMap<String, Fingerprint>,
    pub density: FlowDensities,
}

impl FullNetwork {
    pub fn load(
        data: &Path,
        dataset: Dataset,
        scenario: Scenario,
        composition: &Composition,
        temperature: Temperature,
    ) -> Result<Self> {
        let net = data.join(format!("{}.net", dataset.name));
        let cs = data.join(format!("{}.cs", dataset.name));
        let mut inputs = BTreeMap::new();
        for path in [&net, &cs] {
            inputs.insert(
                path.file_name().unwrap().to_string_lossy().into(),
                Fingerprint::from_bytes(&fs::read(path)?),
            );
        }
        let source = gaslib::load_network(&net, Some(&cs))?;
        let before = dataset.check(&source.network)?;
        let reference = ReferenceConditions::default();
        let normal_density = Gerg2008
            .evaluate(reference.pressure_pa, reference.temperature_k, composition)?
            .values
            .density_kg_m3;
        let density = FlowDensities {
            common_kg_m3: Some(normal_density),
            by_id_kg_m3: source
                .network
                .gas_sources
                .keys()
                .map(|name| (name.clone(), normal_density))
                .collect(),
        };
        let mut network = source.to_mass_flow_network(&density)?;
        let after = dataset.check(&network)?;
        ensure!(
            source
                .network
                .elements
                .iter()
                .map(|e| &e.link().id)
                .eq(network.elements.iter().map(|e| &e.link().id)),
            "{}: SI conversion changed element identities",
            dataset.name
        );
        ensure!(
            source
                .network
                .nodes
                .iter()
                .map(|n| &n.id)
                .eq(network.nodes.iter().map(|n| &n.id)),
            "{}: SI conversion changed node identities",
            dataset.name
        );

        let nomination = if scenario == Scenario::PublishedFlows {
            let relative = match dataset.name {
                "GasLib-582" => "Nominations-582-v2-20211129/nomination_mild_618.scn",
                "GasLib-4197" => "Nominations-4197-v1-20220119/nomination_hot_2476.scn",
                _ => "GasLib-135.scn",
            };
            let path = data.join(relative);
            inputs.insert(
                path.file_name().unwrap().to_string_lossy().into(),
                Fingerprint::from_bytes(&fs::read(&path)?),
            );
            Some(gaslib::load_nomination(&path, &network)?)
        } else {
            None
        };
        let mut conditions = SimulationConditions::default();
        configure_elements(dataset, scenario, &network, &mut conditions, temperature)?;
        if scenario == Scenario::SyntheticLightFlow && dataset.name == "GasLib-4197" {
            synthetic_regulator_references(&mut network, &conditions)?;
        }
        let supplied_flows = nomination
            .as_ref()
            .map(|nomination| nomination.to_mass_flows(&network, &density))
            .transpose()?;
        if let Some(flows) = &supplied_flows {
            for (id, flow) in flows {
                let rate = flow
                    .fixed_kg_s
                    .or_else(|| {
                        let lo = flow.bounds_kg_s.min?.kg_per_second();
                        let hi = flow.bounds_kg_s.max?.kg_per_second();
                        MassFlow::from_kg_per_second(0.5 * (lo + hi)).ok()
                    })
                    .with_context(|| {
                        format!("{id}: nomination requires a fixed flow or two finite flow bounds")
                    })?;
                conditions.mass_injection_kg_s.insert(id.clone(), rate);
            }
        }
        for component in components(&network, &conditions) {
            let anchor = component
                .iter()
                .min_by_key(|&index| {
                    let node = &network.nodes[*index];
                    (
                        dataset.name == "GasLib-582" && node.id != "source_14",
                        node.kind != NodeKind::Entry,
                        node.id.as_str(),
                    )
                })
                .expect("nonempty component");
            let node = &network.nodes[*anchor];
            let target = if node.id == "source_14" && dataset.name == "GasLib-582" {
                node.pressure_bounds_pa_abs
                    .max
                    .map_or(6_000_000.0, Pressure::pascals)
            } else {
                6_000_000.0
            };
            let signed_pressure = nominal_pressure(node, nomination.as_ref(), target)?;
            conditions
                .pressure_pa_abs
                .insert(node.id.clone(), signed_pressure);
            conditions.mass_injection_kg_s.remove(&node.id);
            if scenario == Scenario::SyntheticLightFlow {
                for &index in &component {
                    let sink = &network.nodes[index];
                    if index != *anchor && sink.kind == NodeKind::Exit {
                        conditions
                            .mass_injection_kg_s
                            .insert(sink.id.clone(), MassFlow::from_kg_per_second(-0.02)?);
                    }
                }
            }
        }
        if scenario == Scenario::SyntheticLightFlow && dataset.name == "GasLib-582" {
            let second_source = network
                .nodes
                .iter()
                .filter(|node| {
                    node.kind == NodeKind::Entry
                        && !conditions.pressure_pa_abs.contains_key(&node.id)
                })
                .min_by_key(|node| node.id.as_str())
                .context("GasLib-582 requires a second light-flow source")?;
            conditions.mass_injection_kg_s.insert(
                second_source.id.clone(),
                MassFlow::from_kg_per_second(0.02)?,
            );
        }
        network.validate_simulation(&conditions)?;
        Ok(Self {
            network,
            nomination,
            conditions,
            before,
            after,
            inputs,
            density,
        })
    }
}

fn synthetic_regulator_references(
    network: &mut Network,
    conditions: &SimulationConditions,
) -> Result<()> {
    for element in &mut network.elements {
        let Element::Regulator {
            link,
            limits,
            open_loss,
            ..
        } = element
        else {
            continue;
        };
        if !matches!(
            conditions.regulation.get(&link.id),
            Some(RegulationControl::InService(_))
        ) {
            continue;
        }
        for (loss, reference) in [
            (limits.inlet_loss, &mut open_loss.inlet_reference),
            (limits.outlet_loss, &mut open_loss.outlet_reference),
        ] {
            if loss.pressure_loss_pa.is_some_and(|pa| pa > 0.0) && reference.is_none() {
                let max_flow = link
                    .mass_flow_bounds_kg_s
                    .max
                    .filter(|flow| flow.kg_per_second() > 0.0)
                    .with_context(|| {
                        format!("{}: missing positive synthetic flow reference", link.id)
                    })?;
                *reference = Some(LossReference {
                    mass_flow_kg_s: max_flow,
                    source: "D14 synthetic loss datum at the declared maximum flow".into(),
                });
            }
        }
    }
    Ok(())
}

fn nominal_pressure(
    node: &Node,
    nomination: Option<&Nomination>,
    target_pa: f64,
) -> Result<Pressure> {
    let contract = nomination.and_then(|scenario| scenario.boundaries.get(&node.id));
    let lower = node
        .pressure_bounds_pa_abs
        .min
        .into_iter()
        .chain(contract.and_then(|b| b.pressure_bounds_pa_abs.min))
        .map(Pressure::pascals)
        .reduce(f64::max)
        .unwrap_or(100_000.0);
    let upper = node
        .pressure_bounds_pa_abs
        .max
        .into_iter()
        .chain(contract.and_then(|b| b.pressure_bounds_pa_abs.max))
        .map(Pressure::pascals)
        .reduce(f64::min)
        .unwrap_or(10_000_000.0);
    ensure!(
        lower.is_finite() && upper.is_finite() && lower <= upper,
        "{}: contradictory pressure boundaries",
        node.id
    );
    Ok(Pressure::from_pascals(target_pa.clamp(lower, upper))?)
}

fn configure_elements(
    dataset: Dataset,
    scenario: Scenario,
    network: &Network,
    conditions: &mut SimulationConditions,
    temperature: Temperature,
) -> Result<()> {
    let synthetic_582 = dataset.name == "GasLib-582" && scenario == Scenario::SyntheticLightFlow;
    // The published-flow 582 scenario uses the A-H1 cuts with five running stations.
    // The light-flow scenario instead opens their external bypasses.
    if synthetic_582 {
        conditions
            .closed_elements
            .extend(["controlValve_1", "controlValve_2"].map(str::to_owned));
    } else if dataset.name == "GasLib-582" {
        conditions.closed_elements.extend(
            [
                "valve_1",
                "valve_9",
                "valve_10",
                "valve_20",
                "valve_25",
                "controlValve_1",
            ]
            .map(str::to_owned),
        );
    }
    if dataset.name == "GasLib-4197" {
        // Published group dG_11, decision dG_11_d_1. It removes the
        // lossless path parallel to compressor station 10 without deleting arcs.
        conditions
            .closed_elements
            .extend(["valve_425", "valve_427"].map(str::to_owned));
        conditions.bypass_directions.insert(
            "compressorStation_10".into(),
            StationBypassDirection::Forward,
        );
    }
    for element in &network.elements {
        let link = element.link();
        match element {
            Element::CompressorStation {
                limits, equipment, ..
            } => {
                let command = if synthetic_582 && limits.internal_bypass_required != Some(true) {
                    conditions.closed_elements.insert(link.id.clone());
                    StationControl::Stopped
                } else if limits.internal_bypass_required == Some(true)
                    && (dataset.name != "GasLib-582" || synthetic_582)
                {
                    StationControl::ForcedBypass
                } else {
                    let equipment = equipment
                        .as_ref()
                        .with_context(|| format!("{}: missing station equipment", link.id))?;
                    let configuration = if dataset.name == "GasLib-582" {
                        let expected = if link.id == "compressorStation_5" {
                            "config_2"
                        } else {
                            "config_1"
                        };
                        equipment.configurations.iter().find(|c| c.id == expected)
                    } else {
                        equipment.configurations.iter().min_by_key(|c| {
                            (
                                c.stages
                                    .iter()
                                    .map(|s| s.parallel_units.len())
                                    .sum::<usize>(),
                                c.id.as_str(),
                            )
                        })
                    }
                    .with_context(|| format!("{}: no station configuration", link.id))?;
                    StationControl::InService(StationService {
                        configuration_id: configuration.id.clone(),
                        load_sharing: None,
                        setpoint: if dataset.name == "GasLib-582" {
                            StationSetpoint::OutletPressurePaAbs {
                                value: Pressure::from_bar_abs(55.0)?,
                            }
                        } else {
                            StationSetpoint::PressureRatio { value: 1.05 }
                        },
                        ambient_temperature_k: Some(temperature),
                        fuel_lhv_j_kg: None,
                        electric_efficiency: BTreeMap::new(),
                        fixed_machine_speed_per_s: BTreeMap::new(),
                        cooler_setpoint_k: None,
                        ramp_fraction: None,
                    })
                };
                conditions.stations.insert(link.id.clone(), command);
            }
            Element::Regulator {
                limits,
                pressure_set_pa_abs,
                ..
            } => {
                if conditions.closed_elements.contains(&link.id) {
                    conditions
                        .regulation
                        .insert(link.id.clone(), RegulationControl::ForcedClosed);
                    continue;
                }
                let command = if pressure_set_pa_abs.is_some()
                    || limits.internal_bypass_required != Some(true)
                    || (dataset.name == "GasLib-4197" && link.id == "controlValve_8")
                {
                    let setpoint = pressure_set_pa_abs
                        .or_else(|| {
                            if dataset.name == "GasLib-582" {
                                None
                            } else {
                                limits.outlet_max_pressure_pa_abs
                            }
                        })
                        .unwrap_or(Pressure::from_bar_abs(35.0)?);
                    RegulationControl::InService(ServiceControl {
                        pressure_setpoint_pa_abs: Some(setpoint),
                        ..Default::default()
                    })
                } else {
                    RegulationControl::ForcedBypass
                };
                conditions.regulation.insert(link.id.clone(), command);
            }
            _ => {}
        }
    }
    Ok(())
}

fn components(network: &Network, conditions: &SimulationConditions) -> Vec<Vec<usize>> {
    let index: BTreeMap<_, _> = network
        .nodes
        .iter()
        .enumerate()
        .map(|(i, node)| (node.id.as_str(), i))
        .collect();
    let mut adjacency = vec![vec![]; network.nodes.len()];
    for element in &network.elements {
        let link = element.link();
        if conditions.closed_elements.contains(&link.id) {
            continue;
        }
        let [a, b] = [index[link.from.as_str()], index[link.to.as_str()]];
        adjacency[a].push(b);
        adjacency[b].push(a);
    }
    let mut pending: BTreeSet<_> = (0..network.nodes.len()).collect();
    let mut components = Vec::new();
    while let Some(root) = pending.pop_first() {
        let mut component = Vec::new();
        let mut stack = vec![root];
        while let Some(i) = stack.pop() {
            component.push(i);
            stack.extend(adjacency[i].iter().copied().filter(|j| pending.remove(j)));
        }
        components.push(component);
    }
    components
}
