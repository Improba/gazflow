use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    assembly::{
        structure,
        system::{ActiveAssembly, LayoutCache, System, TimeTerm},
    },
    elements::{
        active::ActiveMode,
        complementarity::NcpMethod,
        pipe::IsothermalGas,
        station::law::{StationEquation, StationEquilibriumSeed, StationMode, StationReport},
    },
    gas::composition::Composition,
    network::{Element, Network, NodeKind, SimulationConditions},
    options::{CompositionCoupling, Integrator},
    result::{ConvergenceReport, ModelStamp, Solution, SolveError},
    steady::{
        self, SteadyConfig, SteadyResult,
        newton::{LinearizationContext, TransientLinearCache},
    },
    units::MassFlow,
};

use super::{
    integrator::{IMPLICIT_WEIGHT, StageScheme, TR_BDF2_GAMMA, tr_bdf2_mass_weights},
    mesh::PipeMesh,
    mode_change::counted_change_between,
    pipe::PipeForcing,
    quality::{
        self, GasField, PhaseSnapshot, SpanFlows, TransientQualityResult, TransientQualityState,
        TransportBoundary, TransportQuadrature, TransportResult, TransportStage,
    },
    thermal::{self, TransientThermalResult},
};

/// Hydraulic closures shared with the stationary study and the optional short-pipe reduction.
pub struct TransientConfig<'a> {
    pub hydraulic: SteadyConfig<'a>,
    /// A one-cell pipe at or below this physical length retains storage with algebraic momentum.
    pub quasi_steady_below_m: Option<f64>,
    /// Output instants of the series. When set, `simulate` computes the detailed hydraulic
    /// result of a step only at these instants and at the end; the state, the chaining of the
    /// cumulative balances and the step sequence are unchanged. Instants are expected to be
    /// breakpoints of the schedule so that a step ends on each. Ignored with quality or thermal
    /// transport.
    pub output_times_s: Option<Vec<f64>>,
    /// When true, the series keeps only the samples at `output_times_s` and the last one (the
    /// end of the study, which carries the cumulative balances); the other accepted steps are
    /// counted in `TransientSeries::accepted_steps` and visited by `simulate_observed` but not
    /// retained, so the memory of a long study no longer grows with its number of steps. Off by
    /// default: the series then keeps every accepted step.
    pub retain_outputs_only: bool,
    /// Account signed exit masses with the accepted hydraulic quadrature for planning.
    pub measure_exit_masses: bool,
    /// Optional in-memory experiment restricted to the C12 hydraulic fixture.
    #[cfg(feature = "c12-prefix")]
    pub prefix: Option<&'a std::sync::Mutex<super::prefix::C12Prefix>>,
}

impl<'a> TransientConfig<'a> {
    pub fn new(hydraulic: SteadyConfig<'a>) -> Self {
        Self {
            hydraulic,
            quasi_steady_below_m: None,
            output_times_s: None,
            retain_outputs_only: false,
            measure_exit_masses: false,
            #[cfg(feature = "c12-prefix")]
            prefix: None,
        }
    }
}

/// One accepted pipe point in the stored orientation.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PipePointState {
    pub pressure_pa_abs: f64,
    pub density_kg_m3: f64,
    pub mass_flow_kg_s: f64,
}

/// The previously accepted active equations, when present in a restart file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModeSnapshot {
    pub elements: BTreeMap<String, ActiveMode>,
    pub stations: BTreeMap<String, (StationMode, StationEquation)>,
    /// Station equations active at their bound besides the selected one, without duplicates.
    #[serde(default)]
    pub station_limits: BTreeMap<String, Vec<StationEquation>>,
}

impl ModeSnapshot {
    pub(crate) fn from_hydraulics(hydraulics: &SteadyResult) -> Self {
        Self {
            elements: hydraulics.element_modes.clone(),
            stations: hydraulics
                .compressor_stations
                .iter()
                .map(|(id, station)| (id.clone(), (station.mode, station.active_equation)))
                .collect(),
            station_limits: hydraulics
                .compressor_stations
                .iter()
                .map(|(id, station)| {
                    let mut limits: Vec<StationEquation> = Vec::new();
                    for margin in &station.active_limits {
                        if !limits.contains(&margin.equation) {
                            limits.push(margin.equation);
                        }
                    }
                    (id.clone(), limits)
                })
                .collect(),
        }
    }
}

/// Accepted state for the next physical step.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransientState {
    pub pressure_pa_abs: BTreeMap<String, f64>,
    pub pipes: BTreeMap<String, Vec<PipePointState>>,
    pub element_inlet_flow_kg_s: BTreeMap<String, f64>,
    /// Local SI values for the equilibrium check at a steady departure only.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stationary_station_values: BTreeMap<String, StationEquilibriumSeed>,
    /// Cell-side density pairs. At a shared pressure point, adjacent mixtures can have distinct densities.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pipe_cell_density_kg_m3: BTreeMap<String, Vec<[f64; 2]>>,
    /// Mass of each cell in excess of its integrated flows, absorbed by the next step.
    /// Present only when the continuity request is near roundoff and the gas is uniform.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pipe_mass_defect_kg: BTreeMap<String, Vec<f64>>,
    /// Conservative parcel history for quality or thermal transport.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality: Option<TransientQualityState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modes: Option<ModeSnapshot>,
    /// Stations closed outside Newton for a reversed pressure rise: the next step forces them to
    /// `Stopped` (`10-organes-pilotes.md`, section 4.3). Absent in older restart files.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub logic_stopped_stations: BTreeSet<String>,
    #[serde(default)]
    pub cumulative_boundary_mass_kg: f64,
    #[serde(default)]
    pub cumulative_balance_error_kg: f64,
}

impl TransientState {
    /// Mass in all pipe cells at this instant, using the same two half-volumes
    /// as the step balance. At a mixture front the two sides of a shared point
    /// can have different densities. Missing profiles never give a partial sum.
    pub fn linepack_kg(&self, network: &Network) -> Option<f64> {
        let sided = self.quality.is_some() || !self.pipe_cell_density_kg_m3.is_empty();
        let mut total = super::CompensatedSum::default();
        for element in &network.elements {
            let Element::Pipe {
                link,
                length_m,
                diameter_m,
                ..
            } = element
            else {
                continue;
            };
            let id = &link.id;
            let points = self.pipes.get(id)?;
            let cells = points.len().checked_sub(1)?;
            if cells == 0 || (sided && self.pipe_cell_density_kg_m3.get(id)?.len() != cells) {
                return None;
            }
            let volume = crate::elements::pipe::cross_section(diameter_m.metres())
                * (length_m.metres() / cells as f64);
            for (index, pair) in points.windows(2).enumerate() {
                let [left, right] = self.cell_densities(id, index, pair);
                let mass = volume * (0.5 * left + 0.5 * right);
                if !(left > 0.0 && right > 0.0 && mass > 0.0 && mass.is_finite()) {
                    return None;
                }
                total.add(mass);
            }
        }
        let total = total.value();
        total.is_finite().then_some(total)
    }

