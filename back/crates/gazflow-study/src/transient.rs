use crate::{
    Result, Study, StudyError as Problem, StudyInput,
    cost::{TransportCost, TransportCostInput},
    fingerprint, schedule,
};
use gazflow_core::{
    gas::{
        composition::Composition,
        eos::{Eos, EosSpecification},
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Element, Network, SimulationConditions},
    quality::{
        delivery::{DeliveryAudit, DeliveryAuditInput, DeliveryBasis},
        transport::{ParcelReduction, ParcelRefinement},
    },
    result::{EosEvaluation, Fingerprint, ModelStamp, SolveError, SolveStatus},
    steady,
    transient::{
        self, BoundarySchedule, ConditionalEvent, EventMonitoring, EventRecord,
        InjectionCompositionKnot, InjectionTemperatureKnot, InterruptedTransient, PipePointState,
        PostJump, StepReduction, StepWindow, TimedSample, TransientConfig, TransientDiagnostics,
        TransientState,
        balance::{BalanceSummary, TransientBalance},
        mesh::PipeMesh,
    },
    units::{MassFlow, Pressure, ReferenceConditions},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

/// Select upstream pipes once from the steady state, before integrating.
#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct UpstreamSelection {
    outlet_count: u32,
    horizon_s: f64,
    subdivisions: u32,
}

// An omitted policy preserves the historical behavior. A present field
// must contain the typed object specified in the contract, never null.
fn explicit_policy<'de, D, T>(deserializer: D) -> std::result::Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/// A portable study, with no server identifiers or transport preferences.
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransientInput {
    #[serde(flatten)]
    study: StudyInput,
    /// Opt in to the fixed-composition GERG pressure spline used by D14.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    gerg_isothermal_table: bool,
    duration_s: f64,
    initial: InitialInput,
    boundary_profiles: schedule::Profiles,
    /// Optional conservative capacity and front protection for the material history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parcel_reduction: Option<ParcelReduction>,
    #[serde(
        default,
        deserialize_with = "explicit_policy",
        skip_serializing_if = "Option::is_none"
    )]
    parcel_refinement: Option<UpstreamSelection>,
    #[serde(
        default,
        deserialize_with = "explicit_policy",
        skip_serializing_if = "Option::is_none"
    )]
    post_jump: Option<PostJump>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    step_windows: Vec<StepWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delivery_audit: Option<DeliveryAuditInput>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    transport_cost: Option<TransportCostInput>,
    #[serde(default)]
    events: Vec<schedule::Event>,
    /// Threshold events: a computed quantity crossing a threshold triggers a command.
    #[serde(default)]
    conditional_events: Vec<ConditionalEvent>,
    #[serde(default)]
    output_mode: OutputMode,
    #[serde(default)]
    output_times_s: Vec<f64>,
    #[serde(default)]
    injection_composition_knots: Vec<InjectionCompositionKnot>,
    #[serde(default)]
    injection_temperature_knots: Vec<InjectionTemperatureKnot>,
}

/// Select published samples without changing the imposed step grid.
#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    #[default]
    AllSteps,
    Requested,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "method", rename_all = "snake_case", deny_unknown_fields)]
enum InitialInput {
    Steady {
        conditions: SimulationConditions,
    },
    Supplied {
        pressure_pa_abs: BTreeMap<String, Pressure>,
        pipe_profiles: BTreeMap<String, Vec<ProfilePoint>>,
        #[serde(default)]
        conditions: SimulationConditions,
    },
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ProfilePoint {
    position_m: f64,
    pressure_pa_abs: Pressure,
    mass_flow_kg_s: MassFlow,
    #[serde(
        default,
        rename = "liquid_volume_fraction",
        skip_serializing,
        deserialize_with = "reject_liquid_fraction"
    )]
    _liquid_volume_fraction: (),
}

fn reject_liquid_fraction<'de, D: serde::Deserializer<'de>>(
    _: D,
) -> std::result::Result<(), D::Error> {
    Err(serde::de::Error::custom(
        "initial.pipe_profiles ne prend pas en charge liquid_volume_fraction. Le calcul exige un gaz monophasique.",
    ))
}

impl TransientInput {
    /// Simulation horizon in seconds.
    pub fn duration_s(&self) -> f64 {
        self.duration_s
    }

    /// Optional ceilings used for admission before launching the time loop.
    pub fn step_limits(&self) -> (Option<PostJump>, &[StepWindow]) {
        (self.post_jump, &self.step_windows)
    }

    fn has_refinement(&self) -> bool {
        self.post_jump.is_some()
            || !self.step_windows.is_empty()
            || self.parcel_refinement.is_some()
    }

