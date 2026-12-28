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
    quality::{
        self, GasField, PhaseSnapshot, SpanFlows, TransientQualityResult, TransientQualityState,
        TransportBoundary, TransportQuadrature, TransportResult, TransportStage,
    },
    thermal::{self, TransientThermalResult},
};

mod coupling;
mod initial;

pub use self::initial::{InitialEquilibrium, initial_state};
pub(super) use self::initial::{ExitOrigin, initial_equilibrium};
use self::coupling::Span;

/// Hydraulic closures shared with the stationary study and the optional short-pipe reduction.
#[derive(Clone)]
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
    /// Ordered, disjoint time windows with stricter step ceilings. Endpoints
    /// are mandatory instants, without changing any boundary interpolation.
    pub step_windows: Vec<super::StepWindow>,
    /// Optional startup and command-jump ceiling, including triggered commands.
    pub post_jump: Option<super::PostJump>,
    /// First proposed duration in seconds. Defaults to the study ceiling.
    /// CFL, error control, calendar and step windows apply to this trial too.
    pub initial_step_s: Option<f64>,
    /// Multiplie le temps d'échange gaz-paroi calculé du stockage à relaxation thermique, pour
    /// les essais de sensibilité aux corrélations d'échange. 1 par défaut ; `∞` donne
    /// l'isentrope, 0 l'isotherme.
    pub exchange_time_factor: f64,
    /// Évalue la correction de stockage à relaxation thermique sous sa forme exacte (deux
    /// états de l'EOS par port et par évaluation de Newton avec une table liée) au lieu de son
    /// développement par étage. Réglage interne de comparaison, absent de l'API d'étude.
    #[doc(hidden)]
    pub exact_relaxed_storage: bool,
    /// Study-local Jacobian scheduling, retained across factor resets.
    /// This execution choice is not part of the serialized model stamp.
    pub newton_policy: super::NewtonPolicy,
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
            step_windows: Vec::new(),
            post_jump: None,
            initial_step_s: None,
            exchange_time_factor: 1.0,
            exact_relaxed_storage: false,
            newton_policy: super::NewtonPolicy::default(),
            #[cfg(feature = "c12-prefix")]
            prefix: None,
        }
    }

    fn linear_cache(&self) -> TransientLinearCache {
        // Check overrides absent from the model stamp. In particular a
        // cloned C12 cache must never carry an adaptive trial history.
        #[cfg(feature = "c12-prefix")]
        if self.prefix.is_some() {
            return TransientLinearCache::default();
        }
        let h = &self.hydraulic;
        let factor = self.exchange_time_factor;
        if h.table.is_none()
            || h.quality.is_some()
            || h.thermal.is_some()
            || h.source_gas.is_some()
            || h.friction.is_some()
            || h.constant_viscosity_pa_s.is_some()
            || h.pipe_adjustments.is_some()
            || self.exact_relaxed_storage
            || factor <= 0.0
            || !factor.is_finite()
        {
            return TransientLinearCache::default();
        }
        TransientLinearCache::with_policy(self.newton_policy)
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
    /// Pression absolue de départ de chaque point de conduite, origine de son isentrope de
    /// stockage. Présente seulement avec `pipe_storage: isentropic` ; fixée au premier pas.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pipe_isentropic_reference_pa_abs: BTreeMap<String, Vec<f64>>,
    /// Écart `θ = T_gaz − T_réf` des deux côtés de chaque maille, en K, avec
    /// `pipe_storage: thermal_relaxation`. Absent d'un départ permanent, où il est nul.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pipe_cell_temperature_offset_k: BTreeMap<String, Vec<[f64; 2]>>,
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

    /// Origines isentropiques des deux ports d'une maille, absentes en stockage isotherme.
    pub(crate) fn storage_reference(&self, id: &str, cell: usize) -> Option<[f64; 2]> {
        let points = self.pipe_isentropic_reference_pa_abs.get(id)?;
        Some([*points.get(cell)?, *points.get(cell + 1)?])
    }

    /// Loi de stockage enregistrée pour les deux côtés d'une maille.
    pub(crate) fn cell_storage(&self, id: &str, cell: usize) -> super::pipe::CellStorage {
        use super::pipe::CellStorage;
        if let Some(origin) = self.storage_reference(id, cell) {
            return CellStorage::Isentropic(origin);
        }
        self.pipe_cell_temperature_offset_k
            .get(id)
            .and_then(|values| values.get(cell))
            .map_or(CellStorage::Isothermal, |offsets| {
                CellStorage::Relaxation(*offsets)
            })
    }

    /// Donne un écart de température nul aux deux côtés de chaque maille, s'il manque :
    /// départ permanent du stockage à relaxation thermique.
    pub(crate) fn with_temperature_offsets(&self) -> Self {
        let mut state = self.clone();
        if state.pipe_cell_temperature_offset_k.is_empty() {
            state.pipe_cell_temperature_offset_k = self
                .pipes
                .iter()
                .map(|(id, points)| (id.clone(), vec![[0.0; 2]; points.len().saturating_sub(1)]))
                .collect();
        }
        state
    }

    /// État prêt pour un étage avec la loi demandée : refuse un état porteur d'une autre loi
    /// et ancre la loi choisie au premier pas.
    pub(crate) fn anchored_storage(
        &self,
        storage: crate::options::PipeStorage,
    ) -> Result<Option<Self>, String> {
        use crate::options::PipeStorage;
        let isentropic = !self.pipe_isentropic_reference_pa_abs.is_empty();
        let relaxing = !self.pipe_cell_temperature_offset_k.is_empty();
        match storage {
            PipeStorage::Isothermal if isentropic => Err(
                "state carries isentropic storage references but pipe_storage is isothermal"
                    .into(),
            ),
            PipeStorage::Isothermal | PipeStorage::Isentropic if relaxing => Err(format!(
                "state carries gas temperature offsets but pipe_storage is {}",
                if storage == PipeStorage::Isothermal {
                    "isothermal"
                } else {
                    "isentropic"
                }
            )),
            PipeStorage::ThermalRelaxation if isentropic => Err(
                "state carries isentropic storage references but pipe_storage is thermal_relaxation"
                    .into(),
            ),
            PipeStorage::Isentropic if !isentropic => Ok(Some(self.with_isentropic_reference())),
            PipeStorage::ThermalRelaxation if !relaxing => {
                Ok(Some(self.with_temperature_offsets()))
            }
            _ => Ok(None),
        }
    }

    /// Fixe l'origine isentropique de chaque point à sa pression actuelle, si elle manque.
    /// Les masses volumiques mémorisées restent celles de l'état : à cette pression,
    /// la loi isentropique rend exactement la masse volumique isotherme.
    pub(crate) fn with_isentropic_reference(&self) -> Self {
        let mut state = self.clone();
        if state.pipe_isentropic_reference_pa_abs.is_empty() {
            state.pipe_isentropic_reference_pa_abs = self
                .pipes
                .iter()
                .map(|(id, points)| {
                    (
                        id.clone(),
                        points.iter().map(|point| point.pressure_pa_abs).collect(),
                    )
                })
                .collect();
        }
        state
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
            cache: config.linear_cache(),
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
        self.cache = self.config.linear_cache();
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

/// Stored law of the pipe cells, as stamped. With the coupled thermal model, the thermal
/// relaxation follows the exchange of that model ([`thermal::stage_exchange`]).
pub(super) fn pipe_storage(
    _config: &TransientConfig<'_>,
    stamp: &ModelStamp,
) -> crate::options::PipeStorage {
    stamp.model_options().pipe_storage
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
    if options.pipe_storage == crate::options::PipeStorage::Isentropic
        && (options.thermal || config.hydraulic.thermal.is_some())
    {
        // The parcel transport already adds the pressure work, one step late:
        // an isentropic storage would count the same compression twice.
        return Err(ill_posed(
            stamp,
            "isentropic pipe storage excludes the coupled thermal model",
            vec![],
        ));
    }
    if config.exchange_time_factor.is_nan() || config.exchange_time_factor < 0.0 {
        return Err(ill_posed(stamp, "invalid gas-wall exchange time factor", vec![]));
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
        let result = quality::advance(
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
        })?;
        if self.config.hydraulic.thermal.is_some() {
            // The accepted parcels carry the work and the exchange of the step: the relaxed
            // storage of the next step starts from their temperature.
            for offsets in stage.state.pipe_cell_temperature_offset_k.values_mut() {
                offsets.fill([0.0; 2]);
            }
        }
        Ok(result)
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
        origin: &TransientState,
    ) -> Result<AcceptedStage, SolveError> {
        let report_error = |reason| ill_posed(stamp, reason, vec![]);
        // The isentropic storage keeps the origin of each pipe point from the first step on;
        // the thermal relaxation starts from zero offsets at a steady departure.
        let anchored = previous
            .anchored_storage(pipe_storage(self.config, stamp))
            .map_err(report_error)?;
        let previous = anchored.as_ref().unwrap_or(previous);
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
        let (initial, historical) = system.transient_seed(previous).map_err(report_error)?;
        let correction = match start {
            Some(guess) => Some(system.transient_seed(guess).map_err(report_error)?.0),
            None => None,
        };
        let guess = correction.as_deref().unwrap_or(&initial);
        if let Err(refusal) = system.check_inverse_cfl(guess, &historical, seconds) {
            self.cfl_refusal = refusal.required_ratio;
            return Err(report_error(refusal.reason));
        }
        let mut forcing = system
            .transient_forcing(&historical, seconds, scheme, self.cache.previous(&system))
            .map_err(report_error)?;
        let coupled = if pipe_storage(self.config, stamp)
            == crate::options::PipeStorage::ThermalRelaxation
        {
            thermal::stage_exchange(self.network, &self.config.hydraulic, origin)
                .map_err(report_error)?
        } else {
            None
        };
        system
            .relax_storage(
                &historical,
                &mut forcing,
                scheme.elapsed_seconds(seconds),
                self.config.exchange_time_factor,
                self.config.exact_relaxed_storage,
                coupled.as_ref(),
            )
            .map_err(report_error)?;
        #[cfg(feature = "d14-timings")]
        drop(_cost_history);
        let time = TimeTerm::Implicit { forcing: &forcing };
        // With a finite, nonzero exchange time, the relaxation storage slope depends on the
        // time elapsed since the history state, which differs between the TR and BDF stages.
        let factor = self.config.exchange_time_factor;
        let elapsed_slope = pipe_storage(self.config, stamp)
            == crate::options::PipeStorage::ThermalRelaxation
            && factor > 0.0
            && factor.is_finite();
        let context = LinearizationContext {
            seconds,
            model: *stamp.model_options(),
            pressure_ref: system.pressure_ref,
            flow_ref: system.flow_ref,
            // Isothermal stages share the same LU but have distinct prediction histories.
            slot: usize::from(
                (elapsed_slope || stamp.model_options().pipe_storage.is_isothermal())
                    && matches!(scheme, StageScheme::Bdf { .. }),
            ),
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
            steady::newton::StepSeed { initial, correction },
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
        let inverse_cfl = match system.check_inverse_cfl(&unknowns, &historical, seconds) {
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
        let (mut state, linepack, change) = system
            .transient_result(
                &unknowns,
                &historical,
                &forcing,
                carries_defect(stamp.solver_options(), quality.is_some()),
                &hydraulics,
            )
            .map_err(failure)?;
        state
            .pipe_isentropic_reference_pa_abs
            .clone_from(&previous.pipe_isentropic_reference_pa_abs);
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
                    &forcing,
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
mod tests;