    pub(crate) fn cell_densities(
        &self,
        id: &str,
        cell: usize,
        points: &[PipePointState],
    ) -> [f64; 2] {
        self.pipe_cell_density_kg_m3
            .get(id)
            .and_then(|values| values.get(cell))
            .copied()
            .unwrap_or_else(|| [points[0].density_kg_m3, points[1].density_kg_m3])
    }
}

/// Residual summary over all pipe continuity rows of the accepted method stages.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct CellBalance {
    pub max_error_kg_s: f64,
    pub max_relative_to_dynamic_terms: f64,
}

/// Strict lower bound on an implicit stage at the given physical state.
#[derive(Clone, Debug, Serialize)]
pub struct InverseCourantFloor {
    pub pipe_cell: String,
    pub seconds: f64,
}

/// Hydraulic state and conservative step balance.
#[derive(Clone, Debug, Serialize)]
pub struct TransientResult {
    pub state: TransientState,
    pub hydraulics: SteadyResult,
    pub linepack_kg: f64,
    pub linepack_change_kg: f64,
    pub net_boundary_mass_kg: f64,
    /// Withdrawals are positive. Absent keys lack an attributable stage history.
    /// This optional observation is never part of a restart or the HTTP response.
    #[serde(skip)]
    pub exit_mass_kg: Option<BTreeMap<String, f64>>,
    pub linepack_balance_error_kg: f64,
    pub linepack_relative_imbalance: f64,
    pub cell_balance: CellBalance,
    pub numeric_factorizations: u32,
    pub inverse_cfl: Option<InverseCourantFloor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<TransientQualityResult>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thermal: Option<TransientThermalResult>,
    /// An implicit stage selected active equations distinct from a neighboring accepted state.
    pub active_mode_changed: bool,
    /// State of the first implicit stage of a TR-BDF2 step, read by the embedded error estimator.
    #[serde(skip)]
    pub(super) stage_state: Option<Box<TransientState>>,
}

pub(super) fn ill_posed(
    stamp: &ModelStamp,
    reason: impl ToString,
    objects: Vec<String>,
) -> SolveError {
    SolveError::IllPosed {
        reason: reason.to_string(),
        objects,
        model_stamp: Box::new(stamp.clone()),
    }
}

/// Residuals of the initial state with the physical time derivatives set to zero.
#[derive(Clone, Debug, Serialize)]
pub struct InitialEquilibrium {
    pub is_equilibrium: bool,
    pub report: ConvergenceReport,
    pub max_relative_pressure_mismatch: f64,
    pub max_relative_density_mismatch: f64,
    pub inverse_cfl: Option<InverseCourantFloor>,
}

/// A short-lived observation only. The scale is the one used to encode the
/// checked initial seed. Accepted stages already carry dimensional rates.
pub(super) type InitialStations = (BTreeMap<String, StationReport>, f64);

#[derive(Clone, Copy)]
pub(super) struct ExitOrigin<'a> {
    pub state: &'a TransientState,
    reports: Option<(&'a BTreeMap<String, StationReport>, f64)>,
}

impl<'a> ExitOrigin<'a> {
    pub fn initial(state: &'a TransientState, proof: Option<&'a InitialStations>) -> Self {
        Self { state, reports: proof.map(|(reports, scale)| (reports, *scale)) }
    }

    pub fn accepted(step: &'a TransientResult) -> Self {
        Self { state: &step.state, reports: Some((&step.hydraulics.compressor_stations, 1.0)) }
    }

    fn bypass_rate(self, id: &str) -> Option<f64> {
        let (reports, scale) = self.reports?;
        let report = reports.get(id)?;
        let q = *self.state.element_inlet_flow_kg_s.get(id)?;
        // Compare in exactly the same SI round trip as transient_seed and
        // results_detailed. Never synthesize a missing device flow from demand.
        let mode = (StationMode::Bypass, StationEquation::BypassPressure);
        (q.is_finite()
            && self.state.modes.as_ref()?.stations.get(id) == Some(&mode)
            && !self.state.logic_stopped_stations.contains(id)
            && (report.mode, report.active_equation) == mode
            && report.m_in_kg_s == (q / scale) * scale
            && report.m_out_kg_s == report.m_in_kg_s
            && report.fuel_kg_s == 0.0)
            .then_some(q)
    }
}

pub(super) fn initial_equilibrium(
    network: &Network,
    conditions: &SimulationConditions,
    config: &TransientConfig<'_>,
    state: &TransientState,
    recipes: &BTreeMap<String, Composition>,
    stamp: &ModelStamp,
) -> Result<(InitialEquilibrium, Option<InitialStations>), SolveError> {
    let report_error = |reason| ill_posed(stamp, reason, vec![]);
    validate_config(config, stamp, false)?;
    let nodes = state.quality.as_ref().map(|quality| quality.transport.nodes());
    let conditions = resolve_normal_volumes(config, conditions, nodes, recipes).map_err(report_error)?;
    let conditions = conditions.as_ref();
    let quality = quality::field(network, &config.hydraulic, state, None).map_err(report_error)?;
    let topology = structure::build_transient(network, conditions, false)
        .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
    let system = System::prepare_transient(
        network,
        &topology,
        config,
        stamp.model_options(),
        conditions,
        state,
        quality.as_ref(),
        None,
    )
    .map_err(|error| ill_posed(stamp, error.reason, error.objects))?;
    let (mut seed, old) = system.transient_seed(state).map_err(report_error)?;
    let compatible_stations = system
        .restore_equilibrium_stations(&mut seed, state, conditions)
        .map_err(report_error)?;
    let forcing: Vec<_> = old
        .into_iter()
        .map(|h| PipeForcing::equilibrium(h.state))
        .collect();
    let mut evaluation = system.evaluation();
    system
        .assemble_with_modes(
            &seed,
            TimeTerm::Implicit { forcing: &forcing },
            None,
            false,
            ActiveAssembly {
                method: NcpMethod::Min,
                floating: &structure::FloatingState::default(),
            },
            &mut evaluation,
        )
        .map_err(report_error)?;
    let report = system.report(&evaluation, 0, 0.0);
    let (pressure, density) = system
        .transient_history_mismatch(&seed, state)
        .map_err(report_error)?;
    let options = stamp.solver_options();
    let equilibrium = InitialEquilibrium {
        is_equilibrium: compatible_stations
            && report.scaled_residual <= options.relative_tolerance
            && report.relative_mass_imbalance <= options.continuity_tolerance
            && pressure <= options.relative_tolerance
            && density <= options.relative_tolerance,
        report,
        max_relative_pressure_mismatch: pressure,
        max_relative_density_mismatch: density,
        inverse_cfl: system.inverse_cfl_floor(&seed).map_err(report_error)?,
    };
    // Re-read the checked seed only when an outlet observation may use a
    // bypass. Failure to establish provenance never affects the physical run.
    let stations = if config.measure_exit_masses && equilibrium.is_equilibrium
        && state.modes.as_ref().is_some_and(|m| m.stations.values().any(|&(mode, _)| mode == StationMode::Bypass))
    {
        system.results_detailed(
            &seed, conditions, &config.hydraulic, stamp.model_options(), options.relative_tolerance, false,
        ).ok().filter(|h| {
            system.station_bypass_circulation(&seed, h, options).is_none()
                && topology.check_solution_parallel_sharing(
                    network, conditions, &h.element_modes, &h.mass_flow_kg_s,
                ).is_ok()
        }).map(|h| (h.compressor_stations, system.flow_ref))
    } else {
        None
    };
    Ok((equilibrium, stations))
}

