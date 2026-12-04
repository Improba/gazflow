use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
    response::{IntoResponse, Response},
};
use gazflow_core::{
    gas::eos::Eos,
    network::{Element, SimulationConditions},
    result::{EosEvaluation, ModelStamp, SolveError},
    steady,
    transient::{
        self, BoundarySchedule, PipePointState, TimedSample, TransientConfig, TransientState,
        mesh::PipeMesh,
    },
    units::{MassFlow, Pressure},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Problem, Result, State,
    archive::Run,
    blocking,
    network::{NetworkDocument, fingerprint},
    steady::{Study, StudyInput, UNITS},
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
    #[serde(default)]
    output_times_s: Vec<f64>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Delivery {
    Batch,
    Stream,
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
    initial: InitialInput,
    duration_s: f64,
    stamp: ModelStamp,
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
        let study = Study::with_transient_options(request.study, true)?;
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
        let schedule = request.boundary_profiles.schedule(
            &document.network,
            base,
            &request.events,
            &request.output_times_s,
            request.duration_s,
        )?;
        let config = study.engine()?;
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
            initial: request.initial,
            duration_s: request.duration_s,
            stamp,
        })
    }

    fn header(&self, status: &str) -> Value {
        json!({"run_id": self.run_id, "status": status, "model_stamp": self.stamp, "units": UNITS})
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
        let config = TransientConfig::new(self.study.config(eos.as_ref()));
        let reference = self.study.model.reference_conditions;
        let normal_density = eos
            .evaluate(
                reference.pressure_pa,
                reference.temperature_k,
                &self.study.composition,
            )
            .map_err(|error| {
                Problem::input("model_options.reference_conditions", error.to_string())
            })?
            .values
            .density_kg_m3;
        let initial = self.initial_state(eos.as_ref(), &config)?;
        let mut steps = Vec::new();
        let outcome = initial.and_then(|initial| {
            transient::simulate_observed(
                &self.document.network,
                &self.schedule,
                &config,
                &initial,
                self.duration_s,
                self.stamp.clone(),
                |sample| {
                    let step = step_frame(sample, normal_density);
                    publish_step(&step);
                    steps.push(step);
                },
            )
        });
        let (status, reason) = match outcome {
            Ok(_) => ("converged", None),
            Err(SolveError::IllPosed { reason, .. }) => ("ill_posed", Some(reason)),
            Err(SolveError::NotConverged { reason, .. }) => ("not_converged", Some(reason)),
        };
        let mut result = self.header(status);
        result["accepted_steps"] = json!(steps);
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
        let mut initial_model = self.study.model;
        initial_model.convective_term = false;
        let stamp = ModelStamp::new(
            initial_model,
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
            modes: None,
            cumulative_boundary_mass_kg: 0.0,
            cumulative_balance_error_kg: 0.0,
        })
    }
}

fn step_frame(sample: &TimedSample, normal_density: f64) -> Value {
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
    let normal_flow = |flows: &BTreeMap<String, f64>| {
        flows
            .iter()
            .map(|(id, flow)| (id.clone(), flow / normal_density))
            .collect::<BTreeMap<_, _>>()
    };
    json!({
        "time_s": sample.time_s,
        "pressure_pa_abs": step.state.pressure_pa_abs,
        "inlet_mass_flow_kg_s": inlet, "outlet_mass_flow_kg_s": outlet,
        "inlet_normal_flow_m3_s": normal_flow(inlet), "outlet_normal_flow_m3_s": normal_flow(&outlet),
        "linepack_kg": step.linepack_kg, "linepack_balance_error_kg": step.linepack_balance_error_kg,
        "element_modes": step.hydraulics.element_modes, "compressor_stations": step.hydraulics.compressor_stations
    })
}
