//! Dimensionless steady residual and exact sparse Jacobian.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use rayon::prelude::*;

use crate::assembly::structure::{FloatingState, PassiveStructure, PortTransfer, structural_rank};
use crate::elements::active::{ActiveDevice, ActiveMode, prepare_active};
use crate::elements::check_valve::CheckValveMode;
use crate::elements::complementarity::{NcpMethod, Scales};
use crate::elements::cv_valve::{CvResult, CvValve, PortState};
use crate::elements::passive::PassiveElement;
use crate::elements::pipe::{ElementError, IsothermalGas, PipeCell, PipeFriction};
use crate::elements::regulator::RegulatorMode;
use crate::elements::station::law::{StationLaw, StationMode, StationScales};
use crate::gas::eos::Eos;
use crate::linalg::CscPattern;
use crate::network::{
    Element, Network, SimulationConditions, StationBypassDirection, StationControl,
};
use crate::options::{ModelOptions, SolverOptions};
use crate::real::{Dual, Real};
use crate::result::{ConvergenceReport, ResidualDiagnostic, ResidualUnit};
use crate::steady::{
    AssemblyMode, PipeCellResult, SteadyClosure, SteadyConfig, SteadyResult, TableClosure,
};

pub(crate) mod calibration;
mod layout;
#[cfg(feature = "nlp-ipopt")]
pub(crate) mod nlp;
#[cfg(test)]
mod reuse_tests;
mod sharing;
mod station;
mod transient;

pub(crate) use layout::LayoutCache;

use station::{StationBlock, StationEvaluation};

use crate::transient::{
    TransientConfig, TransientState, mesh::PipeMesh, pipe::PipeForcing, quality::GasField,
};
use transient::{BoxLayout, BoxWork, TransientPreparation};

const MIN_FLOW_SCALE_KG_S: f64 = 1.0;
const MASS_NORM_FLOOR: f64 = 1e-3;

#[derive(Debug)]
pub(crate) struct PreparationError {
    pub reason: String,
    pub objects: Vec<String>,
}

impl PreparationError {
    fn new(reason: impl ToString, objects: Vec<String>) -> Self {
        Self {
            reason: reason.to_string(),
            objects,
        }
    }
}

/// The physical time derivative uses the accepted density and mass flow at both pipe ports.
#[derive(Clone, Copy)]
pub(crate) enum TimeTerm<'a> {
    Steady,
    Implicit { forcing: &'a [PipeForcing] },
}

#[derive(Clone, Copy)]
pub(crate) struct PseudoTime<'a> {
    pub old: &'a [f64],
    pub inverse_step: f64,
}

type Gas<'a> = IsothermalGas<'a, dyn Eos + Sync + 'a>;

/// Iteration-local active branch and floating pressure reference choices.
pub(crate) struct ActiveAssembly<'a> {
    pub method: NcpMethod,
    pub floating: &'a FloatingState,
}

/// One local pressure dependency and oriented mass link in the current iterate.
pub(crate) struct ActiveLink {
    pub from: usize,
    pub to: usize,
    pub id: String,
    pub passing: bool,
    pub upstream_pressure_anchor: bool,
    pub downstream_pressure_anchor: bool,
    pub flow_normalized: f64,
    pub discharge_flow_normalized: f64,
    pub fuel: Option<(usize, f64)>,
}

enum Law {
    Pipe(PipeCell),
    Resistance(PassiveElement),
    Active(ActiveDevice),
    Station(Box<StationBlock>),
}

impl Law {
    fn residual<R: Real>(
        &self,
        state: &[R; 3],
        gas: &Gas<'_>,
        flow_ref: f64,
        method: NcpMethod,
        derivatives: bool,
    ) -> Result<R, ElementError> {
        match self {
            Self::Station(_) => unreachable!("station contributes a residual block"),
            Self::Pipe(pipe) => pipe.residual(state, gas),
            Self::Resistance(resistor) => resistor.residual(state, gas, flow_ref),
            Self::Active(ActiveDevice::Check(valve)) => valve.residual(state, method),
            Self::Active(ActiveDevice::Regulator { law, terminal_drag }) => law
                .residual_with_open_loss(state, method, terminal_loss(state, gas, *terminal_drag)?),
            Self::Active(ActiveDevice::Cv {
                valve,
                effective_cv,
            }) => Ok(cv_evaluation(valve, *effective_cv, state, gas, derivatives)?.residual),
        }
    }

    fn is_fixed_loss(&self) -> bool {
        matches!(
            self,
            Self::Resistance(PassiveElement::Resistor(
                crate::network::Resistance::FixedLoss { .. }
            ))
        )
    }

    fn reference(&self, pressure_ref: f64, flow_ref: f64) -> f64 {
        match self {
            Self::Pipe(_) => pressure_ref * pressure_ref,
            Self::Resistance(_) => pressure_ref,
            Self::Active(ActiveDevice::Cv { effective_cv, .. }) if *effective_cv > 0.0 => {
                flow_ref * flow_ref
            }
            Self::Active(ActiveDevice::Cv { .. }) => flow_ref,
            Self::Active(_) | Self::Station(_) => 1.0,
        }
    }

    fn residual_unit(&self) -> ResidualUnit {
        match self {
            Self::Pipe(_) => ResidualUnit::PressureSquared,
            Self::Resistance(_) => ResidualUnit::Pressure,
            Self::Active(ActiveDevice::Cv { effective_cv, .. }) if *effective_cv > 0.0 => {
                ResidualUnit::MassFlowSquared
            }
            Self::Active(ActiveDevice::Cv { .. }) => ResidualUnit::MassFlow,
            Self::Active(_) | Self::Station(_) => ResidualUnit::Dimensionless,
        }
    }
}

fn residual_diagnostic(
    normalized: f64,
    scale: f64,
    unit: ResidualUnit,
    scaled_magnitude: f64,
) -> ResidualDiagnostic {
    let dimensional = normalized * scale;
    let (value, unit) = if dimensional.is_finite() {
        (dimensional, unit)
    } else {
        (normalized, ResidualUnit::Dimensionless)
    };
    ResidualDiagnostic {
        value,
        unit,
        scaled_magnitude,
    }
}

fn terminal_loss<R: Real>(
    state: &[R; 3],
    gas: &Gas<'_>,
    drag: [f64; 2],
) -> Result<R, ElementError> {
    let zero = R::from_f64(0.0);
    if state[2].value() < 0.0 {
        return Ok(zero);
    }
    let mut resistance = zero;
    for (coefficient, pressure) in drag.into_iter().zip(&state[..2]) {
        if coefficient > 0.0 {
            resistance = resistance + R::from_f64(coefficient) / gas.density(*pressure)?.0;
        }
    }
    Ok(resistance * state[2] * state[2])
}

fn cv_evaluation<R: Real>(
    valve: &CvValve,
    cv: f64,
    &[p1, p2, q]: &[R; 3],
    gas: &Gas<'_>,
    derivatives: bool,
) -> Result<CvResult<R>, ElementError> {
    let port = |p| -> Result<_, ElementError> {
        if cv == 0.0 {
            // The closed Cv equation decouples both pressures and needs no EOS call.
            Ok(PortState {
                pressure_pa_abs: p,
                density_kg_m3: R::from_f64(0.0),
                cp_over_cv: R::from_f64(0.0),
            })
        } else {
            gas.cv_port(p, derivatives)
        }
    };
    Ok(valve.evaluate(port(p1)?, port(p2)?, q, R::from_f64(cv))?)
}

fn active_mode(
    device: &ActiveDevice,
    state: &[f64; 3],
    gas: &Gas<'_>,
    tolerance: f64,
) -> Result<ActiveMode, ElementError> {
    Ok(match device {
        ActiveDevice::Check(valve) => ActiveMode::CheckValve(valve.mode_of(state, tolerance)?),
        ActiveDevice::Regulator { law, terminal_drag } => {
            ActiveMode::Regulator(law.mode_of_with_open_loss(
                state,
                tolerance,
                terminal_loss(state, gas, *terminal_drag)?,
            )?)
        }
        ActiveDevice::Cv {
            valve,
            effective_cv,
        } => ActiveMode::CvValve(cv_evaluation(valve, *effective_cv, state, gas, false)?.mode),
    })
}

#[derive(Clone, Debug)]
pub(crate) struct Point {
    pub id: String,
    pub column: Option<usize>,
    pub pressure_fixed: f64,
    pub injection: f64,
}

struct Cell {
    element: usize,
    local_index: usize,
    from: usize,
    to: usize,
    law: Law,
    slots: CellSlots,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct CellSlots {
    equation: [Option<usize>; 3],
    from_balance: Option<usize>,
    to_balance: Option<usize>,
}

pub(crate) struct System<'a> {
    pub network: &'a Network,
    pub structure: &'a PassiveStructure,
    gas: Gas<'a>,
    cell_gases: Vec<Vec<Gas<'a>>>,
    node_composition: Option<&'a BTreeMap<String, crate::gas::composition::Composition>>,
    assembly: AssemblyMode,
    pub points: Vec<Point>,
    cells: Vec<Cell>,
    pub cell_ranges: Vec<(usize, Range<usize>)>,
    transient: Option<Arc<BoxLayout>>,
    active_without_cells: BTreeMap<usize, ActiveDevice>,
    stations_without_cells: BTreeMap<usize, StationLaw>,
    station_sharing: Vec<sharing::StationSharing>,
    has_retained_active: bool,
    pub pressure_count: usize,
    labels: Arc<Vec<String>>,
    unknowns: Arc<Vec<String>>,
    pub pattern: Option<CscPattern>,
    storage_slots: Vec<usize>,
    pub pressure_ref: f64,
    pub flow_ref: f64,
}

#[derive(PartialEq, Eq)]
#[cfg_attr(feature = "c12-prefix", derive(Clone))]
pub(crate) struct FixedStationBypass {
    element: usize,
    direction: Option<StationBypassDirection>,
}

#[derive(Clone, Copy, Default)]
struct Local {
    residual: f64,
    gradient: [f64; 3],
}

pub(crate) struct Evaluation {
    local: Vec<Result<Local, String>>,
    box_evaluations: Vec<transient::BoxEvaluation>,
    box_residuals: Vec<Result<transient::BoxResidual, String>>,
    box_jacobian_ready: bool,
    spatial_layout: Option<Arc<BoxLayout>>,
    station: Vec<StationEvaluation>,
    pub residual: Vec<f64>,
    pub jacobian: Vec<f64>,
    throughflow: Vec<f64>,
    dynamic_throughflow: Vec<f64>,
    pub physical_mass_residual: Vec<f64>,
    anchored: Vec<bool>,
}

impl Evaluation {
    // Layouts belong to one stepper with an immutable network and hydraulic
    // configuration. The same Arc binds the geometry and momentum model.
    // Local gas fields can change between stages even on the same layout.
    fn has_spatial_terms(&self, system: &System<'_>) -> bool {
        self.spatial_layout
            .as_ref()
            .zip(system.transient.as_ref())
            .is_some_and(|(old, current)| Arc::ptr_eq(old, current))
            && system.cell_gases.is_empty()
            && system.gas.has_pressure_spline()
    }
}

/// Retain the two Newton work arrays only for exactly the same fully bound
/// transient layout. Only the spatial terms of a fixed tabulated gas may
/// be read again, with all SI inputs checked before reuse.
#[derive(Default)]
pub(crate) struct EvaluationBuffers(Option<(Arc<BoxLayout>, [Evaluation; 2])>);

