use std::{cmp::Ordering, collections::BinaryHeap};

use serde::{Deserialize, Serialize};

use super::{Dispatch, JOULES_PER_MWH, SupplyTransition, Validated, input, inside};
use crate::Result;

/// The same two ceilings apply to each ordering, including proposals rejected by the replay.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SearchBudget {
    pub transitions: usize,
    pub candidates: usize,
}

/// Both rules enumerate the same finite menus, using different priority orders.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchOrder {
    /// Follow the source rates that most closely balance the current period before backtracking.
    Reference,
    /// Explore accumulated estimated cost plus a lower estimate for remaining periods.
    CostGuided,
}

/// Work done by one search in the reduced model.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct SearchCoverage {
    pub transitions_examined: usize,
    pub candidates_returned: usize,
    pub exhausted: bool,
}

/// A path that meets the reduced stock, ramp and capacity constraints.
#[derive(Clone, Debug, Serialize)]
pub struct ReducedPlan {
    pub choices: Vec<usize>,
    pub closing_stock_kg: Vec<f64>,
    pub estimated_cost_eur: f64,
}

/// Bounded reduced-model candidates, in proposal order. This calculation alone cannot verify a network.
#[derive(Debug, Serialize)]
pub struct ReducedCase {
    pub coverage: SearchCoverage,
    pub candidates: Vec<ReducedPlan>,
}

/// Run either deterministic search on the given reduced case without hydraulic certification.
pub fn search_reduced(
    dispatch: &Dispatch,
    budget: SearchBudget,
    order: SearchOrder,
) -> Result<ReducedCase> {
    search(&Validated::new(dispatch)?, budget, order)
}

struct Entry {
    plan: ReducedPlan,
    estimate_eur: f64,
    reference_rank: Vec<usize>,
}

impl Ord for Entry {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .reference_rank
            .cmp(&self.reference_rank)
            .then_with(|| other.estimate_eur.total_cmp(&self.estimate_eur))
            // Prefer a complete or deeper prefix when the cost estimates tie.
            .then_with(|| self.plan.choices.len().cmp(&other.plan.choices.len()))
            .then_with(|| other.plan.choices.cmp(&self.plan.choices))
    }
}

