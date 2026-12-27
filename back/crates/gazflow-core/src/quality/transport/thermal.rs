//! Low-Mach enthalpy and heat sources on the same material parcels as the constituent transport.

use std::{collections::BTreeMap, f64::consts::PI};

use serde::{Deserialize, Serialize};

use crate::{
    elements::pipe::STANDARD_GRAVITY_M_S2,
    gas::{composition::Composition, eos::Eos},
    thermal::{
        enthalpy::{caloric_state, temperature_at_enthalpy},
        is_zero,
        mixing::Balance,
        multilayer,
        parcel::ParcelSource,
        radial::{
            DynamicThermalInput, GasContact, RadialBalance, RadialCell, RadialPipeInput,
            RadialTemperature,
        },
    },
    units::{Pressure, Temperature},
};

use super::{Batch, BatchColumn, End, FluxPlan, ThermalMerge, TransportState};
use crate::quality::batches::BatchThermal;

/// Frozen hydraulic and boundary forcing for one of the conservative flux intervals.
pub struct ThermalPhase<'a> {
    pub eos: &'a dyn Eos,
    pub node_pressure_pa_abs: BTreeMap<String, Pressure>,
    pub injection_temperature_k: BTreeMap<String, Temperature>,
    /// Discharge temperature after the cooler for each active compression station.
    pub station_discharge_temperature_k: BTreeMap<String, Temperature>,
    pub pipes: BTreeMap<String, PipeThermalForcing>,
    /// Two thermal parcels entering a pipe merge when their temperatures differ
    /// by at most this many kelvin (and their compositions agree). The merge
    /// keeps mass, moles and enthalpy exactly. Zero merges only equal
    /// temperatures. The transient solver passes `absolute_temperature_k`.
    pub merge_temperature_tolerance_k: f64,
}

/// Geometry, heat transfer and cell states in the stored orientation of a pipe.
pub struct PipeThermalForcing {
    pub length_m: f64,
    pub diameter_m: f64,
    pub transfer_w_m2_k: f64,
    pub ground: Temperature,
    /// Equal-length hydraulic cells, ordered from the from port to the to port.
    pub cells: Vec<PipeThermalCell>,
}

/// Cell mass and pressure sampled by the hydraulic stage.
pub struct PipeThermalCell {
    pub mass_kg: f64,
    pub pressure_pa_abs: Pressure,
    /// Eulerian pressure derivative at fixed position, in Pa/s.
    pub pressure_rate_pa_s: f64,
}

/// Integrated energy ledger in joules. Advected energy is h + gz, with
/// kinetic energy neglected under the same low-Mach assumption as the heat model.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThermalTransportBalance {
    pub initial_enthalpy_with_elevation_j: f64,
    pub final_enthalpy_with_elevation_j: f64,
    pub injected_j: f64,
    pub withdrawn_j: f64,
    pub fuel_j: f64,
    pub ground_to_gas_j: f64,
    pub pressure_work_j: f64,
    pub station_to_gas_j: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub conditioner_to_gas_j: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radial: Option<RadialBalance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multilayer: Option<multilayer::Balance>,
    /// Modelled potential change at storage-free connections with unequal elevations.
    pub concentrated_elevation_work_j: f64,
    pub continuity_defect_bound_j: f64,
    // Absolute inventories keep a meaningful numerical scale if positive and
    // negative parcel enthalpies almost cancel on the EOS reference.
    absolute_inventory_scale_j: f64,
}

impl ThermalTransportBalance {
    /// Defect in the material balance for h + gz, including Eulerian pressure work.
    pub fn enthalpy_residual_j(&self) -> f64 {
        self.final_enthalpy_with_elevation_j
            - self.initial_enthalpy_with_elevation_j
            - (self.net_advected_j() + self.pressure_work_j)
    }

    /// Defect in the conservative balance for u + gz, using the hydraulic
    /// change in the geometric integral of pressure over the pipe volumes.
    pub fn internal_energy_residual_j(&self, delta_pressure_integral_j: f64) -> f64 {
        (self.final_enthalpy_with_elevation_j - self.initial_enthalpy_with_elevation_j)
            - delta_pressure_integral_j
            - self.net_advected_j()
    }

    /// Include each active solid model once in the gas and solids budget.
    pub(crate) fn coupled_residual_j(&self, gas_residual_j: f64) -> Option<f64> {
        let mut total = gas_residual_j;
        if let Some(radial) = &self.radial {
            total += radial.residual_j();
        }
        if let Some(multilayer) = &self.multilayer {
            total += multilayer.residual_j();
        }
        (self.radial.is_some() || self.multilayer.is_some()).then_some(total)
    }