/// Builds the conservative pipe history from a checked stationary result on the common mesh.
pub fn initial_state(
    network: &Network,
    config: &TransientConfig<'_>,
    solution: &Solution<SteadyResult>,
) -> Result<TransientState, SolveError> {
    let stationary = solution.values();
    let stamp = solution.stamp();
    network
        .validate_fields()
        .map_err(|error| ill_posed(stamp, &error, vec![error.object.clone()]))?;
    let track_parcels = quality::tracks_parcels(&config.hydraulic);
    if stamp.model_options().quality && config.hydraulic.quality.is_none() {
        return Err(ill_posed(
            stamp,
            "a stationary quality result requires transient quality inputs",
            vec![],
        ));
    }
    if stamp.model_options().thermal && config.hydraulic.thermal.is_none() {
        return Err(ill_posed(
            stamp,
            "a stationary thermal result requires transient thermal inputs",
            vec![],
        ));
    }
    let stationary_global = stationary
        .quality
        .as_ref()
        .is_some_and(|quality| quality.global_gas.is_some());
    if stationary_global != config.hydraulic.source_gas.is_some() {
        return Err(ill_posed(
            stamp,
            "a gas described by global properties requires SteadyConfig::with_source_gas in the transient configuration, and only then",
            vec![],
        ));
    }
    validate_config(config, stamp, true)?;
    if let Some(thermal) = config.hydraulic.thermal {
        thermal
            .check(network)
            .map_err(|why| ill_posed(stamp, why, vec![]))?;
    }
    let mut gas = IsothermalGas::new(
        config.hydraulic.eos,
        config.hydraulic.composition,
        config.hydraulic.temperature,
    );
    if let Some((table, fractions)) = config.hydraulic.table {
        gas = gas
            .with_table(table, fractions)
            .map_err(|error| ill_posed(stamp, error, vec![]))?;
    }
    let elevations: BTreeMap<_, _> = network
        .nodes
        .iter()
        .map(|node| (&node.id, node.elevation_m))
        .collect();
    let mut pipes = BTreeMap::new();
    let mut pipe_cell_density_kg_m3 = BTreeMap::new();
    for element in &network.elements {
        let Element::Pipe { link, length_m, .. } = element else {
            continue;
        };
        let report_error = |error| ill_posed(stamp, error, vec![link.id.clone()]);
        let mesh = PipeMesh::new(
            length_m.metres(),
            elevations[&link.to] - elevations[&link.from],
            config.hydraulic.max_cell_length_m,
        )
        .map_err(|error| ill_posed(stamp, error, vec![link.id.clone()]))?;
        let missing = || report_error("missing stationary pipe state");
        let density_error = |error| ill_posed(stamp, error, vec![link.id.clone()]);
        let from = *stationary
            .pressure_pa_abs
            .get(&link.from)
            .ok_or_else(missing)?;
        let to = *stationary
            .pressure_pa_abs
            .get(&link.to)
            .ok_or_else(missing)?;
        let inside = stationary
            .pipe_internal_pressure_pa_abs
            .get(&link.id)
            .ok_or_else(missing)?;
        let flow = *stationary
            .mass_flow_kg_s
            .get(&link.id)
            .ok_or_else(missing)?;
        if inside.len() + 2 != mesh.point_count() {
            return Err(report_error("stationary and transient pipe meshes differ"));
        }
        let pressures: Vec<_> = std::iter::once(from)
            .chain(inside.iter().copied())
            .chain(std::iter::once(to))
            .collect();
        let point = |pressure_pa_abs, density_kg_m3| PipePointState {
            pressure_pa_abs,
            density_kg_m3,
            mass_flow_kg_s: flow,
        };
        let points = if track_parcels {
            let mixture = quality::stationary_pipe_mixture(&config.hydraulic, stationary, &link.id)
                .map_err(|why| ill_posed(stamp, why, vec![link.id.clone()]))?;
            let mut sides = Vec::with_capacity(mesh.cell_count());
            let mut points = Vec::with_capacity(mesh.point_count());
            for (index, pair) in pressures.windows(2).enumerate() {
                let t = quality::stationary_cell_temperature(
                    &config.hydraulic,
                    stationary,
                    &link.id,
                    index,
                );
                let local = quality::initial_pipe_gas(&config.hydraulic, &mixture, t)
                    .map_err(|why| ill_posed(stamp, why, vec![link.id.clone()]))?;
                let [left, right] = [pair[0], pair[1]];
                let [rho_left, rho_right] = [left, right].map(|p| local.density_only(p));
                let rho_left = rho_left.map_err(density_error)?;
                let rho_right = rho_right.map_err(density_error)?;
                if points.is_empty() {
                    points.push(point(left, rho_left));
                }
                points.push(point(right, rho_right));
                sides.push([rho_left, rho_right]);
            }
            pipe_cell_density_kg_m3.insert(link.id.clone(), sides);
            points
        } else {
            pressures
                .into_iter()
                .map(|p| {
                    gas.density_only(p)
                        .map(|rho| point(p, rho))
                        .map_err(density_error)
                })
                .collect::<Result<Vec<_>, SolveError>>()?
        };
        pipes.insert(link.id.clone(), points);
    }
    let mut state = TransientState {
        pressure_pa_abs: stationary.pressure_pa_abs.clone(),
        pipes,
        element_inlet_flow_kg_s: stationary.mass_flow_kg_s.clone(),
        stationary_station_values: stationary
            .compressor_stations
            .iter()
            .filter_map(|(id, station)| Some((id.clone(), station.equilibrium_seed.clone()?)))
            .collect(),
        modes: Some(ModeSnapshot::from_hydraulics(stationary)),
        logic_stopped_stations: stationary
            .compressor_stations
            .iter()
            .filter(|(_, station)| station.active_equation == StationEquation::BelowSuction)
            .map(|(id, _)| id.clone())
            .collect(),
        cumulative_boundary_mass_kg: 0.0,
        cumulative_balance_error_kg: 0.0,
        pipe_cell_density_kg_m3,
        pipe_mass_defect_kg: BTreeMap::new(),
        quality: None,
    };
    if track_parcels {
        state.quality = Some(
            quality::initialize(
                network,
                &config.hydraulic,
                &state,
                stationary,
                stamp.solver_options(),
            )
            .map_err(|why| ill_posed(stamp, why, vec![]))?,
        );
    }
    Ok(state)
}

