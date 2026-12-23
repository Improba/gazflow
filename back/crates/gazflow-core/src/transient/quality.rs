//! Coupling the conservative hydraulic quadrature to plug flow in mass coordinates.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    elements::pipe::{IsothermalGas, cross_section},
    gas::composition::Composition,
    network::{Element, Network},
    options::SolverOptions,
    quality::{
        Basis, Constituents, GlobalGasResult, GlobalGasSet, LocalComposition, NodeQuality,
        QualityInput,
        batches::{Batch, BatchColumn},
        table_basis,
        transport::{
            FuelWithdrawal, ThermalTransportBalance, TransportBalance, TransportFlows,
            TransportState,
        },
    },
    steady::{SteadyConfig, SteadyResult},
    units::{Pressure, ReferenceConditions, Temperature},
};

use super::{
    PipePointState, TransientState,
    thermal::{self, TransientThermalResult},
};

/// Restartable parcel history at an accepted hydraulic instant.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransientQualityState {
    pub transport: TransportState,
    /// Realized endpoint, boundary and fuel rates for the oldest TR-BDF2 quadrature term.
    pub flows: TransportFlows,
    /// Realized station discharge temperatures at the saved hydraulic instant.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub station_discharge_temperature_k: BTreeMap<String, Temperature>,
    /// Mean pressure rates over the last accepted thermal step, to predict the next one.
    /// Absent before the first step: the pressures are then predicted constant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressure_rates: Option<PressureRates>,
    /// Signed stock uncertainty from the accepted discrete integration.
    pub pipe_linepack_error_kg: BTreeMap<String, f64>,
}

/// Pressure rates at fixed position, in Pa/s, per hydraulic cell and per node.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PressureRates {
    pub cells_pa_s: BTreeMap<String, Vec<f64>>,
    pub nodes_pa_s: BTreeMap<String, f64>,
}

/// Integrated constituent balance and quality at the end of the accepted interval.
#[derive(Clone, Debug, Serialize)]
pub struct TransientQualityResult {
    pub balance: TransportBalance,
    pub node_properties: BTreeMap<String, NodeQuality>,
    /// Mixture properties at each node when the gas is described by global properties.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_gas: Option<GlobalGasResult>,
    /// Stored parcel mass minus hydraulic linepack, by pipe, in kilograms.
    pub pipe_linepack_error_kg: BTreeMap<String, f64>,
}

pub(crate) struct GasField<'a> {
    pub nodes: &'a BTreeMap<String, Composition>,
    pub elements: BTreeMap<String, Vec<LocalGas>>,
}

pub(crate) struct LocalGas {
    pub composition: LocalComposition,
    pub temperature: Temperature,
}

/// Masses molaires des cases de composition : celles des sources en gaz décrit par grandeurs
/// globales, celles de GERG-2008 sinon.
pub(crate) fn constituents(config: &SteadyConfig<'_>) -> Constituents {
    config
        .source_gas
        .map_or(Constituents::Gerg, |gas| gas.constituents())
}

/// Normal density of the local mixture, as in the stationary conversion of normal volumes.
pub(super) fn normal_density(
    id: &str,
    config: &SteadyConfig<'_>,
    global: Option<&GlobalGasSet>,
    reference: ReferenceConditions,
    composition: &Composition,
) -> Result<f64, String> {
    crate::quality::volume_density(id, config, global, reference, composition)
}

pub(super) fn tracks_parcels(config: &SteadyConfig<'_>) -> bool {
    config.quality.is_some() || config.thermal.is_some()
}

fn local_composition(
    config: &SteadyConfig<'_>,
    mixture: Composition,
) -> Result<LocalComposition, String> {
    let table_fractions = config
        .table
        .map(|(table, base)| {
            if &mixture == config.composition {
                Ok(base.to_vec())
            } else {
                table_basis::fractions(&table.specification().sources, &mixture)
            }
        })
        .transpose()
        .map_err(str::to_owned)?;
    Ok(LocalComposition {
        mixture,
        table_fractions,
    })
}

pub(super) fn initial_pipe_gas<'a>(
    config: &'a SteadyConfig<'a>,
    local: &'a LocalComposition,
    temperature: Temperature,
) -> Result<IsothermalGas<'a, dyn crate::gas::eos::Eos + Sync + 'a>, String> {
    let mut gas = IsothermalGas::new(config.eos, &local.mixture, temperature);
    if let Some((table, _)) = config.table {
        gas = gas
            .with_table(
                table,
                local.table_fractions.as_deref().expect("table weights"),
            )
            .map_err(|why| why.to_string())?;
    }
    Ok(gas)
}