    fn net_advected_j(&self) -> f64 {
        self.injected_j - self.withdrawn_j - self.fuel_j
            + self.ground_to_gas_j
            + self.station_to_gas_j
            + self.conditioner_to_gas_j
            + self
                .radial
                .as_ref()
                .map_or(0.0, |radial| radial.wall_to_gas_j)
            - self.multilayer.as_ref().map_or(0.0, |m| m.gas_to_wall_j)
            + self.concentrated_elevation_work_j
    }

    /// Appends the next contiguous interval, retaining the starting inventory.
    pub fn accumulate(&mut self, next: Self) {
        self.final_enthalpy_with_elevation_j = next.final_enthalpy_with_elevation_j;
        self.injected_j += next.injected_j;
        self.withdrawn_j += next.withdrawn_j;
        self.fuel_j += next.fuel_j;
        self.ground_to_gas_j += next.ground_to_gas_j;
        self.pressure_work_j += next.pressure_work_j;
        self.station_to_gas_j += next.station_to_gas_j;
        self.conditioner_to_gas_j += next.conditioner_to_gas_j;
        if let Some(radial) = next.radial {
            match &mut self.radial {
                Some(total) => total.accumulate(radial),
                None => self.radial = Some(radial),
            }
        }
        if let Some(layers) = next.multilayer {
            match &mut self.multilayer {
                Some(total) => total.accumulate(layers),
                None => self.multilayer = Some(layers),
            }
        }
        self.concentrated_elevation_work_j += next.concentrated_elevation_work_j;
        self.continuity_defect_bound_j += next.continuity_defect_bound_j;
        self.absolute_inventory_scale_j = self
            .absolute_inventory_scale_j
            .max(next.absolute_inventory_scale_j);
    }

    /// Energy scale used to judge conservation without dividing by the net flux.
    pub fn energy_scale_j(&self) -> f64 {
        self.absolute_inventory_scale_j.max(
            self.injected_j.abs()
                + self.withdrawn_j.abs()
                + self.fuel_j.abs()
                + self.ground_to_gas_j.abs()
                + self.pressure_work_j.abs()
                + self.station_to_gas_j.abs()
                + self.conditioner_to_gas_j.abs()
                + self
                    .radial
                    .as_ref()
                    .map_or(0.0, |radial| radial.wall_to_gas_j.abs())
                + self
                    .multilayer
                    .as_ref()
                    .map_or(0.0, |m| m.gas_to_wall_j.abs())
                + self.concentrated_elevation_work_j.abs(),
        )
    }
}

struct PipeGeometry<'a> {
    forcing: &'a PipeThermalForcing,
    mass_edges: Vec<f64>,
    volume_per_cell_m3: f64,
    wall_per_volume_w_m3_k: f64,
    z_from_m: f64,
    dz_per_cell_m: f64,
    radial: Option<RadialCell>,
    multilayer: Option<multilayer::Model>,
    multilayer_time: Option<multilayer::TimeIntegration>,
}

impl<'a> PipeGeometry<'a> {
    fn new(
        forcing: &'a PipeThermalForcing,
        elevation_m: [f64; 2],
        radial: Option<&RadialPipeInput>,
        layers: Option<&multilayer::Input>,
        time: Option<multilayer::TimeIntegration>,
    ) -> Result<Self, String> {
        if forcing.cells.is_empty()
            || !forcing.length_m.is_finite()
            || forcing.length_m <= 0.0
            || !forcing.diameter_m.is_finite()
            || forcing.diameter_m <= 0.0
            || !forcing.transfer_w_m2_k.is_finite()
            || forcing.transfer_w_m2_k < 0.0
            || forcing.cells.iter().any(|cell| {
                !cell.mass_kg.is_finite()
                    || cell.mass_kg <= 0.0
                    || !cell.pressure_rate_pa_s.is_finite()
            })
        {
            return Err("invalid thermal pipe geometry or cell data".into());
        }
        let count = forcing.cells.len() as f64;
        let volume_per_cell_m3 = 0.25 * PI * forcing.diameter_m.powi(2) * forcing.length_m / count;
        let wall_per_volume_w_m3_k = 4.0 * forcing.transfer_w_m2_k / forcing.diameter_m;
        let dz_per_cell_m = (elevation_m[1] - elevation_m[0]) / count;
        if !(volume_per_cell_m3.is_finite()
            && volume_per_cell_m3 > 0.0
            && wall_per_volume_w_m3_k.is_finite()
            && dz_per_cell_m.is_finite())
        {
            return Err(
                "thermal pipe volume, conductance or slope is outside floating-point range".into(),
            );
        }
        let mut mass_edges = vec![0.0];
        let mut cumulative = 0.0;
        for cell in &forcing.cells {
            let next = cumulative + cell.mass_kg;
            if !next.is_finite() || next <= cumulative {
                return Err("thermal cell mass coordinate is outside floating-point range".into());
            }
            cumulative = next;
            mass_edges.push(cumulative);
        }
        Ok(Self {
            forcing,
            mass_edges,
            volume_per_cell_m3,
            wall_per_volume_w_m3_k,
            z_from_m: elevation_m[0],
            dz_per_cell_m,
            radial: radial
                .map(|input| {
                    input
                        .geometry(forcing.diameter_m)?
                        .cell(forcing.length_m / count)
                })
                .transpose()?,
            multilayer: layers
                .map(|input| input.build_for_pipe(forcing.diameter_m))
                .transpose()?,
            multilayer_time: layers.and(time),
        })
    }