/// Largest relative density change left between the predicted gas and the solved flows.
const COUPLING_TOLERANCE: f64 = 1e-5;
/// Largest relative density change followed without moving all the parcels again.
const SMALL_CORRECTION: f64 = 0.02;
const MAX_COUPLING_CORRECTIONS: usize = 30;

/// Flows that carry the parcels from an accepted state to the instant of a stage.
struct Span<'s> {
    origin: &'s TransientState,
    seconds: f64,
    /// First estimate of the mean flows over the span.
    guess: SpanFlows,
    /// Flows already solved, with their quadrature weights.
    known: Vec<(f64, SpanFlows)>,
    /// Quadrature weight of the flows of the stage being solved.
    end_weight: f64,
    /// Converged prediction at an intermediate instant of the span.
    earlier: Option<quality::Prediction>,
}

/// Advances a succession of steps on one network while reusing compatible sparse factors.
pub struct TransientStepper<'a, 'study> {
    network: &'a Network,
    config: &'a TransientConfig<'study>,
    pub(super) cache: TransientLinearCache,
    layout: LayoutCache,
    /// Floor over the received stage of the last stage refused by the inverse-CFL control.
    cfl_refusal: Option<f64>,
    /// Request a defect estimate only for an adaptive Euler recovery trial.
    pub(super) estimate_euler_error: bool,
    pub(super) euler_error: Option<f64>,
}

impl<'a, 'study> TransientStepper<'a, 'study> {
    pub fn new(network: &'a Network, config: &'a TransientConfig<'study>) -> Self {
        Self {
            network,
            config,
            cache: TransientLinearCache::default(),
            layout: LayoutCache::default(),
            cfl_refusal: None,
            estimate_euler_error: false,
            euler_error: None,
        }
    }

    /// Takes the ratio `floor / received stage` of the last inverse-CFL refusal, if any.
    pub(super) fn take_cfl_refusal(&mut self) -> Option<f64> {
        self.cfl_refusal.take()
    }

    /// Discards the numerical and symbolic factors before an explicit topology restart.
    pub fn reset_factors(&mut self) {
        self.cache = TransientLinearCache::default();
    }

    /// Solves one implicit stage with the gas composition and temperature of its own instant.
    ///
    /// The composition depends on the flows of the span, which depend on the composition. The
    /// first prediction uses `span.guess`. The solved flows then correct it, until the correction
    /// no longer changes any cell density by more than `COUPLING_TOLERANCE`.
    #[allow(clippy::too_many_arguments)]
    fn solve_coupled_stage(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        stage_seconds: f64,
        scheme: StageScheme<'_>,
        stamp: &ModelStamp,
        boundary: &TransportBoundary,
        span: Option<Span<'_>>,
        publish: bool,
    ) -> Result<(AcceptedStage, Option<quality::Prediction>), SolveError> {
        let error = |why| ill_posed(stamp, why, vec![]);
        let config = &self.config.hydraulic;
        let origin = span.as_ref().map_or(previous, |span| span.origin);
        let Some(span) = span.filter(|_| {
            stamp.solver_options().composition_coupling == CompositionCoupling::Predicted
        }) else {
            let gas = quality::field(self.network, config, origin, None).map_err(error)?;
            let nodes = gas.as_ref().map(|gas| gas.nodes);
            let conditions =
                resolve_normal_volumes(self.config, conditions, nodes, &boundary.recipes)
                    .map_err(error)?;
            let stage = self.solve_stage(
                &conditions, previous, stage_seconds, scheme, stamp, gas.as_ref(), None, publish,
            )?;
            return Ok((stage, None));
        };
        let merge_k = stamp.solver_options().step_control.absolute_temperature_k;
        let predict = |flows: &SpanFlows, earlier| {
            quality::predict(
                self.network, config, origin, boundary, merge_k, flows, span.seconds, earlier,
            )
        };
        // The flows of the previous step can be impossible in this one, after a sudden change
        // of a condition. Start then from the accepted gas, and correct it.
        let mut prediction = predict(&span.guess, span.earlier)
            .or_else(|_| predict(&span.guess, None))
            .or_else(|_| predict(&SpanFlows::combine(&[(0.0, &span.guess)]), None))
            .map_err(error)?;
        let mut last: Option<(SpanFlows, Vec<f64>)> = None;
        let mut work = (0_u32, 0);
        let mut corrections = 0;
        let mut start = None;
        loop {
            let gas = quality::field(self.network, config, origin, Some(&prediction))
                .map_err(error)?;
            let nodes = gas.as_ref().map(|gas| gas.nodes);
            let resolved = resolve_normal_volumes(self.config, conditions, nodes, &boundary.recipes)
                .map_err(error)?;
            let mut stage = self.solve_stage(
                &resolved, previous, stage_seconds, scheme, stamp, gas.as_ref(), start.as_ref(),
                publish,
            )?;
            work.0 = work.0.saturating_add(stage.report.iterations);
            work.1 += stage.numeric_factorizations;
            let end = SpanFlows::new(
                &stage.state,
                &stage.transport.as_ref().expect("parcel stage flow history").flows,
            );
            let terms: Vec<_> = span
                .known
                .iter()
                .map(|(weight, flows)| (*weight, flows))
                .chain([(span.end_weight, &end)])
                .collect();
            let realized = SpanFlows::combine(&terms);
            let change = prediction.sensitivity(self.network, boundary, &realized);
            let largest = change.iter().fold(0.0_f64, |top, effect| top.max(effect.abs()));
            if largest <= COUPLING_TOLERANCE {
                (stage.report.iterations, stage.numeric_factorizations) = work;
                return Ok((stage, Some(prediction)));
            }
            corrections += 1;
            let failure = |reason| SolveError::NotConverged {
                reason,
                report: stage.report.clone(),
                model_stamp: Box::new(stamp.clone()),
            };
            if corrections > MAX_COUPLING_CORRECTIONS {
                return Err(failure("gas composition and flows do not converge together".into()));
            }
            // Secant step between the last two corrections. Its weight stays in [0, 1]: the
            // flows remain a mean of solved flows, hence balanced and without a new direction.
            let next = match &last {
                None => realized.clone(),
                Some((earlier, before)) => {
                    let (mut dot, mut norm) = (0.0, 0.0);
                    for (now, old) in change.iter().zip(before) {
                        dot += now * (now - old);
                        norm += (now - old).powi(2);
                    }
                    let share = if norm > 0.0 { (dot / norm).clamp(0.0, 1.0) } else { 0.0 };
                    SpanFlows::combine(&[(1.0 - share, &realized), (share, earlier)])
                }
            };
            if largest > SMALL_CORRECTION || prediction.correct(&next).is_err() {
                prediction = predict(&next, None).map_err(failure)?;
            }
            start = Some(stage.state);
            last = Some((realized, change));
        }
    }

    /// Takes one implicit Euler step without changing the recorded old densities.
    pub fn euler(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        stamp: ModelStamp,
    ) -> Result<Solution<TransientResult>, SolveError> {
        let boundary = self.transport_boundary(conditions, &stamp)?;
        self.euler_with_boundary(conditions, previous, seconds, &boundary, stamp, true)
    }