pub(super) fn stationary_pipe_mixture(
    config: &SteadyConfig<'_>,
    stationary: &SteadyResult,
    id: &str,
) -> Result<LocalComposition, String> {
    let mixture = stationary
        .quality
        .as_ref()
        .and_then(|quality| quality.element_composition.get(id))
        .copied()
        .unwrap_or(stationary.closure.composition);
    local_composition(config, mixture)
}

pub(super) fn cell_stocks(state: &TransientState, element: &Element) -> Result<Vec<f64>, String> {
    let Element::Pipe {
        link,
        length_m,
        diameter_m,
        ..
    } = element
    else {
        unreachable!("linepack is defined only for pipes");
    };
    let id = &link.id;
    let points = state
        .pipes
        .get(id)
        .filter(|points| points.len() >= 2)
        .ok_or_else(|| format!("{id}: missing pipe state"))?;
    let densities = state
        .pipe_cell_density_kg_m3
        .get(id)
        .filter(|densities| densities.len() + 1 == points.len())
        .ok_or_else(|| format!("{id}: missing cell-side densities for quality"))?;
    let volume = cross_section(diameter_m.metres()) * (length_m.metres() / densities.len() as f64);
    densities
        .iter()
        .map(|&[left, right]| {
            let mass = volume * (0.5 * left + 0.5 * right);
            if left.is_finite()
                && right.is_finite()
                && left > 0.
                && right > 0.
                && mass.is_finite()
                && mass > 0.
            {
                Ok(mass)
            } else {
                Err(format!("{id}: invalid cell density or linepack"))
            }
        })
        .collect()
}

/// Mean flows over a span of the step, at the ports of every element and inside the pipes.
#[derive(Clone)]
pub(super) struct SpanFlows {
    pub ports: TransportFlows,
    /// Flow at every point of each pipe, in kg/s.
    points_kg_s: BTreeMap<String, Vec<f64>>,
}

impl SpanFlows {
    pub fn new(state: &TransientState, ports: &TransportFlows) -> Self {
        let points_kg_s = state
            .pipes
            .iter()
            .map(|(id, points)| {
                (id.clone(), points.iter().map(|point| point.mass_flow_kg_s).collect())
            })
            .collect();
        Self { ports: ports.clone(), points_kg_s }
    }

    /// Weighted sum of flows of the same network. Every balance is linear in the flows, so
    /// weights of sum one keep them.
    pub fn combine(terms: &[(f64, &Self)]) -> Self {
        fn add(sum: &mut BTreeMap<String, f64>, weight: f64, values: &BTreeMap<String, f64>) {
            for (id, value) in values {
                *sum.entry(id.clone()).or_default() += weight * value;
            }
        }
        let mut ports = TransportFlows::default();
        let mut points_kg_s = BTreeMap::<String, Vec<f64>>::new();
        for &(weight, term) in terms {
            for (id, &[from, to]) in &term.ports.element_ports_kg_s {
                let sum = ports.element_ports_kg_s.entry(id.clone()).or_default();
                sum[0] += weight * from;
                sum[1] += weight * to;
            }
            add(&mut ports.external_kg_s, weight, &term.ports.external_kg_s);
            for (id, fuel) in &term.ports.fuel_kg_s {
                ports
                    .fuel_kg_s
                    .entry(id.clone())
                    .or_insert_with(|| FuelWithdrawal {
                        node_id: fuel.node_id.clone(),
                        mass_flow_kg_s: 0.0,
                    })
                    .mass_flow_kg_s += weight * fuel.mass_flow_kg_s;
            }
            ports.relative_mass_balance_tolerance = ports
                .relative_mass_balance_tolerance
                .max(term.ports.relative_mass_balance_tolerance);
            ports.absolute_mass_balance_tolerance_kg_s = ports
                .absolute_mass_balance_tolerance_kg_s
                .max(term.ports.absolute_mass_balance_tolerance_kg_s);
            for (id, points) in &term.points_kg_s {
                let sum = points_kg_s
                    .entry(id.clone())
                    .or_insert_with(|| vec![0.0; points.len()]);
                for (total, value) in sum.iter_mut().zip(points) {
                    *total += weight * value;
                }
            }
        }
        Self { ports, points_kg_s }
    }
}