#[cfg(feature = "c12-prefix")]
impl Clone for EvaluationBuffers {
    fn clone(&self) -> Self {
        // Checkpoints carry numerical factors but no mutable work arrays.
        Self::default()
    }
}

impl EvaluationBuffers {
    pub fn previous(&self, system: &System<'_>) -> Option<&Evaluation> {
        let (_, [last, _]) = self.0.as_ref()?;
        last.has_spatial_terms(system).then_some(last)
    }

    pub fn take(&mut self, system: &System<'_>) -> Option<[Evaluation; 2]> {
        let (layout, buffers) = self.0.take()?;
        // A fresh layout gets its own Arc even if dimension and sparsity match.
        Arc::ptr_eq(&layout, system.transient.as_ref()?).then_some(buffers)
    }

    pub fn store(&mut self, system: &System<'_>, buffers: [Evaluation; 2]) {
        // All rows of a pure box system are reset or overwritten by assembly.
        // In particular, there are no inactive boxes or station derivatives
        // whose values could leak into a later rank test or diagnostic.
        if let Some(layout) = &system.transient
            && layout.count == system.cells.len()
        {
            self.0 = Some((Arc::clone(layout), buffers));
        }
    }
}

impl<'a> System<'a> {
    pub fn prepare(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
    ) -> Result<Self, PreparationError> {
        Self::prepare_layout(network, structure, config, options, conditions, None, None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare_transient(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a TransientConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        previous: &TransientState,
        quality: Option<&'a GasField<'a>>,
        layout: Option<&mut LayoutCache>,
    ) -> Result<Self, PreparationError> {
        let previous_pressure_ref = previous
            .pressure_pa_abs
            .values()
            .copied()
            .filter(|value| value.is_finite())
            .fold(0.0, f64::max);
        Self::prepare_layout(
            network,
            structure,
            &config.hydraulic,
            options,
            conditions,
            Some(TransientPreparation {
                previous_pressure_ref,
                quasi_steady_below_m: config.quasi_steady_below_m,
                convective: options.convective_term,
                quality,
            }),
            layout,
        )
    }

    fn prepare_layout(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        transient_setup: Option<TransientPreparation<'a>>,
        layout: Option<&mut LayoutCache>,
    ) -> Result<Self, PreparationError> {
        let pressure_ref = structure
            .fixed_pressure_pa
            .values()
            .copied()
            .fold(0.0, f64::max);
        let pressure_ref = if pressure_ref == 0.0 {
            transient_setup.map_or(0.0, |setup| setup.previous_pressure_ref)
        } else {
            pressure_ref
        };
        Self::prepare_reusing_layout(
            network,
            structure,
            config,
            options,
            conditions,
            pressure_ref,
            transient_setup,
            layout,
        )
    }

    // En profil optimisé sans IPOPT, seul le contrôle sous `debug_assertions` l'appelle.
    #[cfg_attr(not(debug_assertions), allow(dead_code))]
    fn prepare_with_pressure_reference(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        pressure_ref: f64,
        transient_setup: Option<TransientPreparation<'a>>,
    ) -> Result<Self, PreparationError> {
        Self::prepare_reusing_layout(
            network,
            structure,
            config,
            options,
            conditions,
            pressure_ref,
            transient_setup,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn prepare_reusing_layout(
        network: &'a Network,
        structure: &'a PassiveStructure,
        config: &'a SteadyConfig<'a>,
        options: &ModelOptions,
        conditions: &SimulationConditions,
        pressure_ref: f64,
        transient_setup: Option<TransientPreparation<'a>>,
        layout: Option<&mut LayoutCache>,
    ) -> Result<Self, PreparationError> {
        let flow_ref = structure
            .injection_kg_s
            .iter()
            .copied()
            .map(f64::abs)
            .fold(MIN_FLOW_SCALE_KG_S, f64::max);
        if pressure_ref <= 0.0 || !pressure_ref.powi(2).is_finite() || !flow_ref.is_finite() {
            return Err(PreparationError::new(
                "invalid network reference scales",
                vec![],
            ));
        }
        let gas_at = |temperature, local: Option<&'a crate::quality::LocalComposition>| {
            let composition = local.map_or(config.composition, |v| &v.mixture);
            let mut gas = IsothermalGas::new(config.eos, composition, temperature)
                .with_stationary_convection(options.convective_term && transient_setup.is_none());
            if let Some(mu) = config.constant_viscosity_pa_s {
                gas = gas.with_constant_viscosity(mu)?;
            }
            if let Some((table, fractions)) = config.table {
                let fractions = local
                    .and_then(|v| v.table_fractions.as_deref())
                    .unwrap_or(fractions);
                gas = gas.with_table(table, fractions)?;
            }
            Ok::<_, ElementError>(gas)
        };
        let gas = gas_at(config.temperature, None)
            .map_err(|error| PreparationError::new(error, vec![]))?;
        let transient_quality = transient_setup.and_then(|setup| setup.quality);
        let node_composition = transient_quality
            .map(|field| field.nodes)
            .or_else(|| config.quality_field.map(|field| field.nodes));
        let mut cell_gases = Vec::new();
        if config.cell_temperature.is_some()
            || config.quality_field.is_some()
            || transient_quality.is_some()
        {
            for element in &network.elements {
                let id = &element.link().id;
                if let Some(field) = transient_quality {
                    let gases = field.elements[id]
                        .iter()
                        .map(|local| gas_at(local.temperature, Some(&local.composition)))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                    cell_gases.push(gases);
                    continue;
                }
                let local = config.quality_field.map(|field| &field.elements[id]);
                let fallback = [config.temperature];
                let temperatures = if let Some(field) = config.cell_temperature {
                    field.get(id).ok_or_else(|| {
                        PreparationError::new("missing local gas temperature", vec![id.clone()])
                    })?
                } else {
                    fallback.as_slice()
                };
                let gases = temperatures
                    .iter()
                    .copied()
                    .map(|t| gas_at(t, local))
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                cell_gases.push(gases);
            }
        }

        #[cfg(feature = "nlp-ipopt")]
        let gas = if transient_setup.is_none() && structure.fixed_pressure_pa.is_empty() {
            gas.calibrated_domain_only()
        } else {
            gas
        };
        let nodes: BTreeMap<_, _> = network
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.as_str(), index))
            .collect();
        let mut adjustments = BTreeMap::new();
        if let Some(spec) = config.pipe_adjustments {
            for (id, value) in spec {
                let Some(Element::Pipe { diameter_m, .. }) =
                    network.elements.iter().find(|e| e.link().id == *id)
                else {
                    return Err(PreparationError::new(
                        "pipe adjustment refers to an unknown or non-pipe element",
                        vec![id.clone()],
                    ));
                };
                if value
                    .roughness_m
                    .is_some_and(|r| !(0.0..diameter_m.metres()).contains(&r))
                    || value
                        .efficiency
                        .is_some_and(|eta| !(eta > 0.0 && eta <= 1.0))
                {
                    return Err(PreparationError::new(
                        "invalid calibrated roughness or efficiency",
                        vec![id.clone()],
                    ));
                }
                adjustments.insert(id.as_str(), *value);
            }
        }
        let mut points = Vec::new();
        let mut labels = Vec::new();
        for (group, members) in structure.groups.iter().enumerate() {
            let id = members
                .iter()
                .map(|&node| &network.nodes[node].id)
                .min()
                .unwrap()
                .clone();
            let fixed = structure.fixed_pressure_pa.get(&group).copied();
            let column = fixed.is_none().then_some(labels.len());
            if fixed.is_none() {
                labels.push(format!("mass balance at {id}"));
            }
            points.push(Point {
                id,
                column,
                pressure_fixed: fixed.unwrap_or(pressure_ref) / pressure_ref,
                injection: structure.injection_kg_s[group] / flow_ref,
            });
        }

        let mut cells = Vec::new();
        let mut cell_ranges = Vec::new();
        let scales = Scales::new(flow_ref, pressure_ref)
            .map_err(|error| PreparationError::new(error, vec![]))?;
        let mut active_without_cells = BTreeMap::new();
        let mut stations_without_cells = BTreeMap::new();
        let mut station_laws = BTreeMap::new();
        for (index, element) in network.elements.iter().enumerate() {
            if matches!(
                element,
                Element::CheckValve { .. } | Element::Regulator { .. } | Element::CvValve { .. }
            ) {
                let id = &element.link().id;
                let law = prepare_active(element, conditions.regulation.get(id), scales)
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                active_without_cells.insert(index, law);
            } else if matches!(element, Element::CompressorStation { .. }) {
                let id = &element.link().id;
                let control = if structure.closed.contains(&index) {
                    &StationControl::Stopped
                } else {
                    conditions.stations.get(id).ok_or_else(|| {
                        PreparationError::new("missing station command", vec![id.clone()])
                    })?
                };
                let station_scales = StationScales::new(pressure_ref, flow_ref)
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?;
                let mut law = StationLaw::prepare(element, control, station_scales)
                    .map_err(|error| PreparationError::new(error, vec![id.clone()]))?
                    .with_bypass_direction(conditions.bypass_directions.get(id).copied());
                if let Some(fuel_mix) = node_composition
                    .and_then(|nodes| law.fuel_node_id().map(|fuel_node| &nodes[fuel_node]))
                {
                    law.set_local_fuel_composition(fuel_mix);
                }
                if matches!(control, StationControl::Stopped)
                    || structure.contracted.contains(&index)
                {
                    stations_without_cells.insert(index, law);
                } else {
                    station_laws.insert(index, law);
                }
            }
        }
        let check_cell_gases = |cells: &[Cell]| {
            if config.cell_temperature.is_some() || transient_quality.is_some() {
                for cell in cells {
                    if cell.local_index >= cell_gases[cell.element].len() {
                        return Err(PreparationError::new(
                            "missing local gas properties for cell",
                            vec![network.elements[cell.element].link().id.clone()],
                        ));
                    }
                }
            }
            Ok(())
        };
        let sharing_groups = structure.parallel_station_sharing(network, conditions);
        // Sharing dependencies depend on the command groups as well as the station shapes.
        let layout = layout.filter(|_| sharing_groups.is_empty());
        let shape = layout::Inputs {
            structure,
            friction: options.friction,
            convective: options.convective_term,
            quasi_steady_below_m: transient_setup.and_then(|setup| setup.quasi_steady_below_m),
            max_cell_length_m: config.max_cell_length_m,
            quality: transient_quality.is_some(),
        };
        if let Some(reused) = layout.as_deref().and_then(|cache| {
            cache.reuse(
                &shape,
                network,
                flow_ref,
                &mut points,
                &mut station_laws,
                &mut active_without_cells,
            )
        }) {
            let reused = reused?;
            check_cell_gases(&reused.cells)?;
            let has_retained_active = reused
                .cells
                .iter()
                .any(|cell| matches!(cell.law, Law::Active(_) | Law::Station(_)));
            let system = Self {
                network,
                structure,
                gas,
                cell_gases,
                node_composition,
                assembly: config.assembly,
                points: reused.points,
                cells: reused.cells,
                cell_ranges: reused.cell_ranges,
                transient: reused.transient,
                active_without_cells,
                stations_without_cells,
                station_sharing: Vec::new(),
                has_retained_active,
                pressure_count: reused.pressure_count,
                labels: reused.labels,
                unknowns: reused.unknowns,
                pattern: Some(reused.pattern),
                storage_slots: reused.storage_slots,
                pressure_ref,
                flow_ref,
            };
            #[cfg(debug_assertions)]
            {
                let fresh = Self::prepare_with_pressure_reference(
                    network,
                    structure,
                    config,
                    options,
                    conditions,
                    pressure_ref,
                    transient_setup,
                )?;
                layout::assert_same_layout(&system, &fresh);
            }
            return Ok(system);
        }
        let pending = layout
            .as_ref()
            .map(|_| layout::Key::new(&shape, &station_laws));
        for &element in &structure.retained {
            let topology = &network.elements[element];
            let link = topology.link();
            let a = nodes[link.from.as_str()];
            let b = nodes[link.to.as_str()];
            let start = structure.node_group[a];
            let end = structure.node_group[b];
            let first = cells.len();
            match topology {
                Element::Pipe {
                    length_m,
                    diameter_m,
                    roughness_m,
                    ..
                } => {
                    let adjustment = adjustments
                        .get(link.id.as_str())
                        .copied()
                        .unwrap_or_default();
                    let mesh = PipeMesh::new(
                        length_m.metres(),
                        network.nodes[b].elevation_m - network.nodes[a].elevation_m,
                        config.max_cell_length_m,
                    )
                    .map_err(|error| PreparationError::new(error, vec![link.id.clone()]))?;
                    let count = mesh.cell_count();
                    cells
                        .try_reserve(count)
                        .and_then(|()| points.try_reserve(count - 1))
                        .and_then(|()| labels.try_reserve(count - 1))
                        .map_err(|error| PreparationError::new(error, vec![link.id.clone()]))?;
                    let mut from = start;
                    for index in 0..count {
                        let to = if index + 1 == count {
                            end
                        } else {
                            let point = points.len();
                            let id = format!("{}[{}]", link.id, index + 1);
                            points.push(Point {
                                id: id.clone(),
                                column: Some(labels.len()),
                                pressure_fixed: 1.0,
                                injection: 0.0,
                            });
                            labels.push(format!("mass balance at {id}"));
                            point
                        };
                        cells.push(Cell {
                            element,
                            local_index: index,
                            from,
                            to,
                            law: Law::Pipe(PipeCell {
                                length_m: mesh.cell_length_m(),
                                diameter_m: diameter_m.metres(),
                                roughness_m: adjustment
                                    .roughness_m
                                    .unwrap_or_else(|| roughness_m.metres()),
                                elevation_change_m: mesh.cell_elevation_change_m(),
                                efficiency: adjustment.efficiency.unwrap_or(1.0),
                                friction: config
                                    .friction
                                    .unwrap_or(PipeFriction::Dynamic(options.friction)),
                            }),
                            slots: CellSlots::default(),
                        });
                        from = to;
                    }
                }
                Element::Resistor { resistance, .. } => cells.push(Cell {
                    element,
                    local_index: 0,
                    from: start,
                    to: end,
                    law: Law::Resistance(PassiveElement::Resistor(*resistance)),
                    slots: CellSlots::default(),
                }),
                Element::CheckValve { .. }
                | Element::Regulator { .. }
                | Element::CvValve { .. } => {
                    let law = active_without_cells
                        .remove(&element)
                        .expect("prepared active device");
                    if matches!(law, ActiveDevice::Cv { effective_cv, .. } if effective_cv > 0.0)
                        && !flow_ref.powi(2).is_finite()
                    {
                        return Err(PreparationError::new(
                            "invalid Cv flow reference scale",
                            vec![link.id.clone()],
                        ));
                    }
                    cells.push(Cell {
                        element,
                        local_index: 0,
                        from: start,
                        to: end,
                        law: Law::Active(law),
                        slots: CellSlots::default(),
                    });
                }
                Element::CompressorStation { .. } => {
                    let law = station_laws.remove(&element).expect("prepared station");
                    let fuel_node = law.fuel_node_id().map(|id| nodes[id]);
                    cells.push(Cell {
                        element,
                        local_index: 0,
                        from: start,
                        to: end,
                        law: Law::Station(Box::new(StationBlock::new(law, fuel_node))),
                        slots: CellSlots::default(),
                    });
                }
                _ => {
                    return Err(PreparationError::new(
                        "unsupported retained element",
                        vec![link.id.clone()],
                    ));
                }
            }
            cell_ranges.push((element, first..cells.len()));
        }
        let has_retained_active = cells
            .iter()
            .any(|cell| matches!(cell.law, Law::Active(_) | Law::Station(_)));
        let pressure_count = labels.len();
        let mut unknowns: Vec<_> = points
            .iter()
            .filter_map(|point| point.column.map(|_| format!("pressure at {}", point.id)))
            .collect();
        for cell in &cells {
            let name = &network.elements[cell.element].link().id;
            unknowns.push(format!("flow in {name}[{}]", cell.local_index + 1));
            labels.push(match cell.law {
                Law::Station(_) => format!("station command at {name}"),
                _ => format!("momentum at {name}[{}]", cell.local_index + 1),
            });
        }
        let mut station_index = 0;
        for (index, cell) in cells.iter_mut().enumerate() {
            if let Law::Station(station) = &mut cell.law {
                let name = &network.elements[cell.element].link().id;
                station.index = station_index;
                station_index += 1;
                station.configure(
                    [points[cell.from].column, points[cell.to].column],
                    pressure_count + index,
                    station
                        .fuel_node
                        .and_then(|node| points[structure.node_group[node]].column),
                    &mut labels,
                    &mut unknowns,
                    name,
                );
            }
        }
        let mut station_sharing = if sharing_groups.is_empty() {
            Vec::new()
        } else {
            let cell_by_element = cell_ranges
                .iter()
                .map(|(edge, range)| (*edge, range.start))
                .collect();
            sharing_groups
                .into_iter()
                .map(|group| {
                    sharing::StationSharing::prepare(
                        group,
                        &cells,
                        &cell_by_element,
                        pressure_count,
                    )
                })
                .collect()
        };
        let mut transient = transient_setup.map(|setup| {
            BoxLayout::prepare(
                &cells,
                &cell_ranges,
                &points,
                network,
                (&mut labels, &mut unknowns),
                pressure_count,
                setup,
            )
        });
        let columns = labels.len();
        let mut rows = vec![BTreeSet::new(); columns];
        for (index, cell) in cells.iter().enumerate() {
            if let Some(pipe) = transient
                .as_ref()
                .and_then(|layout| layout.cells[index].as_ref())
            {
                pipe.add_dependencies(&mut rows);
                continue;
            }
            if let Law::Station(station) = &cell.law {
                station.add_dependencies(&mut rows);
                continue;
            }
            let flow = pressure_count + index;
            // Structural rank only: away from zero flow the prescribed fixed loss does not depend
            // on the flow, so a loss between two pressure boundaries leaves the flow undetermined
            // and must stay reported as ill-posed. The regularized law has a nonzero flow
            // derivative near zero; its slot is always in the numerical pattern (diagonal
            // slots added below) and carries that derivative.
            if !cell.law.is_fixed_loss() {
                rows[flow].insert(flow);
            }
            let from = points[cell.from].column;
            let to = points[cell.to].column;
            for column in [from, to].into_iter().flatten() {
                rows[flow].insert(column);
            }
            if cell.from != cell.to {
                for row in [from, to].into_iter().flatten() {
                    rows[row].insert(flow);
                }
            }
        }
        for group in &station_sharing {
            group.add_dependencies(&mut rows);
        }
        let row_lists: Vec<_> = rows
            .iter()
            .map(|row| row.iter().copied().collect())
            .collect();
        let rank = structural_rank(&row_lists, columns);
        if !structure.fixed_pressure_pa.is_empty() && rank.rank < columns {
            let objects = rank
                .underdetermined_columns
                .iter()
                .chain(&rank.free_columns)
                .map(|&col| unknowns[col].clone())
                .chain(
                    rank.overdetermined_rows
                        .iter()
                        .chain(&rank.excess_rows)
                        .map(|&row| labels[row].clone()),
                )
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect();
            return Err(PreparationError::new(
                "rank-deficient steady hydraulic system",
                objects,
            ));
        }
        check_cell_gases(&cells)?;
        if columns == 0 {
            return Ok(Self {
                network,
                structure,
                gas,
                cell_gases,
                node_composition,
                assembly: config.assembly,
                points,
                cells,
                cell_ranges,
                transient: transient.map(Arc::new),
                active_without_cells,
                stations_without_cells,
                station_sharing,
                has_retained_active,
                pressure_count,
                labels: Arc::new(labels),
                unknowns: Arc::new(unknowns),
                pattern: None,
                storage_slots: Vec::new(),
                pressure_ref,
                flow_ref,
            });
        }

        // Add numerical slots for the internal pseudo-capacity and for the linear initializer.
        for (index, row) in rows.iter_mut().enumerate() {
            row.insert(index);
        }
        let mut column_rows = vec![Vec::new(); columns];
        for (row, entries) in rows.iter().enumerate() {
            for &column in entries {
                column_rows[column].push(row);
            }
        }
        let mut offsets = vec![0];
        let mut row_indices = Vec::new();
        for entries in column_rows {
            row_indices.extend(entries);
            offsets.push(row_indices.len());
        }
        let slot = |row: usize, column: usize| {
            let start = offsets[column];
            start
                + row_indices[start..offsets[column + 1]]
                    .binary_search(&row)
                    .unwrap()
        };
        let storage_slots = (0..pressure_count).map(|row| slot(row, row)).collect();
        for (index, cell) in cells.iter_mut().enumerate() {
            if let Some(pipe) = transient
                .as_mut()
                .and_then(|layout| layout.cells[index].as_mut())
            {
                pipe.bind_slots(&slot);
                continue;
            }
            if let Law::Station(station) = &mut cell.law {
                station.bind_slots(&slot);
                continue;
            }
            let row = pressure_count + index;
            let from = points[cell.from].column;
            let to = points[cell.to].column;
            cell.slots = CellSlots {
                equation: [
                    from.map(|col| slot(row, col)),
                    to.map(|col| slot(row, col)),
                    Some(slot(row, row)),
                ],
                from_balance: (cell.from != cell.to)
                    .then(|| from.map(|col| slot(col, row)))
                    .flatten(),
                to_balance: (cell.from != cell.to)
                    .then(|| to.map(|col| slot(col, row)))
                    .flatten(),
            };
        }
        for group in &mut station_sharing {
            group.bind_slots(&slot);
        }
        let pattern = CscPattern::try_new(columns, offsets, row_indices)
            .map_err(|error| PreparationError::new(error, vec![]))?;
        let system = Self {
            network,
            structure,
            gas,
            cell_gases,
            node_composition,
            assembly: config.assembly,
            points,
            cells,
            cell_ranges,
            transient: transient.map(Arc::new),
            active_without_cells,
            stations_without_cells,
            station_sharing,
            has_retained_active,
            pressure_count,
            labels: Arc::new(labels),
            unknowns: Arc::new(unknowns),
            pattern: Some(pattern),
            storage_slots,
            pressure_ref,
            flow_ref,
        };
        if let Some((cache, key)) = layout.zip(pending) {
            cache.store(key, &system);
        }
        Ok(system)
    }

    pub fn dimension(&self) -> usize {
        self.labels.len()
    }

    pub fn has_active(&self) -> bool {
        self.has_retained_active
    }

    /// Points whose mass balance holds stored gas: the ends of every pipe cell whose
    /// transient continuity carries a time derivative. Empty for a stationary system.
    pub fn storage_points(&self) -> impl Iterator<Item = usize> + '_ {
        self.transient
            .iter()
            .flat_map(|layout| layout.cells.iter().zip(&self.cells))
            .filter(|(storage, _)| storage.is_some())
            .flat_map(|(_, cell)| [cell.from, cell.to])
    }