impl PartialOrd for Entry {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Entry {}

fn remaining_cost(dispatch: &Dispatch) -> Result<Vec<f64>> {
    let mut remaining = vec![0.0; dispatch.periods.len() + 1];
    let fraction = match dispatch.transition {
        SupplyTransition::Held => 1.0,
        SupplyTransition::Linear => 0.5,
    };
    for (index, period) in dispatch.periods.iter().enumerate().rev() {
        let cost = period
            .choices
            .iter()
            .map(|choice| {
                let purchases = choice
                    .source_kg_s
                    .iter()
                    .zip(&period.offers)
                    .map(|(rate, offer)| (fraction * rate) * offer.eur_per_kg)
                    .sum::<f64>();
                period_cost(period, choice.estimated_electricity_w, purchases)
            })
            .min_by(f64::total_cmp)
            .expect("validated menu");
        remaining[index] = remaining[index + 1] + cost;
        if !remaining[index].is_finite() {
            return Err(input("le coût estimé dépasse la plage numérique"));
        }
    }
    Ok(remaining)
}

fn period_cost(period: &super::Period, electricity_w: f64, purchase_eur_s: f64) -> f64 {
    purchase_eur_s * period.seconds
        + (electricity_w / JOULES_PER_MWH) * period.seconds * period.electricity_eur_per_mwh
        + period.operating_cost_eur
}

fn advance(
    case: &Validated<'_>,
    plan: &ReducedPlan,
    choice_id: usize,
) -> Result<Option<(f64, f64)>> {
    let dispatch = case.dispatch;
    let index = plan.choices.len();
    let period = &dispatch.periods[index];
    let current = &period.choices[choice_id];
    let previous = plan
        .choices
        .last()
        .map_or(case.initial_rates.as_slice(), |&choice| {
            dispatch.periods[index - 1].choices[choice]
                .source_kg_s
                .as_slice()
        });
    let start = match dispatch.transition {
        SupplyTransition::Held => &current.source_kg_s,
        SupplyTransition::Linear => previous,
    };
    let end = &current.source_kg_s;
    if start
        .iter()
        .zip(end)
        .zip(&period.offers)
        .zip(&dispatch.sources)
        .any(|(((&a, &b), offer), source)| {
            a.max(b) > offer.maximum_kg_s
                || source
                    .ramp_kg_s_per_s
                    .is_some_and(|limit| (b - a).abs() / period.seconds > limit)
        })
    {
        return Ok(None);
    }

    let opening = plan
        .closing_stock_kg
        .last()
        .copied()
        .unwrap_or(dispatch.opening_stock_kg);
    let use_kg_s = period.delivery_kg_s.values().sum::<f64>() + current.estimated_fuel_kg_s;
    let net_start = start.iter().sum::<f64>() - use_kg_s;
    let net_end = end.iter().sum::<f64>() - use_kg_s;
    let closing = opening + (0.5 * net_start + 0.5 * net_end) * period.seconds;
    if !closing.is_finite() {
        return Err(input("le stock estimé dépasse la plage numérique"));
    }
    if !inside(closing, dispatch.operating_stock_kg)
        || (index + 1 == dispatch.periods.len() && !inside(closing, dispatch.terminal_stock_kg))
    {
        return Ok(None);
    }
    if net_start.signum() != net_end.signum() {
        let scale = net_start.abs().max(net_end.abs());
        let start = net_start.abs() / scale;
        let fraction = start / (start + net_end.abs() / scale);
        let turning_stock = opening + (0.5 * net_start) * (fraction * period.seconds);
        if !inside(turning_stock, dispatch.operating_stock_kg) {
            return Ok(None);
        }
    }
    let purchases = start
        .iter()
        .zip(end)
        .zip(&period.offers)
        .map(|((&a, &b), offer)| (0.5 * a + 0.5 * b) * offer.eur_per_kg)
        .sum::<f64>();
    let cost =
        plan.estimated_cost_eur + period_cost(period, current.estimated_electricity_w, purchases);
    if !cost.is_finite() {
        return Err(input("le coût estimé dépasse la plage numérique"));
    }
    Ok(Some((closing, cost)))
}

pub(super) fn search(
    case: &Validated<'_>,
    budget: SearchBudget,
    order: SearchOrder,
) -> Result<ReducedCase> {
    if budget.transitions == 0 || budget.candidates == 0 {
        return Err(input(
            "les deux plafonds de recherche doivent être strictement positifs",
        ));
    }
    let periods = &case.dispatch.periods;
    let guided = matches!(order, SearchOrder::CostGuided);
    let remaining = remaining_cost(case.dispatch)?;
    let mut frontier = BinaryHeap::from([Entry {
        plan: ReducedPlan {
            choices: Vec::new(),
            closing_stock_kg: Vec::new(),
            estimated_cost_eur: 0.0,
        },
        estimate_eur: remaining[0],
        reference_rank: Vec::new(),
    }]);
    let mut candidates = Vec::new();
    let mut transitions = 0;
    let mut truncated = false;

    while let Some(entry) = frontier.pop() {
        let index = entry.plan.choices.len();
        if index == periods.len() {
            if candidates.len() == budget.candidates {
                truncated = true;
                break;
            }
            candidates.push(entry.plan);
            continue;
        }
        if candidates.len() == budget.candidates {
            truncated = true;
            break;
        }
        let period = &periods[index];
        let choices = period
            .locked_choice
            .map_or(0..period.choices.len(), |id| id..id + 1);
        let opening = entry
            .plan
            .closing_stock_kg
            .last()
            .copied()
            .unwrap_or(case.dispatch.opening_stock_kg);
        let mut children = Vec::new();
        for choice in choices {
            if transitions == budget.transitions {
                truncated = true;
                break;
            }
            transitions += 1;
            if let Some((stock, cost)) = advance(case, &entry.plan, choice)? {
                children.push((choice, stock, cost));
            }
        }
        if !guided {
            children.sort_by(|a, b| {
                (a.1 - opening)
                    .abs()
                    .total_cmp(&(b.1 - opening).abs())
                    .then_with(|| a.0.cmp(&b.0))
            });
        }
        for (rank, (choice, stock, cost)) in children.into_iter().enumerate() {
            let mut plan = entry.plan.clone();
            plan.choices.push(choice);
            plan.closing_stock_kg.push(stock);
            plan.estimated_cost_eur = cost;
            let mut reference_rank = entry.reference_rank.clone();
            if !guided {
                reference_rank.push(rank);
            }
            let estimate_eur = cost + remaining[index + 1];
            if !estimate_eur.is_finite() {
                return Err(input("le coût estimé dépasse la plage numérique"));
            }
            frontier.push(Entry {
                plan,
                estimate_eur,
                reference_rank,
            });
        }
    }
    Ok(ReducedCase {
        coverage: SearchCoverage {
            transitions_examined: transitions,
            candidates_returned: candidates.len(),
            exhausted: !truncated,
        },
        candidates,
    })
}