/// Gas inventory predicted inside a step, before its hydraulic solution is known.
pub(super) struct Prediction {
    transport: TransportState,
    /// Mean flows and duration that lead from the accepted parcels to this inventory.
    pub flows: SpanFlows,
    seconds: f64,
    cell_mass_kg: BTreeMap<String, Vec<f64>>,
    /// Predicted cell pressures of a thermal study, needed to read temperatures from enthalpies.
    cell_pressure: BTreeMap<String, Vec<Pressure>>,
}

impl Prediction {
    /// Follows a small correction of the flows without moving all the parcels again: the gas
    /// received or given at each pipe end changes, with the composition already found there.
    pub fn correct(&mut self, flows: &SpanFlows) -> Result<(), String> {
        for (id, points) in &flows.points_kg_s {
            let shift: Vec<_> = points
                .iter()
                .zip(&self.flows.points_kg_s[id])
                .map(|(now, before)| (now - before) * self.seconds)
                .collect();
            let cells = self.cell_mass_kg.get_mut(id).expect("predicted pipe");
            for (mass, ports) in cells.iter_mut().zip(shift.windows(2)) {
                *mass += ports[0] - ports[1];
                if !(mass.is_finite() && *mass > 0.0) {
                    return Err(format!("{id}: predicted cell stock is not positive"));
                }
            }
            let (first, last) = (shift[0], shift[shift.len() - 1]);
            if first != 0.0 || last != 0.0 {
                self.transport.shift_pipe(id, [first, -last])?;
            }
        }
        self.flows = flows.clone();
        Ok(())
    }

    /// Effect of a flow correction on the cell densities, relative and signed, for every pipe
    /// point. A shift of mass `dq * seconds` moves the parcels between two cells; it matters in
    /// proportion to the density contrast of the gases present in the pipe or at its ends.
    /// A pipe end that starts to receive gas may receive any gas of the network: the prediction
    /// says nothing about it, so the contrast of the whole network applies.
    pub fn sensitivity(
        &self,
        network: &Network,
        boundary: &TransportBoundary,
        realized: &SpanFlows,
    ) -> Vec<f64> {
        let (used, seconds) = (&self.flows, self.seconds);
        // Density over pressure of a perfect gas: only its contrast is used.
        let weight = |mix: &Composition, temperature: Option<Temperature>| {
            mix.molar_mass_kg_mol() / temperature.map_or(1.0, |t| t.kelvin())
        };
        let widen = |(low, high): (f64, f64), value: f64| (low.min(value), high.max(value));
        let mut whole = (f64::INFINITY, 0.0);
        let temperatures = self.transport.node_temperatures();
        for (id, mix) in self.transport.nodes() {
            let local = temperatures.map(|all| all[id]);
            whole = widen(whole, weight(mix, local));
            if realized.ports.external_kg_s.get(id).is_some_and(|&q| q > 0.0) {
                let recipe = boundary.recipes.get(id).unwrap_or(mix);
                let injected = boundary.temperatures.get(id).copied().or(local);
                whole = widen(whole, weight(recipe, injected));
            }
        }
        for parcel in self.transport.columns().values().flat_map(|column| column.parcels()) {
            whole = widen(whole, weight(&parcel.composition, parcel.temperature()));
        }
        let mut effects = Vec::new();
        for element in &network.elements {
            if !matches!(element, Element::Pipe { .. }) {
                continue;
            }
            let link = element.link();
            let nodes = [&link.from, &link.to].map(|node| {
                let temperature = self.transport.node_temperatures().map(|all| all[node]);
                weight(&self.transport.nodes()[node], temperature)
            });
            let inlets = |flows: &SpanFlows| {
                let [from, to] = flows.ports.element_ports_kg_s[&link.id];
                [from > 0.0, to < 0.0]
            };
            let (before, after) = (inlets(used), inlets(realized));
            let (low, high) = if (0..2).any(|end| after[end] && !before[end]) {
                whole
            } else {
                self.transport.columns()[&link.id]
                    .parcels()
                    .map(|parcel| weight(&parcel.composition, parcel.temperature()))
                    .chain(nodes)
                    .fold((f64::INFINITY, 0.0), widen)
            };
            let contrast = high / low - 1.0;
            let cells = &self.cell_mass_kg[&link.id];
            let points = used.points_kg_s[&link.id].iter().zip(&realized.points_kg_s[&link.id]);
            for (index, (before, after)) in points.enumerate() {
                let stock = cells[index.saturating_sub(1)].min(cells[index.min(cells.len() - 1)]);
                effects.push(contrast * (after - before) * seconds / stock);
            }
        }
        effects
    }
}

