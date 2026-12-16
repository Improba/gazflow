use super::SearchInput;
use crate::{Result, Study};

/// The optional optimizer and the cache shared across its runs.
#[cfg_attr(not(feature = "nlp-ipopt"), derive(Default))]
pub struct NovaEngine {
    #[cfg(feature = "nlp-ipopt")]
    gerg_tables: std::sync::Mutex<GasTableCache<Gerg2008>>,
}

#[cfg(feature = "nlp-ipopt")]
impl Default for NovaEngine {
    fn default() -> Self {
        Self {
            gerg_tables: std::sync::Mutex::new(GasTableCache::new(Gerg2008)),
        }
    }
}

impl NovaEngine {
    /// Initialize an optimizer with the selected model and search budget.
    #[cfg(feature = "nlp-ipopt")]
    pub fn prepare<'a>(
        &self,
        study: &'a Study,
        settings: &'a SearchInput,
    ) -> Result<PreparedSearch<'a>> {
        PreparedSearch::new(self, study, settings)
    }

    /// Report that configuration search needs the optional optimizer.
    #[cfg(not(feature = "nlp-ipopt"))]
    pub fn prepare<'a>(
        &self,
        _study: &'a Study,
        _settings: &'a SearchInput,
    ) -> Result<PreparedSearch<'a>> {
        Err(crate::StudyError::IpoptUnavailable)
    }
}

#[cfg(not(feature = "nlp-ipopt"))]
pub struct PreparedSearch<'a> {
    _study: std::marker::PhantomData<&'a Study>,
}

#[cfg(feature = "nlp-ipopt")]
use super::NominatedStudy;
#[cfg(feature = "nlp-ipopt")]
use crate::{StudyError as Problem, fingerprint};
#[cfg(feature = "nlp-ipopt")]
use gazflow_core::{
    gas::{
        eos::{EosSpecification, Gerg2008},
        table::{GasTable, GasTableCache, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Network, NodeKind, SimulationConditions},
    nova::{
        capacity::{self, Capacity, SearchFailure, Verdict},
        enumerate::Alternative,
        nlp::NlpOptions,
        search::{self, SearchReport, StudyOptions},
        verify::Nomination,
    },
    result::{EosEvaluation, ModelStamp},
    units::Pressure,
};
#[cfg(feature = "nlp-ipopt")]
use serde::Serialize;
#[cfg(feature = "nlp-ipopt")]
use std::{collections::BTreeMap, sync::Arc};

#[cfg(feature = "nlp-ipopt")]
fn table(
    engine: &NovaEngine,
    study: &Study,
    search: &SearchInput,
    eos: &(dyn gazflow_core::gas::eos::Eos + Sync),
) -> Result<Option<Arc<GasTable>>> {
    if matches!(study.eos, EosSpecification::IdealGas { .. }) {
        if search.table_pressure_pa_abs.is_some() || search.table_temperature_k.is_some() {
            return Err(Problem::input(
                "search",
                "le gaz parfait expose directement ses dérivées exactes",
            ));
        }
        return Ok(None);
    }
    let pressure_limits = search
        .table_pressure_pa_abs
        .map_or([1e5, 25e6], |bounds| bounds.map(Pressure::pascals));
    let pressure = GridAxis::new(pressure_limits[0], pressure_limits[1], 121)
        .map_err(|error| Problem::input("search.table_pressure_pa_abs", error.to_string()))?;
    let temperature = if let Some(bounds) = search.table_temperature_k {
        if bounds[0] > study.temperature || bounds[1] < study.temperature {
            return Err(Problem::input(
                "search.table_temperature_k",
                "le domaine doit contenir la température de la fermeture",
            ));
        }
        TemperatureGrid::Thermal(
            GridAxis::new(bounds[0].kelvin(), bounds[1].kelvin(), 33)
                .map_err(|error| Problem::input("search.table_temperature_k", error.to_string()))?,
        )
    } else {
        TemperatureGrid::Isothermal(study.temperature)
    };
    let spec = TableSpec {
        pressure,
        temperature,
        sources: vec![study.composition],
        simplex_degree: 0,
    };
    let result = if study.eos == EosSpecification::Gerg2008 {
        engine
            .gerg_tables
            .lock()
            .map_err(Problem::internal)?
            .get_or_build(&spec)
    } else {
        GasTable::build(eos, &spec).map(Arc::new)
    };
    result
        .map(Some)
        .map_err(|error| Problem::input("search", format!("interpolant EOS : {error}")))
}

#[cfg(feature = "nlp-ipopt")]
pub struct PreparedSearch<'a> {
    study: &'a Study,
    settings: &'a SearchInput,
    eos: Box<dyn gazflow_core::gas::eos::Eos + Sync>,
    table: Option<Arc<GasTable>>,
}

#[cfg(feature = "nlp-ipopt")]
impl<'a> PreparedSearch<'a> {
    pub fn settings(&self) -> &SearchInput {
        self.settings
    }

    fn new(engine: &NovaEngine, study: &'a Study, settings: &'a SearchInput) -> Result<Self> {
        if settings.max_starts == 0
            || settings.max_configurations == 0
            || !settings.mass_tolerance_kg_s.is_finite()
            || settings.mass_tolerance_kg_s <= 0.0
        {
            return Err(Problem::input(
                "search",
                "les budgets et la tolérance de masse doivent être positifs",
            ));
        }
        let eos = study.engine()?;
        let table = table(engine, study, settings, eos.as_ref())?;
        Ok(Self {
            study,
            settings,
            eos,
            table,
        })
    }