    pub(super) fn euler_with_boundary(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        boundary: &TransportBoundary,
        stamp: ModelStamp,
        publish: bool,
    ) -> Result<Solution<TransientResult>, SolveError> {
        validate_step(
            Integrator::ImplicitEuler,
            self.config,
            previous,
            seconds,
            &stamp,
        )?;
        let span = previous.quality.as_ref().map(|quality| Span {
            origin: previous,
            seconds,
            guess: SpanFlows::new(previous, &quality.flows),
            known: vec![],
            end_weight: 1.0,
            earlier: None,
        });
        let (mut stage, _) = self.solve_coupled_stage(
            conditions,
            previous,
            seconds,
            StageScheme::Euler,
            &stamp,
            boundary,
            span,
            publish,
        )?;
        let net_boundary_mass = seconds * stage.boundary_flow;
        if self.config.measure_exit_masses {
            stage.exit_mass_kg = Some(exit_masses(self.network, seconds, &stage.hydraulics, None));
        }
        let residual = seconds * stage.balances.max_error_kg_s;
        let quality = self.transport(
            &mut stage,
            &stamp,
            TransportQuadrature {
                initial: previous,
                auxiliary: &[],
                final_seconds: seconds,
                physical_seconds: seconds,
                cell_residual_kg: residual,
                boundary,
            },
        )?;
        let mode_changed = modes_changed(previous, &stage.state);
        finish(
            stage,
            previous,
            net_boundary_mass,
            quality,
            mode_changed,
            None,
            stamp,
        )
    }

    /// Advances one TR-BDF2 step. The intermediate conditions are at `t + γ Δt`.
    pub fn tr_bdf2(
        &mut self,
        intermediate_conditions: &SimulationConditions,
        final_conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        stamp: ModelStamp,
    ) -> Result<Solution<TransientResult>, SolveError> {
        let boundary = self.transport_boundary(final_conditions, &stamp)?;
        self.tr_bdf2_with_boundary(
            intermediate_conditions,
            final_conditions,
            ExitOrigin::initial(previous, None),
            seconds,
            &boundary,
            stamp,
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn tr_bdf2_with_boundary(
        &mut self,
        intermediate_conditions: &SimulationConditions,
        final_conditions: &SimulationConditions,
        origin: ExitOrigin<'_>,
        seconds: f64,
        boundary: &TransportBoundary,
        stamp: ModelStamp,
        publish: bool,
    ) -> Result<Solution<TransientResult>, SolveError> {
        let previous = origin.state;
        validate_step(Integrator::TrBdf2, self.config, previous, seconds, &stamp)?;
        if intermediate_conditions.closed_elements != final_conditions.closed_elements {
            return Err(ill_posed(
                &stamp,
                "restart with Euler at a topology change",
                vec![],
            ));
        }
        let stage_seconds = IMPLICIT_WEIGHT * seconds;
        let start = previous
            .quality
            .as_ref()
            .map(|quality| SpanFlows::new(previous, &quality.flows));
        let span = start.as_ref().map(|start| Span {
            origin: previous,
            seconds: TR_BDF2_GAMMA * seconds,
            guess: start.clone(),
            known: vec![(0.5, start.clone())],
            end_weight: 0.5,
            earlier: None,
        });
        let (intermediate, earlier) = self.solve_coupled_stage(
            intermediate_conditions,
            previous,
            stage_seconds,
            StageScheme::Trapezoidal,
            &stamp,
            boundary,
            span,
            false,
        )?;
        let weights = tr_bdf2_mass_weights();
        let span = start.zip(intermediate.transport.as_ref()).map(|(start, snapshot)| {
            let middle = SpanFlows::new(&intermediate.state, &snapshot.flows);
            // Final flows are first extrapolated from the start and the intermediate instant.
            let slope = weights[2] / TR_BDF2_GAMMA;
            Span {
                origin: previous,
                seconds,
                guess: SpanFlows::combine(&[
                    (weights[0] + weights[2] - slope, &start),
                    (weights[1] + slope, &middle),
                ]),
                known: vec![(weights[0], start), (weights[1], middle)],
                end_weight: weights[2],
                earlier,
            }
        });
        let (mut last, _) = self.solve_coupled_stage(
            final_conditions,
            &intermediate.state,
            stage_seconds,
            StageScheme::Bdf { initial: previous },
            &stamp,
            boundary,
            span,
            publish,
        )?;
        let precise = precise_exchange(stamp.solver_options());
        let ports = previous.pipes.values().filter_map(|points| {
            Some((points.first()?.mass_flow_kg_s, points.last()?.mass_flow_kg_s))
        });
        let previous_boundary: f64 = if precise {
            compensated(ports.flat_map(|(inlet, outlet)| [inlet, -outlet]))
        } else {
            ports.map(|(inlet, outlet)| inlet - outlet).sum()
        };
        if self.config.measure_exit_masses {
            last.exit_mass_kg = Some(exit_masses(
                self.network,
                seconds,
                &last.hydraulics,
                Some((origin, &intermediate.hydraulics)),
            ));
        }
        let [start, mid, end] = [
            weights[0] * previous_boundary,
            weights[1] * intermediate.boundary_flow,
            weights[2] * last.boundary_flow,
        ];
        let net_boundary_mass = seconds
            * if precise {
                compensated([start, mid, end])
            } else {
                start + mid + end
            };
        let auxiliary = previous
            .quality
            .as_ref()
            .zip(intermediate.transport.as_ref())
            .map(|(start, middle)| {
                [
                    TransportStage {
                        seconds: weights[0] * seconds,
                        state: previous,
                        flows: &start.flows,
                        station_discharge_temperature_k: &start.station_discharge_temperature_k,
                    },
                    TransportStage {
                        seconds: weights[1] * seconds,
                        state: &intermediate.state,
                        flows: &middle.flows,
                        station_discharge_temperature_k: &middle.station_discharge_temperature_k,
                    },
                ]
            });
        let residual = seconds
            * (weights[0] * intermediate.balances.max_error_kg_s
                + weights[2] * last.balances.max_error_kg_s);
        let quality = self.transport(
            &mut last,
            &stamp,
            TransportQuadrature {
                initial: previous,
                auxiliary: auxiliary.as_ref().map_or(&[], |terms| terms.as_slice()),
                final_seconds: weights[2] * seconds,
                physical_seconds: seconds,
                cell_residual_kg: residual,
                boundary,
            },
        )?;
        last.change += intermediate.change;
        last.report.iterations = last
            .report
            .iterations
            .saturating_add(intermediate.report.iterations);
        last.numeric_factorizations += intermediate.numeric_factorizations;
        last.balances.max_error_kg_s = last
            .balances
            .max_error_kg_s
            .max(intermediate.balances.max_error_kg_s);
        last.balances.max_relative_to_dynamic_terms = last
            .balances
            .max_relative_to_dynamic_terms
            .max(intermediate.balances.max_relative_to_dynamic_terms);
        let mode_changed = modes_changed(previous, &intermediate.state)
            || modes_changed(&intermediate.state, &last.state);
        finish(
            last,
            previous,
            net_boundary_mass,
            quality,
            mode_changed,
            Some(Box::new(intermediate.state)),
            stamp,
        )
    }
}

/// Takes one implicit Euler step. A stepper retains factors across multiple steps.
pub fn step_euler(
    network: &Network,
    conditions: &SimulationConditions,
    config: &TransientConfig<'_>,
    previous: &TransientState,
    seconds: f64,
    stamp: ModelStamp,
) -> Result<Solution<TransientResult>, SolveError> {
    TransientStepper::new(network, config).euler(conditions, previous, seconds, stamp)
}

/// Advances one L-stable TR-BDF2 step using the supplied intermediate and final boundaries.
pub fn step_tr_bdf2(
    network: &Network,
    intermediate_conditions: &SimulationConditions,
    final_conditions: &SimulationConditions,
    config: &TransientConfig<'_>,
    previous: &TransientState,
    seconds: f64,
    stamp: ModelStamp,
) -> Result<Solution<TransientResult>, SolveError> {
    TransientStepper::new(network, config).tr_bdf2(
        intermediate_conditions,
        final_conditions,
        previous,
        seconds,
        stamp,
    )
}

/// Converts the normal-volume boundaries of a step to mass flows. A withdrawal uses the normal
/// density of the gas at its node given by the composition coupling (the accepted gas at the start
/// of the step by default, like the gas field); an injection uses the density of its own gas.
/// The mass flow, not the volume, is what the step conserves and publishes.
pub(super) fn resolve_normal_volumes<'c>(
    config: &TransientConfig<'_>,
    conditions: &'c SimulationConditions,
    nodes: Option<&BTreeMap<String, Composition>>,
    recipes: &BTreeMap<String, Composition>,
) -> Result<std::borrow::Cow<'c, SimulationConditions>, String> {
    if conditions.normal_volume_flow.is_empty() {
        return Ok(std::borrow::Cow::Borrowed(conditions));
    }
    let hydraulic = &config.hydraulic;
    let global = hydraulic.source_gas.map(|gas| gas.set());
    let mut resolved = conditions.clone();
    for (id, flow) in std::mem::take(&mut resolved.normal_volume_flow) {
        let composition = if flow.cubic_metres_per_second() > 0.0 {
            recipes.get(&id).copied().ok_or_else(|| {
                format!("{id}: positive normal-volume injection requires a composition")
            })?
        } else {
            nodes
                .and_then(|nodes| nodes.get(&id).copied())
                .unwrap_or(*hydraulic.composition)
        };
        let rho = quality::normal_density(&id, hydraulic, global, flow.reference(), &composition)?;
        let mass = MassFlow::from_kg_per_second(flow.cubic_metres_per_second() * rho)
            .map_err(|why| format!("{id}: {why}"))?;
        resolved.mass_injection_kg_s.insert(id, mass);
    }
    Ok(std::borrow::Cow::Owned(resolved))
}