/// Moves the accepted parcels with the given mean flows during `seconds`.
///
/// The hydraulic stages then see their own composition and temperature, instead of those of the
/// last accepted state. Pressures of a thermal study follow their last accepted rate. The
/// predicted inventory is discarded: the accepted transport still starts from the last accepted
/// parcels with the solved flows.
///
/// `earlier` is a prediction of the same step at an intermediate instant: the parcels then only
/// move over the remaining time, with the flows that complete the requested mean.
#[allow(clippy::too_many_arguments)]
pub(super) fn predict(
    network: &Network,
    config: &SteadyConfig<'_>,
    state: &TransientState,
    boundary: &TransportBoundary,
    merge_temperature_tolerance_k: f64,
    flows: &SpanFlows,
    seconds: f64,
    earlier: Option<Prediction>,
) -> Result<Prediction, String> {
    let quality = state.quality.as_ref().expect("active parcel history");
    let remaining;
    let (mut transport, advance_flows, advance_s) = match earlier {
        Some(earlier) => {
            let advance_s = seconds - earlier.seconds;
            remaining = SpanFlows::combine(&[
                (seconds / advance_s, flows),
                (-earlier.seconds / advance_s, &earlier.flows),
            ]);
            (earlier.transport, &remaining.ports, advance_s)
        }
        None => (quality.transport.clone(), &flows.ports, seconds),
    };
    let cell_mass_kg = network
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Pipe { .. }))
        .map(|pipe| {
            let id = &pipe.link().id;
            let masses = cell_stocks(state, pipe)?
                .into_iter()
                .zip(flows.points_kg_s[id].windows(2))
                .map(|(mass, ports)| {
                    let next = mass + seconds * (ports[0] - ports[1]);
                    (next.is_finite() && next > 0.0)
                        .then_some(next)
                        .ok_or_else(|| format!("{id}: predicted cell stock is not positive"))
                })
                .collect::<Result<_, String>>()?;
            Ok((id.clone(), masses))
        })
        .collect::<Result<BTreeMap<_, Vec<f64>>, String>>()?;
    let mut cell_pressure = BTreeMap::new();
    if let Some(input) = config.thermal {
        let phase = thermal::predicted_phase(
            network,
            config,
            state,
            boundary,
            &cell_mass_kg,
            seconds,
            merge_temperature_tolerance_k,
        )?;
        cell_pressure = phase
            .pipes
            .iter()
            .map(|(id, pipe)| {
                (id.clone(), pipe.cells.iter().map(|cell| cell.pressure_pa_abs).collect())
            })
            .collect();
        let (ports, recipes) = (advance_flows, &boundary.recipes);
        match &input.dynamic {
            Some(dynamic) => {
                transport.advance_thermal_dynamic(ports, recipes, advance_s, &phase, dynamic)?
            }
            None => transport.advance_thermal(ports, recipes, advance_s, &phase)?,
        };
    } else {
        transport.advance_in(
            &constituents(config),
            advance_flows,
            &boundary.recipes,
            advance_s,
        )?;
    }
    Ok(Prediction { transport, flows: flows.clone(), seconds, cell_mass_kg, cell_pressure })
}