    fn validate_step_limits(&self, control: gazflow_core::options::StepControl) -> Result<()> {
        if let Some(policy) = self.post_jump {
            policy
                .validate(control)
                .map_err(|why| Problem::input("post_jump", why))?;
        }
        // Adaptive approach may inspect all future windows at each step.
        if self.step_windows.len() > 1024 {
            return Err(Problem::input(
                "step_windows",
                "at most 1024 step windows are supported",
            ));
        }
        transient::validate_step_windows(&self.step_windows, self.duration_s, control)
            .map_err(|why| Problem::input("step_windows", why))
    }

    fn validate_refinement(&self, study: &Study) -> Result<()> {
        self.validate_step_limits(study.solver.step_control)?;
        if let Some(selection) = self.parcel_refinement {
            let reduction = self.parcel_reduction.as_ref().ok_or_else(|| {
                Problem::input("parcel_refinement", "parcel_reduction is required")
            })?;
            if study.quality.is_none() || !matches!(self.initial, InitialInput::Steady { .. }) {
                return Err(Problem::input(
                    "parcel_refinement",
                    "composition tracking and steady initialization are required",
                ));
            }
            let valid = selection.outlet_count > 0
                && selection.horizon_s > 0.0
                && selection.horizon_s <= self.duration_s
                && selection.subdivisions >= 2
                && reduction.mole_fraction_bin_width / f64::from(selection.subdivisions)
                    >= f64::EPSILON;
            if !valid {
                return Err(Problem::input(
                    "parcel_refinement",
                    "require a positive outlet count, horizon within the study, at least two subdivisions and a class width at least machine epsilon",
                ));
            }
        }
        Ok(())
    }

    pub(super) fn pilotage_profiles(&mut self) -> &mut schedule::Profiles {
        &mut self.boundary_profiles
    }

    pub(super) fn all_steps(&mut self) {
        self.output_mode = OutputMode::AllSteps;
    }

    /// Count distinct hydraulic knots before expanding left and right boundary states.
    /// Composition and temperature overrides have their own unexpanded schedules.
    pub fn hydraulic_instant_count(&self, network: &Network) -> Result<usize> {
        let (InitialInput::Steady { conditions } | InitialInput::Supplied { conditions, .. }) =
            &self.initial;
        let (times, _) = self.boundary_profiles.schedule_times(
            network,
            conditions,
            &self.events,
            &self.output_times_s,
            self.duration_s,
        )?;
        Ok(times.len())
    }

    pub(super) fn dispatch_template(
        &self,
        duration_s: f64,
        initial_rates: &BTreeMap<String, f64>,
        availability_targets: &std::collections::BTreeSet<&str>,
    ) -> Result<&BTreeMap<String, Pressure>> {
        let InitialInput::Supplied {
            conditions,
            pressure_pa_abs,
            ..
        } = &self.initial
        else {
            return Err(Problem::input(
                "dispatch.initial",
                "un état complet fourni est requis",
            ));
        };
        if self.duration_s != duration_s
            || !self.boundary_profiles.is_empty()
            || !conditions.pressure_pa_abs.is_empty()
            || !conditions.normal_volume_flow.is_empty()
            || conditions
                .mass_injection_kg_s
                .iter()
                .any(|(id, rate)| initial_rates.get(id) != Some(&rate.kg_per_second()))
        {
            return Err(Problem::input(
                "dispatch.boundaries",
                "l’horizon et les frontières massiques sont fournis par le plan",
            ));
        }
        if self
            .events
            .iter()
            .any(|event| availability_targets.contains(event.element_id()))
            || self
                .conditional_events
                .iter()
                .any(|event| availability_targets.contains(event.action.element_id()))
            || conditions
                .closed_elements
                .iter()
                .any(|id| availability_targets.contains(id.as_str()))
        {
            return Err(Problem::input(
                "dispatch.unavailable_elements",
                "un ouvrage indisponible est déjà commandé par le modèle de rejeu",
            ));
        }
        Ok(pressure_pa_abs)
    }

    pub(super) fn with_dispatch_schedule(
        &self,
        linear: BTreeMap<String, Vec<(f64, f64)>>,
        held: BTreeMap<String, Vec<(f64, f64)>>,
        availability: &[(f64, &str, bool)],
    ) -> Result<Self> {
        let mut input = self.clone();
        input.boundary_profiles = schedule::Profiles::dispatch(linear, held)?;
        input
            .events
            .extend(availability.iter().map(|&(time, id, available)| {
                schedule::Event::availability(time, id.to_owned(), available)
            }));
        input.output_mode = OutputMode::AllSteps;
        Ok(input)
    }
}

