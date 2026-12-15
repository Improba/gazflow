use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    response::{IntoResponse, Response},
};
use gazflow_core::{
    gas::{calorific, composition::Composition, eos::Eos},
    network::{Element, SimulationConditions},
    quality::QualityInput,
    result::{EosEvaluation, ModelStamp, SolveError},
    steady,
    transient::{
        self, BoundarySchedule, ConditionalEvent, InjectionCompositionKnot, InjectionTemperatureKnot, PipePointState,
        TimedSample, TransientConfig, TransientState, mesh::PipeMesh,
    },
    units::{MassFlow, Pressure, ReferenceConditions},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Problem, Result, State,
    archive::Run,
    blocking,
    network::{NetworkDocument, fingerprint},
    steady::{ENERGY_UNITS, Study, StudyInput, UNITS},
};

mod schedule;
pub(super) mod stream;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TransientRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    duration_s: f64,
    delivery: Delivery,
    initial: InitialInput,
    boundary_profiles: schedule::Profiles,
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

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Delivery {
    Batch,
    Stream,
}

#[derive(Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum OutputMode {
    #[default]
    AllSteps,
    Requested,
}

#[derive(Deserialize, Serialize)]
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

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ProfilePoint {
    position_m: f64,
    pressure_pa_abs: Pressure,
    mass_flow_kg_s: MassFlow,
}

struct Job {
    run_id: String,
    document: Arc<NetworkDocument>,
    study: Study,
    schedule: BoundarySchedule,
    output_mode: OutputMode,
    output_times_s: Vec<f64>,
    initial: InitialInput,
    duration_s: f64,
    stamp: ModelStamp,
    normal_density_kg_m3: f64,
    mesh_source: &'static str,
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
            let response = blocking(move || {
                let _permit = permit;
                let result = job.integrate(|_| {})?;
                job.publish(&state, result)
            })
            .await?;
            Ok(response.into_response())
        }
        Delivery::Stream => stream::launch(state, job, permit),
    }
}

