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

mod prediction;

/// For ideal parcels at common pressure, pV/M = mean(RT). Keep the
/// caloric temperature for enthalpy and use mean(RT)/R_mix for storage.
fn volume_temperature(
    scan: &mut crate::quality::batches::CellScan<'_>,
    left: f64,
    right: f64,
    config: &SteadyConfig<'_>,
    mixture: &Composition,
) -> Result<Option<Temperature>, String> {
    let spec = config.eos.specification().ok_or("missing ideal EOS")?;
    let mut mass = super::CompensatedSum::default();
    let mut rt = super::CompensatedSum::default();
    let mut first = None;
    let mut uniform = true;
    scan.visit_interval(left, right, |parcel, dm| {
        let (cp, r) = spec
            .ideal_parameters(&parcel.composition)
            .ok_or("expected ideal gas")?;
        if !(0. < r && r < cp) {
            return Err("nonphysical ideal gas heat capacity".into());
        }
        uniform &= *first.get_or_insert(r) == r;
        let t = parcel.temperature().ok_or("missing thermal parcel")?;
        mass.add(dm);
        rt.add(dm * r * t.kelvin());
        Ok(())
    })?;
    if uniform {
        return Ok(None);
    }
    let (_, r) = spec.ideal_parameters(mixture).ok_or("expected ideal gas")?;
    Temperature::from_kelvin(rt.value() / (mass.value() * r))
        .map(Some)
        .map_err(|why| why.to_string())
}

pub(super) use self::prediction::{Prediction, SpanFlows, predict};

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
    pub volume_temperature: Option<Temperature>,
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

/// Composition of every element, read in the accepted inventory or in a prediction from it.
pub(super) fn field<'a>(
    network: &Network,
    config: &SteadyConfig<'_>,
    state: &'a TransientState,
    prediction: Option<&'a Prediction>,
    parcel_volumes: bool,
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
                        volume_temperature: None,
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
                let mut thermal_cells = batches.scan();
                let mut volumes = parcel_volumes.then(|| batches.scan());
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
                        thermal_cells
                            .thermal_mean_between(left, right, config.eos, pressure, elevation)
                            .map_err(|why| format!("{id}[{}]: {why}", index + 1))?
                    } else {
                        (
                            batches.mean_between_in(&constituents, left, right)?,
                            config.temperature,
                        )
                    };
                    let mut cell = convert(mixture, temperature)?;
                    if let Some(scan) = &mut volumes {
                        cell.volume_temperature = volume_temperature(
                            scan,
                            left,
                            right,
                            config,
                            &cell.composition.mixture,
                        )
                        .map_err(|why| format!("{id}[{}]: {why}", index + 1))?;
                    }
                    cells.push(cell);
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
            if !dynamic.multilayer.is_empty() {
                let mut profiles = BTreeMap::new();
                for (id, material) in &dynamic.multilayer {
                    let model = material.build().map_err(|why| format!("{id}: {why}"))?;
                    let far = input.far_field_temperature(id)?;
                    let cells = (0..state.pipes[id].len() - 1)
                        .map(|i| {
                            let gas = stationary_cell_temperature(config, stationary, id, i);
                            model.steady(gas, far).map_err(|why| format!("{id}: {why}"))
                        })
                        .collect::<Result<_, _>>()?;
                    profiles.insert(id.clone(), cells);
                }
                transport.initialize_multilayer(dynamic, profiles)?;
            }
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
    let gas = field(network, config, state, None, false)?.expect("active thermal gas field");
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
    let coupled_internal_energy_residual_j = balance.coupled_residual_j(internal_energy_residual_j);
    Ok(TransientThermalResult {
        node_temperature_k: temperatures.clone(),
        radial_temperature_k: transport.radial_cells().clone(),
        multilayer_cells: transport.multilayer_cells().clone(),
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
