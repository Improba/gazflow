use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
};
use gazflow_core::{
    gas::{
        composition::{Component, Composition, Preset},
        eos::{Eos, EosSpecification, Gerg2008, IdealGas, PseudoCritical},
    },
    network::SimulationConditions,
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, ModelStamp, Solution, SolveError},
    steady::{self, SteadyConfig, SteadyResult},
    units::Temperature,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Problem, Result, State, blocking, network::fingerprint};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SteadyRequest {
    network_id: String,
    conditions: SimulationConditions,
    preset: Option<String>,
    model_options: Option<ModelOptions>,
    solver_options: Option<SolverOptions>,
    closure: Option<IsothermalInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IsothermalInput {
    temperature_k: Temperature,
    mole_fractions: BTreeMap<String, f64>,
    eos: EosSpecification,
    max_cell_length_m: Option<f64>,
    velocity_warning_m_s: Option<f64>,
}

struct Study {
    composition: Composition,
    temperature: Temperature,
    eos: EosSpecification,
    model: ModelOptions,
    solver: SolverOptions,
    max_cell_length_m: Option<f64>,
    velocity_warning_m_s: Option<f64>,
}

#[derive(Serialize)]
pub(super) struct SteadyResponse {
    run_id: String,
    units: Units,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Outcome {
    Converged(Box<Solution<SteadyResult>>),
    Diagnosed(SolveError),
}

impl SteadyResponse {
    pub(super) fn values(&self) -> Option<&SteadyResult> {
        match &self.outcome {
            Outcome::Converged(solution) => Some(solution.values()),
            Outcome::Diagnosed(_) => None,
        }
    }
}

#[derive(Serialize)]
struct Units {
    pressure: &'static str,
    pressure_basis: &'static str,
    mass_flow: &'static str,
    normal_volume_flow: &'static str,
    temperature: &'static str,
}

const UNITS: Units = Units {
    pressure: "Pa",
    pressure_basis: "absolute",
    mass_flow: "kg/s",
    normal_volume_flow: "m3/s",
    temperature: "K",
};

pub(super) struct Run {
    pub(super) network_id: String,
    pub(super) result: SteadyResponse,
}

pub(super) async fn simulate(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<SteadyRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = request?;
    if request.network_id.is_empty() {
        return Err(Problem::input("network_id", "identifiant vide"));
    }
    if request.conditions.pressure_pa_abs.is_empty() {
        return Err(Problem::input(
            "conditions.pressure_pa_abs",
            "au moins une pression absolue doit être déclarée",
        ));
    }
    let study = Study::new(
        request.preset,
        request.model_options,
        request.solver_options,
        request.closure,
    )?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        let stamp = ModelStamp::new(
            study.model,
            study.solver,
            document.network_sha256.clone(),
            fingerprint(&request.conditions)?,
            EosEvaluation::Direct,
        )
        .map_err(|error| {
            Problem::input(format!("solver_options.{}", error.0), error.to_string())
        })?;
        let eos = study.engine()?;
        let mut config = SteadyConfig::new(eos.as_ref(), &study.composition, study.temperature);
        config.max_cell_length_m = study.max_cell_length_m;
        config.velocity_warning_m_s = study.velocity_warning_m_s;
        let outcome =
            match steady::solve(&document.network, &request.conditions, &config, None, stamp) {
                Ok(solution) => Outcome::Converged(Box::new(solution)),
                Err(diagnostic) => Outcome::Diagnosed(diagnostic),
            };
        let run_id = state.run_id();
        let run = Run {
            network_id: request.network_id,
            result: SteadyResponse {
                run_id: run_id.clone(),
                units: UNITS,
                outcome,
            },
        };
        let response = serde_json::to_value(&run.result).map_err(Problem::internal)?;
        state
            .catalog
            .write()
            .map_err(Problem::internal)?
            .runs
            .insert(run_id, Arc::new(run));
        Ok(Json(response))
    })
    .await
}