/// Composition of every element, read in the accepted inventory or in a prediction from it.
pub(super) fn field<'a>(
    network: &Network,
    config: &SteadyConfig<'_>,
    state: &'a TransientState,
    prediction: Option<&'a Prediction>,
) -> Result<Option<GasField<'a>>, String> {
    let Some(quality) = &state.quality else {
        if tracks_parcels(config) || !state.pipe_cell_density_kg_m3.is_empty() {
            return Err("quality requires a complete initialized pipe and node history".into());
        }
        return Ok(None);
    };
    if !tracks_parcels(config) {
        return Err("transient parcel history requires quality or thermal transport".into());
    }
    let constituents = constituents(config);
    let source = prediction.map_or(&quality.transport, |p| &p.transport);
    let temperatures = source.node_temperatures();
    if temperatures.is_some() != config.thermal.is_some() {
        return Err("restart thermal history must agree with the declared thermal inputs".into());
    }
    let elevations = thermal::elevations(network);
    quality.transport.validate(network)?;
    quality.transport.validate_radial(
        config.thermal.and_then(|input| input.dynamic.as_ref()),
        |id| {
            state
                .pipes
                .get(id)
                .and_then(|points| points.len().checked_sub(1))
        },
    )?;
    if state.pipe_cell_density_kg_m3.len() != quality.transport.columns().len()
        || quality.pipe_linepack_error_kg.len() != quality.transport.columns().len()
    {
        return Err("restart pipe cell densities do not match the quality columns".into());
    }
    let nodes = source.nodes();
    let elements = network
        .elements
        .iter()
        .map(|element| {
            let link = element.link();
            let id = &link.id;
            let convert = |mix, temperature| {
                local_composition(config, mix)
                    .map(|composition| LocalGas {
                        composition,
                        temperature,
                    })
                    .map_err(|why| format!("{id}: {why}"))
            };
            let cells = if matches!(element, Element::Pipe { .. }) {
                let masses = cell_stocks(state, element)?;
                let batches = &quality.transport.columns()[id];
                let linepack = masses.iter().sum::<f64>();
                let mass = batches.mass_kg();
                let recorded = quality
                    .pipe_linepack_error_kg
                    .get(id)
                    .copied()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("{id}: missing restart inventory balance"))?;
                if (mass - linepack - recorded).abs() > 64.0 * f64::EPSILON * linepack {
                    return Err(format!(
                        "{id}: restart parcel inventory does not match hydraulic history"
                    ));
                }
                let saved_ports = quality.flows.element_ports_kg_s.get(id);
                let historical_ports = pipe_ports(&state.pipes[id]);
                if saved_ports.is_none_or(|saved| {
                    saved.iter().zip(historical_ports).any(|(&q_old, q)| {
                        (q_old - q).abs() > 8.0 * f64::EPSILON * q.abs() || !q_old.is_finite()
                    })
                }) {
                    return Err(format!(
                        "{id}: restart transport flux does not match hydraulic history"
                    ));
                }
                if !(linepack.is_finite() && mass.is_finite() && mass > 0.0) {
                    return Err(format!("{id}: invalid restart inventory"));
                }
                let (masses, batches, linepack, mass) = match prediction {
                    Some(p) => {
                        let masses = p.cell_mass_kg[id].clone();
                        let batches = &p.transport.columns()[id];
                        let linepack = masses.iter().sum::<f64>();
                        (masses, batches, linepack, batches.mass_kg())
                    }
                    None => (masses, batches, linepack, mass),
                };
                // Identify cell boundaries on the column's mass coordinate without
                // changing either the trusted hydraulic densities or the parcel inventory.
                let mut cumulative = 0.0;
                let mut left = 0.0;
                let mut cells = Vec::with_capacity(masses.len());
                for (index, (stock, ports)) in
                    masses.iter().zip(state.pipes[id].windows(2)).enumerate()
                {
                    cumulative += stock;
                    let right = (cumulative / linepack) * mass;
                    let (mixture, temperature) = if temperatures.is_some() {
                        let pressure = match prediction {
                            Some(p) => p.cell_pressure[id][index],
                            None => Pressure::from_pascals(thermal::mean_pressure(ports))
                                .map_err(|why| format!("{id}: {why}"))?,
                        };
                        let elevation = thermal::cell_elevation(
                            elevations[link.from.as_str()],
                            elevations[link.to.as_str()],
                            index,
                            masses.len(),
                        );
                        batches
                            .thermal_mean_between(left, right, config.eos, pressure, elevation)
                            .map_err(|why| format!("{id}[{}]: {why}", index + 1))?
                    } else {
                        (
                            batches.mean_between_in(&constituents, left, right)?,
                            config.temperature,
                        )
                    };
                    cells.push(convert(mixture, temperature)?);
                    left = right;
                }
                cells
            } else {
                let flow = state
                    .element_inlet_flow_kg_s
                    .get(id)
                    .copied()
                    .unwrap_or_default();
                let upstream = if flow < 0. { &link.to } else { &link.from };
                let temperature = temperatures.map_or(config.temperature, |nodes| nodes[upstream]);
                vec![convert(nodes[upstream], temperature)?]
            };
            Ok((id.clone(), cells))
        })
        .collect::<Result<_, String>>()?;
    Ok(Some(GasField { nodes, elements }))
}

fn pipe_ports(points: &[PipePointState]) -> [f64; 2] {
    [
        points
            .first()
            .expect("validated pipe points")
            .mass_flow_kg_s,
        points.last().expect("validated pipe points").mass_flow_kg_s,
    ]
}