    /// Uniform pressure shift of a closed zone, from `state`, that brings every active law on
    /// its boundary back to its admissible side: the zone pressure must rise at least to the
    /// opening pressure of an inflow law (positive shift) and must not exceed that of an
    /// outflow law (negative shift). The zero-flow branches are affine in the end pressures,
    /// so one linear estimate per law gives its boundary. `inside` flags the zone points.
    pub fn closed_zone_shift(&self, state: &[f64], inside: &[bool]) -> Result<f64, String> {
        let (mut rise, mut fall) = (0.0_f64, 0.0_f64);
        for (index, cell) in self.cells.iter().enumerate() {
            if !matches!(cell.law, Law::Active(_)) || inside[cell.from] == inside[cell.to] {
                continue;
            }
            let local = self.local(index, state, NcpMethod::Min, true)?;
            let slope = local.gradient[if inside[cell.from] { 0 } else { 1 }];
            if local.residual < 0.0 && slope != 0.0 {
                let shift = -local.residual / slope;
                if slope > 0.0 {
                    rise = rise.max(shift);
                } else {
                    fall = fall.min(shift);
                }
            }
        }
        Ok(if rise > 0.0 { rise } else { fall })
    }

    /// Returns the active command signature when every retained law is smooth.
    pub fn fixed_bypasses(&self) -> Option<Vec<FixedStationBypass>> {
        let mut bypasses = Vec::new();
        if self.has_active() {
            for cell in &self.cells {
                match &cell.law {
                    Law::Station(station) => bypasses.push(FixedStationBypass {
                        element: cell.element,
                        direction: station.law.fixed_open_bypass_direction()?,
                    }),
                    Law::Active(_) => return None,
                    Law::Pipe(_) | Law::Resistance(_) => {}
                }
            }
        }
        bypasses.extend(
            self.stations_without_cells
                .iter()
                .filter_map(|(&element, law)| {
                    let direction = law.fixed_open_bypass_direction()?;
                    Some(FixedStationBypass { element, direction })
                }),
        );
        Some(bypasses)
    }