    pub fn report(
        &self,
        network: &Network,
        nomination: &Nomination,
        initial: &SimulationConditions,
    ) -> Result<SearchReport> {
        self.report_with(network, nomination, initial, &self.settings.alternatives)
    }

    fn optimizer_options(&self) -> NlpOptions {
        let defaults = NlpOptions::default();
        NlpOptions {
            seed: self.settings.seed,
            starts: self.settings.max_starts,
            fuel: self.settings.fuel,
            tolerance: gazflow_core::nova::verify::Tolerance {
                mass_kg_s: self.settings.mass_tolerance_kg_s,
                ..defaults.tolerance
            },
            ..defaults
        }
    }

    /// Same search with explicit decision groups, for studies whose equipment set changed.
    pub fn report_with(
        &self,
        network: &Network,
        nomination: &Nomination,
        initial: &SimulationConditions,
        alternatives: &BTreeMap<String, Vec<Alternative>>,
    ) -> Result<SearchReport> {
        self.report_with_optimizer(
            network, nomination, initial, alternatives, self.optimizer_options(),
        )
    }

    /// Rank discrete alternatives while keeping the legacy local optimizer within each proposal.
    /// The point must pass NoVa's independent direct-EOS replay before it can enter the ranking.
    pub fn ranked_report(
        &self,
        nominated: &NominatedStudy,
        plan: &super::ranked::ChoicePlan,
        ranker: Option<&mut dyn super::ranked::Ranker>,
    ) -> Result<super::ranked::ChoiceReport> {
        let optimizer = NlpOptions {
            tolerance: plan.tolerance,
            fuel: plan.fuel,
            ..self.optimizer_options()
        };
        let identity = fingerprint(&(
            super::ranked::RANKING_SCHEMA, "local_optimizer", &nominated.network,
            &nominated.nomination, &nominated.initial, self.study.explicit_input(),
            plan, optimizer, self.table.as_ref().map(|table| table.specification()),
        ))?;
        let fixed_choices = BTreeMap::new();
        super::ranked::run_choices(nominated, plan, identity, ranker, |controls| {
            self.report_with_optimizer(
                &nominated.network, &nominated.nomination, controls, &fixed_choices, optimizer,
            ).map(|report| report.outcome)
        })
    }

    fn report_with_optimizer(
        &self,
        network: &Network,
        nomination: &Nomination,
        initial: &SimulationConditions,
        alternatives: &BTreeMap<String, Vec<Alternative>>,
        optimizer: NlpOptions,
    ) -> Result<SearchReport> {
        if let Some(table) = &self.table {
            let [low, high] = table.specification().pressure.endpoints();
            if initial
                .pressure_pa_abs
                .values()
                .any(|p| !(low..=high).contains(&p.pascals()))
            {
                return Err(Problem::input(
                    "nomination.verification_initial_pressure_pa_abs",
                    "pression initiale hors domaine de l’interpolant",
                ));
            }
        }
        let mut hydraulic = self.study.config(self.eos.as_ref());
        hydraulic.table = self.table.as_deref().map(|table| (table, &[1.0][..]));
        let options = StudyOptions {
            hydraulic: &hydraulic,
            model: self.study.model,
            solver: self.study.solver,
            optimizer,
            alternatives,
            configuration_budget: self.settings.max_configurations,
        };
        search::search(network, nomination, initial, &options)
            .map_err(|error| Problem::input("search", error.to_string()))
    }

    /// Re-evaluate the selected outlet at each tested demand, preserving the other boundaries.
    pub fn capacity(
        &self,
        nominated: &NominatedStudy,
        exit_id: &str,
        maximum_fraction: f64,
        resolution: f64,
        budget: usize,
    ) -> Result<Capacity> {
        if !nominated
            .network
            .nodes
            .iter()
            .any(|node| node.id == exit_id && node.kind == NodeKind::Exit)
        {
            return Err(
                Problem::input("exit_id", "nœud de sortie absent").with_object(exit_id.to_owned())
            );
        }
        let mut failure = None;
        let result = capacity::capacity(
            &nominated.nomination,
            exit_id,
            maximum_fraction,
            resolution,
            budget,
            |nomination| match self.report(&nominated.network, nomination, &nominated.initial) {
                Ok(report) => report.outcome,
                Err(error) => {
                    failure.get_or_insert(error);
                    Verdict::NotFound(Box::new(SearchFailure::from_reason(
                        "invalid capacity study",
                    )))
                }
            },
        )
        .map_err(|error| Problem::input("capacity", error.to_string()))?;
        match failure {
            Some(error) => Err(error),
            None => Ok(result),
        }
    }

    pub fn aggregate_stamp(
        &self,
        network: &Network,
        boundaries: &impl Serialize,
    ) -> Result<ModelStamp> {
        let table = self.table.as_ref().map(|t| t.specification());
        ModelStamp::new(
            self.study.model,
            self.study.solver,
            fingerprint(network)?,
            fingerprint(&(
                boundaries,
                self.study.eos,
                self.study.composition,
                self.study.temperature,
                table,
                self.settings,
            ))?,
            self.table
                .as_ref()
                .map_or(EosEvaluation::Direct, |t| t.evaluation()),
        )
        .map_err(|err| Problem::input("solver_options", err.to_string()))
    }
}