pub(super) fn flow_snapshot(
    network: &Network,
    state: &TransientState,
    hydraulic: &SteadyResult,
    options: &SolverOptions,
    flow_ref: f64,
) -> TransportFlows {
    let element_ports_kg_s = network
        .elements
        .iter()
        .map(|element| {
            let id = &element.link().id;
            let inlet = hydraulic.mass_flow_kg_s[id];
            let ports = if let Some(points) = state.pipes.get(id) {
                pipe_ports(points)
            } else if let Some(station) = hydraulic.compressor_stations.get(id) {
                [inlet, station.m_out_kg_s]
            } else {
                [inlet; 2]
            };
            (id.clone(), ports)
        })
        .collect();
    let fuel_kg_s = network
        .elements
        .iter()
        .filter_map(|element| {
            let link = element.link();
            let station = hydraulic.compressor_stations.get(&link.id)?;
            (station.fuel_kg_s > 0.0).then(|| {
                (
                    link.id.clone(),
                    FuelWithdrawal {
                        node_id: station
                            .fuel_node_id
                            .clone()
                            .unwrap_or_else(|| link.from.clone()),
                        mass_flow_kg_s: station.fuel_kg_s,
                    },
                )
            })
        })
        .collect();
    let relative_mass_balance_tolerance = options.continuity_tolerance;
    TransportFlows {
        element_ports_kg_s,
        external_kg_s: hydraulic.net_injection_kg_s.clone(),
        fuel_kg_s,
        relative_mass_balance_tolerance,
        absolute_mass_balance_tolerance_kg_s: flow_ref * relative_mass_balance_tolerance * 1e-3,
    }
}

pub(super) fn initialize(
    network: &Network,
    config: &SteadyConfig<'_>,
    state: &TransientState,
    stationary: &SteadyResult,
    options: &SolverOptions,
) -> Result<TransientQualityState, String> {
    let base = stationary.closure.composition;
    let elevations = thermal::elevations(network);
    let columns = network
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Pipe { .. }))
        .map(|element| {
            let link = element.link();
            let id = &link.id;
            let mixture = stationary
                .quality
                .as_ref()
                .map_or(base, |quality| quality.element_composition[id]);
            let stocks = cell_stocks(state, element)?;
            let column = if config.thermal.is_some() {
                let parcels = stocks
                    .iter()
                    .zip(state.pipes[id].windows(2))
                    .enumerate()
                    .map(|(index, (&mass, points))| {
                        let pressure = Pressure::from_pascals(thermal::mean_pressure(points))
                            .map_err(|why| format!("{id}: {why}"))?;
                        let elevation = thermal::cell_elevation(
                            elevations[link.from.as_str()],
                            elevations[link.to.as_str()],
                            index,
                            stocks.len(),
                        );
                        let temperature =
                            stationary_cell_temperature(config, stationary, id, index);
                        Batch::thermal(mass, mixture, config.eos, pressure, temperature, elevation)
                            .map_err(|why| format!("{id}[{}]: {why}", index + 1))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                BatchColumn::from_batches(parcels)?
            } else {
                BatchColumn::uniform(stocks.iter().sum(), mixture)?
            };
            Ok((id.clone(), column))
        })
        .collect::<Result<_, String>>()?;
    let nodes = network
        .nodes
        .iter()
        .map(|node| {
            let mixture = stationary.quality.as_ref().map_or(base, |quality| {
                quality.node_properties[&node.id].composition
            });
            (node.id.clone(), mixture)
        })
        .collect();
    let pipe_linepack_error_kg = network
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Pipe { .. }))
        .map(|element| (element.link().id.clone(), 0.0))
        .collect();
    let (transport, station_discharge_temperature_k) = if let Some(input) = config.thermal {
        let temperatures = network
            .nodes
            .iter()
            .map(|node| {
                let t = stationary
                    .thermal
                    .as_ref()
                    .map_or(config.temperature, |thermal| {
                        thermal.node_temperature_k[&node.id]
                    });
                (node.id.clone(), t)
            })
            .collect();
        let mut transport = TransportState::new_thermal(network, columns, nodes, temperatures)?;
        if let Some(dynamic) = &input.dynamic {
            let cells = thermal::initial_radial(network, input, state, |id, index| {
                stationary_cell_temperature(config, stationary, id, index)
            })?;
            transport.initialize_radial(dynamic, cells)?;
        }
        (transport, thermal::station_temperatures(stationary)?)
    } else {
        (
            TransportState::new(network, columns, nodes)?,
            BTreeMap::new(),
        )
    };
    Ok(TransientQualityState {
        transport,
        station_discharge_temperature_k,
        pressure_rates: None,
        pipe_linepack_error_kg,
        flows: flow_snapshot(
            network,
            state,
            stationary,
            options,
            stationary
                .net_injection_kg_s
                .values()
                .map(|q| q.abs())
                .fold(1.0, f64::max),
        ),
    })
}

