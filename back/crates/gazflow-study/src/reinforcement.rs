//! Comparison of passive pipe reinforcement plans with stationary hydraulic replay.
use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::{
    network::{Bounds, Network, SimulationConditions},
    nova::{
        capacity::SearchFailure,
        contingency::{self, Outage},
        reinforcement::{GraphCapacity, pipe_capacity},
        verify::{self, NominatedBoundary, Nomination, Reject, Tolerance, VerifiedPoint},
    },
    result::{EosEvaluation, ModelStamp},
    steady::SteadyConfig,
    units::{MassFlow, Pressure},
};
use serde::Serialize;

use crate::{Result, Study, StudyError as Problem, fingerprint};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Horizon {
    pub year: u16,
    pub demand_kg_s: f64,
    pub reserve_fraction: f64,
}

pub struct Comparison<'a> {
    pub entry: &'a str,
    pub exit: &'a str,
    pub entry_pressure_pa_abs: Pressure,
    pub horizons: &'a [Horizon],
    /// Evaluate nominal operation and loss of each listed pipe, one at a time.
    pub outages: &'a BTreeSet<String>,
    pub discount_rate: f64,
    /// Number of descending, evenly spaced positive trial rates per case.
    pub replay_budget: u16,
    pub tolerance: Tolerance,
}

pub struct Design<'a> {
    pub id: &'a str,
    pub reinforcement: Option<Upgrade<'a>>,
    /// Cash paid at each study horizon, declared in EUR of that year.
    pub operating_costs_eur: BTreeMap<u16, f64>,
}

pub struct Upgrade<'a> {
    pub network: &'a Network,
    pub year: u16,
    pub investment_eur: f64,
}

#[derive(Debug, Serialize)]
pub struct DesignResult {
    pub id: String,
    pub discounted_investment_eur: f64,
    pub discounted_operating_cost_eur: f64,
    pub present_cost_eur: f64,
    pub horizons: Vec<HorizonResult>,
}

