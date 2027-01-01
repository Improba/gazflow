use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use gazflow_core::{
    elements::station::law::StationMode,
    network::{Bounds, Element, Network, NodeKind},
    result::{Fingerprint, ModelStamp, SolveStatus},
    transient::{TimedSample, UnresolvedEventInterval, balance::CoverageStatus},
    units::{MassFlow, Pressure},
};
use serde::{Deserialize, Serialize};

use super::{
    Dispatch, JOULES_PER_MWH, SupplyTransition, Validated, input, nonnegative,
    search::{ReducedCase, ReducedPlan, SearchBudget, SearchCoverage, SearchOrder, search},
    service::{self, PeriodDelivery},
};
use crate::{PreparedTransient, Result, TransientInput, fingerprint};

/// Verification tolerances in SI. Stock bounds are checked without these tolerances.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReplayLimits {
    pub pressure_pa: f64,
    pub mass_flow_kg_s: f64,
    pub mass_balance_kg: f64,
    /// Separate budget for the discrepancy between the scheduled integral and simulated storage.
    pub scheduled_mass_difference_kg: f64,
}

/// A comparison of deterministic candidates and their respective hydraulic replays.
#[derive(Debug, Serialize)]
pub struct PlanComparison {
    pub budget: SearchBudget,
    pub limits: ReplayLimits,
    pub frozen_until_s: f64,
    pub reference: SearchRun,
    pub cost_guided: SearchRun,
    pub comparison: Option<Comparison>,
}

/// Work ledger for one ordering. `selected` is an index into `attempts`.
#[derive(Debug, Serialize)]
pub struct SearchRun {
    pub coverage: SearchCoverage,
    pub attempts: Vec<ReplayAttempt>,
    pub selected: Option<usize>,
}

/// Economic comparison of the selected plans, when both are verified.
#[derive(Debug, Serialize)]
pub struct Comparison {
    pub frozen_prefix_matches: bool,
    pub terminal_stock_difference_kg: f64,
    /// Suppressed unless service, history and terminal inventory are comparable.
    pub savings_eur: Option<f64>,
    /// The reason for withholding a price difference between two hydraulic witnesses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub non_comparable_reason: Option<String>,
}

/// Product of one detailed run and its assessment. Numerical convergence alone is insufficient.
#[derive(Debug, Serialize)]
pub struct ReplayAttempt {
    pub plan: ReducedPlan,
    pub stamp: ModelStamp,
    pub status: ReplayStatus,
    pub solver_status: SolveStatus,
    pub reason: Option<String>,
    pub evidence: HydraulicEvidence,
}

/// No status is a certificate of global optimality or impossibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReplayStatus {
    Verified,
    Rejected,
    Incomplete,
}

/// A signed operating margin and the location of its worst numerical observation.
#[derive(Clone, Debug, Serialize)]
pub struct Margin {
    pub object: String,
    pub time_s: f64,
    pub value_si: f64,
}

/// Cash spend over the horizon. Fuel is included in purchased gas and is not billed a second time.
#[derive(Debug, Serialize)]
pub struct CashCost {
    pub purchased_kg: BTreeMap<String, f64>,
    pub purchases_eur: f64,
    pub electricity_eur: f64,
    pub operating_cost_eur: f64,
    pub total_eur: f64,
}

/// Observations from the model, including coverage and the economic basis of the decision.
#[derive(Debug, Default, Serialize)]
pub struct HydraulicEvidence {
    pub accepted_steps: usize,
    pub last_accepted_time_s: Option<f64>,
    pub frozen_prefix_steps: usize,
    pub frozen_prefix_sha256: Option<Fingerprint>,
    pub opening_stock_kg: Option<f64>,
    pub last_accepted_stock_kg: Option<f64>,
    pub terminal_stock_kg: Option<f64>,
    pub terminal_minimum_margin_kg: Option<f64>,
    pub operating_stock_margin_kg: Option<Margin>,
    pub pressure_margin_pa: Option<Margin>,
    pub flow_margin_kg_s: Option<Margin>,
    pub capacity_margin_kg_s: Option<Margin>,
    pub ramp_margin_kg_s_per_s: Option<Margin>,
    pub station_margin_normalized: Option<Margin>,
    pub outage_observations: usize,
    pub max_outage_flow_kg_s: f64,
    pub max_boundary_error_kg_s: f64,
    pub unresolved_events: Vec<UnresolvedEventInterval>,
    pub absolute_balance_error_kg: Option<f64>,
    pub fuel_kg: f64,
    pub electricity_j: f64,
    /// Nominated totals, available only after metered mass and nodal checks.
    pub delivered_kg: Option<BTreeMap<String, f64>>,
    /// Accepted hydraulic quadrature by customer for each completed period.
    pub deliveries: Vec<PeriodDelivery>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_unavailable: Option<String>,
    pub scheduled_mass_balance_difference_kg: Option<f64>,
    pub cost: Option<CashCost>,
}

