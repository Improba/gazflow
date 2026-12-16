use std::{collections::BTreeMap, sync::Arc};

use axum::{
    Json,
    extract::{State as RouteState, rejection::JsonRejection},
};
use gazflow_core::{
    gas::{
        eos::EosSpecification,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Bounds, Network, NodeKind, SimulationConditions},
    nova::{
        capacity::{self, SearchFailure, Verdict},
        enumerate::Alternative,
        nlp::NlpOptions,
        search::{self, SearchReport, StudyOptions},
        verify::{FuelAllowance, Margin, NominatedBoundary, Nomination},
    },
    result::{EosEvaluation, ModelStamp},
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_io::v2::gaslib::{self, FlowDensities, ReadOptions};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(super) mod outages;

use super::{
    Problem, Result, Runtime, State,
    archive::Run,
    blocking,
    network::{NetworkDocument, fingerprint, gaslib11_nomination_profile},
    steady::{SteadyResponse, Study, StudyInput, UNITS},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NovaRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    nomination: NominationInput,
    search: SearchInput,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CapacityRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    nomination: NominationInput,
    search: SearchInput,
    exit_id: String,
    maximum_fraction: f64,
    fraction_resolution: Option<f64>,
    evaluation_budget: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ComparisonRequest {
    network_id: String,
    #[serde(flatten)]
    study: StudyInput,
    first: NominationInput,
    second: NominationInput,
    search: SearchInput,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NominationInput {
    verification_pressure_node: Option<String>,
    verification_initial_pressure_pa_abs: Option<Pressure>,
    verification_fixed_pressure_pa_abs: Option<Pressure>,
    outlet_flow_multiplier: Option<f64>,
    boundaries: Option<BTreeMap<String, BoundaryInput>>,
    nomination_id: Option<String>,
    gaslib_scn: Option<ScnInput>,
    #[serde(default)]
    controls: SimulationConditions,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScnInput {
    xml: String,
    atmosphere_pa_abs: Pressure,
    #[serde(default)]
    flow_densities: FlowDensities,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BoundaryInput {
    mass_injection_kg_s: Option<MassFlow>,
    min_mass_injection_kg_s: Option<MassFlow>,
    max_mass_injection_kg_s: Option<MassFlow>,
    pressure_min_pa_abs: Option<Pressure>,
    pressure_max_pa_abs: Option<Pressure>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SearchInput {
    seed: u64,
    max_starts: u32,
    max_configurations: usize,
    mass_tolerance_kg_s: f64,
    #[serde(default)]
    fuel: FuelAllowance,
    #[serde(default)]
    alternatives: BTreeMap<String, Vec<Alternative>>,
    table_pressure_pa_abs: Option<[Pressure; 2]>,
    table_temperature_k: Option<[Temperature; 2]>,
}

struct NominatedStudy {
    network: Network,
    nomination: Nomination,
    initial: SimulationConditions,
    reference_pressure: PressureReference,
    outlet_flow_multiplier: f64,
    controls_source: &'static str,
}

#[derive(Serialize)]
struct PressureReference {
    node_id: String,
    initial_pressure_pa_abs: Pressure,
    fixed_pressure_pa_abs: Option<Pressure>,
    source: &'static str,
}

pub(super) async fn validate(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<NovaRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = request?;
    let study = Study::new(request.study)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        let nominated = request.nomination.prepare(&state, &document)?;
        let search = PreparedSearch::new(&state, &study, &request.search)?;
        let report = search.report(
            &nominated.network,
            &nominated.nomination,
            &nominated.initial,
        )?;
        publish_report(
            &state,
            &request.network_id,
            &nominated,
            &search,
            &request.search,
            report,
        )
    })
    .await
}

pub(super) async fn estimate_capacity(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<CapacityRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = request?;
    let study = Study::new(request.study)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        let nominated = request.nomination.prepare(&state, &document)?;
        if !nominated.network.nodes.iter().any(|node| node.id == request.exit_id && node.kind == NodeKind::Exit) {
            return Err(Problem::input("exit_id", "nœud de sortie absent").with_object(request.exit_id));
        }
        let search = PreparedSearch::new(&state, &study, &request.search)?;
        let resolution = request.fraction_resolution.unwrap_or(0.01);
        let budget = request.evaluation_budget.unwrap_or(12);
        let mut failure = None;
        let trials = capacity::capacity(
            &nominated.nomination, &request.exit_id, request.maximum_fraction, resolution, budget,
            |nomination| match search.report(&nominated.network, nomination, &nominated.initial) {
                Ok(report) => report.outcome,
                Err(error) => {
                    if failure.is_none() { failure = Some(error); }
                    Verdict::NotFound(Box::new(SearchFailure::from_reason("invalid capacity study")))
                }
            },
        ).map_err(|error| Problem::input("capacity", error.to_string()))?;
        if let Some(error) = failure { return Err(error); }
        let mut outcomes = Vec::with_capacity(trials.trials.len());
        for trial in trials.trials {
            outcomes.push(json!({
                "fraction": trial.fraction,
                "outcome": publish_verdict(&state, &request.network_id, &nominated.nomination.anchor_id, trial.outcome)?,
            }));
        }
        let run_id = state.run_id("capacity");
        let body = json!({
            "run_id": run_id, "status": "completed", "units": UNITS,
            "model_stamp": search.aggregate_stamp(&nominated.network, &(&nominated.nomination, &nominated.initial,
                request.maximum_fraction, resolution, budget, &request.exit_id))?,
            "exit_id": request.exit_id,
            "verified_fraction": trials.verified_fraction,
            "first_proven_infeasible_fraction": trials.first_proven_infeasible_fraction,
            "capacity_status": trials.status,
            "trials": outcomes,
        });
        state.publish(Run::study(request.network_id, run_id, "capacity", body))
    }).await
}

pub(super) async fn compare(
    RouteState(state): RouteState<State>,
    request: std::result::Result<Json<ComparisonRequest>, JsonRejection>,
) -> Result<Json<Value>> {
    let Json(request) = request?;
    let study = Study::new(request.study)?;
    let permit = Arc::clone(&state.simulation_slots)
        .acquire_owned()
        .await
        .map_err(Problem::internal)?;
    blocking(move || {
        let _permit = permit;
        let document = state.network(&request.network_id)?;
        let first = request.first.prepare(&state, &document)?;
        let second = request.second.prepare(&state, &document)?;
        let search = PreparedSearch::new(&state, &study, &request.search)?;
        let first_report = search.report(&first.network, &first.nomination, &first.initial)?;
        let second_report = search.report(&second.network, &second.nomination, &second.initial)?;
        let stamp = search.aggregate_stamp(
            &document.network,
            &(
                fingerprint(&first.network)?,
                &first.nomination,
                &first.initial,
                fingerprint(&second.network)?,
                &second.nomination,
                &second.initial,
            ),
        )?;
        let first = publish_report(
            &state,
            &request.network_id,
            &first,
            &search,
            &request.search,
            first_report,
        )?
        .0;
        let second = publish_report(
            &state,
            &request.network_id,
            &second,
            &search,
            &request.search,
            second_report,
        )?
        .0;
        let run_id = state.run_id("comparison");
        let body = json!({
            "run_id": run_id, "status": "completed", "units": UNITS,
            "model_stamp": stamp, "first": first, "second": second,
        });
        state.publish(Run::study(request.network_id, run_id, "comparison", body))
    })
    .await
}

impl NominationInput {
    fn prepare(self, state: &Runtime, document: &NetworkDocument) -> Result<NominatedStudy> {
        let demo_profile = self
            .nomination_id
            .as_deref()
            .is_some_and(|id| gaslib11_nomination_profile(&document.network_id, id));
        let (anchor, pressure, source) = match (
            self.verification_pressure_node,
            self.verification_initial_pressure_pa_abs,
        ) {
            (Some(anchor), Some(pressure)) => (anchor, pressure, "request"),
            (None, None) if demo_profile => (
                "entry01".to_owned(),
                Pressure::from_pascals(6_000_000.0).expect("positive demo pressure"),
                "gaslib11_nomination_profile",
            ),
            _ => {
                return Err(Problem::input(
                    "nomination.verification_initial_pressure_pa_abs",
                    "indiquer le nœud et la pression absolue initiale de recherche",
                ));
            }
        };
        let multiplier = self.outlet_flow_multiplier.unwrap_or(1.0);
        if !multiplier.is_finite() || multiplier < 0.0 {
            return Err(Problem::input(
                "nomination.outlet_flow_multiplier",
                "le coefficient de soutirage doit être fini et positif ou nul",
            ));
        }
        if !self.controls.pressure_pa_abs.is_empty() {
            return Err(Problem::input(
                "nomination.controls.pressure_pa_abs",
                "indiquer la pression initiale avec verification_initial_pressure_pa_abs et les bornes contractuelles dans la nomination",
            ));
        }
        let (network, mut nomination) = match (self.boundaries, self.nomination_id, self.gaslib_scn)
        {
            (Some(inputs), None, None) => {
                let boundaries = inputs
                    .into_iter()
                    .map(|(id, input)| input.resolve(&id).map(|bound| (id, bound)))
                    .collect::<Result<_>>()?;
                let nomination = Nomination {
                    anchor_id: anchor.clone(),
                    boundaries,
                };
                (document.network.as_ref().clone(), nomination)
            }
            (None, Some(id), None) => {
                let record = state.nomination(document, &id)?;
                record
                    .nomination
                    .to_nova_study(&document.network, &record.densities, &anchor)?
            }
            (None, None, Some(scn)) => {
                let nomination = gaslib::parse_nomination_with_options(
                    &scn.xml,
                    ReadOptions {
                        gauge_atmosphere: scn.atmosphere_pa_abs,
                    },
                )?;
                nomination.to_nova_study(&document.network, &scn.flow_densities, &anchor)?
            }
            _ => {
                return Err(Problem::input(
                    "nomination",
                    "fournir boundaries, nomination_id ou gaslib_scn",
                ));
            }
        };
        if !nomination.boundaries.contains_key(&anchor) {
            return Err(Problem::input(
                "nomination.verification_pressure_node",
                "le nœud de référence doit être nominé",
            )
            .with_object(anchor));
        }
        let node_kind: BTreeMap<_, _> = network
            .nodes
            .iter()
            .map(|node| (&node.id, node.kind))
            .collect();
        for (id, boundary) in &mut nomination.boundaries {
            match node_kind.get(id) {
                Some(NodeKind::Entry) => {}
                Some(NodeKind::Exit) => {
                    let scaled = |value: MassFlow| -> Result<MassFlow> {
                        let value = value.kg_per_second();
                        MassFlow::from_kg_per_second(if value < 0.0 {
                            value * multiplier
                        } else {
                            value
                        })
                        .map_err(|error| {
                            Problem::input("nomination.outlet_flow_multiplier", error.to_string())
                                .with_object(id.clone())
                        })
                    };
                    let bounds = &mut boundary.injection_kg_s;
                    bounds.min = bounds.min.map(scaled).transpose()?;
                    bounds.max = bounds.max.map(scaled).transpose()?;
                }
                _ => {
                    return Err(Problem::input(
                        "nomination.boundaries",
                        "le nœud est absent ou intérieur",
                    )
                    .with_object(id.clone()));
                }
            }
        }
        if let Some(fixed) = self.verification_fixed_pressure_pa_abs {
            let bounds = &mut nomination
                .boundaries
                .get_mut(&anchor)
                .expect("nominated anchor")
                .pressure_pa_abs;
            if bounds.min.is_some_and(|min| fixed < min)
                || bounds.max.is_some_and(|max| fixed > max)
            {
                return Err(Problem::input(
                    "nomination.verification_fixed_pressure_pa_abs",
                    "pression prescrite hors des bornes de la nomination",
                )
                .with_object(anchor));
            }
            *bounds = Bounds {
                min: Some(fixed),
                max: Some(fixed),
            };
        }
        let mut initial = self.controls;
        let controls_source = if demo_profile && initial.stations.is_empty() {
            #[derive(Deserialize)]
            struct Profile {
                conditions: SimulationConditions,
            }
            const PROFILE: &str = include_str!(
                "../../../../../../docs/science/validation/stations/gaslib11-service.json"
            );
            let profile: Profile = serde_json::from_str(PROFILE).map_err(Problem::internal)?;
            initial.stations = profile.conditions.stations;
            "gaslib11_service_profile"
        } else {
            "request"
        };
        for (id, boundary) in &nomination.boundaries {
            if *id != anchor
                && let (Some(min), Some(max)) =
                    (boundary.injection_kg_s.min, boundary.injection_kg_s.max)
                && min == max
            {
                initial.mass_injection_kg_s.entry(id.clone()).or_insert(min);
            }
        }
        initial.pressure_pa_abs.insert(anchor.clone(), pressure);
        Ok(NominatedStudy {
            network,
            nomination,
            initial,
            outlet_flow_multiplier: multiplier,
            controls_source,
            reference_pressure: PressureReference {
                node_id: anchor,
                initial_pressure_pa_abs: pressure,
                fixed_pressure_pa_abs: self.verification_fixed_pressure_pa_abs,
                source,
            },
        })
    }
}

impl BoundaryInput {
    fn resolve(self, id: &str) -> Result<NominatedBoundary> {
        let injection_kg_s = match (
            self.mass_injection_kg_s,
            self.min_mass_injection_kg_s,
            self.max_mass_injection_kg_s,
        ) {
            (Some(flow), None, None) => Bounds {
                min: Some(flow),
                max: Some(flow),
            },
            (None, min, max) if min.is_some() || max.is_some() => {
                if min
                    .zip(max)
                    .is_some_and(|(lo, hi)| lo.kg_per_second() > hi.kg_per_second())
                {
                    return Err(Problem::input(
                        "nomination.boundaries",
                        "borne de débit minimale supérieure à la borne maximale",
                    )
                    .with_object(id.to_owned()));
                }
                Bounds { min, max }
            }
            _ => {
                return Err(Problem::input(
                    "nomination.boundaries",
                    "indiquer un débit fixe signé ou un intervalle de débit signé",
                )
                .with_object(id.to_owned()));
            }
        };
        let pressure_pa_abs = Bounds {
            min: self.pressure_min_pa_abs,
            max: self.pressure_max_pa_abs,
        };
        if pressure_pa_abs
            .min
            .zip(pressure_pa_abs.max)
            .is_some_and(|(lo, hi)| lo > hi)
        {
            return Err(Problem::input(
                "nomination.boundaries",
                "borne de pression minimale supérieure à la borne maximale",
            )
            .with_object(id.to_owned()));
        }
        Ok(NominatedBoundary {
            injection_kg_s,
            pressure_pa_abs,
        })
    }
}

fn table(
    state: &Runtime,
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
        state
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

struct PreparedSearch<'a> {
    study: &'a Study,
    settings: &'a SearchInput,
    eos: Box<dyn gazflow_core::gas::eos::Eos + Sync>,
    table: Option<Arc<GasTable>>,
}

impl<'a> PreparedSearch<'a> {
    fn new(state: &Runtime, study: &'a Study, settings: &'a SearchInput) -> Result<Self> {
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
        let table = table(state, study, settings, eos.as_ref())?;
        Ok(Self {
            study,
            settings,
            eos,
            table,
        })
    }

    fn report(
        &self,
        network: &Network,
        nomination: &Nomination,
        initial: &SimulationConditions,
    ) -> Result<SearchReport> {
        self.report_with(network, nomination, initial, &self.settings.alternatives)
    }

    /// Same search with explicit decision groups, for studies whose equipment set changed.
    fn report_with(
        &self,
        network: &Network,
        nomination: &Nomination,
        initial: &SimulationConditions,
        alternatives: &BTreeMap<String, Vec<Alternative>>,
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
        let defaults = NlpOptions::default();
        let optimizer = NlpOptions {
            seed: self.settings.seed,
            starts: self.settings.max_starts,
            fuel: self.settings.fuel,
            tolerance: gazflow_core::nova::verify::Tolerance {
                mass_kg_s: self.settings.mass_tolerance_kg_s,
                ..defaults.tolerance
            },
            ..defaults
        };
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

    fn aggregate_stamp(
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

fn margin(margin: &Margin) -> Value {
    json!({
        "object": margin.object,
        "quantity": margin.quantity,
        "unit": margin.unit,
        "bound": margin.side,
        "margin": margin.value_si,
        "tolerance_si": margin.tolerance_si,
    })
}

fn publish_report(
    state: &Runtime,
    network_id: &str,
    nominated: &NominatedStudy,
    search: &PreparedSearch,
    settings: &SearchInput,
    report: SearchReport,
) -> Result<Json<Value>> {
    let SearchReport {
        nomination,
        optimizer,
        configuration_budget,
        outcome,
        examined,
        discovery_budget,
        discovery_truncated,
        nonlinear_attempts,
        untested_ranked_configurations,
        conflicting_combinations,
        configurations_remaining,
        attempts,
        verified_choices,
        optimization_stamp,
        phase_two_objective_si,
        phase_two_solver_status,
        replay_references,
        out_of_service,
    } = report;
    let optimization_stamp = optimization_stamp.or_else(|| match &outcome {
        Verdict::NotFound(failure) => failure
            .best_phase_one
            .as_ref()
            .map(|point| point.model_stamp.clone()),
        _ => None,
    });
    let stamp = match &optimization_stamp {
        Some(stamp) => stamp.clone(),
        None => search.aggregate_stamp(
            &nominated.network,
            &(&nominated.nomination, &nominated.initial),
        )?,
    };
    let outcome = publish_verdict(state, network_id, &nominated.nomination.anchor_id, outcome)?;
    let run_id = state.run_id("nova");
    let body = json!({
        "run_id": run_id,
        "status": "completed",
        "model_stamp": stamp,
        "units": UNITS,
        "outcome": outcome,
        "nomination": nomination,
        "reference_pressure": nominated.reference_pressure,
        "initial_controls": nominated.initial,
        "initial_controls_source": nominated.controls_source,
        "outlet_flow_multiplier": nominated.outlet_flow_multiplier,
        "search": {
            "options": settings,
            "optimizer": optimizer,
            "configuration_budget": configuration_budget,
            "examined": examined,
            "discovery_budget": discovery_budget,
            "discovery_truncated": discovery_truncated,
            "nonlinear_attempts": nonlinear_attempts,
            "untested_ranked_configurations": untested_ranked_configurations,
            "conflicting_combinations": conflicting_combinations,
            "configurations_remaining": configurations_remaining,
            "attempts": attempts,
            "verified_choices": verified_choices,
            "optimization_stamp": optimization_stamp,
            "phase_two_objective_si": phase_two_objective_si,
            "phase_two_solver_status": phase_two_solver_status,
            "replay_references": replay_references,
            "out_of_service": out_of_service,
        },
    });
    state.publish(Run::study(network_id.to_owned(), run_id, "nova", body))
}

fn publish_verdict(
    state: &Runtime,
    network_id: &str,
    anchor: &str,
    outcome: Verdict,
) -> Result<Value> {
    Ok(match outcome {
        Verdict::Feasible(point) => {
            let replay_run_id = state.run_id("steady");
            let _ = state.publish(Run::steady(
                network_id.to_owned(),
                SteadyResponse::new(replay_run_id.clone(), Ok(point.replay().clone())),
            ))?;
            let boundaries: BTreeMap<_, _> = point
                .boundaries()
                .iter()
                .map(|(id, outcome)| {
                    let bounds = outcome.nominated_injection_kg_s;
                    let fixed = bounds
                        .min
                        .zip(bounds.max)
                        .filter(|(min, max)| min == max)
                        .map(|(min, _)| min);
                    (
                        id,
                        json!({
                            "nominated_mass_injection_kg_s": fixed,
                            "nominated_injection_bounds_kg_s": bounds,
                            "delivered_mass_injection_kg_s": outcome.delivered_injection_kg_s,
                            "pressure_pa_abs": outcome.pressure_pa_abs,
                            "pressure_anchor": outcome.pressure_anchor,
                        }),
                    )
                })
                .collect();
            json!({
                "verdict": "feasible",
                "replay_run_id": replay_run_id,
                "pressure_anchor": anchor,
                "boundaries": boundaries,
                "margins": point.margins().iter().map(margin).collect::<Vec<_>>(),
                "fuel": point.fuel(),
                "replay_references": point.replay_references(),
                "out_of_service": point.out_of_service(),
                "replay_controls": point.controls(),
            })
        }
        Verdict::NotFound(failure) => json!({
            "verdict": "not_found",
            "search_diagnostics": failure.diagnostics,
            "violations": failure.violations.iter().map(margin).collect::<Vec<_>>(),
            "best_phase_one": failure.best_phase_one,
            "hydraulic_error": failure.hydraulic_error,
        }),
        Verdict::Infeasible(proof) => json!({
            "verdict": "infeasible",
            "proof_kind": proof.kind(),
            "objects": proof.objects(),
            "reason": proof.reason(),
        }),
    })
}