/// Validated inputs, schedule and model stamp for one immutable network revision.
pub struct PreparedTransient {
    network: Arc<Network>,
    network_sha256: Fingerprint,
    study: Study,
    table: Option<Box<GasTable>>,
    schedule: BoundarySchedule,
    request: TransientInput,
    stamp: ModelStamp,
    normal_density_kg_m3: f64,
    mesh_source: &'static str,
}

// D14 uses one source, at the study's fixed temperature and composition.
const SOURCE_FRACTIONS: &[f64] = &[1.0];

fn pressure_table(study: &Study, eos: &dyn Eos) -> Result<Box<GasTable>> {
    let spec = TableSpec {
        pressure: GridAxis::new(1e5, 25e6, 121).map_err(Problem::internal)?,
        temperature: TemperatureGrid::Isothermal(study.temperature),
        sources: vec![study.composition],
        simplex_degree: 0,
    };
    GasTable::build(eos, &spec)
        .map(Box::new)
        .map_err(|why| Problem::input("gerg_isothermal_table", why.to_string()))
}

fn hydraulic_config<'a>(
    study: &'a Study,
    eos: &'a (dyn Eos + Sync),
    table: Option<&'a GasTable>,
) -> steady::SteadyConfig<'a> {
    let mut config = study.config(eos);
    config.table = table.map(|table| (table, SOURCE_FRACTIONS));
    config
}

// Keep the direct EOS digest unchanged and bind both solves to the actual grid.
fn boundary_fingerprint(
    boundaries: &impl Serialize,
    table: Option<&GasTable>,
) -> Result<Fingerprint> {
    match table {
        None => fingerprint(boundaries),
        Some(table) => fingerprint(&(
            boundaries,
            "gerg_isothermal_table",
            table.specification(),
            SOURCE_FRACTIONS,
        )),
    }
}