pub(super) fn stationary_cell_temperature(
    config: &SteadyConfig<'_>,
    stationary: &SteadyResult,
    id: &str,
    cell: usize,
) -> Temperature {
    stationary
        .thermal
        .as_ref()
        .map_or(config.temperature, |thermal| {
            thermal.cell_temperature_k[id][cell]
        })
}

pub(super) fn advance(
    state: &mut TransientState,
    network: &Network,
    previous: &TransientQualityState,
    config: &SteadyConfig<'_>,
    snapshot: PhaseSnapshot,
    forcing: TransportQuadrature<'_>,
    merge_temperature_tolerance_k: f64,
) -> Result<TransportResult, String> {
    let constituents = constituents(config);
    let mut transport = previous.transport.clone();
    let mut stages = forcing.auxiliary.iter().copied().chain([TransportStage {
        seconds: forcing.final_seconds,
        state,
        flows: &snapshot.flows,
        station_discharge_temperature_k: &snapshot.station_discharge_temperature_k,
    }]);
    let first = stages.next().expect("final quadrature term");
    let mut pressure_rates = None;
    let (balance, thermal_balance) = if let Some(input) = config.thermal {
        let pressure_work =
            thermal::pressure_work(network, forcing.initial, state, forcing.physical_seconds)?;
        pressure_rates = Some(PressureRates {
            cells_pa_s: pressure_work.rates_pa_s.clone(),
            nodes_pa_s: state
                .pressure_pa_abs
                .iter()
                .map(|(id, p)| {
                    let before = forcing.initial.pressure_pa_abs[id];
                    (id.clone(), (p - before) / forcing.physical_seconds)
                })
                .collect(),
        });
        let mut next = |step: TransportStage<'_>| {
            let phase = thermal::phase(
                network,
                config,
                step.state,
                step.station_discharge_temperature_k,
                &forcing.boundary.temperatures,
                &pressure_work.rates_pa_s,
                merge_temperature_tolerance_k,
            )?;
            if let Some(dynamic) = &input.dynamic {
                transport.advance_thermal_dynamic(
                    step.flows,
                    &forcing.boundary.recipes,
                    step.seconds,
                    &phase,
                    dynamic,
                )
            } else {
                transport.advance_thermal(
                    step.flows,
                    &forcing.boundary.recipes,
                    step.seconds,
                    &phase,
                )
            }
        };
        let (mut material, mut energy) = next(first)?;
        for step in stages {
            let (next_material, next_energy) = next(step)?;
            material.accumulate(next_material);
            energy.accumulate(next_energy);
        }
        (material, Some((energy, pressure_work.integral_change_j)))
    } else {
        let mut balance = transport.advance_in(
            &constituents,
            first.flows,
            &forcing.boundary.recipes,
            first.seconds,
        )?;
        for step in stages {
            balance.accumulate(transport.advance_in(
                &constituents,
                step.flows,
                &forcing.boundary.recipes,
                step.seconds,
            )?);
        }
        (balance, None)
    };
    let pipe_linepack_error_kg: BTreeMap<_, _> = network
        .elements
        .iter()
        .filter(|element| matches!(element, Element::Pipe { .. }))
        .map(|pipe| {
            let id = &pipe.link().id;
            let stocks = cell_stocks(state, pipe)?;
            let previous_stocks = cell_stocks(forcing.initial, pipe)?;
            let linepack = stocks.iter().sum::<f64>();
            let previous_linepack = previous_stocks.iter().sum::<f64>();
            let current_mass = transport.columns()[id].mass_kg();
            let previous_mass = previous.transport.columns()[id].mass_kg();
            let mismatch = current_mass - linepack;
            let prior_mismatch = previous_mass - previous_linepack;
            let roundoff = 64.0 * f64::EPSILON
                * (linepack.max(previous_linepack))
                * stocks.len() as f64;
            let tolerance = roundoff + forcing.cell_residual_kg * stocks.len() as f64;
            if !mismatch.is_finite() || (mismatch - prior_mismatch).abs() > tolerance {
                return Err(format!("{id}: parcel mass differs from hydraulic linepack by {mismatch} kg (prior {prior_mismatch} kg, step tolerance {tolerance} kg)"));
            }
            Ok((id.clone(), mismatch))
        })
        .collect::<Result<_, String>>()?;
    let temperatures = transport.node_temperatures();
    let quality = config.quality.map(|input| {
        let node_properties = node_properties(input, config, transport.nodes(), temperatures);
        let global_gas = config.source_gas.map(|gas| GlobalGasResult {
            source_ids: gas.set().source_ids().to_vec(),
            node_mixtures: node_properties
                .iter()
                .map(|(id, p)| (id.clone(), gas.mixture(&p.composition)))
                .collect(),
        });
        TransientQualityResult {
            balance,
            node_properties,
            global_gas,
            pipe_linepack_error_kg: pipe_linepack_error_kg.clone(),
        }
    });
    state.quality = Some(TransientQualityState {
        transport,
        flows: snapshot.flows,
        station_discharge_temperature_k: snapshot.station_discharge_temperature_k,
        pressure_rates,
        pipe_linepack_error_kg,
    });
    let thermal = thermal_balance
        .map(|(balance, pressure_integral_change_j)| {
            thermal_result(network, config, state, balance, pressure_integral_change_j)
        })
        .transpose()?;
    Ok(TransportResult { quality, thermal })
}

