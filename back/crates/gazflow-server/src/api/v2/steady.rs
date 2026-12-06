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
    quality::QualityInput,
    thermal::ThermalInput,
    options::{ModelOptions, SolverOptions},
    result::{EosEvaluation, ModelStamp, Solution, SolveError},
    steady::{self, SteadyConfig, SteadyResult},
    units::Temperature,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Problem, Result, State, archive::Run, blocking, network::fingerprint};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SteadyRequest {
    network_id: String,
    conditions: SimulationConditions,
    #[serde(flatten)]
    study: StudyInput,
}

#[derive(Deserialize)]
pub(super) struct StudyInput {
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
    thermal: Option<ThermalInput>,
    quality: Option<QualityInput>,
}

pub(super) struct Study {
    pub(super) composition: Composition,
    pub(super) temperature: Temperature,
    pub(super) eos: EosSpecification,
    pub(super) model: ModelOptions,
    pub(super) solver: SolverOptions,
    pub(super) max_cell_length_m: Option<f64>,
    velocity_warning_m_s: Option<f64>,
    pub(super) thermal: Option<ThermalInput>,
    pub(super) quality: Option<QualityInput>,
}

#[derive(Serialize)]
pub(super) struct SteadyResponse {
    pub(super) run_id: String,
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

#[derive(Clone, Copy, Serialize)]
pub(super) struct Units {
    pressure: &'static str,
    pressure_basis: &'static str,
    mass_flow: &'static str,
    normal_volume_flow: &'static str,
    temperature: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    energy_flow: Option<&'static str>,
}

pub(super) const ENERGY_UNITS: Units = Units { energy_flow: Some("W"), ..UNITS };

pub(super) const UNITS: Units = Units {
    pressure: "Pa",
    pressure_basis: "absolute",
    mass_flow: "kg/s",
    normal_volume_flow: "m3/s",
    temperature: "K",
    energy_flow: None,
};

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
    let study = Study::configured(request.study, false, true, true)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        let eos = study.engine()?;
        let config = study.config(eos.as_ref());
        let stamp = ModelStamp::new(
            study.model,
            study.solver,
            document.network_sha256.clone(),
            fingerprint(&(
                &request.conditions,
                study.eos,
                study.temperature,
                &study.composition,
                &study.quality,
                &study.thermal,
                config.max_cell_length_m,
            ))?,
            EosEvaluation::Direct,
        )
        .map_err(|error| {
            Problem::input(format!("solver_options.{}", error.0), error.to_string())
        })?;
        let simulation =
            steady::solve(&document.network, &request.conditions, &config, None, stamp);
        state.publish(Run::steady(
            request.network_id,
            SteadyResponse::new(state.run_id("steady"), simulation),
        ))
    })
    .await
}

impl SteadyResponse {
    pub(super) fn new(
        run_id: String,
        result: std::result::Result<Solution<SteadyResult>, SolveError>,
    ) -> Self {
        let units = if result.as_ref().is_ok_and(|value| value.stamp().model_options().quality) {
            ENERGY_UNITS
        } else {
            UNITS
        };
        Self {
            run_id,
            units,
            outcome: match result {
                Ok(solution) => Outcome::Converged(Box::new(solution)),
                Err(diagnostic) => Outcome::Diagnosed(diagnostic),
            },
        }
    }
}

impl Study {
    pub(super) fn new(input: StudyInput) -> Result<Self> {
        Self::configured(input, false, false, false)
    }

    pub(super) fn configured(
        input: StudyInput,
        transient: bool,
        allow_thermal: bool,
        allow_quality: bool,
    ) -> Result<Self> {
        match (
            input.preset,
            input.model_options,
            input.solver_options,
            input.closure,
        ) {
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
                    thermal: None,
                    quality: None,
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
                    ("thermal", !allow_thermal && model.thermal),
                    ("quality", !allow_quality && model.quality),
                    ("convective_term", model.convective_term && !transient),
                ] {
                    if enabled {
                        return Err(Problem::input(
                            format!("model_options.{field}"),
                            "option indisponible pour le stationnaire isotherme homogène",
                        ));
                    }
                }
                for (field, enabled, present) in [
                    ("thermal", model.thermal, closure.thermal.is_some()),
                    ("quality", model.quality, closure.quality.is_some()),
                ] {
                    if enabled != present {
                        return Err(Problem::input(
                            format!("closure.{field}"),
                            "les données du modèle sont requises exactement lorsque l’option est active",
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
                    thermal: closure.thermal,
                    quality: closure.quality,
                })
            }
            _ => Err(Problem::input(
                "preset",
                "indiquer un préréglage ou renseigner ensemble closure, model_options et solver_options",
            )),
        }
    }

    pub(super) fn config<'a>(&'a self, eos: &'a (dyn Eos + Sync)) -> SteadyConfig<'a> {
        let mut config = SteadyConfig::new(eos, &self.composition, self.temperature);
        config.thermal = self.thermal.as_ref();
        config.quality = self.quality.as_ref();
        config.max_cell_length_m = self.max_cell_length_m;
        config.velocity_warning_m_s = self.velocity_warning_m_s;
        config
    }

    pub(super) fn engine(&self) -> Result<Box<dyn Eos + Sync>> {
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