/// Solver outcome, independent of presentation and of the number of published steps.
pub struct Execution {
    /// Actual pipe set when the stationary ranking was requested and succeeded.
    pub refined_parcels: Option<ParcelRefinement>,
    pub delivery_audit: Option<DeliveryAudit>,
    pub transport_cost: Option<TransportCost>,
    /// Absent if initialisation failed. Empty accepted coverage if the first step failed.
    pub summary: Option<BalanceSummary>,
    /// Diagnostic supplied by a completed integration, independent of final convergence criteria.
    pub initial_equilibrium: Option<transient::InitialEquilibrium>,
    pub status: SolveStatus,
    pub reason: Option<String>,
    pub accepted_times_s: Vec<f64>,
    pub step_reductions: Vec<StepReduction>,
    pub restart_euler_steps: u32,
    pub events: Vec<EventRecord>,
    pub conditional_monitoring: Option<EventMonitoring>,
}
impl PreparedTransient {
    /// Check the model, initial conditions, commands and schedule before execution.
    pub fn prepare(network: Arc<Network>, mut request: TransientInput) -> Result<Self> {
        if !request.duration_s.is_finite() || request.duration_s <= 0.0 {
            return Err(Problem::input(
                "duration_s",
                "durée strictement positive attendue",
            ));
        }
        let mut study = Study::configured(std::mem::take(&mut request.study), true, true)?;
        if request.gerg_isothermal_table
            && (!matches!(study.eos, EosSpecification::Gerg2008)
                || study.quality.is_some()
                || study.thermal.is_some())
        {
            return Err(Problem::input(
                "gerg_isothermal_table",
                "la table exige GERG-2008 à température et composition constantes, sans transport de qualité ni couplage thermique",
            ));
        }
        let mesh_source = if study.max_cell_length_m.is_some() {
            "declared"
        } else {
            "default"
        };
        if let Some(reduction) = &request.parcel_reduction {
            if study.quality.is_none() && study.thermal.is_none() {
                return Err(Problem::input(
                    "parcel_reduction",
                    "le suivi de composition ou d’enthalpie doit être activé",
                ));
            }
            reduction
                .validate()
                .map_err(|why| Problem::input("parcel_reduction", why))?;
        }
        request.validate_refinement(&study)?;
        if let Some(audit) = &request.delivery_audit {
            if study.quality.is_none() {
                return Err(Problem::input(
                    "delivery_audit",
                    "le suivi de composition doit être activé",
                ));
            }
            audit
                .validate(&network)
                .map_err(|why| Problem::input("delivery_audit", why))?;
        }
        if let Some(cost) = &request.transport_cost {
            let audit = request.delivery_audit.as_ref().ok_or_else(|| {
                Problem::input(
                    "transport_cost",
                    "un suivi des retraits et de leur origine est requis",
                )
            })?;
            cost.validate(audit)
                .map_err(|why| Problem::input("transport_cost", why))?;
        }
        if (study.quality.is_some() || study.thermal.is_some())
            && matches!(request.initial, InitialInput::Supplied { .. })
        {
            return Err(Problem::input(
                "initial.method",
                "le suivi des constituants ou de l’enthalpie exige une initialisation stationnaire traçable",
            ));
        }
        if study
            .quality
            .as_ref()
            .is_some_and(|input| !input.energy_withdrawal_w.is_empty())
        {
            return Err(Problem::input(
                "closure.quality.energy_withdrawal_w",
                "utiliser des frontières massiques en transitoire",
            ));
        }
        if study.quality.is_none() && !request.injection_composition_knots.is_empty() {
            return Err(Problem::input(
                "injection_composition_knots",
                "le suivi de composition doit être activé",
            ));
        }
        if study.thermal.is_none() && !request.injection_temperature_knots.is_empty() {
            return Err(Problem::input(
                "injection_temperature_knots",
                "le couplage thermique doit être activé",
            ));
        }
        for (field, times) in [
            (
                "injection_composition_knots",
                request
                    .injection_composition_knots
                    .iter()
                    .map(|knot| knot.time_s)
                    .collect::<Vec<_>>(),
            ),
            (
                "injection_temperature_knots",
                request
                    .injection_temperature_knots
                    .iter()
                    .map(|knot| knot.time_s)
                    .collect(),
            ),
        ] {
            if times.into_iter().any(|time_s| time_s > request.duration_s) {
                return Err(Problem::input(field, "instant hors de la durée déclarée"));
            }
        }
        network.validate()?;
        let network_sha256 = fingerprint(network.as_ref())?;
        let base = match &request.initial {
            InitialInput::Steady { conditions } => {
                if conditions.pressure_pa_abs.is_empty() {
                    return Err(Problem::input(
                        "initial.conditions.pressure_pa_abs",
                        "au moins une pression absolue doit être déclarée",
                    ));
                }
                network.validate_simulation(conditions)?;
                conditions
            }
            InitialInput::Supplied { conditions, .. } => conditions,
        };
        if let Some(element) = network.elements.iter().find(|element| {
            matches!(element, Element::Pipe { .. })
                && base.closed_elements.contains(&element.link().id)
        }) {
            return Err(Problem::input(
                "initial.conditions.closed_elements",
                "la conduite stockée doit rester dans le domaine transitoire",
            )
            .with_object(element.link().id.clone()));
        }
        let output_times_s = &mut request.output_times_s;
        // Avoid signing a different initial knot for an explicit negative zero.
        for time in output_times_s.iter_mut() {
            if *time == 0.0 {
                *time = 0.0;
            }
        }
        output_times_s.sort_by(f64::total_cmp);
        if output_times_s.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(Problem::input(
                "output_times_s",
                "instants distincts attendus",
            ));
        }
        let schedule = request
            .boundary_profiles
            .schedule(
                &network,
                base,
                &request.events,
                output_times_s,
                request.duration_s,
            )?
            .with_injection_composition(request.injection_composition_knots.clone())
            .map_err(|why| Problem::input("injection_composition_knots", why.to_string()))?
            .with_injection_temperature(request.injection_temperature_knots.clone())
            .map_err(|why| Problem::input("injection_temperature_knots", why.to_string()))?;
        for event in &request.conditional_events {
            request
                .boundary_profiles
                .check_event_target(event.action.element_id())?;
            event.check_network(&network).map_err(|(why, object)| {
                Problem::input("conditional_events", why).with_object(object)
            })?;
        }
        let schedule = schedule
            .with_conditional_events(request.conditional_events.clone())
            .map_err(|why| Problem::input("conditional_events", why.to_string()))?;
        let config = study.engine()?;
        let normal_density_kg_m3 = normal_density(
            config.as_ref(),
            study.model.reference_conditions,
            &study.composition,
        )
        .map_err(|why| Problem::input("model_options.reference_conditions", why))?;
        if study.max_cell_length_m.is_none() {
            let mut pressures: Vec<f64> = base
                .pressure_pa_abs
                .values()
                .map(|pressure| pressure.pascals())
                .collect();
            if let InitialInput::Supplied {
                pressure_pa_abs, ..
            } = &request.initial
            {
                pressures.extend(pressure_pa_abs.values().map(|pressure| pressure.pascals()));
            }
            let length = transient::mesh::default_max_cell_length_m_for_storage(
                &network,
                &study.config(config.as_ref()),
                &study.solver,
                &pressures,
                study.model.pipe_storage,
            )
            .map_err(|why| Problem::input("max_cell_length_m", why.to_string()))?;
            study.max_cell_length_m = Some(length);
        }
        let table = request
            .gerg_isothermal_table
            .then(|| pressure_table(&study, config.as_ref()))
            .transpose()?;
        if let InitialInput::Supplied { .. } = &request.initial {
            let hydraulic = hydraulic_config(&study, config.as_ref(), table.as_deref());
            request.initial.supplied_state(&network, &hydraulic)?;
        }
        let boundaries = (
            &request.initial,
            &schedule,
            request.duration_s,
            study.eos,
            study.temperature,
            study.composition,
            &study.quality,
            &study.thermal,
            study.config(config.as_ref()).max_cell_length_m,
        );
        // A table can only reach the first arm. Reduction requires material or
        // thermal transport, and an audit requires material transport (checked above).
        let boundaries_sha256 = match (&request.parcel_reduction, &request.delivery_audit) {
            (None, None) => boundary_fingerprint(&boundaries, table.as_deref())?,
            (Some(reduction), None) => fingerprint(&(boundaries, reduction))?,
            (None, Some(audit)) => fingerprint(&(boundaries, "delivery_audit", audit))?,
            (Some(reduction), Some(audit)) => {
                fingerprint(&(boundaries, reduction, "delivery_audit", audit))?
            }
        };
        // Preserve historical fingerprints for studies without local refinement.
        let boundaries_sha256 = if request.has_refinement() {
            fingerprint(&(
                boundaries_sha256,
                "transient_refinement_v1",
                request.post_jump,
                &request.step_windows,
                request.parcel_refinement,
            ))?
        } else {
            boundaries_sha256
        };
        let stamp = ModelStamp::new(
            study.model,
            study.solver,
            network_sha256.clone(),
            boundaries_sha256,
            table
                .as_deref()
                .map_or(EosEvaluation::Direct, GasTable::evaluation),
        )
        .map_err(|error| {
            Problem::input(format!("solver_options.{}", error.0), error.to_string())
        })?;
        request.study = study.explicit_input();
        Ok(Self {
            network,
            network_sha256,
            study,
            table,
            schedule,
            request,
            stamp,
            normal_density_kg_m3,
            mesh_source,
        })
    }

    /// Effective inputs, including the resolved mesh and expanded preset.
    pub fn input(&self) -> &TransientInput {
        &self.request
    }

    /// Copy the effective study with a different time-step ceiling, preserving its mesh.
    pub fn with_max_seconds(&self, seconds: f64) -> Result<TransientInput> {
        let mut solver = self.study.solver;
        solver.step_control.max_seconds = seconds;
        solver
            .validate()
            .map_err(|why| Problem::input(format!("solver_options.{}", why.0), why.to_string()))?;
        self.request.validate_step_limits(solver.step_control)?;
        let mut input = self.request.clone();
        input.study = input.study.with_solver(solver);
        Ok(input)
    }
    /// Effective physical configuration.
    pub fn study(&self) -> &Study {
        &self.study
    }
    /// Identity of the model, network and schedule actually used.
    pub fn stamp(&self) -> &ModelStamp {
        &self.stamp
    }
    /// Whether the mesh was specified or calculated.
    pub fn mesh_source(&self) -> &'static str {
        self.mesh_source
    }
    /// Publication policy for this run.
    pub fn output_mode(&self) -> OutputMode {
        self.request.output_mode
    }
    /// Normal density of the homogeneous fluid.
    pub fn normal_density_kg_m3(&self) -> f64 {
        self.normal_density_kg_m3
    }

    /// Integrate the schedule and stream only the selected typed samples to the caller.
    pub fn run(&self, mut publish: impl FnMut(&TimedSample, &dyn Eos)) -> Result<Execution> {
        self.run_while(|sample, eos, publishable, _, _| {
            if publishable {
                publish(sample, eos);
            }
            true
        })
        .map(|execution| execution.expect("unconditional observer"))
    }

    /// Checkpoint all accepted steps, even when only some samples are published.
    /// Returning false cancels the caller's work, distinct from a numerical failure.
    pub fn run_while(
        &self,
        accept: impl FnMut(&TimedSample, &dyn Eos, bool, &TransientDiagnostics, &BalanceSummary) -> bool,
    ) -> Result<Option<Execution>> {
        self.run_tracked(
            false,
            #[cfg(feature = "c12-prefix")]
            None,
            accept,
        )
    }

    pub(crate) fn run_tracked(
        &self,
        measure_exit_masses: bool,
        #[cfg(feature = "c12-prefix")] prefix: Option<
            &std::sync::Mutex<transient::prefix::C12Prefix>,
        >,
        accept: impl FnMut(&TimedSample, &dyn Eos, bool, &TransientDiagnostics, &BalanceSummary) -> bool,
    ) -> Result<Option<Execution>> {
        self.run_inspected(
            measure_exit_masses,
            #[cfg(feature = "c12-prefix")]
            prefix,
            |_, _| Ok(()),
            accept,
        )
    }

    pub(crate) fn run_inspected(
        &self,
        measure_exit_masses: bool,
        #[cfg(feature = "c12-prefix")] prefix: Option<
            &std::sync::Mutex<transient::prefix::C12Prefix>,
        >,
        inspect: impl FnOnce(&TransientState, Option<&steady::SteadyResult>) -> Result<()>,
        mut accept: impl FnMut(
            &TimedSample,
            &dyn Eos,
            bool,
            &TransientDiagnostics,
            &BalanceSummary,
        ) -> bool,
    ) -> Result<Option<Execution>> {
        // Preserve the direct GERG model and its derivatives. The table
        // and transport paths keep their own evaluation strategies.
        let eos: Box<dyn Eos + Sync> = if self.table.is_none()
            && matches!(self.study.eos, EosSpecification::Gerg2008)
            && self.study.quality.is_none()
            && self.study.thermal.is_none()
        {
            Box::new(crate::gerg_cache::DirectGerg::<4096>::new(
                &self.study.composition,
            ))
        } else {
            self.study.engine()?
        };
        let hydraulic = hydraulic_config(&self.study, eos.as_ref(), self.table.as_deref());
        let mut config = TransientConfig::new(hydraulic);
        config.post_jump = self.request.post_jump;
        config.step_windows.clone_from(&self.request.step_windows);
        config.measure_exit_masses = measure_exit_masses;
        // The caller consumes the selected samples. Drop off-grid solver states as we go.
        config.retain_outputs_only = true;
        #[cfg(feature = "c12-prefix")]
        {
            config.prefix = prefix;
        }
        let transport = self.study.quality.is_some() || self.study.thermal.is_some();
        let requested = matches!(self.request.output_mode, OutputMode::Requested);
        if requested && !transport {
            config.output_times_s = Some(self.request.output_times_s.clone());
        }
        // Hydraulics marks off-grid samples as non-detailed. Transport needs full
        // details throughout, so only filter its samples at publication time.
        let publishable = |sample: &TimedSample| {
            if requested && transport {
                sample.time_s == self.request.duration_s
                    || self
                        .request
                        .output_times_s
                        .binary_search_by(|t| t.total_cmp(&sample.time_s))
                        .is_ok()
            } else {
                sample.detailed
            }
        };
        let mut accepted_times_s = Vec::new();
        let initial = self.initial_state(&config, inspect)?;
        let refined_parcels = initial
            .as_ref()
            .ok()
            .and_then(|state| state.quality.as_ref())
            .and_then(|quality| quality.transport.parcel_refinement())
            .cloned();
        let mut balance = initial
            .as_ref()
            .ok()
            .map(|state| {
                TransientBalance::new(
                    &self.network,
                    0.0,
                    self.request.duration_s,
                    state,
                    state.linepack_kg(&self.network),
                )
            })
            .transpose()
            .map_err(Problem::internal)?;
        let mut observation = Ok(());
        let mut delivery_audit = None;
        let outcome = initial
            .map_err(|error| {
                Box::new(InterruptedTransient {
                    error,
                    diagnostics: TransientDiagnostics::default(),
                })
            })
            .and_then(|initial| {
                transient::simulate_while(
                    &self.network,
                    &self.schedule,
                    &config,
                    &initial,
                    self.request.duration_s,
                    self.stamp.clone(),
                    |sample, diagnostics| {
                        let balance = balance.as_mut().expect("initial state before first sample");
                        observation = balance.observe_accepted(sample);
                        if self.request.delivery_audit.is_some() {
                            delivery_audit = sample
                                .values
                                .state
                                .quality
                                .as_ref()
                                .and_then(|state| state.transport.delivery_audit())
                                .cloned();
                        }
                        accepted_times_s.push(sample.time_s);
                        observation.is_ok()
                            && accept(
                                sample,
                                eos.as_ref(),
                                publishable(sample),
                                diagnostics,
                                balance.summary(),
                            )
                    },
                )
            });
        observation.map_err(Problem::internal)?;
        let transport_cost = self.request.transport_cost.as_ref().map(|input| {
            input.evaluate(
                delivery_audit.as_ref(),
                self.request.duration_s,
                matches!(&outcome, Ok(Some(_))),
            )
        });
        let mut execution = Execution {
            refined_parcels,
            delivery_audit,
            transport_cost,
            summary: balance.map(|b| b.summary().clone()),
            initial_equilibrium: None,
            status: SolveStatus::Converged,
            reason: None,
            accepted_times_s,
            step_reductions: Vec::new(),
            restart_euler_steps: 0,
            events: Vec::new(),
            conditional_monitoring: None,
        };
        match outcome {
            Ok(None) => return Ok(None),
            Ok(Some(series)) => {
                execution.initial_equilibrium = Some(series.initial_equilibrium);
                execution.step_reductions = series.step_reductions;
                execution.restart_euler_steps = series.restart_euler_steps;
                execution.events = series.events;
                execution.conditional_monitoring = series.conditional_monitoring;
            }
            Err(failure) => {
                let InterruptedTransient { error, diagnostics } = *failure;
                execution.step_reductions = diagnostics.step_reductions;
                execution.restart_euler_steps = diagnostics.restart_euler_steps;
                execution.events = diagnostics.events;
                execution.conditional_monitoring = diagnostics.conditional_monitoring;
                execution.status = error.status();
                let (SolveError::IllPosed { reason, .. } | SolveError::NotConverged { reason, .. }) =
                    error;
                execution.reason = Some(reason);
            }
        }
        Ok(Some(execution))
    }

    fn initial_state(
        &self,
        config: &TransientConfig<'_>,
        inspect: impl FnOnce(&TransientState, Option<&steady::SteadyResult>) -> Result<()>,
    ) -> Result<std::result::Result<TransientState, SolveError>> {
        let InitialInput::Steady { conditions } = &self.request.initial else {
            let state = self
                .request
                .initial
                .supplied_state(&self.network, &config.hydraulic)?;
            inspect(&state, None)?;
            return Ok(Ok(state));
        };
        let stamp = ModelStamp::new(
            self.study.model,
            self.study.solver,
            self.network_sha256.clone(),
            boundary_fingerprint(conditions, self.table.as_deref())?,
            self.stamp.eos_evaluation(),
        )
        .map_err(Problem::internal)?;
        let steady = steady::solve(&self.network, conditions, &config.hydraulic, None, stamp);
        if (self.request.delivery_audit.is_some() || self.request.parcel_refinement.is_some())
            && steady.as_ref().is_ok_and(|solved| {
                solved
                    .values()
                    .quality
                    .as_ref()
                    .is_some_and(|quality| quality.global_gas.is_some())
            })
        {
            return Err(Problem::input(
                if self.request.delivery_audit.is_some() {
                    "delivery_audit"
                } else {
                    "parcel_refinement"
                },
                "les propriétés globales d’une source ne déterminent pas sa composition molaire",
            ));
        }
        let steady = match steady {
            Ok(steady) => steady,
            Err(error) => return Ok(Err(error)),
        };
        let mut initial = transient::initial_state(&self.network, config, &steady);
        if let (Ok(state), Some(audit), Some(quality)) = (
            &mut initial,
            &self.request.delivery_audit,
            &self.study.quality,
        ) {
            let basis =
                DeliveryBasis::new(quality.combustion_temperature, quality.metering_temperature);
            state
                .quality
                .as_mut()
                .ok_or_else(|| Problem::internal("missing material history for delivery audit"))?
                .transport
                .enable_delivery_audit(&self.network, audit.clone(), basis)
                .map_err(|why| Problem::input("delivery_audit", why))?;
        }
        if let (Ok(state), Some(reduction)) = (&mut initial, &self.request.parcel_reduction) {
            let local = self
                .request
                .parcel_refinement
                .map(|selection| {
                    ParcelRefinement::from_stationary(
                        &self.network,
                        state,
                        selection.outlet_count as usize,
                        selection.horizon_s,
                        selection.subdivisions,
                    )
                    .map_err(|why| Problem::input("parcel_refinement", why))?
                    .ok_or_else(|| {
                        Problem::input(
                            "parcel_refinement",
                            "no flowing storage pipe in the initial state",
                        )
                    })
                })
                .transpose()?;
            let transport = &mut state
                .quality
                .as_mut()
                .ok_or_else(|| Problem::internal("missing material history for parcel reduction"))?
                .transport;
            match local {
                Some(selection) => {
                    transport.enable_refined_parcel_reduction(reduction.clone(), selection)
                }
                None => transport.enable_parcel_reduction(reduction.clone()),
            }
            .map_err(|why| Problem::input("parcel_reduction", why))?;
        }
        if let Ok(state) = &initial {
            inspect(state, Some(steady.values()))?;
        }
        Ok(initial)
    }
}