fn thermal_result(
    network: &Network,
    config: &SteadyConfig<'_>,
    state: &TransientState,
    balance: ThermalTransportBalance,
    pressure_integral_change_j: f64,
) -> Result<TransientThermalResult, String> {
    let transport = &state
        .quality
        .as_ref()
        .expect("active thermal history")
        .transport;
    let temperatures = transport
        .node_temperatures()
        .expect("accepted thermal temperatures");
    let gas = field(network, config, state, None)?.expect("active thermal gas field");
    let cell_temperature_k = gas
        .elements
        .into_iter()
        .map(|(id, cells)| {
            (
                id,
                cells.into_iter().map(|local| local.temperature).collect(),
            )
        })
        .collect();
    let internal_energy_residual_j = balance.internal_energy_residual_j(pressure_integral_change_j);
    let tolerance_j = 1e-10 * balance.energy_scale_j() + balance.continuity_defect_bound_j;
    if !(internal_energy_residual_j.abs() <= tolerance_j && tolerance_j.is_finite()) {
        return Err(format!(
            "transient internal energy ledger does not close: {internal_energy_residual_j} J"
        ));
    }
    let coupled_internal_energy_residual_j = balance
        .radial
        .as_ref()
        .map(|radial| internal_energy_residual_j + radial.residual_j());
    Ok(TransientThermalResult {
        node_temperature_k: temperatures.clone(),
        radial_temperature_k: transport.radial_cells().clone(),
        coupled_internal_energy_residual_j,
        cell_temperature_k,
        internal_energy_residual_j,
        balance,
        pressure_integral_change_j,
    })
}

pub(super) struct PhaseSnapshot {
    pub flows: TransportFlows,
    pub station_discharge_temperature_k: BTreeMap<String, Temperature>,
}

#[derive(Clone, Copy)]
pub(super) struct TransportStage<'a> {
    pub seconds: f64,
    pub state: &'a TransientState,
    pub flows: &'a TransportFlows,
    pub station_discharge_temperature_k: &'a BTreeMap<String, Temperature>,
}

#[derive(Clone, Default)]
pub(super) struct TransportBoundary {
    pub recipes: BTreeMap<String, Composition>,
    pub temperatures: BTreeMap<String, Temperature>,
}

pub(super) struct TransportQuadrature<'a> {
    pub initial: &'a TransientState,
    pub auxiliary: &'a [TransportStage<'a>],
    pub final_seconds: f64,
    pub physical_seconds: f64,
    pub cell_residual_kg: f64,
    pub boundary: &'a TransportBoundary,
}

#[derive(Default)]
pub(super) struct TransportResult {
    pub quality: Option<TransientQualityResult>,
    pub thermal: Option<TransientThermalResult>,
}

fn node_properties(
    input: &QualityInput,
    config: &SteadyConfig<'_>,
    nodes: &BTreeMap<String, Composition>,
    temperatures: Option<&BTreeMap<String, Temperature>>,
) -> BTreeMap<String, NodeQuality> {
    let basis = Basis {
        input,
        global: config.source_gas.map(|gas| gas.set()),
    };
    nodes
        .iter()
        .map(|(id, &composition)| {
            let values = basis.heating(&composition);
            (
                id.clone(),
                NodeQuality {
                    composition,
                    temperature_k: temperatures.map_or(config.temperature, |values| values[id]),
                    hydrogen_mole_fraction: basis.hydrogen_fraction(&composition),
                    pcs_j_mol: values.gross_j_mol,
                    pcs_j_kg: values.gross_j_kg,
                    pcs_j_m3: values.gross_j_m3,
                    gross_wobbe_j_m3: values.gross_wobbe_j_m3,
                    relative_density: values.relative_density,
                },
            )
        })
        .collect()
}