/// Run both deterministic searches and independently replay every proposal on the same network.
/// The transient template supplies the starting state, solver and fixed commands. The dispatch
/// supplies the entire horizon's signed mass boundary profiles and declared device outages.
pub fn compare_plans(
    network: Arc<Network>,
    template: &TransientInput,
    dispatch: &Dispatch,
    budget: SearchBudget,
    limits: ReplayLimits,
) -> Result<PlanComparison> {
    compare(
        network, template, dispatch, budget, limits,
        #[cfg(feature = "c12-prefix")]
        None,
    )
}

pub(super) fn compare(
    network: Arc<Network>,
    template: &TransientInput,
    dispatch: &Dispatch,
    budget: SearchBudget,
    limits: ReplayLimits,
    #[cfg(feature = "c12-prefix")] experiment: Option<&super::prefix::Family>,
) -> Result<PlanComparison> {
    let case = Validated::new(dispatch)?;
    if dispatch.transition != SupplyTransition::Linear {
        return Err(input(
            "le rejeu exige des rampes continues entre les consignes d’achat",
        ));
    }
    if ![
        limits.pressure_pa,
        limits.mass_flow_kg_s,
        limits.mass_balance_kg,
        limits.scheduled_mass_difference_kg,
    ]
    .into_iter()
    .all(nonnegative)
    {
        return Err(input("tolérances de vérification invalides"));
    }
    network.validate()?;
    let schedule = ReplaySchedule::new(&case, &network, template)?;
    #[cfg(feature = "c12-prefix")]
    let schedule = ReplaySchedule { experiment, ..schedule };
    let run = |order| {
        verify_search(
            search(&case, budget, order)?,
            &network,
            template,
            &case,
            &schedule,
            limits,
        )
    };
    let reference = run(SearchOrder::Reference)?;
    let cost_guided = run(SearchOrder::CostGuided)?;
    let comparison = reference.selected.zip(cost_guided.selected).map(|(a, b)| {
        let a = &reference.attempts[a].evidence;
        let b = &cost_guided.attempts[b].evidence;
        service::compare(a, b, case.cut != 0, limits.mass_balance_kg)
    });
    Ok(PlanComparison {
        budget,
        limits,
        frozen_until_s: case.times[case.cut],
        reference,
        cost_guided,
        comparison,
    })
}

struct ReplaySchedule<'a> {
    #[cfg(feature = "c12-prefix")]
    experiment: Option<&'a super::prefix::Family>,
    held: BTreeMap<String, Vec<(f64, f64)>>,
    availability: Vec<(f64, &'a str, bool)>,
    delivered_kg: BTreeMap<String, f64>,
    initial_pressure_margin: Option<Margin>,
}

