use super::{
    Problem, Result, State,
    archive::Run,
    blocking,
    network::NetworkDocument,
    steady::{ENERGY_UNITS, UNITS},
};
use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    response::{IntoResponse, Response},
};
use gazflow_core::{
    gas::{calorific, composition::Composition, eos::Eos},
    network::Element,
    quality::QualityInput,
    result::SolveStatus,
    transient::TimedSample,
    units::ReferenceConditions,
};
use gazflow_study::{PreparedTransient, TransientInput, normal_density};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

pub(super) mod queue;
pub(super) mod stream;

#[derive(Deserialize)]
pub(super) struct TransientRequest {
    network_id: String,
    delivery: Delivery,
    calendar_origin: Option<CalendarOrigin>,
    #[serde(flatten)]
    input: TransientInput,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Delivery {
    Batch,
    Stream,
}

/// Declared clock origin, carried to the archive independently of the calculation.
#[derive(Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CalendarOrigin {
    pub(super) start_utc: String,
    pub(super) source: String,
}

impl CalendarOrigin {
    fn validate(&self) -> Result<()> {
        if !super::study_archive::valid_origin(&self.start_utc) {
            return Err(Problem::input(
                "calendar_origin.start_utc",
                "instant UTC valide attendu au format AAAA-MM-JJThh:mm:ssZ",
            ));
        }
        if self.source.trim().is_empty()
            || self.source.chars().count() > 256
            || self.source.chars().any(char::is_control)
        {
            return Err(Problem::input(
                "calendar_origin.source",
                "source non vide de 256 caractères au plus, sans caractère de contrôle",
            ));
        }
        Ok(())
    }
}

/// Inputs and solver facts recorded separately from transport and publication failures.
pub(super) struct StudySnapshot {
    pub(super) network: Value,
    pub(super) request: Value,
    pub(super) calendar_origin: Option<CalendarOrigin>,
    pub(super) accepted_times_s: Vec<f64>,
    pub(super) solver_status: SolveStatus,
    pub(super) solver_reason: Option<String>,
}

/// The caller already owns a simulation permit. Do not publish until the replay completes.
pub(super) fn replay(
    state: &State,
    document: Arc<NetworkDocument>,
    request: TransientRequest,
) -> Result<(Run, StudySnapshot)> {
    Job::for_network(state, document, request.input)?.integrate(|_| {})
}

struct Job {
    run_id: String,
    document: Arc<NetworkDocument>,
    prepared: PreparedTransient,
    calendar_origin: Option<CalendarOrigin>,
}

pub(super) async fn simulate(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<TransientRequest>, JsonRejection>,
) -> Result<Response> {
    let Json(request) = request?;
    let delivery = request.delivery;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    let prepare_state = Arc::clone(&state);
    let job = blocking(move || Job::prepare(&prepare_state, request)).await?;
    match delivery {
        Delivery::Batch => {
            // Send the stored text, converted on the blocking thread.
            blocking(move || {
                let _permit = permit;
                let (run, snapshot) = job.integrate(|_| {})?;
                state
                    .publish_transient(run, snapshot)
                    .map(IntoResponse::into_response)
            })
            .await
        }
        Delivery::Stream => stream::launch(state, job, permit),
    }
}

/// Simulated duration of a prepared study. `TransientInput` keeps the field
/// private: read it back from its own serialization, which is small next to
/// the calculation.
fn duration_s(prepared: &PreparedTransient) -> Result<f64> {
    #[derive(Deserialize)]
    struct Duration {
        duration_s: f64,
    }
    let bytes = serde_json::to_vec(prepared.input()).map_err(Problem::internal)?;
    serde_json::from_slice::<Duration>(&bytes)
        .map(|duration| duration.duration_s)
        .map_err(Problem::internal)
}

/// Run the batch solver synchronously without building or publishing a server archive.
pub(super) fn simulate_offline(state: &State, request: TransientRequest) -> Result<Json<Value>> {
    if matches!(request.delivery, Delivery::Stream) {
        return Err(Problem::input(
            "delivery",
            "le calcul local exige le mode batch",
        ));
    }
    let job = Job::prepare(state, request)?;
    let (mut result, _) = job.compute(|_| {})?;
    if let Some(origin) = job.calendar_origin {
        result["calendar_origin"] = json!(origin);
    }
    Ok(Json(result))
}

impl Job {
    fn prepare(state: &State, request: TransientRequest) -> Result<Self> {
        if let Some(origin) = &request.calendar_origin {
            origin.validate()?;
        }
        let document = state.network(&request.network_id)?;
        let mut job = Self::for_network(state, document, request.input)?;
        job.calendar_origin = request.calendar_origin;
        Ok(job)
    }

