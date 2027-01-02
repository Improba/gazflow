//! Event-driven plug flow in mass coordinates and instantaneous nodal mixing.

mod delivery;
mod forward;
mod plan;
mod sweep;
#[cfg(test)]
mod sweep_tests;
mod thermal;

use delivery::{AuditRun, AuditState};
use plan::*;
pub use sweep::TransportExecution;
use thermal::ThermalRun;
pub use thermal::{PipeThermalCell, PipeThermalForcing, ThermalPhase, ThermalTransportBalance};

use std::{
    collections::{BTreeMap, BTreeSet},
    iter,
};

use serde::{Deserialize, Serialize};

use crate::{
    gas::composition::{COMPONENT_COUNT, Component, Composition},
    network::{Element, Network},
    result::Fingerprint,
    thermal::{
        multilayer,
        radial::{DynamicThermalInput, RadialTemperature},
    },
    units::Temperature,
};

use super::{
    Constituents,
    batches::{Batch, BatchColumn, End, ThermalMerge},
    delivery::{DeliveryAudit, DeliveryAuditInput, DeliveryBasis},
    mixing::{self, Transfer},
};

const MERGE_MOLE_FRACTION_TOLERANCE: f64 = 1e-12;
const COMPONENT_BALANCE_TOLERANCE: f64 = 1e-10;
type Moles = [f64; COMPONENT_COUNT];

/// Constant signed fluxes over a transport interval.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportFlows {
    /// Two fluxes per element in stored orientation, at its from and to ports.
    /// Positive at the from port feeds the pipe; positive at the to port drains it.
    pub element_ports_kg_s: BTreeMap<String, [f64; 2]>,
    /// External node fluxes, positive for injection, negative for deliveries.
    /// Omitted nodes have no external flux.
    pub external_kg_s: BTreeMap<String, f64>,
    /// Gas consumed by stations, keyed by station identifier.
    pub fuel_kg_s: BTreeMap<String, FuelWithdrawal>,
    /// Relative allowance for certified hydraulic balance residuals.
    pub relative_mass_balance_tolerance: f64,
    /// Absolute allowance for certified hydraulic balance residuals, in kg/s.
    pub absolute_mass_balance_tolerance_kg_s: f64,
}

/// Gas removed at a station's suction port or at its declared fuel supply.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelWithdrawal {
    pub node_id: String,
    pub mass_flow_kg_s: f64,
}

/// Inventories and cumulative external exchanges over an accepted interval.
/// Constituent arrays use GERG component order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportBalance {
    pub initial_mass_kg: f64,
    pub final_mass_kg: f64,
    pub injected_mass_kg: f64,
    pub withdrawn_mass_kg: f64,
    pub fuel_mass_kg: f64,
    pub initial_moles: Moles,
    pub final_moles: Moles,
    pub injected_moles: Moles,
    pub withdrawn_moles: Moles,
    pub fuel_moles: Moles,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery_audit: Option<DeliveryAudit>,
}

impl TransportBalance {
    /// Final minus initial inventory, less the net exchange with the exterior.
    pub fn mass_residual_kg(&self) -> f64 {
        (self.final_mass_kg - self.initial_mass_kg)
            - (self.injected_mass_kg - self.withdrawn_mass_kg - self.fuel_mass_kg)
    }

    /// Final minus initial inventory, less the net exchange, for each constituent.
    pub fn component_residual_moles(&self) -> Moles {
        std::array::from_fn(|i| {
            (self.final_moles[i] - self.initial_moles[i])
                - (self.injected_moles[i] - self.withdrawn_moles[i] - self.fuel_moles[i])
        })
    }