#[derive(Debug, Serialize)]
pub struct HorizonResult {
    pub horizon: Horizon,
    pub required_with_reserve_kg_s: f64,
    pub cases: Vec<AvailabilityResult>,
    /// Worst demand shortfall among nominal operation and the named contingencies.
    pub firm_unserved: Unserved,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Unserved {
    pub minimum_kg_s: f64,
    pub maximum_kg_s: f64,
}

#[derive(Debug, Serialize)]
pub struct AvailabilityResult {
    pub outage_pipe: Option<String>,
    pub graph: GraphCapacity,
    pub verified_delivery_kg_s: Option<f64>,
    pub witness: Option<Box<VerifiedPoint>>,
    pub failed_replays: Vec<FailedReplay>,
    pub unserved: Unserved,
    pub reserve_margin_verified_kg_s: Option<f64>,
    pub reserve_margin_upper_kg_s: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct FailedReplay {
    pub requested_kg_s: f64,
    pub failure: SearchFailure,
}

/// Evaluate all designs on the same horizons, outlet, pressure and contingency set.
/// The result states verified service and independent graph bounds. A rejected
/// hydraulic replay supplies diagnostic evidence, with no claim of infeasibility.
pub fn compare(
    study: &Study,
    base: &Network,
    comparison: &Comparison<'_>,
    designs: &[Design<'_>],
) -> Result<Vec<DesignResult>> {
    comparison.validate()?;
    if designs.is_empty()
        || designs
            .iter()
            .map(|design| design.id)
            .collect::<BTreeSet<_>>()
            .len()
            != designs.len()
    {
        return Err(Problem::input(
            "designs",
            "des variantes identifiées et distinctes sont requises",
        ));
    }
    let eos = study.engine()?;
    let config = study.config(eos.as_ref());
    let mut assessments = Vec::new();
    for design in designs {
        let (investment, operating) = comparison.costs(design)?;
        if let Some(upgrade) = &design.reinforcement {
            if base.nodes != upgrade.network.nodes
                || base.gas_sources != upgrade.network.gas_sources
            {
                return Err(Problem::input(
                    "reinforcement",
                    "les nœuds, leurs limites et les gaz aux sources restent communs",
                ));
            }
            if base.elements.iter().any(|old| {
                upgrade
                    .network
                    .elements
                    .iter()
                    .find(|new| new.link().id == old.link().id)
                    .is_some_and(|new| pipe_pressure_limit(old) != pipe_pressure_limit(new))
            }) {
                return Err(Problem::input(
                    "reinforcement",
                    "les limites de pression des conduites existantes restent communes",
                ));
            }
        }
        let mut horizons = Vec::new();
        for &horizon in comparison.horizons {
            let network = design
                .reinforcement
                .as_ref()
                .filter(|upgrade| horizon.year >= upgrade.year)
                .map_or(base, |upgrade| upgrade.network);
            let mut cases = Vec::new();
            for outage in std::iter::once(None).chain(comparison.outages.iter().map(Some)) {
                let active = Hydraulics {
                    study,
                    network,
                    config: &config,
                    comparison,
                };
                cases.push(active.evaluate(horizon, outage)?);
            }
            let firm_unserved = cases.iter().fold(Unserved::default(), |mut worst, case| {
                worst.minimum_kg_s = worst.minimum_kg_s.max(case.unserved.minimum_kg_s);
                worst.maximum_kg_s = worst.maximum_kg_s.max(case.unserved.maximum_kg_s);
                worst
            });
            horizons.push(HorizonResult {
                horizon,
                required_with_reserve_kg_s: horizon.required(),
                cases,
                firm_unserved,
            });
        }
        assessments.push(DesignResult {
            id: design.id.to_owned(),
            discounted_investment_eur: investment,
            discounted_operating_cost_eur: operating,
            present_cost_eur: investment + operating,
            horizons,
        });
    }
    Ok(assessments)
}

fn pipe_pressure_limit(element: &gazflow_core::network::Element) -> Option<Pressure> {
    match element {
        gazflow_core::network::Element::Pipe {
            pressure_max_pa_abs,
            ..
        } => *pressure_max_pa_abs,
        _ => None,
    }
}

impl Horizon {
    fn required(self) -> f64 {
        self.demand_kg_s * (1.0 + self.reserve_fraction)
    }
}

fn nonnegative(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

impl Comparison<'_> {
    fn validate(&self) -> Result<()> {
        if self.horizons.is_empty()
            || self
                .horizons
                .windows(2)
                .any(|pair| pair[0].year >= pair[1].year)
            || self.horizons.iter().any(|horizon| {
                !nonnegative(horizon.demand_kg_s)
                    || !nonnegative(horizon.reserve_fraction)
                    || !nonnegative(horizon.required())
            })
            || !nonnegative(self.discount_rate)
            || self.replay_budget == 0
            || ![
                self.tolerance.mass_kg_s,
                self.tolerance.pressure_pa,
                self.tolerance.replay_relative,
            ]
            .into_iter()
            .all(|value| value.is_finite() && value > 0.0)
        {
            return Err(Problem::input(
                "comparison",
                "horizons, réserves, actualisation, budget ou tolérances invalides",
            ));
        }
        Ok(())
    }

    fn costs(&self, design: &Design<'_>) -> Result<(f64, f64)> {
        let discount = |year: u16, cost: f64| {
            let factor = (1.0 + self.discount_rate).powi(i32::from(year));
            if !nonnegative(cost) || !factor.is_finite() {
                return Err(Problem::input(
                    "cost",
                    "coût ou actualisation non représentable",
                ));
            }
            Ok(cost / factor)
        };
        if design.id.trim().is_empty() || design.operating_costs_eur.len() != self.horizons.len() {
            return Err(Problem::input(
                "design",
                "identifiant et coût d’exploitation requis à chaque horizon",
            ));
        }
        let mut operating = 0.0;
        for horizon in self.horizons {
            let cost = design
                .operating_costs_eur
                .get(&horizon.year)
                .ok_or_else(|| {
                    Problem::input(
                        "operating_costs_eur",
                        format!("année {} absente", horizon.year),
                    )
                })?;
            operating += discount(horizon.year, *cost)?;
        }
        let investment = if let Some(upgrade) = &design.reinforcement {
            if upgrade.year > self.horizons.last().expect("nonempty horizons").year {
                return Err(Problem::input(
                    "reinforcement",
                    "mise en service après le dernier horizon",
                ));
            }
            discount(upgrade.year, upgrade.investment_eur)?
        } else {
            0.0
        };
        if !(operating + investment).is_finite() {
            return Err(Problem::input("cost", "coût total non représentable"));
        }
        Ok((investment, operating))
    }
}

struct Hydraulics<'a> {
    study: &'a Study,
    network: &'a Network,
    config: &'a SteadyConfig<'a>,
    comparison: &'a Comparison<'a>,
}

impl Hydraulics<'_> {
    fn evaluate(&self, horizon: Horizon, outage: Option<&String>) -> Result<AvailabilityResult> {
        let unavailable = outage.into_iter().cloned().collect();
        let graph = pipe_capacity(
            self.network,
            self.comparison.entry,
            self.comparison.exit,
            &unavailable,
        )
        .map_err(|why| Problem::input("capacity_graph", why.to_string()))?;
        let upper = graph.upper_kg_s();
        let target = horizon.required();
        let top = upper.map_or(target, |bound| bound.min(target));
        let mut failed_replays = Vec::new();
        let mut witness = None;
        let mut verified_delivery_kg_s = None;
        if top > 0.0 {
            for step in (1..=self.comparison.replay_budget).rev() {
                let rate = top * (f64::from(step) / f64::from(self.comparison.replay_budget));
                match self.replay(rate, outage)? {
                    Ok(point) => {
                        verified_delivery_kg_s = Some(
                            -point.boundaries()[self.comparison.exit].delivered_injection_kg_s,
                        );
                        witness = Some(Box::new(point));
                        break;
                    }
                    Err(rejection) => failed_replays.push(FailedReplay {
                        requested_kg_s: rate,
                        failure: SearchFailure::from_replay(rejection),
                    }),
                }
            }
        }
        let unserved = |delivery: f64| (horizon.demand_kg_s - delivery).max(0.0);
        Ok(AvailabilityResult {
            outage_pipe: outage.cloned(),
            graph,
            verified_delivery_kg_s,
            witness,
            failed_replays,
            unserved: Unserved {
                minimum_kg_s: upper.map_or(0.0, unserved),
                maximum_kg_s: unserved(verified_delivery_kg_s.unwrap_or(0.0)),
            },
            reserve_margin_verified_kg_s: verified_delivery_kg_s.map(|value| value - target),
            reserve_margin_upper_kg_s: upper.map(|value| value - target),
        })
    }