    fn reference_work_w(&self) -> f64 {
        self.forcing
            .cells
            .iter()
            .map(|cell| cell.pressure_rate_pa_s * self.volume_per_cell_m3)
            .sum()
    }

    fn relax(
        &self,
        eos: &dyn Eos,
        column: &mut BatchColumn,
        seconds: f64,
        balance: &mut ThermalTransportBalance,
        mut temperatures: Option<&mut Vec<RadialTemperature>>,
        profiles: Option<&mut Vec<multilayer::State>>,
    ) -> Result<(), String> {
        let dynamic = self.radial.is_some() || self.multilayer.is_some();
        if let Some((cell, temperatures)) = self.radial.zip(temperatures.as_deref_mut()) {
            let radial = balance.radial.as_mut().expect("active radial ledger");
            for temperature in temperatures {
                cell.solid_step(temperature, self.forcing.ground, 0.5 * seconds, radial)?;
            }
        }
        let total = column.mass_kg();
        let hydraulic_mass = self.mass_edges[self.mass_edges.len() - 1];
        // Map the whole physical volume to the current parcel inventory without
        // changing either the parcel mass or the hydraulic state.
        let edges: Vec<_> = self
            .mass_edges
            .iter()
            .map(|&m| (m / hydraulic_mass) * total)
            .collect();
        if edges.windows(2).any(|s| s[0] >= s[1]) || !total.is_finite() {
            return Err("thermal cell interval vanished on the parcel mass coordinate".into());
        }
        let mut cell = 0;
        let mut left = 0.0;
        let mut contacts = Vec::new();
        let mut gas = Vec::new();
        let sdirk2 = matches!(
            self.multilayer_time,
            Some(multilayer::TimeIntegration::Sdirk2 { .. })
        );
        let mut work_j = Vec::new();
        let mut caloric = Vec::new();
        let mut locations = Vec::new();
        for (parcel, batch) in column.parcels_mut().enumerate() {
            let right = left + batch.mass_kg;
            let mut field = AveragedCell::default();
            while left < right {
                let cell_left = edges[cell];
                let cell_right = edges[cell + 1];
                let end = right.min(cell_right);
                if end <= left {
                    return Err("thermal parcel cannot advance on its mass interval".into());
                }
                let width = cell_right - cell_left;
                let weight = (end - left) / batch.mass_kg;
                let within = ((left - cell_left) + 0.5 * (end - left)) / width;
                field.add(self, cell, within, width, weight);
                if dynamic {
                    contacts.push(GasContact {
                        parcel,
                        wall: cell,
                        fraction: (end - left) / width,
                    });
                }
                left = end;
                if cell_right <= left && cell + 1 < self.forcing.cells.len() {
                    cell += 1;
                }
            }
            let pressure =
                Pressure::from_pascals(field.pressure_pa_abs).map_err(|why| why.to_string())?;
            let gravity = STANDARD_GRAVITY_M_S2 * field.elevation_m;
            let source = ParcelSource {
                pressure,
                ground: self.forcing.ground,
                conductance_w_kg_k: if dynamic {
                    0.0
                } else {
                    field.conductance_w_kg_k
                },
                pressure_work_w_kg: field.pressure_work_w_kg,
            };
            let old = batch.thermal.ok_or("missing thermal parcel state")?;
            // SDIRK2 starts from the enthalpy before pressure work. Work is
            // integrated in the stage solves and credited exactly once here.
            let change = source.apply(
                eos,
                &batch.composition,
                old.enthalpy_with_elevation_j_kg - gravity,
                old.temperature_k,
                if sdirk2 { 0.0 } else { seconds },
            )?;
            let pressure_work = if sdirk2 {
                field.pressure_work_w_kg * seconds
            } else {
                change.pressure_work_j_kg
            };
            batch.thermal = Some(BatchThermal {
                enthalpy_with_elevation_j_kg: old.enthalpy_with_elevation_j_kg
                    + (pressure_work + change.heat_from_ground_j_kg),
                temperature_k: change.temperature,
            });
            if dynamic {
                let (_, cp) = caloric_state(eos, &batch.composition, pressure, change.temperature)?;
                if sdirk2 {
                    work_j.push(pressure_work * batch.mass_kg);
                    caloric.push((
                        &batch.composition,
                        batch.mass_kg,
                        old.enthalpy_with_elevation_j_kg - gravity,
                    ));
                }
                gas.push((change.temperature, cp * batch.mass_kg));
                locations.push((pressure, gravity));
            }
            balance.ground_to_gas_j += batch.mass_kg * change.heat_from_ground_j_kg;
            balance.pressure_work_j += batch.mass_kg * pressure_work;
        }
        let heat = if let Some((cell, temperatures)) = self.radial.zip(temperatures) {
            let radial = balance.radial.as_mut().expect("active radial ledger");
            let heat = cell.gas_contacts(temperatures, &gas, &contacts, seconds)?;
            for q in &heat {
                radial.wall_to_gas_j += q;
            }
            for temperature in temperatures {
                cell.solid_step(temperature, self.forcing.ground, 0.5 * seconds, radial)?;
            }
            heat
        } else if let Some(model) = &self.multilayer {
            let profiles = profiles.ok_or("missing multilayer profiles")?;
            let length = self.forcing.length_m / profiles.len() as f64;
            let ledger = balance
                .multilayer
                .as_mut()
                .ok_or("missing multilayer ledger")?;
            if self.multilayer_time.is_some() {
                ledger.substeps += 1;
            }
            if sdirk2 {
                model.sdirk2(
                    profiles,
                    length,
                    &mut gas,
                    &work_j,
                    &contacts,
                    self.forcing.ground,
                    seconds,
                    ledger,
                    |i, t| {
                        let (mix, mass, initial_h) = caloric[i];
                        let (h, _) = caloric_state(eos, mix, locations[i].0, t)?;
                        Ok((h - initial_h) * mass)
                    },
                )?
            } else {
                model
                    .exchange(
                        profiles,
                        length,
                        &gas,
                        None,
                        &contacts,
                        self.forcing.ground,
                        seconds,
                        ledger,
                    )
                    .map_err(|why| why.to_string())?
            }
        } else if dynamic {
            return Err("missing radial temperatures".into());
        } else {
            return Ok(());
        };
        for ((batch, (pressure, gravity)), q) in column.parcels_mut().zip(locations).zip(heat) {
            let thermal = batch.thermal.as_mut().expect("validated thermal parcel");
            thermal.enthalpy_with_elevation_j_kg += q / batch.mass_kg;
            thermal.temperature_k = temperature_at_enthalpy(
                eos,
                &batch.composition,
                pressure,
                thermal.enthalpy_with_elevation_j_kg - gravity,
                thermal.temperature_k,
            )?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct AveragedCell {
    pressure_pa_abs: f64,
    elevation_m: f64,
    conductance_w_kg_k: f64,
    pressure_work_w_kg: f64,
}

impl AveragedCell {
    fn add(&mut self, pipe: &PipeGeometry<'_>, cell: usize, within: f64, width: f64, weight: f64) {
        let sample = &pipe.forcing.cells[cell];
        let vol_per_mass = pipe.volume_per_cell_m3 / width;
        self.pressure_pa_abs += weight * sample.pressure_pa_abs.pascals();
        self.elevation_m += weight * (pipe.z_from_m + (cell as f64 + within) * pipe.dz_per_cell_m);
        self.conductance_w_kg_k += weight * pipe.wall_per_volume_w_m3_k * vol_per_mass;
        self.pressure_work_w_kg += weight * sample.pressure_rate_pa_s * vol_per_mass;
    }
}

pub(super) struct FinishedInterval {
    pub balance: ThermalTransportBalance,
    pub temperatures: BTreeMap<String, Temperature>,
    pub radial_cells: BTreeMap<String, Vec<RadialTemperature>>,
    pub multilayer_cells: BTreeMap<String, Vec<multilayer::State>>,
}

pub(super) struct ThermalRun<'a> {
    eos: &'a dyn Eos,
    merge_tolerance_k: f64,
    pipes: BTreeMap<&'a str, PipeGeometry<'a>>,
    pressure: Vec<Pressure>,
    elevation_potential_j_kg: Vec<f64>,
    source_j_kg: Vec<Option<f64>>,
    conditioning_power_w: Vec<f64>,
    radial_cells: BTreeMap<String, Vec<RadialTemperature>>,
    multilayer_cells: BTreeMap<String, Vec<multilayer::State>>,
    discharge_temperatures: Vec<Option<Temperature>>,
    discharge_enthalpies: Vec<Option<f64>>,
    temperatures: Vec<Temperature>,
    enthalpies: Vec<f64>,
    balance: ThermalTransportBalance,
}

impl<'a> ThermalRun<'a> {
    pub(super) fn new(
        state: &TransportState,
        plan: &FluxPlan<'_>,
        phase: &'a ThermalPhase<'a>,
        model: Option<&DynamicThermalInput>,
    ) -> Result<Self, String> {
        let temperatures = state.node_temperatures().ok_or("missing thermal history")?;
        if state.nodes.keys().ne(phase.node_pressure_pa_abs.keys())
            || state.columns.keys().ne(phase.pipes.keys())
            || phase
                .injection_temperature_k
                .keys()
                .any(|id| !state.nodes.contains_key(id))
            || phase.station_discharge_temperature_k.keys().any(|id| {
                !matches!(
                    state.topology.get(id).map(|p| &p.kind),
                    Some(super::ElementKind::Station { .. })
                )
            })
        {
            return Err("thermal forcing identities differ from the transport network".into());
        }
        if let Some(model) = model {
            model.check_multilayer_time()?;
        }
        let pipes = phase
            .pipes
            .iter()
            .map(|(id, pipe)| {
                let ports = &state.topology[id];
                let elevation =
                    [&ports.from, &ports.to].map(|node| state.thermal_elevations_m[node]);
                let radial = model.and_then(|model| model.pipes.get(id));
                let layers = model.and_then(|model| model.multilayer.get(id));
                PipeGeometry::new(
                    pipe,
                    elevation,
                    radial,
                    layers,
                    model.and_then(|m| m.multilayer_time),
                )
                .map(|pipe| (id.as_str(), pipe))
                .map_err(|why| format!("{id}: {why}"))
            })
            .collect::<Result<_, _>>()?;
        let pressure: Vec<_> = plan
            .node_ids
            .iter()
            .map(|&id| phase.node_pressure_pa_abs[id])
            .collect();
        let elevation_potential_j_kg = plan
            .node_ids
            .iter()
            .map(|&id| STANDARD_GRAVITY_M_S2 * state.thermal_elevations_m[id])
            .collect();
        let mut source_j_kg = vec![None; pressure.len()];
        let mut conditioning_power_w = vec![0.0; pressure.len()];
        if model.is_some_and(|model| {
            model
                .conditioners
                .keys()
                .any(|id| !state.nodes.contains_key(id))
        }) {
            return Err("conditioner identities differ from the transport network".into());
        }
        for (i, composition) in plan.injection.iter().enumerate() {
            if let Some(composition) = composition {
                let id = plan.node_ids[i];
                let temperature =
                    phase
                        .injection_temperature_k
                        .get(id)
                        .copied()
                        .ok_or_else(|| {
                            format!("{id}: positive injection requires a gas temperature")
                        })?;
                let source = enthalpy(phase.eos, pressure[i], temperature, composition)?;
                let power = model
                    .and_then(|model| model.conditioners.get(id))
                    .map(|device| {
                        device.power_w(
                            phase.eos,
                            composition,
                            pressure[i],
                            source,
                            plan.external[i],
                        )
                    })
                    .transpose()
                    .map_err(|why| format!("{id}: {why}"))?
                    .unwrap_or(0.0);
                conditioning_power_w[i] = power;
                source_j_kg[i] = Some(source + power / plan.external[i]);
            }
        }
        let discharge_temperatures = plan
            .direct_ids
            .iter()
            .map(|&id| phase.station_discharge_temperature_k.get(id).copied())
            .collect();
        let (initial_enthalpy_with_elevation_j, absolute_inventory_scale_j) =
            stock(&state.columns)?;
        let radial_cells = state.radial_cells.clone();
        let radial = (!radial_cells.is_empty()).then(|| {
            let [initial_wall_j, initial_soil_j] = solid_stock(&pipes, &radial_cells);
            RadialBalance {
                initial_wall_j,
                initial_soil_j,
                ..Default::default()
            }
        });
        let multilayer_cells = state.multilayer_cells.clone();
        let multilayer = (!multilayer_cells.is_empty()).then(|| multilayer::Balance {
            initial_j: multilayer_stock(&pipes, &multilayer_cells).0,
            ..Default::default()
        });
        let balance = ThermalTransportBalance {
            initial_enthalpy_with_elevation_j,
            absolute_inventory_scale_j,
            radial,
            multilayer,
            ..Default::default()
        };
        if !phase.merge_temperature_tolerance_k.is_finite()
            || phase.merge_temperature_tolerance_k < 0.0
        {
            return Err("thermal parcel merge tolerance must be finite and nonnegative".into());
        }
        Ok(Self {
            eos: phase.eos,
            merge_tolerance_k: phase.merge_temperature_tolerance_k,
            pipes,
            pressure,
            elevation_potential_j_kg,
            source_j_kg,
            conditioning_power_w,
            radial_cells,
            multilayer_cells,
            discharge_temperatures,
            discharge_enthalpies: vec![None; plan.direct.len()],
            temperatures: temperatures.values().copied().collect(),
            enthalpies: vec![0.0; plan.node_ids.len()],
            balance,
        })
    }

    pub(super) fn relax(
        &mut self,
        columns: &mut BTreeMap<String, BatchColumn>,
        seconds: f64,
    ) -> Result<(), String> {
        for (id, column) in columns {
            let pipe = &self.pipes[id.as_str()];
            let count = match pipe.multilayer_time {
                Some(time) => time.steps(seconds).map_err(|why| format!("{id}: {why}"))?,
                None => 1,
            };
            for _ in 0..count {
                pipe.relax(
                    self.eos,
                    column,
                    seconds / count as f64,
                    &mut self.balance,
                    self.radial_cells.get_mut(id),
                    self.multilayer_cells.get_mut(id),
                )
                .map_err(|why| format!("{id}: {why}"))?;
            }
        }
        Ok(())
    }

    pub(super) fn mix(
        &mut self,
        plan: &FluxPlan<'_>,
        columns: &BTreeMap<String, BatchColumn>,
        nodes: &[Composition],
    ) -> Result<(), String> {
        let mut eq = Balance::new(nodes.len());
        let mut known = vec![(0.0, 0.0); nodes.len()];
        let mut prior = Vec::with_capacity(nodes.len());
        for (i, &composition) in nodes.iter().enumerate() {
            prior.push(enthalpy(
                self.eos,
                self.pressure[i],
                self.temperatures[i],
                &composition,
            )?);
            if let Some(h) = self.source_j_kg[i] {
                eq.inject(i, plan.external[i], h);
                add_enthalpy_rate(&mut known[i], plan.external[i], h);
            }
        }
        for pipe in &plan.pipes {
            for (i, end) in [End::Left, End::Right].into_iter().enumerate() {
                let rate = pipe.out_of_pipe[i];
                if rate > 0.0 {
                    let parcel = columns[pipe.id]
                        .at(end)
                        .and_then(|b| b.thermal)
                        .ok_or_else(|| {
                            format!("{}: missing thermal state at outflow port", pipe.id)
                        })?;
                    let node = pipe.nodes[i];
                    let h =
                        parcel.enthalpy_with_elevation_j_kg - self.elevation_potential_j_kg[node];
                    eq.inject(node, rate, h);
                    add_enthalpy_rate(&mut known[node], rate, h);
                }
            }
        }
        for (i, transfer) in plan.direct.iter().enumerate() {
            let q = transfer.received;
            let to = transfer.to;
            self.discharge_enthalpies[i] = self.discharge_temperatures[i]
                .map(|temperature| {
                    enthalpy(
                        self.eos,
                        self.pressure[to],
                        temperature,
                        &nodes[transfer.from],
                    )
                })
                .transpose()?;
            if let Some(h_out) = self.discharge_enthalpies[i] {
                eq.inject(to, q, h_out);
                add_enthalpy_rate(&mut known[to], q, h_out);
            } else {
                eq.transfer(transfer.from, to, q, 1.0, 0.0);
            }
        }
        let (mixed, _) = eq.solve(&prior)?;
        for (i, transfer) in plan.direct.iter().enumerate() {
            if self.discharge_enthalpies[i].is_none() {
                add_enthalpy_rate(
                    &mut known[transfer.to],
                    transfer.received,
                    mixed[transfer.from],
                );
            }
        }
        for (i, (&h, (total, magnitude))) in mixed.iter().zip(known).enumerate() {
            let expected = plan.incoming[i] * h;
            let tolerance = 1e-10 * magnitude.max(expected.abs());
            if !(expected.is_finite()
                && tolerance.is_finite()
                && (expected - total).abs() <= tolerance)
            {
                return Err(format!(
                    "{}: nodal enthalpy balance failed",
                    plan.node_ids[i]
                ));
            }
            if plan.incoming[i] > 0.0 {
                self.temperatures[i] = temperature_at_enthalpy(
                    self.eos,
                    &nodes[i],
                    self.pressure[i],
                    h,
                    self.temperatures[i],
                )
                .map_err(|why| format!("{}: {why}", plan.node_ids[i]))?;
            }
        }
        self.enthalpies = mixed;
        Ok(())
    }

    /// Merge rule for parcels entering a pipe from node `i`.
    pub(super) fn merge_rule(&self, i: usize) -> ThermalMerge<'a> {
        ThermalMerge {
            eos: self.eos,
            pressure: self.pressure[i],
            potential_j_kg: self.elevation_potential_j_kg[i],
            tolerance_k: self.merge_tolerance_k,
        }
    }

    pub(super) fn parcel(&self, mass_kg: f64, composition: Composition, i: usize) -> Batch {
        Batch {
            mass_kg,
            composition,
            origins: None,
            thermal: Some(BatchThermal {
                enthalpy_with_elevation_j_kg: self.enthalpies[i] + self.elevation_potential_j_kg[i],
                temperature_k: self.temperatures[i],
            }),
        }
    }

    pub(super) fn exchange(&mut self, plan: &FluxPlan<'_>, dt: f64) {
        let potential = &self.elevation_potential_j_kg;
        for (i, &q) in plan.external.iter().enumerate() {
            if let Some(h) = self.source_j_kg[i] {
                let conditioned_j = dt * self.conditioning_power_w[i];
                self.balance.injected_j += q * dt * (h + potential[i]) - conditioned_j;
                self.balance.conditioner_to_gas_j += conditioned_j;
            } else if q < 0.0 {
                self.balance.withdrawn_j -= q * dt * (self.enthalpies[i] + potential[i]);
            }
        }
        for &(i, rate) in &plan.fuel {
            self.balance.fuel_j += rate * dt * (self.enthalpies[i] + potential[i]);
        }
        for (i, transfer) in plan.direct.iter().enumerate() {
            let mass = transfer.received * dt;
            if let Some(h) = self.discharge_enthalpies[i] {
                self.balance.station_to_gas_j += mass * (h - self.enthalpies[transfer.from]);
            }
            self.balance.concentrated_elevation_work_j +=
                mass * (potential[transfer.to] - potential[transfer.from]);
        }
        let nodal = plan
            .incoming
            .iter()
            .zip(&plan.outgoing)
            .enumerate()
            .map(|(i, (incoming, outgoing))| (i, (incoming - outgoing).abs()));
        for (i, rate) in nodal.chain(plan.element_defects.iter().copied()) {
            self.balance.continuity_defect_bound_j +=
                rate * dt * (self.enthalpies[i] + potential[i]).abs();
        }
    }

    pub(super) fn finish(
        mut self,
        columns: &BTreeMap<String, BatchColumn>,
        node_ids: &[&str],
        duration_s: f64,
    ) -> Result<FinishedInterval, String> {
        let (stock_final_j, scale_final_j) = stock(columns)?;
        self.balance.final_enthalpy_with_elevation_j = stock_final_j;
        self.balance.absolute_inventory_scale_j =
            self.balance.absolute_inventory_scale_j.max(scale_final_j);
        if let Some(radial) = &mut self.balance.radial {
            [radial.final_wall_j, radial.final_soil_j] =
                solid_stock(&self.pipes, &self.radial_cells);
            let budget = 1e-10
                * [
                    radial.initial_wall_j,
                    radial.final_wall_j,
                    radial.initial_soil_j,
                    radial.final_soil_j,
                    radial.wall_to_gas_j,
                    radial.wall_to_soil_j,
                    radial.far_field_to_soil_j,
                ]
                .into_iter()
                .map(f64::abs)
                .sum::<f64>()
                + 1e-7;
            if !(budget.is_finite()
                && radial.wall_residual_j().abs() <= budget
                && radial.soil_residual_j().abs() <= budget)
            {
                return Err("radial wall or soil energy ledger does not close".into());
            }
        }
        if let Some(layers) = &mut self.balance.multilayer {
            let (stock, roundoff) = multilayer_stock(&self.pipes, &self.multilayer_cells);
            layers.final_j = stock;
            layers.check(roundoff)?;
        }
        let budget = 1e-10 * self.balance.energy_scale_j() + self.balance.continuity_defect_bound_j;
        let residual = self.balance.enthalpy_residual_j();
        if !(budget.is_finite() && residual.abs() <= budget) {
            return Err(format!(
                "transport enthalpy ledger does not close: {residual} J"
            ));
        }
        let reference_work = self
            .pipes
            .values()
            .map(PipeGeometry::reference_work_w)
            .sum::<f64>()
            * duration_s;
        let abs_work = self
            .pipes
            .values()
            .flat_map(|pipe| {
                pipe.forcing
                    .cells
                    .iter()
                    .map(|c| (c.pressure_rate_pa_s * pipe.volume_per_cell_m3).abs())
            })
            .sum::<f64>()
            * duration_s;
        let work_error = self.balance.pressure_work_j - reference_work;
        if !(abs_work.is_finite() && work_error.abs() <= 1e-10 * abs_work) {
            return Err(format!(
                "parcel pressure work differs from the volume integral by {work_error} J"
            ));
        }
        let temperatures = node_ids
            .iter()
            .map(|&id| id.to_owned())
            .zip(self.temperatures)
            .collect();
        Ok(FinishedInterval {
            balance: self.balance,
            temperatures,
            radial_cells: self.radial_cells,
            multilayer_cells: self.multilayer_cells,
        })
    }
}

fn multilayer_stock(
    pipes: &BTreeMap<&str, PipeGeometry<'_>>,
    cells: &BTreeMap<String, Vec<multilayer::State>>,
) -> ([f64; 3], [f64; 3]) {
    let mut stock = [0.0; 3];
    let mut roundoff = [0.0; 3];
    for (id, profiles) in cells {
        let pipe = &pipes[id.as_str()];
        let model = pipe
            .multilayer
            .as_ref()
            .expect("active multilayer geometry");
        let length = pipe.forcing.length_m / profiles.len() as f64;
        model.add_stock(profiles, length, &mut stock, &mut roundoff);
    }
    (stock, roundoff)
}

fn solid_stock(
    pipes: &BTreeMap<&str, PipeGeometry<'_>>,
    radial_cells: &BTreeMap<String, Vec<RadialTemperature>>,
) -> [f64; 2] {
    let mut stock = [0.0; 2];
    for (id, temperatures) in radial_cells {
        let cell = pipes[id.as_str()].radial.expect("active radial geometry");
        for temperature in temperatures {
            let [wall, soil] = cell.stock_j(temperature);
            stock[0] += wall;
            stock[1] += soil;
        }
    }
    stock
}

fn enthalpy(
    eos: &dyn Eos,
    pressure: Pressure,
    temperature: Temperature,
    mixture: &Composition,
) -> Result<f64, String> {
    let h = eos
        .evaluate(pressure, temperature, mixture)
        .map_err(|why| why.to_string())?
        .values
        .enthalpy_j_kg;
    if h.is_finite() {
        Ok(h)
    } else {
        Err("nonfinite specific enthalpy".into())
    }
}

fn add_enthalpy_rate(total: &mut (f64, f64), rate: f64, enthalpy: f64) {
    let value = rate * enthalpy;
    total.0 += value;
    total.1 += value.abs();
}

fn stock(columns: &BTreeMap<String, BatchColumn>) -> Result<(f64, f64), String> {
    let (total, magnitude) = columns.values().flat_map(BatchColumn::parcels).try_fold(
        (0.0, 0.0),
        |(sum, abs), parcel| {
            let thermal = parcel.thermal.ok_or("missing thermal parcel state")?;
            let quantity = parcel.mass_kg * thermal.enthalpy_with_elevation_j_kg;
            Ok::<_, &str>((sum + quantity, abs + quantity.abs()))
        },
    )?;
    if total.is_finite() && magnitude.is_finite() {
        Ok((total, magnitude))
    } else {
        Err("nonfinite transport enthalpy inventory".into())
    }
}