impl Job {
    fn prepare(state: &State, request: TransientRequest) -> Result<Self> {
        if !request.duration_s.is_finite() || request.duration_s <= 0.0 {
            return Err(Problem::input(
                "duration_s",
                "durée strictement positive attendue",
            ));
        }
        let mut study = Study::configured(request.study, true, true)?;
        let mesh_source = if study.max_cell_length_m.is_some() { "declared" } else { "default" };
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
        let document = state.network(&request.network_id)?;
        let base = match &request.initial {
            InitialInput::Steady { conditions } => {
                if conditions.pressure_pa_abs.is_empty() {
                    return Err(Problem::input(
                        "initial.conditions.pressure_pa_abs",
                        "au moins une pression absolue doit être déclarée",
                    ));
                }
                document.network.validate_simulation(conditions)?;
                conditions
            }
            InitialInput::Supplied { conditions, .. } => conditions,
        };
        if let Some(element) = document.network.elements.iter().find(|element| {
            matches!(element, Element::Pipe { .. })
                && base.closed_elements.contains(&element.link().id)
        }) {
            return Err(Problem::input(
                "initial.conditions.closed_elements",
                "la conduite stockée doit rester dans le domaine transitoire",
            )
            .with_object(element.link().id.clone()));
        }
        let mut output_times_s = request.output_times_s;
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
                &document.network,
                base,
                &request.events,
                &output_times_s,
                request.duration_s,
            )?
            .with_injection_composition(request.injection_composition_knots)
            .map_err(|why| Problem::input("injection_composition_knots", why.to_string()))?
            .with_injection_temperature(request.injection_temperature_knots)
            .map_err(|why| Problem::input("injection_temperature_knots", why.to_string()))?;
        for event in &request.conditional_events {
            event.check_network(&document.network).map_err(|(why, object)| {
                Problem::input("conditional_events", why).with_object(object)
            })?;
        }
        let schedule = schedule
            .with_conditional_events(request.conditional_events)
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
            if let InitialInput::Supplied { pressure_pa_abs, .. } = &request.initial {
                pressures.extend(pressure_pa_abs.values().map(|pressure| pressure.pascals()));
            }
            let length = transient::mesh::default_max_cell_length_m(
                &document.network,
                &study.config(config.as_ref()),
                &study.solver,
                &pressures,
            )
            .map_err(|why| Problem::input("max_cell_length_m", why.to_string()))?;
            study.max_cell_length_m = Some(length);
        }
        if let InitialInput::Supplied { .. } = &request.initial {
            request
                .initial
                .supplied_state(&document, &study, config.as_ref())?;
        }
        let stamp = ModelStamp::new(
            study.model,
            study.solver,
            document.network_sha256.clone(),
            fingerprint(&(
                &request.initial,
                &schedule,
                request.duration_s,
                study.eos,
                study.temperature,
                study.composition,
                &study.quality,
                &study.thermal,
                study.config(config.as_ref()).max_cell_length_m,
            ))?,
            EosEvaluation::Direct,
        )
        .map_err(|error| {
            Problem::input(format!("solver_options.{}", error.0), error.to_string())
        })?;
        Ok(Self {
            run_id: state.run_id("transient"),
            document,
            study,
            schedule,
            output_mode: request.output_mode,
            output_times_s,
            initial: request.initial,
            duration_s: request.duration_s,
            stamp,
            normal_density_kg_m3,
            mesh_source,
        })
    }

    fn header(&self, status: &str) -> Value {
        let units = if self.study.quality.is_some() {
            ENERGY_UNITS
        } else {
            UNITS
        };
        json!({
            "run_id": self.run_id, "status": status, "model_stamp": self.stamp, "units": units,
            "mesh": {"max_cell_length_m": self.study.max_cell_length_m, "source": self.mesh_source}
        })
    }

    fn publish(&self, state: &State, result: Value) -> Result<Json<Value>> {
        state.publish(Run::study(
            self.document.network_id.clone(),
            self.run_id.clone(),
            "transient",
            result,
        ))
    }

    fn integrate(&self, mut publish_step: impl FnMut(&Value)) -> Result<Value> {
        let eos = self.study.engine()?;
        let mut config = TransientConfig::new(self.study.config(eos.as_ref()));
        // The observer builds the JSON trajectory. Drop off-grid solver states as we go.
        config.retain_outputs_only = true;
        let transport = self.study.quality.is_some() || self.study.thermal.is_some();
        let requested = matches!(self.output_mode, OutputMode::Requested);
        if requested && !transport {
            config.output_times_s = Some(self.output_times_s.clone());
        }
        // Hydraulics marks off-grid samples as non-detailed. Transport needs full
        // details throughout, so only filter its samples at publication time.
        let publishable = |sample: &TimedSample| {
            if requested && transport {
                sample.time_s == self.duration_s
                    || self.output_times_s.binary_search_by(|t| t.total_cmp(&sample.time_s)).is_ok()
            } else {
                sample.detailed
            }
        };
        let reference = self.study.model.reference_conditions;
        let initial = self.initial_state(eos.as_ref(), &config)?;
        let mut steps = Vec::new();
        let mut accepted_step_count = 0_usize;
        let mut last_accepted_time_s = None;
        let mut publication_error = None;
        let outcome = initial.and_then(|initial| {
            transient::simulate_observed(
                &self.document.network,
                &self.schedule,
                &config,
                &initial,
                self.duration_s,
                self.stamp.clone(),
                |sample| {
                    accepted_step_count += 1;
                    last_accepted_time_s = Some(sample.time_s);
                    if publication_error.is_some() || !publishable(sample) {
                        return;
                    }
                    match step_frame(
                        sample,
                        self.normal_density_kg_m3,
                        &self.document.network,
                        eos.as_ref(),
                        reference,
                        self.study.quality.as_ref(),
                    ) {
                        Ok(step) => {
                            publish_step(&step);
                            steps.push(step);
                        }
                        Err(error) => publication_error = Some(error),
                    }
                },
            )
        });
        let mut step_reductions = Vec::new();
        let mut restart_euler_steps = 0;
        let mut events = Vec::new();
        let (status, reason) = match (publication_error, outcome) {
            (Some(reason), _) => ("not_converged", Some(reason)),
            (None, Ok(series)) => {
                step_reductions = series.step_reductions;
                restart_euler_steps = series.restart_euler_steps;
                events = series.events;
                ("converged", None)
            }
            (None, Err(SolveError::IllPosed { reason, .. })) => ("ill_posed", Some(reason)),
            (None, Err(SolveError::NotConverged { reason, .. })) => ("not_converged", Some(reason)),
        };
        let mut result = self.header(status);
        result["accepted_steps"] = Value::Array(steps);
        result["output_mode"] = json!(self.output_mode);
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
        if let Some(reason) = reason {
            result["reason"] = json!(reason);
        }
        Ok(result)
    }

    fn initial_state(
        &self,
        eos: &(dyn Eos + Sync),
        config: &TransientConfig<'_>,
    ) -> Result<std::result::Result<TransientState, SolveError>> {
        let InitialInput::Steady { conditions } = &self.initial else {
            return self
                .initial
                .supplied_state(&self.document, &self.study, eos)
                .map(Ok);
        };
        let stamp = ModelStamp::new(
            self.study.model,
            self.study.solver,
            self.document.network_sha256.clone(),
            fingerprint(conditions)?,
            EosEvaluation::Direct,
        )
        .map_err(Problem::internal)?;
        Ok(steady::solve(
            &self.document.network,
            conditions,
            &config.hydraulic,
            None,
            stamp,
        )
        .and_then(|steady| transient::initial_state(&self.document.network, config, &steady)))
    }
}

impl InitialInput {
    fn supplied_state(
        &self,
        document: &NetworkDocument,
        study: &Study,
        eos: &(dyn Eos + Sync),
    ) -> Result<TransientState> {
        let Self::Supplied {
            pressure_pa_abs,
            pipe_profiles,
            ..
        } = self
        else {
            unreachable!("supplied state variant")
        };
        let elevations: BTreeMap<_, _> = document
            .network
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
        let max_cell_length = study.config(eos).max_cell_length_m;
        for element in &document.network.elements {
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
                    let density = eos
                        .evaluate(point.pressure_pa_abs, study.temperature, &study.composition)
                        .map_err(|error| invalid(&error.to_string()))?
                        .values
                        .density_kg_m3;
                    Ok(PipePointState {
                        pressure_pa_abs: point.pressure_pa_abs.pascals(),
                        density_kg_m3: density,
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
            pipe_cell_density_kg_m3: BTreeMap::new(),
            quality: None,
            modes: None,
            logic_stopped_stations: Default::default(),
            cumulative_boundary_mass_kg: 0.0,
            cumulative_balance_error_kg: 0.0,
        })
    }
}

fn normal_density(
    eos: &dyn Eos,
    reference: ReferenceConditions,
    composition: &Composition,
) -> std::result::Result<f64, String> {
    eos.evaluate(reference.pressure_pa, reference.temperature_k, composition)
        .map(|gas| gas.values.density_kg_m3)
        .map_err(|error| error.to_string())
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
    Ok(output)
}
