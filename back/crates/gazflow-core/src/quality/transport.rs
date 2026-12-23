//! Event-driven plug flow in mass coordinates and instantaneous nodal mixing.

mod delivery;
mod thermal;

use delivery::{AuditRun, AuditState};
use thermal::ThermalRun;
pub use thermal::{PipeThermalCell, PipeThermalForcing, ThermalPhase, ThermalTransportBalance};

use std::{collections::BTreeMap, iter};

use serde::{Deserialize, Serialize};

use crate::{
    gas::composition::{COMPONENT_COUNT, Component, Composition},
    network::{Element, Network},
    result::Fingerprint,
    thermal::radial::{DynamicThermalInput, RadialTemperature},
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
        if self.protected_mole_fractions.values().flatten().any(|threshold| {
            !(0.0..=1.0).contains(threshold)
        }) {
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
            && self.protected_mole_fractions.iter().all(|(component, thresholds)| {
                let i = *component as usize;
                thresholds.iter().all(|&threshold| {
                    (a.fractions()[i] >= threshold) == (b.fractions()[i] >= threshold)
                })
            })
    }
}

/// Material state, independent of the hydraulic mesh. The serialized topology
/// lets a resumed state detect changed pipe orientations and fuel connections.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportState {
    columns: BTreeMap<String, BatchColumn>,
    nodes: BTreeMap<String, Composition>,
    topology: BTreeMap<String, ElementPorts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    node_temperatures: Option<BTreeMap<String, Temperature>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    thermal_elevations_m: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    radial_cells: BTreeMap<String, Vec<RadialTemperature>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    radial_pipe_sha256: Option<Fingerprint>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery_audit: Option<Box<AuditState>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parcel_reduction: Option<ParcelReduction>,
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

struct PipeFlux<'a> {
    id: &'a str,
    nodes: [usize; 2],
    into_pipe: [f64; 2],
    out_of_pipe: [f64; 2],
}

impl PipeFlux<'_> {
    // These are the only time-varying inputs that this column supplies to
    // FluxPlan::mix. Include both ports on a draining pipe and preserve -0.
    fn outlet_bits(&self, column: &BatchColumn) -> [Option<[u64; COMPONENT_COUNT]>; 2] {
        std::array::from_fn(|i| {
            if self.out_of_pipe[i] > 0.0 {
                column
                    .at([End::Left, End::Right][i])
                    .map(|batch| batch.composition.fractions().map(f64::to_bits))
            } else {
                None
            }
        })
    }
}

