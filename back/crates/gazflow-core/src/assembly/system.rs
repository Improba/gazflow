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
mod prepare;
mod results;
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
pub(crate) use transient::{CoupledExchange, PipeWallExchange};
use transient::{BoxLayout, BoxWork, TransientPreparation};

const MIN_FLOW_SCALE_KG_S: f64 = 1.0;
const MASS_NORM_FLOOR: f64 = 1e-3;
/// Keep the normalized cold-start resistance positive at rest. This cap
/// applies only to the initial linear solve, never to the physical residual.
const INITIAL_SLOPE_CEILING: f64 = -1e-8;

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
                isentropic_exponent: R::from_f64(0.0),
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
    pub id: Arc<str>,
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
    cells: Arc<Vec<Cell>>,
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
    pub(crate) fn has_spatial_terms(&self, system: &System<'_>) -> bool {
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
    /// Smooth implicit pipe boxes sharing one fixed tabulated gas.
    pub(crate) fn tabulated_boxes(&self) -> bool {
        self.transient
            .as_ref()
            .is_some_and(|layout| layout.count > 0 && layout.count == self.cells.len())
            && self.cell_gases.is_empty()
            && self.gas.has_pressure_spline()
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
            .flat_map(|layout| layout.cells.iter().zip(self.cells.iter()))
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
            for cell in self.cells.iter() {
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

    /// At the lower flow bound, the pressure derivative can still connect both
    /// sides. Check for an upstream rise or downstream fall at zero flow. Only
    /// a subsequent island check can tell whether either side has stored gas,
    /// another supply or a prescribed pressure.
    pub fn reversing_boundaries(
        &self,
        state: &[f64],
        start: &[f64],
        options: &SolverOptions,
    ) -> Result<Vec<usize>, String> {
        let mut candidates = Vec::new();
        let mut stored = None;
        let tolerance = options.relative_tolerance;
        for (index, cell) in self.cells.iter().enumerate() {
            let Law::Active(law @ (ActiveDevice::Check(_) | ActiveDevice::Regulator { .. })) =
                &cell.law
            else {
                continue;
            };
            let [from, to, q] = self.local_state(index, cell, state);
            if q.abs() > options.continuity_tolerance {
                continue;
            }
            let rise = self.points[cell.from].column.is_some_and(|i| from - start[i] > tolerance);
            let fall = self.points[cell.to].column.is_some_and(|i| start[i] - to > tolerance);
            if rise || fall {
                let inputs = [from * self.pressure_ref, to * self.pressure_ref, q * self.flow_ref];
                let gas = self.gas_at(cell.element, cell.local_index);
                let mode = active_mode(law, &inputs, gas, tolerance)
                    .map_err(|error| error.to_string())?;
                if matches!(
                    mode,
                    ActiveMode::CheckValve(CheckValveMode::Coincident)
                        | ActiveMode::Regulator(RegulatorMode::ClosingBoundary(_))
                ) {
                    let stored = stored.get_or_insert_with(|| {
                        let mut flags = vec![false; self.points.len()];
                        for point in self.storage_points() {
                            flags[point] = true;
                        }
                        flags
                    });
                    let free = |i: usize| self.points[i].injection == 0.0 && !stored[i];
                    if (rise && free(cell.from)) || (fall && free(cell.to)) {
                        candidates.push(index);
                    }
                }
            }
        }
        Ok(candidates)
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
        #[cfg(feature = "d14-timings")]
        let _kind = crate::timings::scope(if derivatives {
            "assembly_jacobian"
        } else {
            "assembly_residual"
        });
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
        let mut inline_box = None;
        if let Some((layout, forcing)) = box_step {
            let reuse = output.has_spatial_terms(self);
            // The compact scalar pass leaves the old derivative storage untouched.
            // Publish it again only after every cell has differentiated successfully.
            output.box_jacobian_ready = false;
            output.spatial_layout = None;
            let evaluate = move |index: usize,
                                 pipe: &transient::BoxCell,
                                 terms: &mut transient::BoxEvaluation,
                                 inlet| {
                pipe.evaluate(
                    self,
                    &self.cells[index],
                    state,
                    &forcing[pipe.old_index],
                    if derivatives {
                        BoxWork::Differentiate(terms)
                    } else {
                        BoxWork::Residual(reuse.then_some(terms))
                    },
                    inlet,
                )
            };
            let compute = |(index, ((local, result), terms)): (usize, ((_, &mut _), _))| {
                if let Some(pipe) = &layout.cells[index] {
                    *result = evaluate(index, pipe, terms, None).map(|(value, _)| value);
                } else {
                    solve_cell((index, local));
                }
            };
            match self.assembly {
                // With one worker and only boxes, compute each value at its
                // ordered scatter site. No box reads an assembled row.
                mode if layout.count == self.cells.len()
                    && (mode == AssemblyMode::Sequential || rayon::current_num_threads() == 1) =>
                {
                    let share = self.cell_gases.is_empty() && self.gas.has_pressure_spline();
                    inline_box = Some((evaluate, share, forcing));
                }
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
        let mut last_outlet = None;
        for (index, cell) in self.cells.iter().enumerate() {
            let row = self.pressure_count + index;
            if let Some((layout, _)) = box_step
                && let Some(pipe) = &layout.cells[index]
            {
                let value = if let Some((evaluate, share, forcing)) = inline_box {
                    // Inline boxes follow pipe and history order. Only the same
                    // internal point can pass a density to the next half-volume.
                    let inlet = last_outlet.filter(|_| {
                        share
                            && cell.local_index > 0
                            && self.cells[index - 1].to == cell.from
                            && forcing[pipe.old_index].shares_outlet_law(&forcing[pipe.old_index - 1])
                    });
                    let (value, outlet) =
                        evaluate(index, pipe, &mut output.box_evaluations[index], inlet)?;
                    last_outlet = Some(outlet);
                    value
                } else {
                    *output.box_residuals[index].as_ref().map_err(Clone::clone)?
                };
                pipe.scatter(index, value, state, output, derivatives);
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
            let fallback = local.gradient[2].min(INITIAL_SLOPE_CEILING);
            let slope = probe
                .ok()
                .zip(reversed.ok())
                .map_or(fallback, |(positive, negative)| {
                    let secant = 0.5 * (positive - negative);
                    if secant.is_finite() {
                        secant.min(INITIAL_SLOPE_CEILING)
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

    /// Evaluates `f` for every cell index. The parallel mode keeps the order of the cells.
    pub(super) fn map_cells<T: Send>(&self, f: impl Fn(usize) -> T + Sync + Send) -> Vec<T> {
        match self.assembly {
            AssemblyMode::Sequential => (0..self.cells.len()).map(f).collect(),
            AssemblyMode::Parallel => (0..self.cells.len()).into_par_iter().map(f).collect(),
        }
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
        for cell in self.cells.iter() {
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
mod tests;