impl<'a> ReplaySchedule<'a> {
    fn new(case: &Validated<'a>, network: &Network, template: &TransientInput) -> Result<Self> {
        let periods = &case.dispatch.periods;
        let node_kind: BTreeMap<_, _> = network
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node.kind))
            .collect();
        let mut initial_rates = BTreeMap::new();
        for source in &case.dispatch.sources {
            if node_kind.get(source.node_id.as_str()) != Some(&NodeKind::Entry) {
                return Err(input(format!(
                    "le point d’achat {} doit être une entrée du réseau",
                    source.node_id
                )));
            }
            initial_rates.insert(source.node_id.clone(), source.initial_kg_s);
        }
        let mut held = BTreeMap::new();
        let mut delivered_kg = BTreeMap::new();
        for (id, rate) in &periods[0].delivery_kg_s {
            if node_kind.get(id.as_str()) != Some(&NodeKind::Exit) {
                return Err(input(format!(
                    "la livraison {id} doit être une sortie du réseau"
                )));
            }
            initial_rates.insert(id.clone(), -*rate);
            held.insert(
                id.clone(),
                periods
                    .iter()
                    .zip(&case.times)
                    .map(|(p, t)| (*t, -p.delivery_kg_s[id]))
                    .collect(),
            );
            let delivered = periods
                .iter()
                .map(|p| p.delivery_kg_s[id] * p.seconds)
                .sum::<f64>();
            if !delivered.is_finite() {
                return Err(input("la masse livrée dépasse la plage numérique"));
            }
            delivered_kg.insert(id.clone(), delivered);
        }
        let targets: BTreeSet<_> = periods
            .iter()
            .flat_map(|p| p.unavailable_elements.iter().map(String::as_str))
            .collect();
        let devices: BTreeSet<_> = network
            .elements
            .iter()
            .filter(|e| !matches!(e, Element::Pipe { .. }))
            .map(|e| e.link().id.as_str())
            .collect();
        if let Some(id) = targets.difference(&devices).next() {
            return Err(input(format!(
                "indisponibilité sur {id}: un organe distinct de la conduite est requis"
            )));
        }
        let initial_pressures = template.dispatch_template(
            *case.times.last().expect("validated duration"),
            &initial_rates,
            &targets,
        )?;
        let mut initial_pressure_margin = None;
        for node in &network.nodes {
            let pressure = initial_pressures
                .get(&node.id)
                .ok_or_else(|| input(format!("pression initiale absente pour {}", node.id)))?;
            observe_margin(
                &mut initial_pressure_margin,
                &node.id,
                0.0,
                bound_margin(
                    &node.pressure_bounds_pa_abs,
                    pressure.pascals(),
                    Pressure::pascals,
                ),
            );
        }
        let mut availability = Vec::new();
        let mut previous = BTreeSet::new();
        for (period, &time) in periods.iter().zip(&case.times) {
            let current: BTreeSet<_> = period
                .unavailable_elements
                .iter()
                .map(String::as_str)
                .collect();
            availability.extend(previous.difference(&current).map(|&id| (time, id, true)));
            availability.extend(current.difference(&previous).map(|&id| (time, id, false)));
            previous = current;
        }
        Ok(Self {
            held,
            availability,
            delivered_kg,
            initial_pressure_margin,
            #[cfg(feature = "c12-prefix")]
            experiment: None,
        })
    }
}

fn verify_search(
    proposed: ReducedCase,
    network: &Arc<Network>,
    template: &TransientInput,
    case: &Validated<'_>,
    schedule: &ReplaySchedule<'_>,
    limits: ReplayLimits,
) -> Result<SearchRun> {
    let mut attempts = Vec::new();
    for plan in proposed.candidates {
        attempts.push(replay(network, template, case, schedule, plan, limits)?);
    }
    let selected = attempts
        .iter()
        .enumerate()
        .filter(|(_, attempt)| attempt.status == ReplayStatus::Verified)
        .min_by(|(ai, a), (bi, b)| {
            a.evidence
                .cost
                .as_ref()
                .expect("verified cost")
                .total_eur
                .total_cmp(&b.evidence.cost.as_ref().expect("verified cost").total_eur)
                .then_with(|| ai.cmp(bi))
        })
        .map(|(index, _)| index);
    Ok(SearchRun {
        coverage: proposed.coverage,
        attempts,
        selected,
    })
}