    fn replay(
        &self,
        rate: f64,
        outage: Option<&String>,
    ) -> Result<std::result::Result<VerifiedPoint, Reject>> {
        let mass = |value| MassFlow::from_kg_per_second(value).map_err(Problem::internal);
        let source = self.comparison.entry;
        let sink = self.comparison.exit;
        let draw = mass(-rate)?;
        let supply = mass(rate)?;
        let boundary = |flow| NominatedBoundary {
            injection_kg_s: Bounds {
                min: Some(flow),
                max: Some(flow),
            },
            pressure_pa_abs: Bounds::default(),
        };
        let nomination = Nomination {
            anchor_id: source.into(),
            boundaries: [
                (source.into(), boundary(supply)),
                (sink.into(), boundary(draw)),
            ]
            .into(),
        };
        let conditions = SimulationConditions {
            pressure_pa_abs: [(source.into(), self.comparison.entry_pressure_pa_abs)].into(),
            mass_injection_kg_s: [(sink.into(), draw)].into(),
            ..Default::default()
        };
        let unavailable = outage
            .map(|id| {
                contingency::prepare(
                    self.network,
                    &nomination,
                    &conditions,
                    &Outage::Pipe { id: id.clone() },
                )
                .map_err(|why| Problem::input("outage", why))
            })
            .transpose()?;
        let (network, nomination, conditions) = unavailable
            .as_ref()
            .map_or((self.network, &nomination, &conditions), |study| {
                (&study.network, &study.nomination, &study.conditions)
            });
        let stamp = ModelStamp::new(
            self.study.model,
            self.study.solver,
            fingerprint(network)?,
            fingerprint(&(nomination, conditions, self.study.explicit_input()))?,
            EosEvaluation::Direct,
        )
        .map_err(Problem::internal)?;

        Ok(verify::solve_and_verify(
            network,
            nomination,
            conditions,
            self.config,
            stamp,
            self.comparison.tolerance,
        ))
    }
}
