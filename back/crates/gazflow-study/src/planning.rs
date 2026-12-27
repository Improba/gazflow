//! Bounded multi-period scheduling with an independent transient verification step.

pub mod pilotage;
#[cfg(feature = "c12-prefix")]
pub mod prefix;
pub mod regimes;
mod replay;
mod search;
mod service;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{Result, StudyError, cost::JOULES_PER_MWH};

pub use replay::{
    CashCost, Comparison, HydraulicEvidence, Margin, PlanComparison, ReplayAttempt, ReplayLimits,
    ReplayStatus, SearchRun, compare_plans,
};
pub use search::{
    ReducedCase, ReducedPlan, SearchBudget, SearchCoverage, SearchOrder, search_reduced,
};
pub use service::PeriodDelivery;

/// Shared initial state, offers, and discrete decision menus, in chronological order.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Dispatch {
    pub opening_stock_kg: f64,
    pub operating_stock_kg: StockRange,
    pub terminal_stock_kg: StockRange,
    pub sources: Vec<Source>,
    pub periods: Vec<Period>,
    pub transition: SupplyTransition,
}

/// Closed inventory range. The terminal lower bound cannot be below opening stock.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StockRange {
    pub min_kg: f64,
    pub max_kg: f64,
}

/// Initial source rate and optional symmetric physical ramp limit.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub node_id: String,
    pub initial_kg_s: f64,
    pub ramp_kg_s_per_s: Option<f64>,
}

/// Held rates are supported by the reduced test model. A replay uses continuous ramps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplyTransition {
    Held,
    Linear,
}

/// A period's nominations and capacity apply throughout its duration, including ramps.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Period {
    pub seconds: f64,
    /// Positive mass withdrawals by delivery node. The same nodes are named in every period.
    pub delivery_kg_s: BTreeMap<String, f64>,
    pub offers: Vec<Offer>,
    pub choices: Vec<Choice>,
    /// An index in `choices`. Locked periods must form a prefix of the horizon.
    pub locked_choice: Option<usize>,
    /// These devices are closed for the whole period. Stocked pipes cannot be closed directly.
    #[serde(default)]
    pub unavailable_elements: BTreeSet<String>,
    pub electricity_eur_per_mwh: f64,
    pub operating_cost_eur: f64,
}

/// Capacity and purchase price for one source. A capacity of zero expresses an outage.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub maximum_kg_s: f64,
    pub eur_per_kg: f64,
}

/// Rates follow `sources` order. Energy estimates only guide the search.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub source_kg_s: Vec<f64>,
    pub estimated_fuel_kg_s: f64,
    pub estimated_electricity_w: f64,
}

fn nonnegative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn input(reason: impl Into<String>) -> StudyError {
    StudyError::input("dispatch", reason)
}

fn inside(value: f64, range: StockRange) -> bool {
    value.is_finite() && (range.min_kg..=range.max_kg).contains(&value)
}

struct Validated<'a> {
    dispatch: &'a Dispatch,
    initial_rates: Vec<f64>,
    /// Starts with zero; each subsequent entry ends a period.
    times: Vec<f64>,
    cut: usize,
}

impl<'a> Validated<'a> {
    fn new(dispatch: &'a Dispatch) -> Result<Self> {
        let Dispatch {
            opening_stock_kg,
            operating_stock_kg,
            terminal_stock_kg,
            sources,
            periods,
            transition,
        } = dispatch;
        if !nonnegative(operating_stock_kg.min_kg)
            || !operating_stock_kg.max_kg.is_finite()
            || !inside(*opening_stock_kg, *operating_stock_kg)
            || !inside(terminal_stock_kg.min_kg, *operating_stock_kg)
            || !inside(terminal_stock_kg.max_kg, *operating_stock_kg)
            || terminal_stock_kg.min_kg < *opening_stock_kg
            || terminal_stock_kg.max_kg < terminal_stock_kg.min_kg
        {
            return Err(input(
                "bornes de stock incohérentes ou vidange terminale autorisée",
            ));
        }
        if sources.is_empty() || periods.is_empty() {
            return Err(input("au moins une source et un créneau sont requis"));
        }
        let mut ids = BTreeSet::new();
        for source in sources {
            if source.node_id.trim().is_empty()
                || !ids.insert(source.node_id.as_str())
                || !nonnegative(source.initial_kg_s)
                || source
                    .ramp_kg_s_per_s
                    .is_some_and(|rate| !nonnegative(rate))
                || (*transition == SupplyTransition::Held && source.ramp_kg_s_per_s.is_some())
            {
                return Err(input("source dupliquée, débit ou rampe non admissible"));
            }
        }
        let deliveries: Vec<_> = periods[0].delivery_kg_s.keys().collect();
        if deliveries.is_empty()
            || deliveries
                .iter()
                .any(|id| id.trim().is_empty() || ids.contains(id.as_str()))
        {
            return Err(input(
                "les livraisons sont requises et distinctes des sources",
            ));
        }
        let mut times = vec![0.0];
        let mut cut = 0;
        for (index, period) in periods.iter().enumerate() {
            let end = times[index] + period.seconds;
            if !nonnegative(period.seconds)
                || !end.is_finite()
                || end <= times[index]
                || !period.delivery_kg_s.keys().eq(deliveries.iter().copied())
                || period
                    .delivery_kg_s
                    .values()
                    .any(|rate| !nonnegative(*rate))
                || period.offers.len() != sources.len()
                || period
                    .offers
                    .iter()
                    .any(|offer| !nonnegative(offer.maximum_kg_s) || !nonnegative(offer.eur_per_kg))
                || period.choices.is_empty()
                || !nonnegative(period.electricity_eur_per_mwh)
                || !nonnegative(period.operating_cost_eur)
            {
                return Err(input(format!(
                    "créneau {index} incomplet ou valeur non valide"
                )));
            }
            for choice in &period.choices {
                if choice.source_kg_s.len() != sources.len()
                    || choice.source_kg_s.iter().any(|rate| !nonnegative(*rate))
                    || !nonnegative(choice.estimated_fuel_kg_s)
                    || !nonnegative(choice.estimated_electricity_w)
                {
                    return Err(input(format!(
                        "menu de décisions invalide au créneau {index}"
                    )));
                }
            }
            if let Some(choice) = period.locked_choice {
                if cut != index || choice >= period.choices.len() {
                    return Err(input(
                        "les décisions gelées doivent former un préfixe valide",
                    ));
                }
                cut += 1;
            }
            times.push(end);
        }
        Ok(Self {
            dispatch,
            initial_rates: sources.iter().map(|source| source.initial_kg_s).collect(),
            times,
            cut,
        })
    }
}