    fn for_network(
        state: &State,
        document: Arc<NetworkDocument>,
        input: TransientInput,
    ) -> Result<Self> {
        let prepared = PreparedTransient::prepare(Arc::clone(&document.network), input)?;
        // Preparation resolves the default mesh without building it. Check the
        // size before the solver allocates cells or starts the time loop.
        let study = prepared.study();
        state
            .limits
            .check_duration(duration_s(&prepared)?, study.solver.step_control.max_seconds)?;
        state
            .limits
            .check_mesh(&document.network, study.max_cell_length_m)?;
        Ok(Self {
            run_id: state.run_id("transient"),
            document,
            prepared,
            calendar_origin: None,
        })
    }

    fn header(&self, status: &str) -> Value {
        let units = if self.prepared.study().quality.is_some() {
            ENERGY_UNITS
        } else {
            UNITS
        };
        json!({
            "run_id": self.run_id, "status": status, "model_stamp": self.prepared.stamp(), "units": units,
            "mesh": {"max_cell_length_m": self.prepared.study().max_cell_length_m, "source": self.prepared.mesh_source()}
        })
    }

    fn terminal(
        &self,
        execution: &gazflow_study::Execution,
        publication_error: Option<String>,
    ) -> Value {
        let status = match (publication_error.is_some(), execution.status) {
            (false, SolveStatus::Converged) => "converged",
            (false, SolveStatus::IllPosed) => "ill_posed",
            _ => "not_converged",
        };
        let reason = publication_error.or(execution.reason.clone());
        let step_reductions = &execution.step_reductions;
        let restart_euler_steps = execution.restart_euler_steps;
        let events = &execution.events;
        let accepted_step_count = execution.accepted_times_s.len();
        let last_accepted_time_s = execution.accepted_times_s.last();
        let mut result = self.header(status);
        if let Some(start) = &execution.initial_equilibrium {
            // Publish the solver verdict itself, including compatibility checks on station data.
            result["initial_equilibrium"] = json!({
                "is_equilibrium": start.is_equilibrium,
                "scaled_residual": start.report.scaled_residual,
                "relative_mass_imbalance": start.report.relative_mass_imbalance,
                "max_relative_pressure_mismatch": start.max_relative_pressure_mismatch,
                "max_relative_density_mismatch": start.max_relative_density_mismatch,
            });
        }
        if let Some(summary) = &execution.summary {
            result["summary"] = json!(summary);
        }
        if let Some(audit) = &execution.delivery_audit {
            result["delivery_audit"] = json!(audit);
        }
        if let Some(cost) = &execution.transport_cost {
            result["transport_cost"] = json!(cost);
        }
        result["output_mode"] = json!(self.prepared.output_mode());
        result["accepted_step_count"] = json!(accepted_step_count);
        result["last_accepted_time_s"] = json!(last_accepted_time_s);
        if !step_reductions.is_empty() {
            // Imposed-step mode only: each Newton failure answered by a halved step.
            result["step_reductions"] = json!(step_reductions);
        }
        if restart_euler_steps > 0 {
            // Accepted implicit Euler steps of the restarts after a discontinuity.
            result["restart_euler_steps"] = json!(restart_euler_steps);
        }
        if !events.is_empty() {
            // Trigger and action instants of the conditional events.
            result["events"] = json!(events);
        }
        if let Some(monitoring) = &execution.conditional_monitoring {
            result["conditional_monitoring"] = json!(monitoring);
        }
        if let Some(reason) = reason {
            result["reason"] = json!(reason);
        }
        result
    }

    fn compute(
        &self,
        mut publish_step: impl FnMut(&Value),
    ) -> Result<(Value, gazflow_study::Execution)> {
        let study = self.prepared.study();
        let mut steps = Vec::new();
        let mut publication_error = None;
        let execution = self.prepared.run(|sample, eos| {
            if publication_error.is_some() {
                return;
            }
            match step_frame(
                sample,
                self.prepared.normal_density_kg_m3(),
                &self.document.network,
                eos,
                study.model.reference_conditions,
                study.quality.as_ref(),
            ) {
                Ok(step) => {
                    publish_step(&step);
                    steps.push(step);
                }
                Err(error) => publication_error = Some(error),
            }
        })?;
        let mut result = self.terminal(&execution, publication_error);
        result["accepted_steps"] = Value::Array(steps);
        Ok((result, execution))
    }

    fn integrate(&self, publish_step: impl FnMut(&Value)) -> Result<(Run, StudySnapshot)> {
        let (result, execution) = self.compute(publish_step)?;
        let snapshot = StudySnapshot {
            network: serde_json::to_value(self.document.network.as_ref())
                .map_err(Problem::internal)?,
            request: serde_json::to_value(self.prepared.input()).map_err(Problem::internal)?,
            calendar_origin: self.calendar_origin.clone(),
            accepted_times_s: execution.accepted_times_s,
            solver_status: execution.status,
            solver_reason: execution.reason,
        };
        Ok((
            Run::study(
                self.document.network_id.clone(),
                self.run_id.clone(),
                "transient",
                result,
            ),
            snapshot,
        ))
    }
}