fn validate_step(
    expected: Integrator,
    config: &TransientConfig<'_>,
    previous: &TransientState,
    seconds: f64,
    stamp: &ModelStamp,
) -> Result<(), SolveError> {
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err(ill_posed(stamp, "invalid physical time step", vec![]));
    }
    if stamp.solver_options().integrator != expected {
        return Err(ill_posed(
            stamp,
            "physical time entry point and stamped integrator differ",
            vec![],
        ));
    }
    if config
        .quasi_steady_below_m
        .is_some_and(|x| !(x.is_finite() && x >= 0.0))
    {
        return Err(ill_posed(stamp, "invalid quasi-steady pipe length", vec![]));
    }
    if !(previous.cumulative_boundary_mass_kg.is_finite()
        && previous.cumulative_balance_error_kg.is_finite())
    {
        return Err(ill_posed(stamp, "invalid cumulative mass history", vec![]));
    }
    validate_config(config, stamp, false)
}

fn validate_config(
    config: &TransientConfig<'_>,
    stamp: &ModelStamp,
    from_stationary: bool,
) -> Result<(), SolveError> {
    let mut options = *stamp.model_options();
    if from_stationary {
        options.quality = config.hydraulic.quality.is_some();
        options.thermal = config.hydraulic.thermal.is_some();
    }
    if !options.quality && !options.thermal {
        return config
            .hydraulic
            .validate(&options, stamp.eos_evaluation())
            .map_err(|why| ill_posed(stamp, why, vec![]));
    }
    if config.hydraulic.source_gas.is_some()
        && (config.hydraulic.quality.is_none()
            || config.hydraulic.table.is_some()
            || config.hydraulic.thermal.is_some())
    {
        // Same refusals as the stationary solve: the correlations and tables read GERG cases.
        return Err(ill_posed(
            stamp,
            "gas described by global properties requires quality tracking and excludes EOS tables and thermal coupling",
            vec![],
        ));
    }
    if config
        .hydraulic
        .quality
        .is_some_and(|input| !input.energy_withdrawal_w.is_empty())
    {
        return Err(ill_posed(
            stamp,
            "transient gas quality requires mass-based boundaries",
            vec![],
        ));
    }
    config
        .hydraulic
        .validate_steady(&options, stamp.eos_evaluation())
        .map_err(|error| ill_posed(stamp, error, vec![]))
}

struct AcceptedStage {
    state: TransientState,
    hydraulics: SteadyResult,
    report: ConvergenceReport,
    balances: CellBalance,
    numeric_factorizations: u32,
    inverse_cfl: Option<InverseCourantFloor>,
    linepack: f64,
    change: f64,
    boundary_flow: f64,
    exit_mass_kg: Option<BTreeMap<String, f64>>,
    transport: Option<PhaseSnapshot>,
}