    /// Appends the next contiguous interval, retaining the starting inventory.
    pub fn accumulate(&mut self, next: Self) {
        self.final_mass_kg = next.final_mass_kg;
        self.final_moles = next.final_moles;
        self.injected_mass_kg += next.injected_mass_kg;
        self.withdrawn_mass_kg += next.withdrawn_mass_kg;
        self.fuel_mass_kg += next.fuel_mass_kg;
        add_scaled(&mut self.injected_moles, next.injected_moles, 1.0);
        add_scaled(&mut self.withdrawn_moles, next.withdrawn_moles, 1.0);
        add_scaled(&mut self.fuel_moles, next.fuel_moles, 1.0);
        if let Some(report) = next.delivery_audit {
            match &mut self.delivery_audit {
                Some(total) => total.append(report),
                None => self.delivery_audit = Some(report),
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum ElementKind {
    Storage,
    Direct,
    Station { external_fuel_node: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ElementPorts {
    from: String,
    to: String,
    kind: ElementKind,
}

/// Opt-in conservative reduction of adjacent inlet parcels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParcelReduction {
    /// Maximum number of parcels in any one pipe.
    pub max_parcels_per_pipe: usize,
    /// Width of the fixed, zero-anchored mole-fraction classes.
    pub mole_fraction_bin_width: f64,
    /// Inclusive lower thresholds that may never be crossed by a merge.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub protected_mole_fractions: BTreeMap<Component, Vec<f64>>,
}

impl ParcelReduction {
    /// Checks the capacity, class width and declared protection thresholds.
    pub fn validate(&self) -> Result<(), String> {
        if self.max_parcels_per_pipe == 0 {
            return Err("maximum parcel count must be positive".into());
        }
        if !(f64::EPSILON..=1.0).contains(&self.mole_fraction_bin_width) {
            return Err("mole fraction class width must be between machine epsilon and one".into());
        }
        if self
            .protected_mole_fractions
            .values()
            .flatten()
            .any(|threshold| !(0.0..=1.0).contains(threshold))
        {
            return Err("protected mole fractions must be between zero and one".into());
        }
        Ok(())
    }

    pub(super) fn same_class(&self, a: &Composition, b: &Composition) -> bool {
        let class = |fraction: f64| (fraction / self.mole_fraction_bin_width).floor();
        a.fractions()
            .iter()
            .zip(b.fractions())
            .all(|(&x, &y)| x == y || class(x) == class(y))
            && self
                .protected_mole_fractions
                .iter()
                .all(|(component, thresholds)| {
                    let i = *component as usize;
                    thresholds.iter().all(|&threshold| {
                        (a.fractions()[i] >= threshold) == (b.fractions()[i] >= threshold)
                    })
                })
    }
}

/// Divide the composition class width on selected physical pipes. Capacity,
/// delivery thresholds and the rule protecting origin fractions are unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParcelRefinement {
    pub pipes: BTreeSet<String>,
    pub subdivisions: u32,
}

impl ParcelRefinement {
    fn validate(
        &self,
        base: &ParcelReduction,
        columns: &BTreeMap<String, BatchColumn>,
    ) -> Result<(), String> {
        if self.subdivisions < 2
            || base.mole_fraction_bin_width / f64::from(self.subdivisions) < f64::EPSILON
            || self.pipes.is_empty()
        {
            return Err("invalid parcel refinement or empty selection".into());
        }
        for id in &self.pipes {
            if !columns.contains_key(id) {
                return Err(format!("{id}: unknown storage pipe in parcel refinement"));
            }
        }
        Ok(())
    }
}

/// Material state, independent of the hydraulic mesh. The serialized topology
/// lets a resumed state detect changed pipe orientations and fuel connections.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportState {
    /// Preserve the closure across thermal restarts, including an explicit switch back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) parcel_volume_storage: bool,
    #[serde(skip)]
    execution: TransportExecution,
    columns: BTreeMap<String, BatchColumn>,
    nodes: BTreeMap<String, Composition>,
    topology: BTreeMap<String, ElementPorts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    node_temperatures: Option<BTreeMap<String, Temperature>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    thermal_elevations_m: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    radial_cells: BTreeMap<String, Vec<RadialTemperature>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    multilayer_cells: BTreeMap<String, Vec<multilayer::State>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radial_pipe_sha256: Option<Fingerprint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery_audit: Option<Box<AuditState>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parcel_reduction: Option<ParcelReduction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parcel_refinement: Option<ParcelRefinement>,
}

fn protect_audited_limits(policy: &mut ParcelReduction, input: &DeliveryAuditInput) {
    let limits = policy
        .protected_mole_fractions
        .entry(Component::Hydrogen)
        .or_default();
    limits.extend(input.hydrogen_boundaries());
    limits.sort_unstable_by(f64::total_cmp);
    limits.dedup();
}

fn topology(network: &Network) -> Result<BTreeMap<String, ElementPorts>, String> {
    let ports: BTreeMap<_, _> = network
        .elements
        .iter()
        .map(|element| {
            let link = element.link();
            let kind = match element {
                Element::Pipe { .. } => ElementKind::Storage,
                Element::CompressorStation { fuel_gas_node, .. } => ElementKind::Station {
                    external_fuel_node: fuel_gas_node
                        .as_ref()
                        .filter(|id| **id != link.from)
                        .cloned(),
                },
                _ => ElementKind::Direct,
            };
            (
                link.id.clone(),
                ElementPorts {
                    from: link.from.clone(),
                    to: link.to.clone(),
                    kind,
                },
            )
        })
        .collect();
    if ports.len() != network.elements.len() {
        return Err("duplicate transport element identifier".into());
    }
    Ok(ports)
}

impl TransportState {
    /// Builds transport inventory from one ordered column per pipe and one
    /// initial composition per node.
    pub fn new(
        network: &Network,
        columns: BTreeMap<String, BatchColumn>,
        nodes: BTreeMap<String, Composition>,
    ) -> Result<Self, String> {
        Self::build(network, columns, nodes, None)
    }

    /// Builds a thermal inventory from thermal parcels and the initial temperatures of the nodes.
    pub fn new_thermal(
        network: &Network,
        columns: BTreeMap<String, BatchColumn>,
        nodes: BTreeMap<String, Composition>,
        node_temperatures: BTreeMap<String, Temperature>,
    ) -> Result<Self, String> {
        Self::build(network, columns, nodes, Some(node_temperatures))
    }

    fn build(
        network: &Network,
        columns: BTreeMap<String, BatchColumn>,
        nodes: BTreeMap<String, Composition>,
        node_temperatures: Option<BTreeMap<String, Temperature>>,
    ) -> Result<Self, String> {
        let thermal_elevations_m = if node_temperatures.is_some() {
            elevations(network)
        } else {
            BTreeMap::new()
        };
        let result = Self {
            parcel_volume_storage: false,
            execution: TransportExecution::default(),
            columns,
            nodes,
            topology: topology(network)?,
            node_temperatures,
            thermal_elevations_m,
            radial_cells: BTreeMap::new(),
            multilayer_cells: BTreeMap::new(),
            radial_pipe_sha256: None,
            delivery_audit: None,
            parcel_reduction: None,
            parcel_refinement: None,
        };
        result.validate_nodes(network)?;
        result.validate_storage()?;
        Ok(result)
    }

    /// Validates identities, orientation and inventory before resuming a state
    /// loaded from a checkpoint.
    pub fn validate(&self, network: &Network) -> Result<(), String> {
        self.validate_nodes(network)?;
        if self.topology != topology(network)? {
            return Err("transport topology differs from network".into());
        }
        if self.node_temperatures.is_some() && self.thermal_elevations_m != elevations(network) {
            return Err("thermal transport elevations differ from network".into());
        }
        if let Some(audit) = &self.delivery_audit {
            audit.input.validate(network)?;
        }
        self.validate_storage()
    }

    fn validate_nodes(&self, network: &Network) -> Result<(), String> {
        let mut ids: Vec<_> = network.nodes.iter().map(|node| &node.id).collect();
        ids.sort_unstable();
        if self.nodes.keys().ne(ids) {
            return Err("transport node inventory differs from network nodes".into());
        }
        Ok(())
    }

    fn validate_storage(&self) -> Result<(), String> {
        let pipes = self
            .topology
            .iter()
            .filter(|(_, port)| port.kind == ElementKind::Storage)
            .map(|(id, _)| id);
        if self.columns.keys().ne(pipes) {
            return Err("transport inventory must have exactly one column per pipe".into());
        }
        for (id, element) in &self.topology {
            let fuel_node = match &element.kind {
                ElementKind::Station { external_fuel_node } => external_fuel_node.as_ref(),
                _ => None,
            };
            for node in [&element.from, &element.to].into_iter().chain(fuel_node) {
                if !self.nodes.contains_key(node) {
                    return Err(format!("{id}: unknown transport node {node}"));
                }
            }
        }
        let thermal = self.node_temperatures.is_some();
        if let Some(temperatures) = &self.node_temperatures {
            if self.nodes.keys().ne(temperatures.keys())
                || self.nodes.keys().ne(self.thermal_elevations_m.keys())
                || self.thermal_elevations_m.values().any(|z| !z.is_finite())
            {
                return Err(
                    "thermal history must contain temperature and elevation at each node".into(),
                );
            }
        } else if !self.thermal_elevations_m.is_empty() {
            return Err("isothermal transport history contains thermal elevations".into());
        }
        if self.radial_cells.is_empty() != self.radial_pipe_sha256.is_none()
            || self
                .radial_cells
                .iter()
                .any(|(id, cells)| !thermal || !self.columns.contains_key(id) || cells.is_empty())
        {
            return Err("invalid radial thermal history".into());
        }
        if self.multilayer_cells.iter().any(|(id, cells)| {
            !thermal
                || !self.columns.contains_key(id)
                || self.radial_cells.contains_key(id)
                || cells.is_empty()
                || cells.iter().any(|cell| cell.temperatures_k().is_empty())
        }) {
            return Err("invalid multilayer thermal history".into());
        }
        if self
            .columns
            .values()
            .flat_map(BatchColumn::parcels)
            .any(|batch| batch.thermal.is_some() != thermal)
        {
            return Err("transport inventory mixes thermal and isothermal states".into());
        }
        if let Some(audit) = &self.delivery_audit {
            audit.validate(&self.nodes, &self.columns)?;
        } else if self
            .columns
            .values()
            .flat_map(BatchColumn::parcels)
            .any(|batch| batch.origins.is_some())
        {
            return Err("checkpoint contains provenance without a delivery audit".into());
        }
        if let Some(policy) = &self.parcel_reduction {
            policy.validate()?;
            self.check_parcel_capacity(policy)?;
            if let Some(local) = &self.parcel_refinement {
                local.validate(policy, &self.columns)?;
            }
        } else if self.parcel_refinement.is_some() {
            return Err("parcel refinement without a reduction policy".into());
        }
        Ok(())
    }

    /// Attach initial temperatures to a new thermal transport state.
    pub fn initialize_radial(
        &mut self,
        model: &DynamicThermalInput,
        cells: BTreeMap<String, Vec<RadialTemperature>>,
    ) -> Result<(), String> {
        if self.node_temperatures.is_none()
            || !self.radial_cells.is_empty()
            || cells
                .keys()
                .any(|id| self.multilayer_cells.contains_key(id))
            || cells.keys().ne(model.pipes.keys())
            || cells
                .iter()
                .any(|(id, field)| !self.columns.contains_key(id) || field.is_empty())
        {
            return Err("radial initialization differs from thermal inventory".into());
        }
        self.radial_pipe_sha256 = if cells.is_empty() {
            None
        } else {
            Some(model.pipe_fingerprint()?)
        };
        self.radial_cells = cells;
        Ok(())
    }

    /// Wall and soil temperatures in hydraulic cell order.
    pub fn radial_cells(&self) -> &BTreeMap<String, Vec<RadialTemperature>> {
        &self.radial_cells
    }

    /// Attach initial radial profiles in stored hydraulic cell order.
    pub fn initialize_multilayer(
        &mut self,
        model: &DynamicThermalInput,
        cells: BTreeMap<String, Vec<multilayer::State>>,
    ) -> Result<(), String> {
        if self.node_temperatures.is_none()
            || !self.multilayer_cells.is_empty()
            || cells.keys().ne(model.multilayer.keys())
            || cells.iter().any(|(id, field)| {
                !self.columns.contains_key(id)
                    || field.is_empty()
                    || self.radial_cells.contains_key(id)
                    || model.pipes.contains_key(id)
            })
        {
            return Err("multilayer initialization differs from thermal inventory".into());
        }
        check_profiles(model, &cells)?;
        self.multilayer_cells = cells;
        Ok(())
    }

    /// Profiles ordered first in pipe orientation, then by increasing radius.
    pub fn multilayer_cells(&self) -> &BTreeMap<String, Vec<multilayer::State>> {
        &self.multilayer_cells
    }

    pub(crate) fn validate_radial(
        &self,
        model: Option<&DynamicThermalInput>,
        cell_count: impl Fn(&str) -> Option<usize>,
    ) -> Result<(), String> {
        if let Some(dynamic) = model.filter(|m| !m.multilayer.is_empty()) {
            if self.multilayer_cells.keys().ne(dynamic.multilayer.keys())
                || self.multilayer_cells.iter().any(|(id, cells)| {
                    dynamic.pipes.contains_key(id) || cell_count(id) != Some(cells.len())
                })
            {
                return Err(
                    "restart multilayer history differs from the declared pipe model or mesh"
                        .into(),
                );
            }
            check_profiles(dynamic, &self.multilayer_cells)?;
        } else if !self.multilayer_cells.is_empty() {
            return Err("restart contains undeclared multilayer profiles".into());
        }
        let model = model.filter(|model| !model.pipes.is_empty());
        match model {
            None if self.radial_cells.is_empty() && self.radial_pipe_sha256.is_none() => Ok(()),
            Some(model)
                if self.radial_cells.keys().eq(model.pipes.keys())
                    && self.radial_pipe_sha256.as_ref() == Some(&model.pipe_fingerprint()?)
                    && self
                        .radial_cells
                        .iter()
                        .all(|(id, cells)| cell_count(id) == Some(cells.len())) =>
            {
                Ok(())
            }
            _ => Err("restart radial history differs from the declared pipe model or mesh".into()),
        }
    }

    /// Enables bounded parcel transport. An existing checkpoint keeps its selected policy.
    /// No state is discarded when a requested policy cannot hold the current inventory.
    pub fn enable_parcel_reduction(&mut self, policy: ParcelReduction) -> Result<(), String> {
        self.configure_reduction(policy, None)
    }

    /// Install global and local classes together, before the first reduced step.
    pub fn enable_refined_parcel_reduction(
        &mut self,
        policy: ParcelReduction,
        local: ParcelRefinement,
    ) -> Result<(), String> {
        local.validate(&policy, &self.columns)?;
        self.configure_reduction(policy, Some(local))
    }

    /// Local resolution saved with the transport checkpoint.
    pub fn parcel_refinement(&self) -> Option<&ParcelRefinement> {
        self.parcel_refinement.as_ref()
    }

    fn configure_reduction(
        &mut self,
        mut policy: ParcelReduction,
        local: Option<ParcelRefinement>,
    ) -> Result<(), String> {
        policy.validate()?;
        if let Some(audit) = &self.delivery_audit {
            protect_audited_limits(&mut policy, &audit.input);
        }
        if self
            .parcel_reduction
            .as_ref()
            .is_some_and(|active| active != &policy || self.parcel_refinement != local)
        {
            return Err("parcel reduction policy differs from the saved transport history".into());
        }
        self.check_parcel_capacity(&policy)?;
        self.parcel_reduction = Some(policy);
        self.parcel_refinement = local;
        Ok(())
    }

    /// The reduction policy saved with this material history, if enabled.
    pub fn parcel_reduction(&self) -> Option<&ParcelReduction> {
        self.parcel_reduction.as_ref()
    }

    fn check_parcel_capacity(&self, policy: &ParcelReduction) -> Result<(), String> {
        for (id, column) in &self.columns {
            let count = column.parcels().count();
            if count > policy.max_parcels_per_pipe {
                return Err(format!(
                    "{id}: saved inventory has {count} parcels, above the configured limit of {}",
                    policy.max_parcels_per_pipe
                ));
            }
        }
        Ok(())
    }

    /// Trace subsequent injections and tag the existing inventory as initial stock.
    pub fn enable_delivery_audit(
        &mut self,
        network: &Network,
        input: DeliveryAuditInput,
        basis: DeliveryBasis,
    ) -> Result<(), String> {
        if self.delivery_audit.is_some() || !basis.valid_reference() {
            return Err("invalid delivery audit basis or audit already initialized".into());
        }
        input.validate(network)?;
        self.validate(network)?;
        let audit = AuditState::new(input, basis, &self.nodes);
        let initial = audit.initial_origin();
        for parcel in self.columns.values_mut().flat_map(BatchColumn::parcels_mut) {
            parcel.origins = Some(initial.clone());
        }
        if let Some(policy) = &mut self.parcel_reduction {
            protect_audited_limits(policy, &audit.input);
        }
        self.delivery_audit = Some(Box::new(audit));
        Ok(())
    }

    /// Audit through the last observation accepted by the transport solver.
    pub fn delivery_audit(&self) -> Option<&DeliveryAudit> {
        self.delivery_audit.as_ref()?.cumulative.as_ref()
    }

    /// Ordered material inventory for each physical pipe.
    pub fn columns(&self) -> &BTreeMap<String, BatchColumn> {
        &self.columns
    }

    /// Corrects the gas received at both ends of a pipe in a predicted inventory, in kg.
    pub(crate) fn shift_pipe(&mut self, id: &str, received_kg: [f64; 2]) -> Result<(), String> {
        let column = self.columns.get_mut(id).ok_or("unknown pipe")?;
        for (end, mass_kg) in [End::Left, End::Right].into_iter().zip(received_kg) {
            column
                .shift(end, mass_kg)
                .map_err(|why| format!("{id}: {why}"))?;
        }
        Ok(())
    }

    /// Instantaneous node mixture at the last accepted time. Idle nodes retain
    /// their previous reference. An outlet event exactly at the end exposes
    /// the next parcel here, while the balance integrates the preceding parcel.
    pub fn nodes(&self) -> &BTreeMap<String, Composition> {
        &self.nodes
    }

    /// Instantaneous nodal temperatures at the last accepted time.
    pub fn node_temperatures(&self) -> Option<&BTreeMap<String, Temperature>> {
        self.node_temperatures.as_ref()
    }

    /// Set a runtime execution policy. Clones share the supplied pool.
    /// A serialized checkpoint contains no worker configuration and
    /// restarts in reference mode until this method is called again.
    pub fn set_execution(&mut self, execution: TransportExecution) {
        self.execution = execution;
    }

    /// Advances one hydraulic flux snapshot, stopping internally at every
    /// composition front. An invalid interval leaves the input state intact.
    pub fn advance(
        &mut self,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        duration_s: f64,
    ) -> Result<TransportBalance, String> {
        self.advance_in(&Constituents::Gerg, flows, injections, duration_s)
    }

    /// As `advance`, for any constituent set: the cases of every composition are read with the
    /// molar masses of `constituents`.
    pub fn advance_in(
        &mut self,
        constituents: &Constituents,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        duration_s: f64,
    ) -> Result<TransportBalance, String> {
        Ok(self
            .advance_with_sources(
                constituents,
                flows,
                injections,
                duration_s,
                None,
                None,
                true,
                self.execution.configured(self.columns.len()),
            )?
            .0)
    }

    /// Advances the same parcel transport with thermal exchange, pressure
    /// work and the enthalpy flux at every outlet.
    pub fn advance_thermal(
        &mut self,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        duration_s: f64,
        phase: &ThermalPhase<'_>,
    ) -> Result<(TransportBalance, ThermalTransportBalance), String> {
        let (material, thermal) = self.advance_with_sources(
            &Constituents::Gerg,
            flows,
            injections,
            duration_s,
            Some(phase),
            None,
            true,
            TransportExecution::Reference,
        )?;
        Ok((
            material,
            thermal.ok_or("missing thermal transport balance")?,
        ))
    }

    /// Advects the thermal parcels without pressure work nor exchange with the wall or the
    /// ground: each parcel keeps its enthalpy, and the wall and soil temperatures stay as
    /// they are. This is the gas seen by the hydraulic stages of the coupled thermal model,
    /// whose storage law carries the work and the exchange of the step itself.
    pub fn advance_thermal_advection(
        &mut self,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        duration_s: f64,
        phase: &ThermalPhase<'_>,
        model: Option<&DynamicThermalInput>,
    ) -> Result<(TransportBalance, ThermalTransportBalance), String> {
        let (material, thermal) = self.advance_with_sources(
            &Constituents::Gerg,
            flows,
            injections,
            duration_s,
            Some(phase),
            model,
            false,
            TransportExecution::Reference,
        )?;
        Ok((
            material,
            thermal.ok_or("missing thermal transport balance")?,
        ))
    }

    /// Advance with position-fixed heat storage and the same conservative parcels.
    pub fn advance_thermal_dynamic(
        &mut self,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        duration_s: f64,
        phase: &ThermalPhase<'_>,
        model: &DynamicThermalInput,
    ) -> Result<(TransportBalance, ThermalTransportBalance), String> {
        let (material, thermal) = self.advance_with_sources(
            &Constituents::Gerg,
            flows,
            injections,
            duration_s,
            Some(phase),
            Some(model),
            true,
            TransportExecution::Reference,
        )?;
        Ok((
            material,
            thermal.ok_or("missing thermal transport balance")?,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn advance_with_sources(
        &mut self,
        constituents: &Constituents,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        duration_s: f64,
        phase: Option<&ThermalPhase<'_>>,
        model: Option<&DynamicThermalInput>,
        sources: bool,
        execution: TransportExecution,
    ) -> Result<(TransportBalance, Option<ThermalTransportBalance>), String> {
        if !duration_s.is_finite() || duration_s <= 0.0 {
            return Err("transport interval must be finite and positive".into());
        }
        self.validate_storage()?;
        if matches!(constituents, Constituents::Sources(_))
            && self
                .parcel_reduction
                .as_ref()
                .is_some_and(|policy| !policy.protected_mole_fractions.is_empty())
        {
            return Err(
                "species thresholds are unavailable for gas described by global source properties"
                    .into(),
            );
        }
        if self.node_temperatures.is_some() != phase.is_some() {
            return Err("thermal forcing does not match the transport history".into());
        }
        self.validate_radial(model, |id| phase?.pipes.get(id).map(|p| p.cells.len()))?;
        let plan = FluxPlan::new(self, flows, injections, *constituents)?;
        // Resolve identifiers once per hydraulic interval, outside the front loop.
        let local = self.parcel_refinement.as_ref().map(|settings| {
            let mut policy = self.parcel_reduction.clone().expect("validated reduction");
            policy.mole_fraction_bin_width /= f64::from(settings.subdivisions);
            let selected: Vec<_> = plan
                .pipes
                .iter()
                .map(|pipe| settings.pipes.contains(pipe.id))
                .collect();
            (policy, selected)
        });
        let mut audit = self
            .delivery_audit
            .as_ref()
            .map(|settings| {
                if *constituents != Constituents::Gerg {
                    return Err(
                        "delivery audit requires identifiable GERG constituent composition".into(),
                    );
                }
                AuditRun::new(settings, &self.columns, &plan)
            })
            .transpose()?;
        let mut thermal = phase
            .map(|phase| ThermalRun::new(self, &plan, phase, model))
            .transpose()?;
        let mut columns = self.columns.clone();
        // validate_storage checks exactly the storage keys. FluxPlan keeps all
        // of them in BTreeMap order, even at zero flow. Only column contents
        // change during this advance, so each front can use paired iterators.
        debug_assert!(
            plan.pipes
                .iter()
                .map(|pipe| pipe.id)
                .eq(columns.keys().map(String::as_str))
        );
        let mut nodes: Vec<_> = self.nodes.values().copied().collect();
        let (initial_mass_kg, initial_moles) = inventory(&columns, constituents)?;
        let mut balance = TransportBalance {
            initial_mass_kg,
            initial_moles,
            ..Default::default()
        };
        let mut defect = HydraulicDefect::default();
        // Within one fixed plan, unchanged outlets give the same mixing
        // system, including reachability. Idle nodes retain their old values.
        // Never reuse across advances or skip thermal or delivery accounting.
        let mut mix_required = true;
        let mut forward = if thermal.is_none() && audit.is_none() {
            forward::Forward::new(&plan, &nodes)
        } else {
            None
        };
        let reduction = |index: usize| match &local {
            Some((policy, selected)) if selected[index] => Some(policy),
            _ => self.parcel_reduction.as_ref(),
        };
        if let Some(cache) = forward
            .as_mut()
            .filter(|_| !matches!(execution, TransportExecution::Reference))
        {
            sweep::Sweep {
                plan: &plan,
                nodes: &mut nodes,
                cache,
                balance: &mut balance,
                defect: &mut defect,
            }
            .run(&mut columns, reduction, duration_s, execution)?;
        } else {
            // One hydraulic interval, including its final sample. A subsequent
            // advance borrows a new plan, even when the network is unchanged.
            let mut mixer = mixing::FixedMixing::new(
                &plan.node_ids,
                &plan.direct,
                &plan.incoming,
                &plan.outgoing,
                plan.negligible_kg_s,
            );
            integrate(duration_s, |remaining| {
                let interval = plan
                    .pipes
                    .iter()
                    .zip(columns.values())
                    .map(|(pipe, column)| column.next_front_s(pipe.out_of_pipe))
                    .fold(remaining, f64::min);
                let interval = front_interval(interval)?;
                if let Some(cache) = &mut forward {
                    cache.update(&plan, &columns, &mut nodes)?;
                } else if mix_required {
                    nodes = plan.mix(&mut mixer, &columns, &nodes)?;
                }
                if let Some(thermal) = thermal.as_mut() {
                    if sources {
                        thermal.relax(&mut columns, 0.5 * interval)?;
                    }
                    thermal.mix(&plan, &columns, &nodes)?;
                    thermal.exchange(&plan, interval);
                }
                if let Some(audit) = audit.as_mut() {
                    audit.mix(&plan, &columns)?;
                    audit.observe(&plan, &nodes, interval);
                }
                let concentration = |i: usize| {
                    forward.as_ref().map_or_else(
                        || constituents.concentrations_mol_kg(&nodes[i]),
                        |cache| cache.actual[i],
                    )
                };
                plan.exchange(concentration, interval, &mut balance);
                plan.measure_hydraulic_defect(concentration, interval, &mut defect);
                mix_required = thermal.is_some() || audit.is_some();
                for (index, (pipe, column)) in
                    plan.pipes.iter().zip(columns.values_mut()).enumerate()
                {
                    let previous =
                        (forward.is_none() && !mix_required).then(|| pipe.outlet_bits(column));
                    let mut column_changed = column
                        .withdraw_ports(pipe.out_of_pipe.map(|flow| flow * interval))
                        .map_err(|why| format!("{}: {why}", pipe.id))?;
                    for (port, end) in [End::Left, End::Right].into_iter().enumerate() {
                        let mass_kg = pipe.into_pipe[port] * interval;
                        if mass_kg == 0.0 {
                            continue;
                        }
                        let node = pipe.nodes[port];
                        let mut parcel = thermal.as_ref().map_or_else(
                            || Batch::isothermal(mass_kg, nodes[node]),
                            |thermal| thermal.parcel(mass_kg, nodes[node], node),
                        );
                        if let Some(audit) = audit.as_ref().filter(|_| mass_kg > 0.0) {
                            parcel.origins = Some(audit.origins(node));
                        }
                        let merge = thermal.as_ref().map(|thermal| thermal.merge_rule(node));
                        column_changed |= column
                            .feed(
                                end,
                                parcel,
                                MERGE_MOLE_FRACTION_TOLERANCE,
                                reduction(index),
                                merge.as_ref(),
                                constituents,
                            )
                            .map_err(|why| format!("{}: {why}", pipe.id))?;
                    }
                    if column_changed && let Some(cache) = &mut forward {
                        cache.invalidate(pipe);
                    }
                    if previous.is_some_and(|bits| bits != pipe.outlet_bits(column)) {
                        mix_required = true;
                    }
                    if column.at(End::Left).is_none() {
                        return Err(format!("{}: transport would empty the pipe", pipe.id));
                    }
                }
                if let Some(thermal) = thermal.as_mut().filter(|_| sources) {
                    thermal.relax(&mut columns, 0.5 * interval)?;
                }
                Ok(interval)
            })?;
            if let Some(cache) = &mut forward {
                cache.update(&plan, &columns, &mut nodes)?;
            } else if mix_required {
                nodes = plan.mix(&mut mixer, &columns, &nodes)?;
            }
        }
        (balance.final_mass_kg, balance.final_moles) = inventory(&columns, constituents)?;
        balance.check(&defect)?;
        let finished_audit = audit
            .map(|mut audit| {
                audit.mix(&plan, &columns)?;
                audit.finish(&plan, &columns, &balance, duration_s, defect.mass)
            })
            .transpose()?;
        let thermal = thermal
            .map(|mut thermal| {
                thermal.mix(&plan, &columns, &nodes)?;
                thermal.finish(&columns, &plan.node_ids, duration_s)
            })
            .transpose()?;
        // Both views follow the unchanged topology in node identifier order.
        for (previous, next) in self.nodes.values_mut().zip(nodes) {
            *previous = next;
        }
        self.columns = columns;
        if let Some(interval) = finished_audit {
            balance.delivery_audit = Some(
                self.delivery_audit
                    .as_mut()
                    .expect("active audit")
                    .commit(interval),
            );
        }
        let thermal = thermal.map(|interval| {
            self.node_temperatures = Some(interval.temperatures);
            self.radial_cells = interval.radial_cells;
            self.multilayer_cells = interval.multilayer_cells;
            interval.balance
        });
        Ok((balance, thermal))
    }
}

fn front_interval(interval: f64) -> Result<f64, String> {
    if interval > 0.0 && interval.is_finite() {
        Ok(interval)
    } else {
        Err("transport front time is outside floating-point range".into())
    }
}

fn integrate(
    duration_s: f64,
    mut step: impl FnMut(f64) -> Result<f64, String>,
) -> Result<(), String> {
    let mut remaining = duration_s;
    let mut clock_correction = 0.0;
    while remaining > 0.0 {
        let interval = step(remaining)?;
        if interval == remaining {
            break;
        }
        // A short-lived parcel can occupy less than one ulp of the clock.
        // Retain that elapsed time for the next subtraction.
        let increment = -interval - clock_correction;
        let next = remaining + increment;
        clock_correction = (next - remaining) - increment;
        remaining = next;
    }
    Ok(())
}

fn check_profiles(
    model: &DynamicThermalInput,
    cells: &BTreeMap<String, Vec<multilayer::State>>,
) -> Result<(), String> {
    for (id, profiles) in cells {
        let geometry = model.multilayer[id]
            .build()
            .map_err(|why| format!("{id}: {why}"))?;
        for profile in profiles {
            geometry
                .check_state(profile)
                .map_err(|why| format!("{id}: {why}"))?;
        }
    }
    Ok(())
}

fn elevations(network: &Network) -> BTreeMap<String, f64> {
    network
        .nodes
        .iter()
        .map(|node| (node.id.clone(), node.elevation_m))
        .collect()
}

impl TransportBalance {
    fn check(&self, defect: &HydraulicDefect) -> Result<(), String> {
        // Bound integration error separately from the hydraulic defects already
        // certified at the nodes and ports. Publish the uncorrected ledger.
        let mass_scale = self
            .initial_mass_kg
            .max(self.final_mass_kg)
            .max(self.injected_mass_kg + self.withdrawn_mass_kg + self.fuel_mass_kg);
        let mass_bound = defect.mass + COMPONENT_BALANCE_TOLERANCE * mass_scale;
        let residual = self.mass_residual_kg();
        if !(mass_bound.is_finite() && residual.abs() <= mass_bound) {
            return Err(format!(
                "transport mass ledger does not close: {residual} kg"
            ));
        }
        for (i, residual) in self.component_residual_moles().into_iter().enumerate() {
            let scale = self.initial_moles[i]
                .max(self.final_moles[i])
                .max(self.injected_moles[i] + self.withdrawn_moles[i] + self.fuel_moles[i]);
            let bound = defect.moles[i] + COMPONENT_BALANCE_TOLERANCE * scale;
            if !(bound.is_finite() && residual.abs() <= bound) {
                return Err(format!(
                    "transport ledger for constituent {i} does not close: {residual} mol"
                ));
            }
        }
        Ok(())
    }
}

fn inventory(
    columns: &BTreeMap<String, BatchColumn>,
    constituents: &Constituents,
) -> Result<(f64, Moles), String> {
    let mut mass = 0.0;
    let mut moles = [0.0; COMPONENT_COUNT];
    for column in columns.values() {
        mass += column.mass_kg();
        add_scaled(&mut moles, column.component_moles_in(constituents), 1.0);
    }
    if iter::once(&mass)
        .chain(&moles)
        .any(|value| !value.is_finite())
    {
        return Err("nonfinite material inventory".into());
    }
    Ok((mass, moles))
}

fn add_scaled(total: &mut Moles, partial: Moles, scale: f64) {
    for (sum, value) in total.iter_mut().zip(partial) {
        *sum += scale * value;
    }
}