    pub fn has_retained_station(&self) -> bool {
        self.cells
            .iter()
            .any(|cell| matches!(cell.law, Law::Station(_)))
    }

    pub fn requires_implicit_rank_check(&self, evaluation: &Evaluation) -> bool {
        if self.has_active() && self.has_retained_station() {
            return true;
        }
        self.stations_without_cells
            .values()
            .any(|law| law.fixed_open_bypass_direction().is_some())
            && !(evaluation.box_jacobian_ready
                && evaluation
                    .box_evaluations
                    .iter()
                    .all(|cell| cell.certifies_pressure_rank()))
    }

    pub fn active_connectivity(
        &self,
        state: &[f64],
        tolerance: f64,
    ) -> Result<Vec<ActiveLink>, String> {
        self.cells
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                let id = &self.network.elements[cell.element].link().id;
                let subdivided = cell.local_index > 0
                    || self
                        .cells
                        .get(index + 1)
                        .is_some_and(|next| next.element == cell.element);
                let flow = state[self.pressure_count + index];
                let mut discharge = flow;
                let mut fuel = None;
                let gradient = match &cell.law {
                    Law::Active(_) => {
                        let [a, b, _] = self.local(index, state, NcpMethod::Min, true)?.gradient;
                        [a, b]
                    }
                    Law::Station(station) => {
                        let mut evaluation = StationEvaluation::new(station);
                        self.evaluate_station(
                            index,
                            station,
                            state,
                            NcpMethod::Min,
                            true,
                            &mut evaluation,
                        )?;
                        discharge = evaluation.discharge;
                        fuel = station
                            .fuel_node
                            .map(|node| (self.structure.node_group[node], evaluation.fuel));
                        evaluation.pressure_dependencies()
                    }
                    _ => [1.0, -1.0],
                };
                let [a, b] = gradient;
                let floor = a.abs().max(b.abs()) * tolerance;
                let (upstream, downstream) = (a.abs() > floor, b.abs() > floor);
                Ok(ActiveLink {
                    from: cell.from,
                    to: cell.to,
                    id: if subdivided {
                        format!("{id}[{}]", cell.local_index + 1)
                    } else {
                        id.clone()
                    },
                    passing: upstream && downstream,
                    upstream_pressure_anchor: upstream && !downstream,
                    downstream_pressure_anchor: downstream && !upstream,
                    flow_normalized: flow,
                    discharge_flow_normalized: discharge,
                    fuel,
                })
            })
            .collect()
    }

    pub fn evaluation(&self) -> Evaluation {
        let box_slots = self.transient.as_ref().map_or(0, |_| self.cells.len());
        Evaluation {
            local: (0..self.cells.len())
                .map(|_| Ok(Local::default()))
                .collect(),
            spatial_layout: None,
            box_jacobian_ready: false,
            box_residuals: vec![Ok(transient::BoxResidual::default()); box_slots],
            box_evaluations: vec![transient::BoxEvaluation::default(); box_slots],
            station: self
                .cells
                .iter()
                .filter_map(|cell| match &cell.law {
                    Law::Station(station) => Some(StationEvaluation::new(station)),
                    _ => None,
                })
                .collect(),
            residual: vec![0.0; self.dimension()],
            jacobian: vec![0.0; self.pattern.as_ref().map_or(0, CscPattern::nnz)],
            throughflow: vec![0.0; self.dimension()],
            dynamic_throughflow: vec![
                0.0;
                if self.transient.is_some() {
                    self.dimension()
                } else {
                    0
                }
            ],
            physical_mass_residual: vec![0.0; self.pressure_count],
            anchored: vec![false; self.pressure_count],
        }
    }

    fn pressure(&self, point: usize, state: &[f64]) -> f64 {
        let point = &self.points[point];
        point
            .column
            .map_or(point.pressure_fixed, |column| state[column])
    }

    fn gas_at(&self, element: usize, local: usize) -> &Gas<'a> {
        self.cell_gases
            .get(element)
            .and_then(|values| values.get(local).or_else(|| values.first()))
            .unwrap_or(&self.gas)
    }

    fn local_state(&self, cell_index: usize, cell: &Cell, state: &[f64]) -> [f64; 3] {
        [
            self.pressure(cell.from, state),
            self.pressure(cell.to, state),
            state[self.pressure_count + cell_index],
        ]
    }

    fn residual<R: Real>(
        &self,
        cell: &Cell,
        state: [R; 3],
        method: NcpMethod,
        derivatives: bool,
    ) -> Result<R, String> {
        let [a, b, q] = state;
        let inputs = [
            a * R::from_f64(self.pressure_ref),
            b * R::from_f64(self.pressure_ref),
            q * R::from_f64(self.flow_ref),
        ];
        cell.law
            .residual(
                &inputs,
                self.gas_at(cell.element, cell.local_index),
                self.flow_ref,
                method,
                derivatives,
            )
            .map(|value| value / R::from_f64(cell.law.reference(self.pressure_ref, self.flow_ref)))
            .map_err(|error| {
                format!(
                    "{}[{}]: {error}",
                    self.network.elements[cell.element].link().id,
                    cell.local_index + 1
                )
            })
    }

    fn evaluate_station(
        &self,
        index: usize,
        station: &StationBlock,
        state: &[f64],
        method: NcpMethod,
        derivatives: bool,
        output: &mut StationEvaluation,
    ) -> Result<(), String> {
        let cell = &self.cells[index];
        let input = station.input(
            self.local_state(index, cell, state),
            state,
            self.pressure_ref,
            self.flow_ref,
        );
        station
            .evaluate(
                &input,
                self.gas_at(cell.element, cell.local_index),
                method,
                [self.pressure_ref, self.flow_ref],
                derivatives,
                output,
            )
            .map_err(|error| format!("{}: {error}", self.network.elements[cell.element].link().id))
    }

    pub fn seed_stations(&self, state: &mut [f64]) {
        for (index, cell) in self.cells.iter().enumerate() {
            if let Law::Station(station) = &cell.law {
                station.seed(
                    self.local_state(index, cell, state),
                    [self.pressure_ref, self.flow_ref],
                    state,
                );
            }
        }
    }

    pub fn base_dimension(&self) -> usize {
        self.pressure_count + self.cells.len()
    }

    fn local(
        &self,
        index: usize,
        state: &[f64],
        method: NcpMethod,
        derivatives: bool,
    ) -> Result<Local, String> {
        let cell = &self.cells[index];
        let input = self.local_state(index, cell, state);
        let local = if derivatives {
            let dual = std::array::from_fn(|lane| Dual::<3>::variable(input[lane], lane));
            let result = self.residual(cell, dual, method, true)?;
            Local {
                residual: result.value(),
                gradient: *result.gradient(),
            }
        } else {
            Local {
                residual: self.residual(cell, input, method, false)?,
                ..Local::default()
            }
        };
        if !local.residual.is_finite() || local.gradient.iter().any(|value| !value.is_finite()) {
            return Err(format!(
                "nonfinite {}",
                self.labels[self.pressure_count + index]
            ));
        }
        Ok(local)
    }

    #[cfg(test)]
    fn assemble(
        &self,
        state: &[f64],
        time: TimeTerm<'_>,
        pseudo: Option<PseudoTime<'_>>,
        derivatives: bool,
        output: &mut Evaluation,
    ) -> Result<(), String> {
        self.assemble_with_modes(
            state,
            time,
            pseudo,
            derivatives,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating: &FloatingState::default(),
            },
            output,
        )
    }

    pub fn assemble_with_modes(
        &self,
        state: &[f64],
        time: TimeTerm<'_>,
        pseudo: Option<PseudoTime<'_>>,
        derivatives: bool,
        active: ActiveAssembly<'_>,
        output: &mut Evaluation,
    ) -> Result<(), String> {
        self.assemble_selected(state, time, pseudo, derivatives, Some(active), output)
    }

    fn assemble_selected(
        &self,
        state: &[f64],
        time: TimeTerm<'_>,
        pseudo: Option<PseudoTime<'_>>,
        derivatives: bool,
        active: Option<ActiveAssembly<'_>>,
        output: &mut Evaluation,
    ) -> Result<(), String> {
        #[cfg(feature = "d14-timings")]
        let _cost = crate::timings::scope("assembly");
        let box_step = match (&self.transient, time) {
            (None, TimeTerm::Steady) => None,
            (Some(layout), TimeTerm::Implicit { forcing }) if forcing.len() == layout.count => {
                Some((layout, forcing))
            }
            _ => return Err("implicit pipe layout and time history do not match".into()),
        };
        output.residual.fill(0.0);
        output.jacobian.fill(0.0);
        output.throughflow.fill(0.0);
        output.anchored.fill(false);
        let method = active
            .as_ref()
            .map_or(NcpMethod::Min, |selection| selection.method);
        let solve_cell = |(index, value): (usize, &mut Result<Local, String>)| {
            *value = if box_step.is_some_and(|(layout, _)| layout.cells[index].is_some())
                || matches!(self.cells[index].law, Law::Station(_))
                || (active.is_none() && matches!(self.cells[index].law, Law::Active(_)))
            {
                // The linear initializer replaces this row without requiring a trial mode.
                Ok(Local::default())
            } else {
                self.local(index, state, method, derivatives)
            };
        };
        if let Some((layout, forcing)) = box_step {
            let reuse = output.has_spatial_terms(self);
            // The compact scalar pass leaves the old derivative storage untouched.
            // Publish it again only after every cell has differentiated successfully.
            output.box_jacobian_ready = false;
            output.spatial_layout = None;
            let compute = |(index, ((local, result), terms)): (usize, ((_, &mut _), _))| {
                if let Some(pipe) = &layout.cells[index] {
                    *result = pipe.evaluate(
                        self,
                        &self.cells[index],
                        state,
                        forcing[pipe.old_index],
                        if derivatives {
                            BoxWork::Differentiate(terms)
                        } else {
                            BoxWork::Residual(reuse.then_some(terms))
                        },
                    );
                } else {
                    solve_cell((index, local));
                }
            };
            match self.assembly {
                AssemblyMode::Sequential => output
                    .local
                    .iter_mut()
                    .zip(&mut output.box_residuals)
                    .zip(&mut output.box_evaluations)
                    .enumerate()
                    .for_each(compute),
                AssemblyMode::Parallel => output
                    .local
                    .par_iter_mut()
                    .zip(output.box_residuals.par_iter_mut())
                    .zip(output.box_evaluations.par_iter_mut())
                    .enumerate()
                    .for_each(compute),
            }
        } else {
            match self.assembly {
                AssemblyMode::Sequential => {
                    output.local.iter_mut().enumerate().for_each(solve_cell)
                }
                AssemblyMode::Parallel => {
                    output.local.par_iter_mut().enumerate().for_each(solve_cell)
                }
            }
        }
        for point in &self.points {
            if let Some(row) = point.column {
                output.residual[row] = -point.injection;
                output.throughflow[row] = point.injection.abs();
            }
        }
        for (index, cell) in self.cells.iter().enumerate() {
            let row = self.pressure_count + index;
            if let Some((layout, _)) = box_step
                && let Some(pipe) = &layout.cells[index]
            {
                pipe.scatter(index, state, output, derivatives)?;
                continue;
            }
            if let Law::Station(station) = &cell.law {
                let evaluated = &mut output.station[station.index];
                if active.is_some() {
                    self.evaluate_station(index, station, state, method, derivatives, evaluated)?;
                } else {
                    evaluated.transparent(state[row]);
                }
                station.scatter(
                    evaluated,
                    state[row],
                    derivatives,
                    &mut output.residual,
                    &mut output.jacobian,
                    &mut output.throughflow,
                );
                continue;
            }
            let local = output.local[index].as_ref().map_err(Clone::clone)?;
            output.residual[row] = local.residual;
            if derivatives {
                for (location, derivative) in cell.slots.equation.iter().zip(local.gradient) {
                    if let Some(location) = location {
                        output.jacobian[*location] += derivative;
                    }
                }
            }
            if cell.from != cell.to {
                let flow = state[row];
                for (point, location, sign) in [
                    (cell.from, cell.slots.from_balance, 1.0),
                    (cell.to, cell.slots.to_balance, -1.0),
                ] {
                    if let Some(balance) = self.points[point].column {
                        output.residual[balance] += sign * flow;
                        output.throughflow[balance] += flow.abs();
                    }
                    if derivatives && let Some(location) = location {
                        output.jacobian[location] += sign;
                    }
                }
            }
        }
        if derivatives && let Some((layout, _)) = box_step {
            output.box_jacobian_ready = true;
            if layout.count == self.cells.len()
                && self.cell_gases.is_empty()
                && self.gas.has_pressure_spline()
            {
                output.spatial_layout = Some(Arc::clone(layout));
            }
        }
        output
            .physical_mass_residual
            .copy_from_slice(&output.residual[..self.pressure_count]);
        for group in &self.station_sharing {
            group.assemble(&self.cells, state, derivatives, output);
        }
        if let Some(pseudo) = pseudo {
            for (row, &location) in self.storage_slots.iter().enumerate() {
                output.residual[row] += pseudo.inverse_step * (state[row] - pseudo.old[row]);
                if derivatives {
                    output.jacobian[location] += pseudo.inverse_step;
                }
            }
        }
        let Some(active) = active else {
            return Ok(());
        };
        for (&row, &pressure) in &active.floating.anchors {
            if row >= self.pressure_count || !pressure.is_finite() || pressure <= 0.0 {
                return Err(format!("invalid floating-pressure anchor at row {row}"));
            }
            output.anchored[row] = true;
            output.residual[row] = state[row] - pressure;
        }
        if derivatives
            && !active.floating.anchors.is_empty()
            && let Some(pattern) = &self.pattern
        {
            for (index, &row) in pattern.row_indices().iter().enumerate() {
                if row < self.pressure_count && output.anchored[row] {
                    output.jacobian[index] = 0.0;
                }
            }
            for &row in active.floating.anchors.keys() {
                output.jacobian[self.storage_slots[row]] = 1.0;
            }
        }
        Ok(())
    }

    pub fn initializer_system(&self, seed: &[f64], output: &mut Evaluation) -> Result<(), String> {
        self.assemble_selected(seed, TimeTerm::Steady, None, true, None, output)?;
        for (index, cell) in self.cells.iter().enumerate() {
            let row = self.pressure_count + index;
            let [a, b, flow] = self.local_state(index, cell, seed);
            if let Law::Station(station) = &cell.law {
                station.initialize_linear([a, b, flow], output);
                continue;
            }
            if matches!(cell.law, Law::Active(_)) {
                // Give the linear initializer a positive conductance before a branch is chosen.
                output.residual[row] = a - b - flow;
                for (location, derivative) in
                    cell.slots.equation.iter().zip([0.5 / a, -0.5 / b, -1.0])
                {
                    if let Some(location) = location {
                        output.jacobian[*location] = derivative;
                    }
                }
                continue;
            }
            // Work in p² and use a symmetric flow secant about zero for a finite
            // linear resistance even when the constitutive law is purely quadratic.
            let probe = self.residual(cell, [a, b, 1.0], NcpMethod::Min, false);
            let reversed = self.residual(cell, [a, b, -1.0], NcpMethod::Min, false);
            let local = output.local[index].as_ref().map_err(Clone::clone)?;
            let fallback = local.gradient[2].min(-1e-8);
            let slope = probe
                .ok()
                .zip(reversed.ok())
                .map_or(fallback, |(positive, negative)| {
                    let secant = 0.5 * (positive - negative);
                    if secant.is_finite() {
                        secant.min(-1e-8)
                    } else {
                        fallback
                    }
                });
            let zero_flow_residual = if cell.law.is_fixed_loss() {
                // Use the secant through the origin for the initializer only. Picking
                // either exact offset at q = Δp = 0 would create a spurious pressure source.
                a - b
            } else {
                self.residual(cell, [a, b, 0.0], NcpMethod::Min, false)?
            };
            output.residual[row] = zero_flow_residual + slope * flow;
            let mut locations = cell.slots.equation[..2].iter().flatten();
            if let Some(first) = locations.next() {
                output.jacobian[*first] = 0.0;
            }
            if let Some(second) = locations.next() {
                output.jacobian[*second] = 0.0;
            }
            for (location, pressure, derivative) in [
                (cell.slots.equation[0], a, local.gradient[0]),
                (cell.slots.equation[1], b, local.gradient[1]),
            ] {
                if let Some(location) = location {
                    output.jacobian[location] += 0.5 * derivative / pressure;
                }
            }
            output.jacobian[cell.slots.equation[2].unwrap()] = slope;
        }
        Ok(())
    }

    pub fn unknown_label(&self, column: usize) -> &str {
        &self.unknowns[column]
    }

    /// Name the deficient blocks of the active sparsity pattern after a failed factorization.
    pub fn active_jacobian_rank(&self, pattern: &CscPattern, values: &[f64]) -> String {
        let n = pattern.dimension();
        let mut rows = vec![vec![]; n];
        for (column, offsets) in pattern.col_offsets().windows(2).enumerate() {
            for index in offsets[0]..offsets[1] {
                if values[index] != 0.0 {
                    rows[pattern.row_indices()[index]].push(column);
                }
            }
        }
        let rank = structural_rank(&rows, n);
        if rank.rank == n {
            return format!(
                "active Jacobian has full structural rank {n}/{n} on its nonzero entries"
            );
        }
        let objects: BTreeSet<_> = rank
            .underdetermined_columns
            .iter()
            .chain(&rank.free_columns)
            .map(|&column| self.unknown_label(column))
            .chain(
                rank.overdetermined_rows
                    .iter()
                    .chain(&rank.excess_rows)
                    .map(|&row| self.labels[row].as_str()),
            )
            .collect();
        const DISPLAY_LIMIT: usize = 8;
        let names = objects
            .iter()
            .copied()
            .take(DISPLAY_LIMIT)
            .collect::<Vec<_>>()
            .join(", ");
        let omitted = objects.len().saturating_sub(DISPLAY_LIMIT);
        let suffix = if omitted > 0 {
            format!(" and {omitted} more")
        } else {
            String::new()
        };
        format!(
            "active Jacobian structural rank {}/{n}; deficient blocks: {names}{suffix}",
            rank.rank
        )
    }

    pub fn report(
        &self,
        evaluation: &Evaluation,
        iterations: u32,
        scaled_step: f64,
    ) -> ConvergenceReport {
        let mut worst: Option<(usize, bool, ResidualDiagnostic)> = None;
        let mut scaled_residual = 0.0_f64;
        let mut relative_mass_imbalance = 0.0_f64;
        for (index, value) in evaluation.residual.iter().copied().enumerate() {
            let box_balance = self
                .transient
                .as_ref()
                .is_some_and(|layout| layout.continuity_rows[index]);
            let (diagnostic, is_anchor) = if index < self.pressure_count || box_balance {
                let anchored = evaluation.anchored.get(index).copied().unwrap_or(false);
                let mass = if anchored {
                    evaluation.physical_mass_residual[index]
                } else {
                    value
                };
                let stock_scale = evaluation.throughflow[index].max(MASS_NORM_FLOOR);
                let mut relative = mass.abs() / stock_scale;
                if box_balance {
                    // Absolute floating-point uncertainty of differencing stored densities.
                    // It bounds only the part of the actual residual indistinguishable from rounding.
                    let roundoff = 8.0 * f64::EPSILON * stock_scale;
                    let dynamics = evaluation.dynamic_throughflow[index].max(MASS_NORM_FLOOR);
                    relative = relative.max((mass.abs() - roundoff).max(0.0) / dynamics);
                }
                relative_mass_imbalance = relative_mass_imbalance.max(relative);
                if anchored {
                    scaled_residual = scaled_residual.max(value.abs());
                }
                if anchored && value.abs() > relative {
                    (
                        residual_diagnostic(
                            value,
                            self.pressure_ref,
                            ResidualUnit::Pressure,
                            value.abs(),
                        ),
                        true,
                    )
                } else {
                    (
                        residual_diagnostic(mass, self.flow_ref, ResidualUnit::MassFlow, relative),
                        false,
                    )
                }
            } else {
                scaled_residual = scaled_residual.max(value.abs());
                let (scale, unit) = self.cells.get(index - self.pressure_count).map_or(
                    (1.0, ResidualUnit::Dimensionless),
                    |cell| {
                        (
                            cell.law.reference(self.pressure_ref, self.flow_ref),
                            cell.law.residual_unit(),
                        )
                    },
                );
                (residual_diagnostic(value, scale, unit, value.abs()), false)
            };
            let previous = worst.map_or(0.0, |(_, _, last)| last.scaled_magnitude);
            if diagnostic.scaled_magnitude > previous {
                worst = Some((index, is_anchor, diagnostic));
            }
        }
        let (worst_equation, worst_residual) = worst.map_or_else(
            || (String::new(), None),
            |(row, is_anchor, diagnostic)| {
                let label = if is_anchor {
                    self.labels[row].replacen("mass balance", "pressure anchor", 1)
                } else {
                    self.labels[row].clone()
                };
                (label, Some(diagnostic))
            },
        );
        ConvergenceReport {
            iterations,
            scaled_residual,
            relative_mass_imbalance,
            scaled_step,
            worst_equation,
            worst_residual,
        }
    }

    /// Evaluates `f` for every cell index. The parallel mode keeps the order of the cells.
    pub(super) fn map_cells<T: Send>(&self, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
        match self.assembly {
            AssemblyMode::Sequential => (0..self.cells.len()).map(f).collect(),
            AssemblyMode::Parallel => (0..self.cells.len()).into_par_iter().map(f).collect(),
        }
    }

    pub fn results(
        &self,
        state: &[f64],
        conditions: &SimulationConditions,
        config: &SteadyConfig<'_>,
        options: &ModelOptions,
        mode_tolerance: f64,
    ) -> Result<SteadyResult, String> {
        self.results_detailed(state, conditions, config, options, mode_tolerance, true)
    }

    /// Like [`Self::results`]. With `detail` false, the fields that only a published state needs
    /// (cell diagnostics, warnings, normal volume flows) stay empty. Every computation that can
    /// fail still runs in the same order, so the same errors are reported.
    pub fn results_detailed(
        &self,
        state: &[f64],
        conditions: &SimulationConditions,
        config: &SteadyConfig<'_>,
        options: &ModelOptions,
        mode_tolerance: f64,
        detail: bool,
    ) -> Result<SteadyResult, String> {
        let pressure_pa_abs: BTreeMap<_, _> = self
            .network
            .nodes
            .iter()
            .enumerate()
            .map(|(index, node)| {
                let group = self.structure.node_group[index];
                let pressure = self
                    .structure
                    .fixed_pressure_pa
                    .get(&group)
                    .copied()
                    .unwrap_or_else(|| self.pressure(group, state) * self.pressure_ref);
                (node.id.clone(), pressure)
            })
            .collect();
        let diagnose = |index: usize| {
            let cell = &self.cells[index];
            let Law::Pipe(pipe) = &cell.law else {
                return None;
            };
            let [a, b, mut q] = self.local_state(index, cell, state);
            if let Some(layout) = &self.transient
                && let Some(box_cell) = &layout.cells[index]
            {
                q = 0.5 * (q + state[box_cell.outlet]);
            }
            Some(pipe.diagnostics(
                &[
                    a * self.pressure_ref,
                    b * self.pressure_ref,
                    q * self.flow_ref,
                ],
                self.gas_at(cell.element, cell.local_index),
            ))
        };
        // The cells are independent: a transient study evaluates them together and the loop below
        // consumes the outcomes in its own order, so the first error and the warnings are unchanged.
        let mut precomputed = self.transient.is_some().then(|| self.map_cells(diagnose));
        let mut flows = vec![0.0; self.network.elements.len()];
        let mut compressor_stations = BTreeMap::new();
        let mut port_transfers = BTreeMap::new();
        let mut pipe_cells = BTreeMap::new();
        let mut pipe_internal_pressure_pa_abs = BTreeMap::new();
        let mut warnings = Vec::new();
        for &index in &self.structure.zero_circulation {
            if detail {
                warnings.push(format!(
                    "{}: indeterminate lossless circulation set to zero",
                    self.network.elements[index].link().id
                ));
            }
        }
        for (element, range) in &self.cell_ranges {
            let id = &self.network.elements[*element].link().id;
            flows[*element] = state[self.pressure_count + range.start] * self.flow_ref;
            let cell = &self.cells[range.start];
            if let Law::Station(station) = &cell.law {
                let inputs = station.input(
                    self.local_state(range.start, cell, state),
                    state,
                    self.pressure_ref,
                    self.flow_ref,
                );
                let mut report = station
                    .law
                    .report(
                        station::ports(&inputs),
                        &inputs[3..],
                        self.gas_at(cell.element, cell.local_index),
                        mode_tolerance,
                    )
                    .map_err(|error| format!("{id}: {error}"))?;
                if self.transient.is_none() && !station.law.unknowns().is_empty() {
                    use crate::elements::station::law::StationEquilibriumSeed;
                    let configuration_id = report
                        .configuration_id
                        .clone()
                        .ok_or_else(|| format!("{id}: missing station configuration"))?;
                    let unknowns_si = station
                        .law
                        .unknowns()
                        .iter()
                        .zip(&inputs[3..])
                        .map(|(unknown, &value)| (unknown.id.clone(), value))
                        .collect();
                    report.equilibrium_seed = Some(StationEquilibriumSeed {
                        configuration_id,
                        unknowns_si,
                    });
                }
                port_transfers.insert(
                    *element,
                    PortTransfer {
                        discharge: report.m_out_kg_s,
                        external_fuel: station.fuel_node.map(|node| (node, report.fuel_kg_s)),
                    },
                );
                compressor_stations.insert(id.clone(), report);
                continue;
            }
            if let Some(layout) = &self.transient
                && let Some(pipe) = &layout.cells[range.end - 1]
            {
                port_transfers.insert(
                    *element,
                    PortTransfer {
                        discharge: state[pipe.outlet] * self.flow_ref,
                        external_fuel: None,
                    },
                );
            }
            let mut diagnostics = Vec::new();
            let mut internal = Vec::new();
            for index in range.clone() {
                let cell = &self.cells[index];
                if !matches!(cell.law, Law::Pipe(_)) {
                    continue;
                }
                let [_, b, _] = self.local_state(index, cell, state);
                let outcome = match &mut precomputed {
                    Some(outcomes) => outcomes[index].take(),
                    None => diagnose(index),
                };
                let result = outcome
                    .expect("pipe cell diagnostics")
                    .map_err(|error| format!("{id}[{}]: {error}", cell.local_index + 1))?;
                if !detail {
                    continue;
                }
                // Warnings use the low-pressure end of the cell, where velocity is largest;
                // the published cell fields stay at the mean pressure.
                if result.maximum_mach > 0.2 {
                    warnings.push(format!(
                        "{id}[{}]: Mach {:.4} exceeds 0.2",
                        cell.local_index + 1,
                        result.maximum_mach
                    ));
                }
                if let Some(threshold) = config.velocity_warning_m_s
                    && result.maximum_velocity_m_s > threshold
                {
                    warnings.push(format!(
                        "{id}[{}]: speed {:.4} m/s exceeds {threshold} m/s",
                        cell.local_index + 1,
                        result.maximum_velocity_m_s
                    ));
                }
                if index + 1 < range.end {
                    internal.push(b * self.pressure_ref);
                }
                diagnostics.push(PipeCellResult {
                    mean_pressure_pa: result.mean_pressure_pa,
                    density_kg_m3: result.density_kg_m3,
                    viscosity_pa_s: result.viscosity_pa_s,
                    velocity_m_s: result.velocity_m_s,
                    reynolds: result.reynolds,
                    darcy_factor: result.darcy_factor,
                    mach: result.mach,
                });
            }
            if !diagnostics.is_empty() {
                pipe_cells.insert(id.clone(), diagnostics);
                pipe_internal_pressure_pa_abs.insert(id.clone(), internal);
            }
        }
        let injections = self
            .structure
            .recover_flows_with_ports(self.network, conditions, &mut flows, &port_transfers)
            .map_err(|error| error.to_string())?;
        for (&index, law) in &self.stations_without_cells {
            let link = self.network.elements[index].link();
            let ports = station::ports(&[
                pressure_pa_abs[&link.from],
                pressure_pa_abs[&link.to],
                flows[index],
            ]);
            let result = law
                .report(ports, &[], self.gas_at(index, 0), mode_tolerance)
                .map_err(|error| format!("{}: {error}", link.id))?;
            compressor_stations.insert(link.id.clone(), result);
        }
        for &index in &self.structure.zero_active {
            if detail {
                warnings.push(format!(
                    "{}: both ports in the same contracted point, flow set to zero",
                    self.network.elements[index].link().id
                ));
            }
        }
        let mut element_modes = BTreeMap::new();
        let retained_active = self.cell_ranges.iter().filter_map(|(index, range)| {
            match &self.cells[range.start].law {
                Law::Active(law) => Some((index, law)),
                _ => None,
            }
        });
        for (&index, law) in retained_active.chain(&self.active_without_cells) {
            let link = self.network.elements[index].link();
            let inputs = [
                pressure_pa_abs[&link.from],
                pressure_pa_abs[&link.to],
                flows[index],
            ];
            let mode = active_mode(law, &inputs, self.gas_at(index, 0), mode_tolerance)
                .map_err(|error| format!("{}: {error}", link.id))?;
            if matches!(
                mode,
                ActiveMode::CheckValve(CheckValveMode::OutOfLaw)
                    | ActiveMode::Regulator(RegulatorMode::OutOfLaw)
            ) {
                return Err(format!("{}: {mode:?}", link.id));
            }
            if mode == ActiveMode::Regulator(RegulatorMode::OutsideTechnicalLimits)
                && let ActiveDevice::Regulator { law, terminal_drag } = law
            {
                let limits = terminal_loss(&inputs, self.gas_at(index, 0), *terminal_drag)
                    .and_then(|loss| law.violated_limits(&inputs, mode_tolerance, loss))
                    .map_err(|error| format!("{}: {error}", link.id))?;
                if detail {
                    warnings.push(format!(
                        "{}: outside technical limits: {}",
                        link.id,
                        limits.join(", ")
                    ));
                }
            }
            element_modes.insert(link.id.clone(), mode);
        }
        let reference = options.reference_conditions;
        let normal_density = |mix| {
            config
                .eos
                .evaluate(reference.pressure_pa, reference.temperature_k, mix)
                .map(|point| point.values.density_kg_m3)
                .map_err(|error| format!("normal-volume reference density: {error}"))
        };
        let rho_normal = normal_density(config.composition)?;
        let local_density = self
            .node_composition
            .map(|nodes| {
                nodes
                    .iter()
                    .map(|(id, mix)| normal_density(mix).map(|rho| (id, rho)))
                    .collect::<Result<BTreeMap<_, _>, _>>()
            })
            .transpose()?;
        // Per-element densities depend on the parcel composition when quality is tracked, and
        // their evaluation can then fail at any state: keep it for every stage.
        let normal_needed = detail || (options.quality && self.transient.is_some());
        let normal_flow_m3_s = self
            .network
            .elements
            .iter()
            .filter(|_| normal_needed)
            .zip(&flows)
            .enumerate()
            .map(|(index, (element, flow))| {
                let link = element.link();
                let upstream = if *flow < 0.0 { &link.to } else { &link.from };
                let density = local_density
                    .as_ref()
                    .map_or(rho_normal, |density| density[upstream]);
                let density = if options.quality
                    && self.transient.is_some()
                    && matches!(element, Element::Pipe { .. })
                {
                    normal_density(self.gas_at(index, 0).composition())?
                } else {
                    density
                };
                Ok((link.id.clone(), flow / density))
            })
            .collect::<Result<_, String>>()?;
        let mass_flow_kg_s = self
            .network
            .elements
            .iter()
            .zip(flows)
            .map(|(element, flow)| (element.link().id.clone(), flow))
            .collect();
        let net_injection_kg_s = self
            .network
            .nodes
            .iter()
            .zip(injections)
            .map(|(node, injection)| (node.id.clone(), injection))
            .collect();
        let closure = SteadyClosure {
            eos: config
                .eos
                .specification()
                .ok_or("EOS specification missing at publication")?,
            temperature_k: config.temperature,
            composition: *config.composition,
            friction: config
                .friction
                .unwrap_or(PipeFriction::Dynamic(options.friction)),
            constant_viscosity_pa_s: config.constant_viscosity_pa_s,
            max_cell_length_m: config.max_cell_length_m,
            velocity_warning_m_s: config.velocity_warning_m_s,
            assembly: config.assembly,
            pipe_adjustments: config.pipe_adjustments.cloned().unwrap_or_default(),
            table: config.table.map(|(table, source_fractions)| TableClosure {
                local_fraction_cells: table.local_fraction_cells(),
                specification: table.specification().clone(),
                source_fractions: source_fractions.to_vec(),
            }),
        };
        if let Some((table, _)) = config.table.filter(|_| detail) {
            // The table continues affinely beyond its specification (gas/table.rs): the solution
            // stays published, but any node, cell boundary or cell mean pressure outside the
            // calibrated range is named.
            let [low, high] = table.specification().pressure.endpoints();
            let outside = |pressure: f64| pressure < low || pressure > high;
            let mut named = |what: &str, name: &str, pressure: f64| {
                warnings.push(format!(
                    "{what} {name}: pressure {pressure:.1} Pa outside the EOS table range \
                     [{low:.1}, {high:.1}] Pa, tangent extension used"
                ));
            };
            for (node, &pressure) in &pressure_pa_abs {
                if outside(pressure) {
                    named("node", node, pressure);
                }
            }
            for (pipe, cells) in &pipe_cells {
                let boundaries = pipe_internal_pressure_pa_abs[pipe].iter().copied();
                let means = cells.iter().map(|cell| cell.mean_pressure_pa);
                if let Some(pressure) = boundaries.chain(means).find(|&value| outside(value)) {
                    named("pipe", pipe, pressure);
                }
            }
        }
        let station_load_sharing = self
            .station_sharing
            .iter()
            .filter_map(|group| group.report(self.network, &self.cells, &compressor_stations))
            .collect();
        Ok(SteadyResult {
            quality: None,
            thermal: None,
            temperature_k: None,
            energy_flow_w: None,
            closure,
            pressure_pa_abs,
            mass_flow_kg_s,
            net_injection_kg_s,
            normal_flow_m3_s,
            normal_density_kg_m3: BTreeMap::new(),
            pipe_internal_pressure_pa_abs,
            floating_pressure_anchors_pa_abs: BTreeMap::new(),
            element_modes,
            compressor_stations,
            station_load_sharing,
            pipe_cells,
            warnings,
        })
    }

    /// Find a reversible redistribution through ideal clapets involving a station.
    pub fn station_bypass_circulation(
        &self,
        state: &[f64],
        values: &SteadyResult,
        options: &SolverOptions,
    ) -> Option<Vec<String>> {
        if !self.has_active()
            || !values.compressor_stations.values().any(|station| {
                matches!(
                    station.mode,
                    StationMode::Bypass | StationMode::BypassCoincident
                )
            })
        {
            return None;
        }
        let mut graph = station::CirculationGraph::new(self.points.len());
        let tolerance = options.continuity_tolerance * self.flow_ref;
        for cell in &self.cells {
            let link = self.network.elements[cell.element].link();
            let is_station = matches!(cell.law, Law::Station(_));
            let ideal_check = if is_station {
                matches!(
                    values.compressor_stations.get(&link.id).map(|s| s.mode),
                    Some(StationMode::Bypass | StationMode::BypassCoincident)
                )
            } else {
                matches!(cell.law, Law::Active(ActiveDevice::Check(_)))
            };
            if !ideal_check
                || cell.from == cell.to
                || (self.pressure(cell.from, state) - self.pressure(cell.to, state)).abs()
                    > options.relative_tolerance
            {
                continue;
            }

            // Use the effective signed interval from the station law or the
            // nonnegative interval from the native check valve.
            let flow = values.mass_flow_kg_s[&link.id];
            let [minimum, maximum] = if let Law::Station(station) = &cell.law {
                station.law.bypass_bounds_kg_s()
            } else {
                let bounds = &link.mass_flow_bounds_kg_s;
                [
                    Some(
                        bounds
                            .min
                            .map_or(0.0, |minimum| minimum.kg_per_second().max(0.0)),
                    ),
                    bounds.max.map(|maximum| maximum.kg_per_second()),
                ]
            };
            if maximum.is_none_or(|max| max - flow > tolerance) {
                graph.add(cell.from, cell.to, cell.element, is_station);
            }
            if minimum.is_none_or(|min| flow - min > tolerance) {
                graph.add(cell.to, cell.from, cell.element, is_station);
            }
        }
        graph.cycle().map(|elements| {
            elements
                .into_iter()
                .map(|index| self.network.elements[index].link().id.clone())
                .collect()
        })
    }

    pub fn pressure_floor(&self) -> f64 {
        // Keep the interior strictly positive even for low-pressure controlled fixtures.
        let minimum = self
            .structure
            .fixed_pressure_pa
            .values()
            .copied()
            .fold(f64::INFINITY, f64::min);
        minimum.min(10.0) * 0.1 / self.pressure_ref
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::assembly::structure;
    use crate::gas::composition::{Component, Composition};
    use crate::gas::eos::{Gerg2008, IdealGas};
    use crate::gas::table::{GasTable, GridAxis, TableSpec, TemperatureGrid};
    use crate::units::{Pressure, Temperature};

    #[test]
    fn contracted_station_bypass_matches_the_explicit_transient_equations() {
        use crate::options::EosModel;
        use crate::result::{EosEvaluation, Fingerprint, ModelStamp};
        use crate::steady::newton::{LinearizationContext, solve_step};
        use crate::transient::{initial_state, integrator::StageScheme};
        use crate::units::MassFlow;

        let network: Network = serde_json::from_value(json!({
            "nodes":[
                {"id":"a","kind":"entry","elevation_m":0.0},
                {"id":"b","kind":"interior","elevation_m":0.0},
                {"id":"c","kind":"exit","elevation_m":0.0}
            ],
            "edges":[
                {"kind":"compressor_station","id":"s","from":"a","to":"b",
                 "limits":{"internal_bypass_required":true},
                 "equipment":{"bypass_characteristic":"gas_lib_open_valve",
                              "compressors":[],"drives":[],"configurations":[]}},
                {"kind":"pipe","id":"p","from":"b","to":"c","length_m":1000.0,
                 "diameter_m":0.8,"roughness_m":0.0}
            ]
        }))
        .unwrap();
        let mut conditions: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":3e6},"mass_injection_kg_s":{"c":2.0},
            "stations":{"s":{"command":"forced_bypass"}}
        }))
        .unwrap();
        let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config = TransientConfig::new(SteadyConfig::new(
            &eos,
            &composition,
            Temperature::from_kelvin(300.0).unwrap(),
        ));
        let options = ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        };
        let solver_options = SolverOptions::default();
        let stamp = ModelStamp::new(
            options,
            solver_options,
            Fingerprint::from_bytes(b"network"),
            Fingerprint::from_bytes(b"conditions"),
            EosEvaluation::Direct,
        )
        .unwrap();
        let steady =
            crate::steady::solve(&network, &conditions, &config.hydraulic, None, stamp).unwrap();
        let previous = initial_state(&network, &config, &steady).unwrap();
        conditions
            .mass_injection_kg_s
            .insert("c".into(), MassFlow::from_kg_per_second(2.1).unwrap());
        // The hydraulic root carries reverse flow. Change the direction command to check
        // that reporting still evaluates the recovered signed flow against the bounds.
        conditions
            .bypass_directions
            .insert("s".into(), StationBypassDirection::Forward);
        let explicit = structure::build_transient(&network, &conditions, false).unwrap();
        let contracted = structure::build_transient(&network, &conditions, true).unwrap();
        let [explicit, contracted] = [&explicit, &contracted].map(|topology| {
            let system = System::prepare_transient(
                &network,
                topology,
                &config,
                &options,
                &conditions,
                &previous,
                None,
                None,
            )
            .unwrap();
            let (seed, history) = system.transient_seed(&previous).unwrap();
            let seconds = 60.0;
            let forcing = system
                .transient_forcing(&history, seconds, StageScheme::Euler, None)
                .unwrap();
            let state = solve_step(
                &system,
                seed,
                TimeTerm::Implicit { forcing: &forcing },
                &solver_options,
                &mut Default::default(),
                LinearizationContext {
                    seconds,
                    model: options,
                    pressure_ref: system.pressure_ref,
                    flow_ref: system.flow_ref,
                },
                &|_| panic!("default tolerances must skip refinement"),
            )
            .map_err(|error| error.reason)
            .unwrap()
            .state;
            let hydraulic = system
                .results(
                    &state,
                    &conditions,
                    &config.hydraulic,
                    &options,
                    solver_options.relative_tolerance,
                )
                .unwrap();
            (system.dimension(), hydraulic)
        });
        assert_eq!(explicit.0 - contracted.0, 2);
        for id in ["a", "b", "c"] {
            assert!(
                (explicit.1.pressure_pa_abs[id] - contracted.1.pressure_pa_abs[id]).abs() < 1e-7
            );
            assert!(
                (explicit.1.net_injection_kg_s[id] - contracted.1.net_injection_kg_s[id]).abs()
                    < 1e-9
            );
        }
        for id in ["s", "p"] {
            assert!((explicit.1.mass_flow_kg_s[id] - contracted.1.mass_flow_kg_s[id]).abs() < 1e-9);
        }
        let report = &contracted.1.compressor_stations["s"];
        assert_eq!(report.mode, StationMode::OutsideEnvelope);
        assert_eq!(report.m_in_kg_s, report.m_out_kg_s);
        assert!(report.m_in_kg_s < 0.0);
        assert_eq!(report.fuel_kg_s, 0.0);
        assert_eq!(report.violated_limits.len(), 1);

        let mut two_anchors = conditions.clone();
        two_anchors
            .pressure_pa_abs
            .insert("b".into(), Pressure::from_pascals(3e6).unwrap());
        let error = structure::build_transient(&network, &two_anchors, true).unwrap_err();
        assert!(error.to_string().contains("indeterminate bypass flow"));
    }

    #[test]
    fn floating_reference_keeps_the_physical_balance_and_fixed_csc_coordinates() {
        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes":[
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"exit", "kind":"exit", "elevation_m":0.0}
                ],
                "edges":[{"kind":"check_valve", "id":"check", "from":"source", "to":"exit"}]
            }, {
                "pressure_pa_abs":{"source":6000000.0}
            }]))
            .unwrap();
        let topology = structure::build(&network, &conditions).unwrap();
        let eos = IdealGas::new(2200.).unwrap();
        let composition = Composition::pure(Component::Methane);
        let setup = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(288.).unwrap());
        let system = System::prepare(
            &network,
            &topology,
            &setup,
            &ModelOptions::default(),
            &conditions,
        )
        .unwrap();
        let pattern = system.pattern.as_ref().unwrap();
        let state = [1.05, 0.1];
        assert!(system.active_connectivity(&state, 1e-8).unwrap()[0].passing);
        assert!(!system.active_connectivity(&[1.05, 0.0], 1e-8).unwrap()[0].passing);
        let mut batch = system.evaluation();
        let floating = FloatingState {
            anchors: BTreeMap::from([(0, 1.0)]),
        };
        system
            .assemble_with_modes(
                &state,
                TimeTerm::Steady,
                None,
                true,
                ActiveAssembly {
                    method: NcpMethod::Min,
                    floating: &floating,
                },
                &mut batch,
            )
            .unwrap();
        assert_eq!(batch.physical_mass_residual, [-0.1]);
        assert!((batch.residual[0] - 0.05).abs() < 1e-14);
        for column in 0..pattern.dimension() {
            let range = pattern.col_offsets()[column]..pattern.col_offsets()[column + 1];
            let diagonal = pattern.row_indices()[range.clone()]
                .binary_search(&0)
                .unwrap();
            let expected = if column == 0 { 1.0 } else { 0.0 };
            assert_eq!(batch.jacobian[range.start + diagonal], expected);
        }
        let report = system.report(&batch, 1, 0.);
        assert_eq!(report.relative_mass_imbalance, 1.0);
        assert!((report.scaled_residual - 0.05).abs() < 1e-14);
        assert_eq!(report.worst_equation, "mass balance at exit");
        let rank = system.active_jacobian_rank(pattern, &batch.jacobian);
        assert!(
            rank.contains("structural rank 1/2") && rank.contains("flow in check[1]"),
            "{rank}"
        );
        let diagnostic = serde_json::to_value(report).unwrap();
        assert_eq!(
            diagnostic["worst_residual"],
            json!({
                "value": -0.1, "unit": "kg/s", "scaled_magnitude": 1.0
            })
        );

        system
            .assemble_with_modes(
                &[state[0], 0.0],
                TimeTerm::Steady,
                None,
                true,
                ActiveAssembly {
                    method: NcpMethod::Min,
                    floating: &floating,
                },
                &mut batch,
            )
            .unwrap();
        let report = system.report(&batch, 1, 0.);
        assert_eq!(report.worst_equation, "pressure anchor at exit");
        let diagnostic = serde_json::to_value(report).unwrap();
        assert_eq!(diagnostic["worst_residual"]["unit"], "Pa");
        assert!((diagnostic["worst_residual"]["value"].as_f64().unwrap() - 3e5).abs() < 1e-8);
    }

    #[test]
    fn large_pipe_inventory_does_not_hide_a_dynamic_mass_residual() {
        use crate::options::{EosModel, SolverOptions};
        use crate::result::{EosEvaluation, Fingerprint, ModelStamp};
        use crate::transient::{TransientConfig, initial_state, integrator::StageScheme};

        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
            "nodes": [
                {"id":"a","kind":"entry","elevation_m":0.0},
                {"id":"b","kind":"exit","elevation_m":0.0}
            ],
            "edges": [
                {"kind":"pipe","id":"p","from":"a","to":"b","length_m":4.0,
                 "diameter_m":2.0,"roughness_m":0.0}
            ]
        },{"pressure_pa_abs":{"a":3e6}}]))
            .unwrap();
        let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let mut hydraulic =
            SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(300.0).unwrap());
        hydraulic.friction = Some(PipeFriction::Frictionless);
        let mut config = TransientConfig::new(hydraulic);
        config.quasi_steady_below_m = Some(5.0);
        let options = ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        };
        let solver_options = SolverOptions::default();
        let stamp = ModelStamp::new(
            options,
            solver_options,
            Fingerprint::from_bytes(b"pipe"),
            Fingerprint::from_bytes(b"conditions"),
            EosEvaluation::Direct,
        )
        .unwrap();
        let steady =
            crate::steady::solve(&network, &conditions, &config.hydraulic, None, stamp).unwrap();
        let previous = initial_state(&network, &config, &steady).unwrap();
        let structure = structure::build_transient(&network, &conditions, false).unwrap();
        let system = System::prepare_transient(
            &network,
            &structure,
            &config,
            &options,
            &conditions,
            &previous,
            None,
            None,
        )
        .unwrap();
        let (mut perturbation, history) = system.transient_seed(&previous).unwrap();
        let forcing = system
            .transient_forcing(&history, 0.1, StageScheme::Euler, None)
            .unwrap();
        // Inject a finite mass-flow error at the fixed-pressure inlet, leaving the outlet
        // flow and both stored pressures alone. Nodal and momentum rows retain zero residual.
        perturbation[system.pressure_count] = 1e-9 / system.flow_ref;
        let mut evaluation = system.evaluation();
        system
            .assemble_with_modes(
                &perturbation,
                TimeTerm::Implicit { forcing: &forcing },
                None,
                true,
                ActiveAssembly {
                    method: NcpMethod::Min,
                    floating: &FloatingState::default(),
                },
                &mut evaluation,
            )
            .unwrap();
        let layout = system.transient.as_ref().unwrap();
        let row = layout
            .continuity_rows
            .iter()
            .position(|&flag| flag)
            .unwrap();
        let stock_only = evaluation.residual[row].abs() / evaluation.throughflow[row];
        assert!(stock_only < solver_options.continuity_tolerance);
        let report = system.report(&evaluation, 1, 0.0);
        assert!(report.relative_mass_imbalance > solver_options.continuity_tolerance);
        assert_eq!(report.worst_equation, "continuity in p[1]");
        assert!((report.worst_residual.unwrap().value.abs() - 1e-9).abs() < 1e-15);
    }

    #[test]
    fn regulator_terminal_loss_differentiates_density_at_both_ports() {
        let eos = IdealGas::with_specific_gas_constant(2200.0, 500.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let gas: Gas<'_> =
            IsothermalGas::new(&eos, &composition, Temperature::from_kelvin(300.).unwrap());
        let [p1, p2, q] = [5e6_f64, 4e6, 40.];
        let gradient = std::array::from_fn(|i| Dual::<3>::variable([p1, p2, q][i], i));
        let a = 300.;
        let b = 400.;
        let chi = 500. * 300.;
        let loss = terminal_loss(&gradient, &gas, [a, b]).unwrap();
        let expected = chi * q * q * (a / p1 + b / p2);
        let derivative = [
            -chi * q * q * a / p1.powi(2),
            -chi * q * q * b / p2.powi(2),
            2. * expected / q,
        ];
        assert!((loss.value() / expected - 1.).abs() < 1e-14);
        for (calculated, expected) in loss.gradient().iter().zip(derivative) {
            assert!((calculated / expected - 1.).abs() < 1e-14);
        }
        assert_eq!(terminal_loss(&[p1, p2, 0.], &gas, [a, b]).unwrap(), 0.0);
    }

    #[test]
    fn cv_port_uses_and_differentiates_the_caloric_ratio_of_each_eos_representation() {
        let eos = Gerg2008;
        let composition = Composition::pure(Component::Methane);
        let temperature = Temperature::from_kelvin(288.15).unwrap();
        let table = GasTable::build(
            &eos,
            &TableSpec {
                pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
                temperature: TemperatureGrid::Isothermal(temperature),
                sources: vec![composition],
                simplex_degree: 0,
            },
        )
        .unwrap();
        let direct = IsothermalGas::new(&eos, &composition, temperature);
        let tabulated = IsothermalGas::new(&eos, &composition, temperature)
            .with_table(&table, &[1.0])
            .unwrap();
        let p = 5.1e6;
        let h = 100.;
        for (gas, expected) in [
            (
                &direct,
                eos.evaluate(
                    Pressure::from_pascals(p).unwrap(),
                    temperature,
                    &composition,
                )
                .unwrap()
                .values,
            ),
            (
                &tabulated,
                table
                    .evaluate(Pressure::from_pascals(p).unwrap(), temperature, &[1.])
                    .unwrap()
                    .values,
            ),
        ] {
            let property = gas.cv_port(Dual::<1>::variable(p, 0), true).unwrap();
            assert!(
                (property.cp_over_cv.value() - expected.cp_j_kg_k / expected.cv_j_kg_k).abs()
                    < 1e-14
            );
            assert!((property.cp_over_cv.value() - expected.isentrope_exponent).abs() > 1e-3);
            let low = gas.cv_port(p - h, false).unwrap();
            let high = gas.cv_port(p + h, false).unwrap();
            let finite = (high.cp_over_cv - low.cp_over_cv) / (2. * h);
            assert!(finite.abs() > 1e-10);
            assert!((property.cp_over_cv.gradient()[0] / finite - 1.).abs() < 5e-6);
        }
    }

    #[test]
    fn initializer_has_no_arbitrary_fixed_loss_at_equal_reference_pressures() {
        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"exit", "kind":"exit", "elevation_m":0.0}
                ],
                "edges": [
                    {"kind":"resistor", "id":"a", "from":"source", "to":"exit",
                     "resistance":{"model":"fixed_loss","pressure_loss_pa":50000.0}}
                ]
            }, {
                "pressure_pa_abs":{"source":6000000.0},
                "mass_injection_kg_s":{"exit":-1.0}
            }]))
            .unwrap();
        let structure = structure::build(&network, &conditions).unwrap();
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config =
            SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        let system = System::prepare(
            &network,
            &structure,
            &config,
            &ModelOptions::default(),
            &conditions,
        )
        .unwrap();
        let mut linear = system.evaluation();
        system.initializer_system(&[1.0, 0.0], &mut linear).unwrap();
        assert_eq!(linear.residual[1], 0.0);
    }

    #[test]
    fn stationary_and_pseudo_time_csc_match_finite_differences() {
        let (network, conditions): (Network, SimulationConditions) =
            serde_json::from_value(json!([{
                "nodes": [
                    {"id":"source", "kind":"entry", "elevation_m":0.0},
                    {"id":"joint", "kind":"interior", "elevation_m":100.0},
                    {"id":"exit", "kind":"exit", "elevation_m":100.0}
                ],
                "edges": [
                    {"kind":"pipe", "id":"pipe", "from":"source", "to":"joint", "length_m":25000.0,
                     "diameter_m":0.75, "roughness_m":0.0001},
                    {"kind":"resistor", "id":"resistor", "from":"joint", "to":"exit",
                     "resistance":{"model":"drag","zeta":4.0,"diameter_m":0.75}}
                ]
            }, {
                "pressure_pa_abs":{"source":6000000.0},
                "mass_injection_kg_s":{"exit":-50.0}
            }]))
            .unwrap();
        let structure = structure::build(&network, &conditions).unwrap();
        let gas = IdealGas::new(2200.0).unwrap();
        let composition = Composition::pure(Component::Methane);
        let config =
            SteadyConfig::new(&gas, &composition, Temperature::from_kelvin(288.0).unwrap());
        let system = System::prepare(
            &network,
            &structure,
            &config,
            &ModelOptions::default(),
            &conditions,
        )
        .unwrap();
        let pattern = system.pattern.as_ref().unwrap();
        let state = [0.98, 0.95, 0.83, 0.91];
        for pseudo in [
            None,
            Some(PseudoTime {
                old: &[1.0, 1.0, 1.0, 1.0],
                inverse_step: 2.0,
            }),
        ] {
            let mut exact = system.evaluation();
            let mut low = system.evaluation();
            let mut high = system.evaluation();
            system
                .assemble(&state, TimeTerm::Steady, pseudo, true, &mut exact)
                .unwrap();
            let h = 1e-5;
            for column in 0..pattern.dimension() {
                let mut from = state;
                let mut to = state;
                from[column] -= h;
                to[column] += h;
                system
                    .assemble(&from, TimeTerm::Steady, pseudo, false, &mut low)
                    .unwrap();
                system
                    .assemble(&to, TimeTerm::Steady, pseudo, false, &mut high)
                    .unwrap();
                let start = pattern.col_offsets()[column];
                let end = pattern.col_offsets()[column + 1];
                for row in 0..pattern.dimension() {
                    let actual = pattern.row_indices()[start..end]
                        .binary_search(&row)
                        .map_or(0.0, |i| exact.jacobian[start + i]);
                    let expected = (high.residual[row] - low.residual[row]) / (2.0 * h);
                    assert!(
                        (actual - expected).abs() < 1e-7,
                        "J[{row},{column}]: {actual} != {expected}"
                    );
                }
            }
        }
    }
}