fn replay(
    network: &Arc<Network>,
    template: &TransientInput,
    case: &Validated<'_>,
    schedule: &ReplaySchedule<'_>,
    plan: ReducedPlan,
    limits: ReplayLimits,
) -> Result<ReplayAttempt> {
    let choices: Vec<_> = case
        .dispatch
        .periods
        .iter()
        .zip(&plan.choices)
        .map(|(period, &id)| &period.choices[id])
        .collect();
    let linear = case
        .dispatch
        .sources
        .iter()
        .enumerate()
        .map(|(index, source)| {
            let rates = std::iter::once(source.initial_kg_s)
                .chain(choices.iter().map(|choice| choice.source_kg_s[index]));
            (
                source.node_id.clone(),
                case.times.iter().copied().zip(rates).collect(),
            )
        })
        .collect();
    let request =
        template.with_dispatch_schedule(linear, schedule.held.clone(), &schedule.availability)?;
    let prepared = PreparedTransient::prepare(Arc::clone(network), request)?;
    let stamp = prepared.stamp().clone();
    let mut observer = Observer::default();
    observer.evidence.pressure_margin_pa = schedule.initial_pressure_margin.clone();
    if let Some(margin) = &schedule.initial_pressure_margin {
        check(
            &mut observer.failure,
            margin.value_si >= -limits.pressure_pa,
            || format!("pression initiale hors bornes à {}", margin.object),
        );
    }
    let mut observation = Ok(());
    #[cfg(feature = "c12-prefix")]
    let mut trace = super::prefix::Trace::default();
    let execution = prepared.run_tracked(
        true,
        #[cfg(feature = "c12-prefix")]
        schedule.experiment.map(|family| &family.session),
        |sample, _, _, _diagnostics, _balance| {
            observation = observer.observe(network, case, &plan, sample, limits);
            #[cfg(feature = "c12-prefix")]
            if schedule.experiment.is_some() && observation.is_ok() {
                observation = trace.accept(case.times[case.cut], sample, _diagnostics, _balance);
            }
            observation.is_ok()
        },
    )?;
    observation?;
    let execution = execution.expect("observer only stops on error");
    #[cfg(feature = "c12-prefix")]
    if let Some(family) = schedule.experiment {
        family.record(trace, &execution)?;
    }
    let mut evidence = observer.evidence;
    evidence.absolute_balance_error_kg = execution
        .summary
        .as_ref()
        .filter(|summary| summary.residual.coverage.status() == CoverageStatus::Complete)
        .and_then(|summary| summary.residual.absolute_kg);
    evidence.unresolved_events = execution
        .conditional_monitoring
        .map_or_else(Vec::new, |monitoring| monitoring.unresolved_intervals);
    let complete = execution.status == SolveStatus::Converged
        && evidence.last_accepted_time_s == case.times.last().copied()
        && observer.breaks_observed == case.dispatch.periods.len();
    if !complete {
        return Ok(ReplayAttempt {
            plan,
            stamp,
            status: ReplayStatus::Incomplete,
            solver_status: execution.status,
            reason: execution
                .reason
                .or_else(|| Some("couverture transitoire incomplète".into())),
            evidence,
        });
    }
    let mut reason = observer.failure;
    if prepared.study().quality.is_some() || prepared.study().thermal.is_some() {
        evidence.service_unavailable = Some(
            "service énergétique et qualité par client non certifiés par le bilan massique".into(),
        );
    }
    let opening = evidence.opening_stock_kg.expect("covered initial stock");
    let terminal = evidence
        .last_accepted_stock_kg
        .expect("covered terminal stock");
    evidence.terminal_stock_kg = Some(terminal);
    let closing_range = case.dispatch.terminal_stock_kg;
    let closing_margin = terminal - closing_range.min_kg.max(opening);
    evidence.terminal_minimum_margin_kg = Some(closing_margin);
    check(
        &mut reason,
        (opening - case.dispatch.opening_stock_kg).abs() <= limits.mass_balance_kg,
        || "stock initial déclaré différent du rejeu".into(),
    );
    check(
        &mut reason,
        closing_margin >= 0.0 && terminal <= closing_range.max_kg,
        || "stock terminal hors cible ou inférieur au stock initial".into(),
    );
    check(
        &mut reason,
        evidence
            .absolute_balance_error_kg
            .is_some_and(|error| error <= limits.mass_balance_kg),
        || "défaut de bilan massique cumulé".into(),
    );
    check(&mut reason, evidence.unresolved_events.is_empty(), || {
        "surveillance d’événement conditionnel non résolue".into()
    });
    if let Some(index) = observer.unpriced_station {
        check(&mut reason, false, || {
            format!("énergie d’entraînement indisponible pour {index}")
        });
    } else {
        let cost = cash_cost(case, &plan, observer.electricity_eur)?;
        let purchased = cost.purchased_kg.values().sum::<f64>();
        let delivered = schedule.delivered_kg.values().sum::<f64>();
        let difference = purchased - delivered - evidence.fuel_kg - (terminal - opening);
        if !difference.is_finite() {
            return Err(input(
                "le rapprochement massique dépasse la plage numérique",
            ));
        }
        evidence.scheduled_mass_balance_difference_kg = Some(difference);
        check(&mut reason, difference.abs() <= limits.scheduled_mass_difference_kg, || {
            "écart entre le calendrier de livraison et le bilan de stock".into()
        });
        evidence.cost = Some(cost);
    }
    if !observer.boundary_missing && evidence.max_boundary_error_kg_s <= limits.mass_flow_kg_s
        && observer.delivery_failure.is_none()
        && evidence.deliveries.iter().all(|row| row.measured_kg.is_some())
    {
        evidence.delivered_kg = Some(schedule.delivered_kg.clone());
    }
    reason = reason.or(observer.delivery_failure);
    let status = if reason.is_none() {
        ReplayStatus::Verified
    } else {
        ReplayStatus::Rejected
    };
    Ok(ReplayAttempt {
        plan,
        stamp,
        status,
        solver_status: execution.status,
        reason,
        evidence,
    })
}