struct FluxPlan<'a> {
    node_ids: Vec<&'a str>,
    external: Vec<f64>,
    injection: Vec<Option<Composition>>,
    pipes: Vec<PipeFlux<'a>>,
    direct: Vec<Transfer>,
    direct_ids: Vec<&'a str>,
    fuel: Vec<(usize, f64)>,
    incoming: Vec<f64>,
    outgoing: Vec<f64>,
    /// Flow under which a node without upstream reference is idle: relative tolerance times the
    /// gas injected at the boundaries.
    negligible_kg_s: f64,
    element_defects: Vec<(usize, f64)>,
    constituents: Constituents,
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
            columns,
            nodes,
            topology: topology(network)?,
            node_temperatures,
            thermal_elevations_m,
            radial_cells: BTreeMap::new(),
            radial_pipe_sha256: None,
            delivery_audit: None,
            parcel_reduction: None,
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

    pub(crate) fn validate_radial(
        &self,
        model: Option<&DynamicThermalInput>,
        cell_count: impl Fn(&str) -> Option<usize>,
    ) -> Result<(), String> {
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
    pub fn enable_parcel_reduction(&mut self, mut policy: ParcelReduction) -> Result<(), String> {
        policy.validate()?;
        if self.parcel_reduction.as_ref().is_some_and(|active| active != &policy) {
            return Err("parcel reduction policy differs from the saved transport history".into());
        }
        self.check_parcel_capacity(&policy)?;
        if let Some(audit) = &self.delivery_audit {
            protect_audited_limits(&mut policy, &audit.input);
        }
        self.parcel_reduction = Some(policy);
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
            column.shift(end, mass_kg).map_err(|why| format!("{id}: {why}"))?;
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
            .advance_with_sources(constituents, flows, injections, duration_s, None, None)?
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
        )?;
        Ok((
            material,
            thermal.ok_or("missing thermal transport balance")?,
        ))
    }

    fn advance_with_sources(
        &mut self,
        constituents: &Constituents,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        duration_s: f64,
        phase: Option<&ThermalPhase<'_>>,
        model: Option<&DynamicThermalInput>,
    ) -> Result<(TransportBalance, Option<ThermalTransportBalance>), String> {
        if !duration_s.is_finite() || duration_s <= 0.0 {
            return Err("transport interval must be finite and positive".into());
        }
        self.validate_storage()?;
        if matches!(constituents, Constituents::Sources(_))
            && self.parcel_reduction.as_ref().is_some_and(|policy| !policy.protected_mole_fractions.is_empty())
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
        // One hydraulic interval, including its final sample. A subsequent
        // advance borrows a new plan, even when the network is unchanged.
        let mut mixer = mixing::FixedMixing::new(
            &plan.node_ids,
            &plan.direct,
            &plan.incoming,
            &plan.outgoing,
            plan.negligible_kg_s,
        );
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
        let mut remaining = duration_s;
        let mut clock_correction = 0.0;
        let mut defect = HydraulicDefect::default();
        // Within one fixed plan, unchanged outlets give the same mixing
        // system, including reachability. Idle nodes retain their old values.
        // Never reuse across advances or skip thermal or delivery accounting.
        let mut mix_required = true;
        while remaining > 0.0 {
            let interval = plan
                .pipes
                .iter()
                .zip(columns.values())
                .map(|(pipe, column)| column.next_front_s(pipe.out_of_pipe))
                .fold(remaining, f64::min);
            if !(interval > 0.0 && interval.is_finite()) {
                return Err("transport front time is outside floating-point range".into());
            }
            if mix_required {
                nodes = plan.mix(&mut mixer, &columns, &nodes)?;
            }
            if let Some(thermal) = thermal.as_mut() {
                thermal.relax(&mut columns, 0.5 * interval)?;
                thermal.mix(&plan, &columns, &nodes)?;
                thermal.exchange(&plan, interval);
            }
            if let Some(audit) = audit.as_mut() {
                audit.mix(&plan, &columns)?;
                audit.observe(&plan, &nodes, interval);
            }
            plan.exchange(&nodes, interval, &mut balance);
            plan.measure_hydraulic_defect(&nodes, interval, &mut defect);
            mix_required = thermal.is_some() || audit.is_some();
            for (pipe, column) in plan.pipes.iter().zip(columns.values_mut()) {
                let previous = (!mix_required).then(|| pipe.outlet_bits(column));
                column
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
                    column
                        .feed(
                            end,
                            parcel,
                            MERGE_MOLE_FRACTION_TOLERANCE,
                            self.parcel_reduction.as_ref(),
                            merge.as_ref(),
                            constituents,
                        )
                        .map_err(|why| format!("{}: {why}", pipe.id))?;
                }
                if previous.is_some_and(|bits| bits != pipe.outlet_bits(column)) {
                    mix_required = true;
                }
                if column.at(End::Left).is_none() {
                    return Err(format!("{}: transport would empty the pipe", pipe.id));
                }
            }
            if let Some(thermal) = thermal.as_mut() {
                thermal.relax(&mut columns, 0.5 * interval)?;
            }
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
        if mix_required {
            nodes = plan.mix(&mut mixer, &columns, &nodes)?;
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
        self.nodes = plan
            .node_ids
            .into_iter()
            .map(str::to_owned)
            .zip(nodes)
            .collect();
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
            interval.balance
        });
        Ok((balance, thermal))
    }
}

fn elevations(network: &Network) -> BTreeMap<String, f64> {
    network
        .nodes
        .iter()
        .map(|node| (node.id.clone(), node.elevation_m))
        .collect()
}

impl<'a> FluxPlan<'a> {
    fn new(
        state: &'a TransportState,
        flows: &TransportFlows,
        injections: &BTreeMap<String, Composition>,
        constituents: Constituents,
    ) -> Result<Self, String> {
        let indices: BTreeMap<_, _> = state
            .nodes
            .keys()
            .map(String::as_str)
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        let n = indices.len();
        if state.topology.keys().ne(flows.element_ports_kg_s.keys()) {
            return Err("transport snapshot requires two port fluxes per network element".into());
        }
        if flows
            .external_kg_s
            .keys()
            .chain(injections.keys())
            .any(|id| !state.nodes.contains_key(id))
        {
            return Err(
                "transport external flux or injection recipe references an unknown node".into(),
            );
        }
        if flows.fuel_kg_s.keys().any(|id| {
            !matches!(
                state.topology.get(id).map(|p| &p.kind),
                Some(ElementKind::Station { .. })
            )
        }) {
            return Err("fuel withdrawal references an unknown compressor station".into());
        }
        let tolerance = [
            flows.relative_mass_balance_tolerance,
            flows.absolute_mass_balance_tolerance_kg_s,
        ];
        if tolerance.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err("invalid hydraulic balance tolerances".into());
        }