/// The initial TR term uses stored pipe faces and certified, fuel-free
/// bypasses. Every other device makes its affected outlets unavailable.
fn exit_masses(
    network: &Network,
    seconds: f64,
    end: &SteadyResult,
    tr: Option<(ExitOrigin<'_>, &SteadyResult)>,
) -> BTreeMap<String, f64> {
    let exits = network.nodes.iter().filter(|n| n.kind == NodeKind::Exit);
    let Some((origin, middle)) = tr else {
        return exits.filter_map(|node| {
            let rate = end.net_injection_kg_s.get(&node.id)?;
            Some((node.id.clone(), -rate * seconds))
        }).collect();
    };
    let mut masses: BTreeMap<_, _> = exits.map(|node| (node.id.clone(), 0.0)).collect();
    for edge in &network.elements {
        let link = edge.link();
        let ports = match edge {
            Element::Pipe { .. } => origin.state.pipes.get(&link.id).and_then(|points| {
                Some((points.first()?.mass_flow_kg_s, points.last()?.mass_flow_kg_s))
            }),
            Element::CompressorStation { .. } => origin.bypass_rate(&link.id).map(|q| (q, q)),
            _ => None,
        };
        if let Some((inlet, outlet)) = ports {
            if let Some(rate) = masses.get_mut(&link.from) {
                *rate -= inlet;
            }
            if let Some(rate) = masses.get_mut(&link.to) {
                *rate += outlet;
            }
        } else {
            masses.remove(&link.from);
            masses.remove(&link.to);
            if let Element::CompressorStation { fuel_gas_node: Some(id), .. } = edge {
                masses.remove(id);
            }
        }
    }
    let [a, b, c] = tr_bdf2_mass_weights();
    masses.retain(|id, mass| {
        let Some((mid, right)) = middle.net_injection_kg_s.get(id).zip(end.net_injection_kg_s.get(id))
        else {
            return false;
        };
        *mass = seconds * (a * *mass - b * mid - c * right);
        mass.is_finite()
    });
    masses
}

impl TransientStepper<'_, '_> {
    pub(super) fn transport_boundary(
        &self,
        conditions: &SimulationConditions,
        stamp: &ModelStamp,
    ) -> Result<TransportBoundary, SolveError> {
        let config = &self.config.hydraulic;
        if !quality::tracks_parcels(config) {
            return Ok(TransportBoundary::default());
        }
        let mut recipes = match (config.source_gas, config.quality) {
            // One pseudo-constituent per source: the gas of an injection is the pure source gas.
            (Some(gas), Some(input)) => gas.recipes(self.network, input),
            (_, input) => input
                .map(|input| input.sources(self.network, conditions))
                .transpose()
                .map(Option::unwrap_or_default),
        }
        .map_err(|why| ill_posed(stamp, why, vec![]))?;
        let temperatures = if let Some(thermal) = config.thermal {
            thermal
                .check(self.network)
                .map_err(|why| ill_posed(stamp, why, vec![]))?;
            let mut temperatures: BTreeMap<_, _> = self
                .network
                .gas_sources
                .iter()
                .filter_map(|(id, source)| source.temperature_k.map(|t| (id.clone(), t)))
                .collect();
            temperatures.extend(
                thermal
                    .injection_temperature_k
                    .iter()
                    .map(|(id, t)| (id.clone(), *t)),
            );
            temperatures
        } else {
            BTreeMap::new()
        };
        for node in &self.network.nodes {
            recipes
                .entry(node.id.clone())
                .or_insert(*config.composition);
        }
        Ok(TransportBoundary {
            recipes,
            temperatures,
        })
    }

    fn transport(
        &self,
        stage: &mut AcceptedStage,
        stamp: &ModelStamp,
        forcing: TransportQuadrature<'_>,
    ) -> Result<TransportResult, SolveError> {
        let Some(previous) = &forcing.initial.quality else {
            return Ok(TransportResult::default());
        };
        #[cfg(feature = "d14-timings")]
        let _cost = crate::timings::scope("transport");
        let snapshot = stage.transport.take().expect("parcel stage flow history");
        quality::advance(
            &mut stage.state,
            self.network,
            previous,
            &self.config.hydraulic,
            snapshot,
            forcing,
            stamp.solver_options().step_control.absolute_temperature_k,
        )
        .map_err(|reason| SolveError::NotConverged {
            reason,
            report: stage.report.clone(),
            model_stamp: Box::new(stamp.clone()),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn solve_stage(
        &mut self,
        conditions: &SimulationConditions,
        previous: &TransientState,
        seconds: f64,
        scheme: StageScheme<'_>,
        stamp: &ModelStamp,
        quality: Option<&GasField<'_>>,
        start: Option<&TransientState>,
        publish: bool,
    ) -> Result<AcceptedStage, SolveError> {
        let report_error = |reason| ill_posed(stamp, reason, vec![]);
        // A pipe with algebraic momentum can provide an undamped flow split.
        // Keep the explicit station checks for configurations outside inertial low Mach.
        let contract_bypasses =
            self.config.quasi_steady_below_m.is_none() && !stamp.model_options().convective_term;
        #[cfg(feature = "d14-timings")]
        let _cost_preparation = crate::timings::scope("preparation");
        let topology = structure::build_transient(self.network, conditions, contract_bypasses)
            .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
        let system = System::prepare_transient(
            self.network,
            &topology,
            self.config,
            stamp.model_options(),
            conditions,
            previous,
            quality,
            Some(&mut self.layout),
        )
        .map_err(|error| ill_posed(stamp, error.reason, error.objects))?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_preparation);
        #[cfg(feature = "d14-timings")]
        let _cost_history = crate::timings::scope("history");
        let (mut seed, historical) = system.transient_seed(previous).map_err(report_error)?;
        if let Some(start) = start {
            // Same stage with a slightly different gas: its last solution is the closest start.
            seed = system.transient_seed(start).map_err(report_error)?.0;
        }
        if let Err(refusal) = system.check_inverse_cfl(&seed, seconds) {
            self.cfl_refusal = refusal.required_ratio;
            return Err(report_error(refusal.reason));
        }
        let forcing = system
            .transient_forcing(&historical, seconds, scheme, self.cache.previous(&system))
            .map_err(report_error)?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_history);
        let time = TimeTerm::Implicit { forcing: &forcing };
        let context = LinearizationContext {
            seconds,
            model: *stamp.model_options(),
            pressure_ref: system.pressure_ref,
            flow_ref: system.flow_ref,
        };
        #[cfg(feature = "d14-timings")]
        let _cost_newton_total = crate::timings::scope("newton_total");
        let steady::newton::SolvedStep {
            state: unknowns,
            report,
            balances,
            mut factorizations,
            floating,
        } = steady::newton::solve_step(
            &system,
            seed,
            time,
            stamp.solver_options(),
            &mut self.cache,
            context,
            &|state| {
                // Use the publication path, including modes on contracted links.
                let hydraulic = system
                    .results_detailed(
                        state,
                        conditions,
                        &self.config.hydraulic,
                        stamp.model_options(),
                        stamp.solver_options().relative_tolerance,
                        false,
                    )
                    .ok()?;
                Some(ModeSnapshot::from_hydraulics(&hydraulic))
            },
        )
        .map_err(|failure| SolveError::NotConverged {
            reason: failure.reason,
            report: failure.report,
            model_stamp: Box::new(stamp.clone()),
        })?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_newton_total);
        let failure = |reason| SolveError::NotConverged {
            reason,
            report: report.clone(),
            model_stamp: Box::new(stamp.clone()),
        };
        #[cfg(feature = "d14-timings")]
        let _cost_results = crate::timings::scope("results");
        let inverse_cfl = match system.check_inverse_cfl(&unknowns, seconds) {
            Ok(floor) => floor,
            Err(refusal) => {
                self.cfl_refusal = refusal.required_ratio;
                return Err(failure(refusal.reason));
            }
        };
        let hydraulics = system
            .results_detailed(
                &unknowns,
                conditions,
                &self.config.hydraulic,
                stamp.model_options(),
                stamp.solver_options().relative_tolerance,
                // Parcel transport reads the full result of every stage.
                publish || quality.is_some(),
            )
            .map_err(failure)?;
        if let Some(objects) =
            system.station_bypass_circulation(&unknowns, &hydraulics, stamp.solver_options())
        {
            return Err(ill_posed(
                stamp,
                "indeterminate station bypass circulation during step",
                objects,
            ));
        }
        topology
            .check_solution_parallel_sharing(
                self.network,
                conditions,
                &hydraulics.element_modes,
                &hydraulics.mass_flow_kg_s,
            )
            .map_err(|error| ill_posed(stamp, &error, error.objects()))?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_results);
        #[cfg(feature = "d14-timings")]
        let _cost_state = crate::timings::scope("state");
        let (state, linepack, change) = system
            .transient_result(
                &unknowns,
                &historical,
                carries_defect(stamp.solver_options(), quality.is_some()).then_some(forcing.as_slice()),
                &hydraulics,
            )
            .map_err(failure)?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_state);
        if self.estimate_euler_error
            && matches!(scheme, StageScheme::Euler)
            && !modes_changed(previous, &state)
        {
            let error = system
                .euler_step_error(
                    &unknowns,
                    previous,
                    seconds,
                    stamp.solver_options().step_control,
                    |rhs| {
                        factorizations += 1;
                        self.cache
                            .solve_current_tangent(&system, &unknowns, time, &floating, rhs)
                    },
                )
                .map_err(failure)?;
            self.euler_error = Some(error);
        }
        // A small net flow can be lost when all inlets precede all withdrawals.
        let nodes = hydraulics.net_injection_kg_s.values().copied();
        let fuel = hydraulics.compressor_stations.values().map(|s| s.fuel_kg_s);
        let boundary_flow = boundary_exchange(nodes, fuel, stamp.solver_options());
        if !boundary_flow.is_finite() {
            return Err(failure("nonfinite net boundary flow".into()));
        }
        let transport = if quality.is_some() {
            let flows = quality::flow_snapshot(
                self.network,
                &state,
                &hydraulics,
                stamp.solver_options(),
                system.flow_ref,
            );
            let station_discharge_temperature_k = if self.config.hydraulic.thermal.is_some() {
                thermal::station_temperatures(&hydraulics).map_err(failure)?
            } else {
                BTreeMap::new()
            };
            Some(PhaseSnapshot {
                flows,
                station_discharge_temperature_k,
            })
        } else {
            None
        };
        Ok(AcceptedStage {
            state,
            hydraulics,
            report,
            balances,
            numeric_factorizations: factorizations,
            inverse_cfl,
            linepack,
            change,
            boundary_flow,
            exit_mass_kg: None,
            transport,
        })
    }
}