impl Study {
    fn new(
        preset: Option<String>,
        model: Option<ModelOptions>,
        solver: Option<SolverOptions>,
        closure: Option<IsothermalInput>,
    ) -> Result<Self> {
        match (preset, model, solver, closure) {
            (Some(id), None, None, None) => {
                let preset: Preset = match id.as_str() {
                    "g20_nominal" | "pure_ch4" => Preset::MethanePur,
                    _ => serde_json::from_value(Value::String(id.clone()))
                        .map_err(|_| Problem::not_found("preset", &id))?,
                };
                Ok(Self {
                    composition: preset.composition(),
                    temperature: Temperature::from_kelvin(288.15)
                        .expect("fixed preset temperature is positive"),
                    eos: EosSpecification::Gerg2008,
                    model: ModelOptions::default(),
                    solver: SolverOptions::default(),
                    max_cell_length_m: None,
                    velocity_warning_m_s: None,
                })
            }
            (None, Some(model), Some(solver), Some(closure)) => {
                if closure.eos.model() != model.eos {
                    return Err(Problem::input(
                        "closure.eos",
                        "EOS différente de model_options.eos",
                    ));
                }
                for (field, enabled) in [
                    ("thermal", model.thermal),
                    ("quality", model.quality),
                    ("convective_term", model.convective_term),
                ] {
                    if enabled {
                        return Err(Problem::input(
                            format!("model_options.{field}"),
                            "option indisponible pour le stationnaire isotherme homogène",
                        ));
                    }
                }
                for (field, value) in [
                    ("max_cell_length_m", closure.max_cell_length_m),
                    ("velocity_warning_m_s", closure.velocity_warning_m_s),
                ] {
                    if value.is_some_and(|value| !value.is_finite() || value <= 0.0) {
                        return Err(Problem::input(
                            format!("closure.{field}"),
                            "valeur positive attendue",
                        ));
                    }
                }
                Ok(Self {
                    composition: composition(closure.mole_fractions)?,
                    temperature: closure.temperature_k,
                    eos: closure.eos,
                    model,
                    solver,
                    max_cell_length_m: closure.max_cell_length_m,
                    velocity_warning_m_s: closure.velocity_warning_m_s,
                })
            }
            _ => Err(Problem::input(
                "preset",
                "indiquer un préréglage ou renseigner ensemble closure, model_options et solver_options",
            )),
        }
    }

    fn engine(&self) -> Result<Box<dyn Eos + Sync>> {
        let error = |error: gazflow_core::gas::eos::EosError| {
            Problem::input("closure.eos", error.to_string())
        };
        Ok(match self.eos {
            EosSpecification::Gerg2008 => Box::new(Gerg2008),
            EosSpecification::IdealGas {
                cp_j_kg_k,
                specific_gas_constant_j_kg_k,
            } => Box::new(
                match specific_gas_constant_j_kg_k {
                    Some(r) => IdealGas::with_specific_gas_constant(cp_j_kg_k, r),
                    None => IdealGas::new(cp_j_kg_k),
                }
                .map_err(error)?,
            ),
            EosSpecification::PseudoCritical {
                pressure_pa_abs,
                temperature_k,
                molar_mass_kg_mol,
                ideal_cp_j_kg_k,
                form,
            } => Box::new(
                PseudoCritical::new(
                    pressure_pa_abs,
                    temperature_k,
                    molar_mass_kg_mol,
                    ideal_cp_j_kg_k,
                    form,
                )
                .map_err(error)?,
            ),
        })
    }
}

/// Symbols used by the HTTP composition map, in the core GERG component order.
fn composition(fractions: BTreeMap<String, f64>) -> Result<Composition> {
    const SYMBOLS: [&str; Component::ALL.len()] = [
        "CH4", "N2", "CO2", "C2H6", "C3H8", "i-C4H10", "n-C4H10", "i-C5H12", "n-C5H12", "n-C6H14",
        "n-C7H16", "n-C8H18", "n-C9H20", "n-C10H22", "H2", "O2", "CO", "H2O", "H2S", "He", "Ar",
    ];
    let mut values = [0.0; Component::ALL.len()];
    for (symbol, value) in fractions {
        let index = SYMBOLS.iter().position(|&s| s == symbol).ok_or_else(|| {
            Problem::input("closure.mole_fractions", "constituant GERG inconnu").with_object(symbol)
        })?;
        values[index] = value;
    }
    Composition::new(values)
        .map_err(|error| Problem::input("closure.mole_fractions", error.to_string()))
}