fn step_frame(
    sample: &TimedSample,
    homogeneous_density: f64,
    network: &gazflow_core::network::Network,
    eos: &dyn Eos,
    reference: ReferenceConditions,
    quality: Option<&QualityInput>,
) -> std::result::Result<Value, String> {
    let step = &sample.values;
    let inlet = &step.hydraulics.mass_flow_kg_s;
    let mut outlet = inlet.clone();
    for (id, points) in &step.state.pipes {
        if let Some(last) = points.last() {
            outlet.insert(id.clone(), last.mass_flow_kg_s);
        }
    }
    for (id, station) in &step.hydraulics.compressor_stations {
        outlet.insert(id.clone(), station.m_out_kg_s);
    }
    let mut output = json!({
        "time_s": sample.time_s,
        "pressure_pa_abs": step.state.pressure_pa_abs,
        "inlet_mass_flow_kg_s": inlet, "outlet_mass_flow_kg_s": outlet,
        "linepack_kg": step.linepack_kg, "linepack_balance_error_kg": step.linepack_balance_error_kg,
        "element_modes": step.hydraulics.element_modes, "compressor_stations": step.hydraulics.compressor_stations
    });
    if !step.hydraulics.station_load_sharing.is_empty() {
        output["station_load_sharing"] = json!(step.hydraulics.station_load_sharing);
    }
    if let Some(thermal) = &step.thermal {
        output["temperature_k"] = json!(thermal.node_temperature_k);
        output["thermal"] = json!(thermal);
    }
    let Some(quality) = quality else {
        for (field, flows) in [
            ("inlet_normal_flow_m3_s", inlet),
            ("outlet_normal_flow_m3_s", &outlet),
        ] {
            let normal: BTreeMap<_, _> = flows
                .iter()
                .map(|(id, flow)| (id, flow / homogeneous_density))
                .collect();
            output[field] = json!(normal);
        }
        return Ok(output);
    };
    let transport = &step
        .state
        .quality
        .as_ref()
        .ok_or("historique qualité transitoire absent")?
        .transport;
    let node = |id: &str| {
        transport
            .nodes()
            .get(id)
            .ok_or_else(|| format!("{id}: composition absente"))
    };
    let mixed = |id: &str, mass: f64, composition: &Composition| {
        let pcs = calorific::calculate(
            composition,
            quality.combustion_temperature,
            quality.metering_temperature,
        )
        .gross_j_kg;
        normal_density(eos, reference, composition)
            .map(|density| (mass / density, mass * pcs))
            .map_err(|why| format!("{id}: volume normal indisponible : {why}"))
    };
    let positive_port =
        |link: &gazflow_core::network::Link, flow: f64, at_inlet: bool, is_pipe: bool| {
            if flow == 0.0 {
                return Ok((0.0, 0.0));
            }
            let upstream_at_from = flow > 0.0;
            let composition = if !is_pipe || upstream_at_from == at_inlet {
                node(if upstream_at_from {
                    &link.from
                } else {
                    &link.to
                })?
            } else {
                let mut parcels = transport
                    .columns()
                    .get(&link.id)
                    .ok_or_else(|| format!("{}: historique de conduite absent", link.id))?
                    .parcels();
                let parcel = if at_inlet {
                    parcels.next()
                } else {
                    parcels.next_back()
                };
                &parcel
                    .ok_or_else(|| format!("{}: conduite sans inventaire qualité", link.id))?
                    .composition
            };
            mixed(&link.id, flow, composition)
        };
    let mut inlet_normal = BTreeMap::new();
    let mut outlet_normal = BTreeMap::new();
    let mut inlet_energy = BTreeMap::new();
    let mut outlet_energy = BTreeMap::new();
    for element in &network.elements {
        let link = element.link();
        let pipe = matches!(element, Element::Pipe { .. });
        let (normal, energy) = positive_port(link, inlet[&link.id], true, pipe)?;
        inlet_normal.insert(&link.id, normal);
        inlet_energy.insert(&link.id, energy);
        let (normal, energy) = positive_port(link, outlet[&link.id], false, pipe)?;
        outlet_normal.insert(&link.id, normal);
        outlet_energy.insert(&link.id, energy);
    }
    output["inlet_normal_flow_m3_s"] = json!(inlet_normal);
    output["outlet_normal_flow_m3_s"] = json!(outlet_normal);
    output["inlet_energy_flow_w"] = json!(inlet_energy);
    output["outlet_energy_flow_w"] = json!(outlet_energy);
    let measured = step
        .quality
        .as_ref()
        .ok_or("propriétés de qualité absentes")?;
    output["quality"] = json!({
        "node_properties": measured.node_properties,
        "balance": measured.balance,
        "pipe_linepack_error_kg": measured.pipe_linepack_error_kg,
        "combustion_temperature": quality.combustion_temperature,
        "metering_temperature": quality.metering_temperature,
    });
    if let Some(audit) = step
        .state
        .quality
        .as_ref()
        .and_then(|state| state.transport.delivery_audit())
    {
        output["quality"]["delivery_audit_cumulative"] = json!(audit);
    }
    Ok(output)
}