fn modes_changed(before: &TransientState, after: &TransientState) -> bool {
    before.modes.is_some()
        && counted_change_between(before.modes.as_ref(), after.modes.as_ref())
}

// A strict local continuity request can leave the relative Newton tolerance
// unchanged. Preserve small boundary contributions in either precision regime.
fn precise_exchange(options: &crate::options::SolverOptions) -> bool {
    super::near_roundoff(options.relative_tolerance)
        || super::near_roundoff(options.continuity_tolerance)
}

/// Rounding defects of one sign add up over hundreds of steps. Parcel transport checks its
/// volumes against each step's own flows, so it keeps the original equation.
fn carries_defect(options: &crate::options::SolverOptions, tracks_gas: bool) -> bool {
    !tracks_gas && super::near_roundoff(options.continuity_tolerance)
}

fn boundary_exchange(
    nodes: impl Iterator<Item = f64>,
    fuel: impl Iterator<Item = f64>,
    options: &crate::options::SolverOptions,
) -> f64 {
    if precise_exchange(options) {
        compensated(nodes.chain(fuel.map(|q| -q)))
    } else {
        nodes.sum::<f64>() - fuel.sum::<f64>()
    }
}

fn compensated(terms: impl IntoIterator<Item = f64>) -> f64 {
    let mut total = super::CompensatedSum::default();
    for term in terms {
        total.add(term);
    }
    total.value()
}

fn finish(
    stage: AcceptedStage,
    previous: &TransientState,
    net_boundary_mass_kg: f64,
    transported: TransportResult,
    active_mode_changed: bool,
    stage_state: Option<Box<TransientState>>,
    stamp: ModelStamp,
) -> Result<Solution<TransientResult>, SolveError> {
    let mut state = stage.state;
    let net = net_boundary_mass_kg;
    let error = stage.change - net;
    state.cumulative_boundary_mass_kg = previous.cumulative_boundary_mass_kg + net;
    state.cumulative_balance_error_kg = previous.cumulative_balance_error_kg + error;
    if ![
        net,
        error,
        state.cumulative_boundary_mass_kg,
        state.cumulative_balance_error_kg,
    ]
    .into_iter()
    .all(f64::is_finite)
    {
        return Err(SolveError::NotConverged {
            reason: "nonfinite total boundary mass or inventory balance".into(),
            report: stage.report,
            model_stamp: Box::new(stamp),
        });
    }
    let values = TransientResult {
        state,
        hydraulics: stage.hydraulics,
        linepack_kg: stage.linepack,
        linepack_change_kg: stage.change,
        net_boundary_mass_kg: net,
        exit_mass_kg: stage.exit_mass_kg,
        linepack_balance_error_kg: error,
        linepack_relative_imbalance: error.abs()
            / (stage.change.abs() + net.abs()).max(f64::MIN_POSITIVE),
        cell_balance: stage.balances,
        numeric_factorizations: stage.numeric_factorizations,
        inverse_cfl: stage.inverse_cfl,
        quality: transported.quality,
        thermal: transported.thermal,
        active_mode_changed,
        stage_state,
    };
    Solution::checked(values, stamp, stage.report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn either_tolerance_selects_precise_boundary_exchange_at_the_threshold() {
        use crate::options::SolverOptions;

        assert!(!precise_exchange(&SolverOptions::default()));
        for (residual, continuity, expected) in [
            (65., 65., false),
            (64., 65., true),
            (65., 64., true),
            (64., 64., true),
        ] {
            let options = SolverOptions {
                relative_tolerance: residual * f64::EPSILON,
                continuity_tolerance: continuity * f64::EPSILON,
                ..Default::default()
            };
            assert_eq!(precise_exchange(&options), expected);
            // The exact dyadic balance is -3 eps. Ordinary addition loses
            // the small injection before the two large ones cancel.
            let nodes = [24.0, f64::EPSILON, -24.0];
            let fuel = [4.0 * f64::EPSILON];
            let flow = boundary_exchange(nodes.into_iter(), fuel.into_iter(), &options);
            assert_eq!(flow, (if expected { -3.0 } else { -4.0 }) * f64::EPSILON);
        }
    }

    #[test]
    fn compensation_preserves_small_withdrawals_between_opposite_flows() {
        let residual = -f64::EPSILON;
        let terms = [24.0, residual, -24.0];
        assert_eq!(terms.iter().sum::<f64>(), 0.0);
        assert_eq!(compensated(terms), residual);
    }
}