impl InitialInput {
    fn supplied_state(
        &self,
        network: &Network,
        config: &steady::SteadyConfig<'_>,
    ) -> Result<TransientState> {
        let Self::Supplied {
            pressure_pa_abs,
            pipe_profiles,
            ..
        } = self
        else {
            unreachable!("supplied state variant")
        };
        let elevations: BTreeMap<_, _> = network
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node.elevation_m))
            .collect();
        if pressure_pa_abs.len() != elevations.len()
            || pressure_pa_abs
                .keys()
                .any(|id| !elevations.contains_key(id.as_str()))
        {
            return Err(Problem::input(
                "initial.pressure_pa_abs",
                "renseigner exactement les nœuds du réseau",
            ));
        }
        let mut pipes = BTreeMap::new();
        let max_cell_length = config.max_cell_length_m;
        for element in &network.elements {
            let Element::Pipe { link, length_m, .. } = element else {
                continue;
            };
            let invalid = |reason: &str| {
                Problem::input("initial.pipe_profiles", reason).with_object(link.id.clone())
            };
            let mesh = PipeMesh::new(
                length_m.metres(),
                elevations[link.to.as_str()] - elevations[link.from.as_str()],
                max_cell_length,
            )
            .map_err(|error| invalid(&error.to_string()))?;
            let points = pipe_profiles
                .get(&link.id)
                .filter(|points| points.len() == mesh.point_count())
                .ok_or_else(|| invalid("le profil doit couvrir les points du maillage déclaré"))?;
            if points[0].pressure_pa_abs != pressure_pa_abs[&link.from]
                || points[points.len() - 1].pressure_pa_abs != pressure_pa_abs[&link.to]
            {
                return Err(invalid(
                    "les pressions aux extrémités doivent être celles des nœuds",
                ));
            }
            let values = points
                .iter()
                .enumerate()
                .map(|(index, point)| {
                    let position = mesh.cell_length_m() * index as f64;
                    let rounding = 8.0 * f64::EPSILON * length_m.metres();
                    if (position - point.position_m).abs() > rounding || point.position_m < 0.0 {
                        return Err(invalid(
                            "position incompatible avec le maillage uniforme en mètres",
                        ));
                    }
                    let pressure = point.pressure_pa_abs;
                    let values = match config.table {
                        Some((table, fractions)) => {
                            table
                                .evaluate(pressure, config.temperature, fractions)
                                .map_err(|error| invalid(&error.to_string()))?
                                .values
                        }
                        None => {
                            config
                                .eos
                                .evaluate(pressure, config.temperature, config.composition)
                                .map_err(|error| invalid(&error.to_string()))?
                                .values
                        }
                    };
                    Ok(PipePointState {
                        pressure_pa_abs: point.pressure_pa_abs.pascals(),
                        density_kg_m3: values.density_kg_m3,
                        mass_flow_kg_s: point.mass_flow_kg_s.kg_per_second(),
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            pipes.insert(link.id.clone(), values);
        }
        if pipes.len() != pipe_profiles.len() {
            return Err(Problem::input(
                "initial.pipe_profiles",
                "profil d’un ouvrage absent ou autre qu’une conduite",
            ));
        }
        Ok(TransientState {
            pressure_pa_abs: pressure_pa_abs
                .iter()
                .map(|(id, pressure)| (id.clone(), pressure.pascals()))
                .collect(),
            pipes,
            element_inlet_flow_kg_s: BTreeMap::new(),
            stationary_station_values: Default::default(),
            pipe_cell_density_kg_m3: BTreeMap::new(),
            pipe_mass_defect_kg: BTreeMap::new(),
            pipe_isentropic_reference_pa_abs: BTreeMap::new(),
            pipe_cell_temperature_offset_k: BTreeMap::new(),
            quality: None,
            modes: None,
            logic_stopped_stations: Default::default(),
            cumulative_boundary_mass_kg: 0.0,
            cumulative_balance_error_kg: 0.0,
        })
    }
}

/// Density for the declared normal-volume reference conditions.
pub fn normal_density(
    eos: &dyn Eos,
    reference: ReferenceConditions,
    composition: &Composition,
) -> std::result::Result<f64, String> {
    eos.evaluate(reference.pressure_pa, reference.temperature_k, composition)
        .map(|gas| gas.values.density_kg_m3)
        .map_err(|error| error.to_string())
}