        let mut plan = Self {
            node_ids: indices.keys().copied().collect(),
            external: vec![0.0; n],
            injection: vec![None; n],
            pipes: Vec::new(),
            direct: Vec::new(),
            direct_ids: Vec::new(),
            fuel: Vec::new(),
            incoming: vec![0.0; n],
            outgoing: vec![0.0; n],
            negligible_kg_s: 0.0,
            element_defects: Vec::new(),
            constituents,
        };
        for (id, &q) in &flows.external_kg_s {
            if !q.is_finite() {
                return Err(format!("{id}: nonfinite external flux"));
            }
            let node = indices[id.as_str()];
            plan.external[node] = q;
            if q > 0.0 {
                plan.injection[node] =
                    Some(*injections.get(id).ok_or_else(|| {
                        format!("{id}: positive injection requires a gas recipe")
                    })?);
                plan.incoming[node] += q;
                plan.negligible_kg_s += q;
            } else {
                plan.outgoing[node] -= q;
            }
        }
        plan.negligible_kg_s *= tolerance[0];

        for (id, element) in &state.topology {
            let ports = flows.element_ports_kg_s[id];
            if ports.iter().any(|q| !q.is_finite()) {
                return Err(format!("{id}: nonfinite element port flux"));
            }
            let nodes = [indices[element.from.as_str()], indices[element.to.as_str()]];
            let into_element = [ports[0], -ports[1]];
            let into_pipe = into_element.map(|q| q.max(0.0));
            let out_of_pipe = into_element.map(|q| (-q).max(0.0));
            for ((node, sent), received) in nodes.into_iter().zip(into_pipe).zip(out_of_pipe) {
                plan.incoming[node] += received;
                plan.outgoing[node] += sent;
            }
            if element.kind == ElementKind::Storage {
                plan.pipes.push(PipeFlux {
                    id,
                    nodes,
                    into_pipe,
                    out_of_pipe,
                });
                continue;
            }

            let internal_fuel = match flows.fuel_kg_s.get(id) {
                Some(fuel) => plan.station_fuel(id, element, fuel, &indices)?,
                None => 0.0,
            };
            let forward = ports[0] > 0.0 || ports[1] > 0.0;
            let (upstream, downstream, sent, received) = if forward {
                (nodes[0], nodes[1], ports[0], ports[1])
            } else {
                (nodes[1], nodes[0], -ports[1], -ports[0])
            };
            if sent < 0.0 || received < 0.0 || (!forward && internal_fuel > 0.0) {
                return Err(format!(
                    "{id}: incompatible directions for a storage-free element"
                ));
            }
            check_mass_rate(sent, received + internal_fuel, tolerance)
                .map_err(|why| format!("{id}: {why}"))?;
            let defect = (sent - received - internal_fuel).abs();
            if defect > 0.0 {
                plan.element_defects.push((upstream, defect));
            }
            if received > 0.0 {
                plan.direct_ids.push(id);
                plan.direct.push(Transfer {
                    from: upstream,
                    to: downstream,
                    received,
                });
            }
        }
        for (i, id) in plan.node_ids.iter().enumerate() {
            check_mass_rate(plan.incoming[i], plan.outgoing[i], tolerance)
                .map_err(|why| format!("{id}: {why}"))?;
        }
        Ok(plan)
    }

    fn station_fuel(
        &mut self,
        id: &str,
        element: &ElementPorts,
        fuel: &FuelWithdrawal,
        indices: &BTreeMap<&str, usize>,
    ) -> Result<f64, String> {
        let ElementKind::Station { external_fuel_node } = &element.kind else {
            return Err(format!("{id}: fuel requires a compressor station"));
        };
        let expected = external_fuel_node.as_ref().unwrap_or(&element.from);
        let rate = fuel.mass_flow_kg_s;
        if &fuel.node_id != expected || !rate.is_finite() || rate < 0.0 {
            return Err(format!("{id}: invalid fuel node or fuel rate"));
        }
        let node = indices[expected.as_str()];
        self.fuel.push((node, rate));
        if external_fuel_node.is_some() {
            self.outgoing[node] += rate;
            Ok(0.0)
        } else {
            Ok(rate)
        }
    }

    fn mix(
        &self,
        mixer: &mut mixing::FixedMixing<'_>,
        columns: &BTreeMap<String, BatchColumn>,
        previous: &[Composition],
    ) -> Result<Vec<Composition>, String> {
        let constituents = self.constituents;
        let mut known = vec![[0.0; COMPONENT_COUNT]; self.node_ids.len()];
        let mut first = None;
        let mut homogeneous = true;
        let mut include = |node: usize, rate: f64, recipe: Composition| {
            homogeneous &= *first.get_or_insert(recipe) == recipe;
            add_scaled(&mut known[node], constituents.concentrations_mol_kg(&recipe), rate);
        };
        for (node, &recipe) in self.injection.iter().enumerate() {
            if let Some(recipe) = recipe {
                include(node, self.external[node], recipe);
            }
        }
        for (pipe, column) in self.pipes.iter().zip(columns.values()) {
            for (i, end) in [End::Left, End::Right].into_iter().enumerate() {
                let rate = pipe.out_of_pipe[i];
                if rate > 0.0 {
                    let parcel = column
                        .at(end)
                        .ok_or_else(|| format!("{}: no material at outflow port", pipe.id))?;
                    include(pipe.nodes[i], rate, parcel.composition);
                }
            }
        }

        let mixed = mixer.mix(&known, previous)?;
        let nodes = mixed
            .values
            .into_iter()
            .zip(mixed.reached)
            .enumerate()
            .map(|(i, (values, reached))| {
                if !reached {
                    return Ok(previous[i]);
                }
                if homogeneous && let Some(recipe) = first {
                    return Ok(recipe);
                }
                Composition::from_molar_concentrations(values).map_err(|why| {
                    format!("{}: invalid nodal molar mixture: {why}", self.node_ids[i])
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let actual: Vec<_> = nodes
            .iter()
            .map(|composition| constituents.concentrations_mol_kg(composition))
            .collect();
        for transfer in &self.direct {
            add_scaled(
                &mut known[transfer.to],
                actual[transfer.from],
                transfer.received,
            );
        }
        for (i, incoming) in known.into_iter().enumerate() {
            for (value, concentration) in incoming.into_iter().zip(actual[i]) {
                let mixed = self.incoming[i] * concentration;
                let scale = value.abs().max(mixed.abs());
                // Below the smallest normal number, rounding has no relative bound: gas slowing
                // down in a dead end gets there. That floor is under 1e-307 mol/s.
                if !(value.is_finite()
                    && mixed.is_finite()
                    && (value - mixed).abs()
                        <= COMPONENT_BALANCE_TOLERANCE * scale + f64::MIN_POSITIVE)
                {
                    return Err(format!(
                        "{}: nodal constituent balance failed",
                        self.node_ids[i]
                    ));
                }
            }
        }
        Ok(nodes)
    }

    fn measure_hydraulic_defect(
        &self,
        nodes: &[Composition],
        dt: f64,
        defect: &mut HydraulicDefect,
    ) {
        let nodal = self
            .incoming
            .iter()
            .zip(&self.outgoing)
            .enumerate()
            .map(|(i, (incoming, outgoing))| (i, (incoming - outgoing).abs()));
        for (i, rate) in nodal.chain(self.element_defects.iter().copied()) {
            if rate > 0.0 {
                let mass = rate * dt;
                defect.mass += mass;
                add_scaled(
                    &mut defect.moles,
                    self.constituents.concentrations_mol_kg(&nodes[i]),
                    mass,
                );
            }
        }
    }

    fn exchange(&self, nodes: &[Composition], dt: f64, balance: &mut TransportBalance) {
        for (i, &q) in self.external.iter().enumerate() {
            let mass = q.abs() * dt;
            if let Some(recipe) = self.injection[i] {
                balance.injected_mass_kg += mass;
                add_scaled(
                    &mut balance.injected_moles,
                    self.constituents.concentrations_mol_kg(&recipe),
                    mass,
                );
            } else if q < 0.0 {
                balance.withdrawn_mass_kg += mass;
                add_scaled(
                    &mut balance.withdrawn_moles,
                    self.constituents.concentrations_mol_kg(&nodes[i]),
                    mass,
                );
            }
        }
        for &(i, rate) in &self.fuel {
            let mass = rate * dt;
            balance.fuel_mass_kg += mass;
            add_scaled(
                &mut balance.fuel_moles,
                self.constituents.concentrations_mol_kg(&nodes[i]),
                mass,
            );
        }
    }
}

fn check_mass_rate(incoming: f64, outgoing: f64, tolerance: [f64; 2]) -> Result<(), String> {
    let scale = incoming.max(outgoing);
    let allowed = (tolerance[0] + 8.0 * f64::EPSILON) * scale + tolerance[1];
    let residual = incoming - outgoing;
    if !(incoming.is_finite()
        && outgoing.is_finite()
        && allowed.is_finite()
        && residual.abs() <= allowed)
    {
        return Err(format!(
            "mass flux imbalance {residual} kg/s exceeds {allowed} kg/s"
        ));
    }
    Ok(())
}

#[derive(Default)]
struct HydraulicDefect {
    mass: f64,
    moles: Moles,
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