fn cash_cost(case: &Validated<'_>, plan: &ReducedPlan, electricity_eur: f64) -> Result<CashCost> {
    let mut purchased_kg = BTreeMap::new();
    let mut purchases_eur = 0.0;
    for (index, source) in case.dispatch.sources.iter().enumerate() {
        let mut previous = source.initial_kg_s;
        let mut source_mass = 0.0;
        for (period, &choice) in case.dispatch.periods.iter().zip(&plan.choices) {
            let end = period.choices[choice].source_kg_s[index];
            let mass = (0.5 * previous + 0.5 * end) * period.seconds;
            source_mass += mass;
            purchases_eur += mass * period.offers[index].eur_per_kg;
            previous = end;
        }
        purchased_kg.insert(source.node_id.clone(), source_mass);
    }
    let operating_cost_eur: f64 = case
        .dispatch
        .periods
        .iter()
        .map(|period| period.operating_cost_eur)
        .sum();
    let total_eur = purchases_eur + electricity_eur + operating_cost_eur;
    if !total_eur.is_finite() || purchased_kg.values().any(|mass| !mass.is_finite()) {
        return Err(input(
            "le coût ou la masse des achats dépasse la plage numérique",
        ));
    }
    Ok(CashCost {
        purchased_kg,
        purchases_eur,
        electricity_eur,
        operating_cost_eur,
        total_eur,
    })
}

#[derive(Default)]
struct Observer {
    evidence: HydraulicEvidence,
    failure: Option<String>,
    unpriced_station: Option<String>,
    electricity_eur: f64,
    boundary_missing: bool,
    breaks_observed: usize,
    deliveries: service::Ledger,
    delivery_failure: Option<String>,
}

fn check(failure: &mut Option<String>, satisfied: bool, message: impl FnOnce() -> String) {
    if !satisfied && failure.is_none() {
        *failure = Some(message());
    }
}

pub(super) fn observe_margin(slot: &mut Option<Margin>, object: &str, time_s: f64, value_si: f64) {
    if value_si.is_finite() && slot.as_ref().is_none_or(|old| value_si < old.value_si) {
        *slot = Some(Margin {
            object: object.to_owned(),
            time_s,
            value_si,
        });
    }
}

pub(super) fn bound_margin<T: Copy>(bounds: &Bounds<T>, value: f64, convert: fn(T) -> f64) -> f64 {
    let lower = bounds
        .min
        .map(convert)
        .map_or(f64::INFINITY, |lower| value - lower);
    let upper = bounds
        .max
        .map(convert)
        .map_or(f64::INFINITY, |upper| upper - value);
    lower.min(upper)
}

