use crate::{Result, StudyError as Problem};
use gazflow_core::{
    gas::{
        composition::{Component, Composition, Preset},
        eos::{Eos, EosSpecification, Gerg2008, IdealGas, PseudoCritical},
    },
    options::{ModelOptions, PipeStorage, SolverOptions},
    quality::QualityInput,
    steady::SteadyConfig,
    thermal::ThermalInput,
    units::Temperature,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Either a named preset or a fully specified study.
#[derive(Clone, Default, Deserialize, Serialize)]
pub struct StudyInput {
    #[serde(skip_serializing_if = "Option::is_none")]
    preset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    model_options: Option<ModelOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    solver_options: Option<SolverOptions>,
    #[serde(skip_serializing_if = "Option::is_none")]
    closure: Option<IsothermalInput>,
}

impl StudyInput {
    /// Maximal cell length declared in `closure`, if any. A preset or an omitted
    /// value leaves the mesh to the study family. Lets a service bound the
    /// number of cells before preparing the calculation.
    pub fn max_cell_length_m(&self) -> Option<f64> {
        self.closure
            .as_ref()
            .and_then(|closure| closure.max_cell_length_m)
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct IsothermalInput {
    temperature_k: Temperature,
    mole_fractions: BTreeMap<String, f64>,
    eos: EosSpecification,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_cell_length_m: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    velocity_warning_m_s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thermal: Option<ThermalInput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    quality: Option<QualityInput>,
    // Diagnostic only. Reject the declaration even if null, never archive it.
    #[serde(
        default,
        rename = "phase",
        skip_serializing,
        deserialize_with = "reject_phase"
    )]
    _phase: (),
}

fn reject_phase<'de, D: serde::Deserializer<'de>>(_: D) -> std::result::Result<(), D::Error> {
    Err(serde::de::Error::custom(
        "closure.phase est hors domaine. Le calcul exige un gaz monophasique et ne modélise aucun changement de phase.",
    ))
}

/// Validated fluid properties, models and solver options shared by study families.
pub struct Study {
    pub composition: Composition,
    pub temperature: Temperature,
    pub eos: EosSpecification,
    pub model: ModelOptions,
    pub solver: SolverOptions,
    pub max_cell_length_m: Option<f64>,
    velocity_warning_m_s: Option<f64>,
    pub thermal: Option<ThermalInput>,
    pub quality: Option<QualityInput>,
}

impl Study {
    /// Preserve the effective model, mesh and commands without depending on preset aliases.
    pub(crate) fn explicit_input(&self) -> StudyInput {
        let mole_fractions = SYMBOLS
            .iter()
            .zip(self.composition.fractions())
            .filter(|(_, x)| **x > 0.0)
            .map(|(name, x)| (name.to_string(), *x))
            .collect();
        StudyInput {
            preset: None,
            model_options: Some(self.model),
            solver_options: Some(self.solver),
            closure: Some(IsothermalInput {
                temperature_k: self.temperature,
                mole_fractions,
                eos: self.eos,
                max_cell_length_m: self.max_cell_length_m,
                velocity_warning_m_s: self.velocity_warning_m_s,
                thermal: self.thermal.clone(),
                quality: self.quality.clone(),
                _phase: (),
            }),
        }
    }

    /// Configure an isothermal homogeneous study.
    pub fn new(input: StudyInput) -> Result<Self> {
        Self::configured(input, false, false)
    }

    /// Resolve a preset or validate explicit options against the supported physics.
    pub fn configured(input: StudyInput, allow_thermal: bool, allow_quality: bool) -> Result<Self> {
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
                ] {
                    if enabled {
                        return Err(Problem::input(
                            format!("model_options.{field}"),
                            "option indisponible pour le stationnaire isotherme homogène",
                        ));
                    }
                }
                if !model.pipe_storage.is_isothermal() && model.thermal {
                    return Err(Problem::input(
                        "model_options.pipe_storage",
                        if model.pipe_storage == PipeStorage::Isentropic {
                            "le stockage isentropique exclut la thermique couplée, qui ajoute déjà le travail de pression"
                        } else {
                            "le stockage à relaxation thermique exclut pour l'instant la thermique couplée, qui ajoute déjà le travail de pression"
                        },
                    ));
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

    /// Borrow the resolved closure for a hydraulic calculation.
    pub fn config<'a>(&'a self, eos: &'a (dyn Eos + Sync)) -> SteadyConfig<'a> {
        let mut config = SteadyConfig::new(eos, &self.composition, self.temperature);
        config.thermal = self.thermal.as_ref();
        config.quality = self.quality.as_ref();
        config.max_cell_length_m = self.max_cell_length_m;
        config.velocity_warning_m_s = self.velocity_warning_m_s;
        config
    }

    /// Construct the equation of state selected by the request.
    pub fn engine(&self) -> Result<Box<dyn Eos + Sync>> {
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

// Component names in core GERG order.
const SYMBOLS: [&str; Component::ALL.len()] = [
    "CH4", "N2", "CO2", "C2H6", "C3H8", "i-C4H10", "n-C4H10", "i-C5H12", "n-C5H12", "n-C6H14",
    "n-C7H16", "n-C8H18", "n-C9H20", "n-C10H22", "H2", "O2", "CO", "H2O", "H2S", "He", "Ar",
];

fn composition(fractions: BTreeMap<String, f64>) -> Result<Composition> {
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