impl Observer {
    fn observe(
        &mut self,
        network: &Network,
        case: &Validated<'_>,
        plan: &ReducedPlan,
        sample: &TimedSample,
        limits: ReplayLimits,
    ) -> Result<()> {
        let time = sample.time_s;
        let previous_time = self.evidence.last_accepted_time_s.unwrap_or(0.0);
        let seconds = time - previous_time;
        let evidence = &mut self.evidence;
        let dispatch = case.dispatch;
        let index = self.breaks_observed;
        let period = &dispatch.periods[index];
        let start = case.times[index];
        let end = case.times[index + 1];
        check(
            &mut self.failure,
            sample.detailed && time <= end && seconds > 0.0,
            || format!("couverture détaillée manquante à {time} s"),
        );
        self.deliveries.observe(period, sample.values.exit_mass_kg.as_ref());
        if time == end {
            self.deliveries.close(
                start..end, period, limits.mass_balance_kg, evidence, &mut self.delivery_failure,
            );
            self.breaks_observed += 1;
        }
        evidence.accepted_steps += 1;
        evidence.last_accepted_time_s = Some(time);
        if time <= case.times[case.cut] {
            evidence.frozen_prefix_sha256 = Some(fingerprint(&(
                &evidence.frozen_prefix_sha256,
                time,
                &sample.values.state,
            ))?);
            evidence.frozen_prefix_steps += 1;
        }
        let values = &sample.values;
        let opening = *evidence
            .opening_stock_kg
            .get_or_insert(values.linepack_kg - values.linepack_change_kg);
        evidence.last_accepted_stock_kg = Some(values.linepack_kg);
        for (when, stock) in [(0.0, opening), (time, values.linepack_kg)] {
            let bounds = dispatch.operating_stock_kg;
            let margin = (stock - bounds.min_kg).min(bounds.max_kg - stock);
            observe_margin(
                &mut evidence.operating_stock_margin_kg,
                "linepack",
                when,
                margin,
            );
            check(
                &mut self.failure,
                stock.is_finite() && margin >= 0.0,
                || format!("stock hors bornes à {when} s"),
            );
        }
        let mut rates = BTreeMap::new();
        let fraction = (time - start) / (end - start);
        for (number, source) in dispatch.sources.iter().enumerate() {
            let initial = if index == 0 {
                source.initial_kg_s
            } else {
                dispatch.periods[index - 1].choices[plan.choices[index - 1]].source_kg_s[number]
            };
            let current = period.choices[plan.choices[index]].source_kg_s[number];
            let prescribed = (1.0 - fraction) * initial + fraction * current;
            if let Some(limit) = source.ramp_kg_s_per_s {
                let margin = limit - (current - initial).abs() / (end - start);
                observe_margin(
                    &mut evidence.ramp_margin_kg_s_per_s,
                    &source.node_id,
                    time,
                    margin,
                );
                check(&mut self.failure, margin >= 0.0, || {
                    format!("rampe d’achat dépassée pour {} à {time} s", source.node_id)
                });
            }
            rates.insert(source.node_id.as_str(), prescribed);
            let actual = values
                .hydraulics
                .net_injection_kg_s
                .get(&source.node_id)
                .copied()
                .unwrap_or(f64::NAN);
            let margin = period.offers[number].maximum_kg_s - actual;
            observe_margin(
                &mut evidence.capacity_margin_kg_s,
                &source.node_id,
                time,
                margin,
            );
            check(
                &mut self.failure,
                actual.is_finite()
                    && actual >= -limits.mass_flow_kg_s
                    && margin >= -limits.mass_flow_kg_s,
                || {
                    format!(
                        "capacité d’achat dépassée pour {} à {time} s",
                        source.node_id
                    )
                },
            );
        }
        rates.extend(
            period
                .delivery_kg_s
                .iter()
                .map(|(id, rate)| (id.as_str(), -*rate)),
        );
        for node in &network.nodes {
            let id = &node.id;
            let pressure = values
                .state
                .pressure_pa_abs
                .get(id)
                .copied()
                .unwrap_or(f64::NAN);
            let flow = values
                .hydraulics
                .net_injection_kg_s
                .get(id)
                .copied()
                .unwrap_or(f64::NAN);
            let discrepancy = (flow - rates.get(id.as_str()).copied().unwrap_or(0.0)).abs();
            if discrepancy.is_finite() {
                evidence.max_boundary_error_kg_s =
                    evidence.max_boundary_error_kg_s.max(discrepancy);
            } else {
                self.boundary_missing = true;
            }
            check(
                &mut self.failure,
                discrepancy <= limits.mass_flow_kg_s,
                || format!("nomination non servie ou mouvement non tarifé à {id}, {time} s"),
            );
            let pressure_margin =
                bound_margin(&node.pressure_bounds_pa_abs, pressure, Pressure::pascals);
            let flow_margin =
                bound_margin(&node.mass_flow_bounds_kg_s, flow, MassFlow::kg_per_second);
            observe_margin(&mut evidence.pressure_margin_pa, id, time, pressure_margin);
            observe_margin(&mut evidence.flow_margin_kg_s, id, time, flow_margin);
            check(
                &mut self.failure,
                pressure.is_finite() && pressure_margin >= -limits.pressure_pa,
                || format!("pression hors bornes à {id}, {time} s"),
            );
            check(
                &mut self.failure,
                flow.is_finite() && flow_margin >= -limits.mass_flow_kg_s,
                || format!("débit de frontière hors bornes à {id}, {time} s"),
            );
        }
        let mut electrical_w = 0.0;
        let mut fuel_kg_s = 0.0;
        for element in &network.elements {
            let link = element.link();
            let id = &link.id;
            let unavailable = period.unavailable_elements.contains(id);
            let flow = values
                .hydraulics
                .mass_flow_kg_s
                .get(id)
                .copied()
                .unwrap_or(f64::NAN);
            if unavailable {
                evidence.outage_observations += 1;
                evidence.max_outage_flow_kg_s = evidence.max_outage_flow_kg_s.max(flow.abs());
                check(
                    &mut self.failure,
                    flow.abs() <= limits.mass_flow_kg_s,
                    || format!("débit non nul sur {id} indisponible à {time} s"),
                );
            }
            let mut verify_flow = |flow: f64| {
                let margin =
                    bound_margin(&link.mass_flow_bounds_kg_s, flow, MassFlow::kg_per_second);
                observe_margin(&mut evidence.flow_margin_kg_s, id, time, margin);
                check(
                    &mut self.failure,
                    flow.is_finite() && (unavailable || margin >= -limits.mass_flow_kg_s),
                    || format!("débit d’ouvrage hors bornes à {id}, {time} s"),
                );
            };
            verify_flow(flow);
            if let Some(points) = values.state.pipes.get(id) {
                for point in points {
                    verify_flow(point.mass_flow_kg_s);
                }
            }
            if let Some(station) = values.hydraulics.compressor_stations.get(id) {
                check(
                    &mut self.failure,
                    station.violated_limits.is_empty()
                        && station.mode != StationMode::OutsideEnvelope,
                    || format!("limite de station violée à {id}, {time} s"),
                );
                for margin in &station.margins {
                    observe_margin(
                        &mut evidence.station_margin_normalized,
                        id,
                        time,
                        margin.value_si / margin.scale_si,
                    );
                }
                if (matches!(
                    station.mode,
                    StationMode::Compression | StationMode::Recycling
                ) && station.drives.is_empty())
                    || !nonnegative(station.fuel_kg_s)
                    || station
                        .drives
                        .iter()
                        .any(|drive| !nonnegative(drive.electrical_input_w))
                {
                    self.unpriced_station.get_or_insert_with(|| id.clone());
                }
                electrical_w += station
                    .drives
                    .iter()
                    .map(|drive| drive.electrical_input_w)
                    .sum::<f64>();
                fuel_kg_s += station.fuel_kg_s;
            } else if matches!(element, Element::CompressorStation { .. }) && !unavailable {
                self.unpriced_station.get_or_insert_with(|| id.clone());
            }
        }
        evidence.fuel_kg += fuel_kg_s * seconds;
        evidence.electricity_j += electrical_w * seconds;
        self.electricity_eur +=
            (electrical_w / JOULES_PER_MWH) * seconds * period.electricity_eur_per_mwh;
        if ![
            evidence.fuel_kg,
            evidence.electricity_j,
            self.electricity_eur,
        ]
        .into_iter()
        .all(nonnegative)
        {
            return Err(input("l’intégrale d’énergie dépasse la plage numérique"));
        }
        Ok(())
    }
}
