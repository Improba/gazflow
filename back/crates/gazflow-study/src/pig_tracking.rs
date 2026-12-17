//! Offline kinematics of a point pig at prescribed speed on an immutable network.
//! No hydraulic coupling or inference of equipment passability.

use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::network::{Element, Link, Network};
use serde::{Deserialize, Serialize};

use crate::StudyError;

/// Speed relative to the launched itinerary. A change of sign reverses motion.
/// The first interval starts at zero and the remaining intervals are contiguous.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpeedInterval {
    pub until_s: f64,
    pub speed_m_s: f64,
}

/// Exact evidence of the outgoing pipe at departure from a junction.
/// A visit in the opposite direction requires its own observation.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BranchObservation {
    pub time_s: f64,
    pub node: String,
    pub incoming_pipe: String,
    pub outgoing_pipe: String,
}

/// The intended receiver is a stopping condition, never a routing hint.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackingPlan {
    pub launch_node: String,
    pub first_pipe: String,
    pub receiver_node: String,
    pub speeds: Vec<SpeedInterval>,
    #[serde(default)]
    pub observations: Vec<BranchObservation>,
}

/// A speed boundary or node crossing. Offset is measured from the pipe's
/// declared origin, while total distance includes all backtracking.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Position {
    pub time_s: f64,
    pub pipe: String,
    pub offset_m: f64,
    pub distance_m: f64,
    pub node: Option<String>,
}

/// The position remains known through the final reported instant only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Outcome {
    Received,
    Horizon,
    DeadEnd,
    Ambiguous {
        candidates: Vec<String>,
    },
    Unsupported {
        element: String,
    },
    /// A second traversal in the same direction without an intervening reversal.
    Cycle,
}

/// Chronological trajectory and zero-based indices of the actual routing evidence.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Track {
    pub positions: Vec<Position>,
    pub used_observations: Vec<usize>,
    pub outcome: Outcome,
}

type Junctions<'a> = BTreeMap<&'a str, BTreeMap<&'a str, &'a Element>>;

fn topology<'a>(network: &'a Network, plan: &TrackingPlan) -> Result<Junctions<'a>, StudyError> {
    network.validate()?;
    let mut junctions = Junctions::new();
    for element in &network.elements {
        let link = element.link();
        for end in [&link.from, &link.to] {
            junctions.entry(end).or_default().insert(&link.id, element);
        }
    }
    if plan.receiver_node == plan.launch_node
        || !junctions.contains_key(plan.receiver_node.as_str())
    {
        return Err(StudyError::input(
            "receiver_node",
            "expected a distinct receiver in the network",
        ));
    }
    let mut horizon = 0.0;
    let mut launched = false;
    for interval in &plan.speeds {
        if !interval.until_s.is_finite()
            || interval.until_s <= horizon
            || !interval.speed_m_s.is_finite()
        {
            return Err(StudyError::input(
                "speeds",
                "expected strictly increasing finite ends and finite speeds",
            ));
        }
        if !launched && interval.speed_m_s < 0.0 {
            return Err(StudyError::input(
                "speeds",
                "the first movement must enter the launch pipe",
            ));
        }
        launched |= interval.speed_m_s > 0.0;
        horizon = interval.until_s;
    }
    if plan.speeds.is_empty() {
        return Err(StudyError::input("speeds", "missing time horizon"));
    }
    let mut last = 0.0;
    for obs in &plan.observations {
        let incident_pipe = |id: &str| {
            matches!(
                junctions
                    .get(obs.node.as_str())
                    .and_then(|edges| edges.get(id)),
                Some(Element::Pipe { .. })
            )
        };
        let valid_passage = last < obs.time_s
            && obs.time_s <= horizon
            && obs.incoming_pipe != obs.outgoing_pipe
            && incident_pipe(&obs.incoming_pipe)
            && incident_pipe(&obs.outgoing_pipe);
        if !valid_passage {
            return Err(StudyError::input(
                "observations",
                "expected chronological passages between distinct incident pipes",
            )
            .with_object(obs.node.clone()));
        }
        last = obs.time_s;
    }
    Ok(junctions)
}

struct Cursor<'a> {
    link: &'a Link,
    length: f64,
    forward: bool,
    position: Position,
}

impl<'a> Cursor<'a> {
    fn enter(
        element: &'a Element,
        node: &str,
        time_s: f64,
        distance_m: f64,
    ) -> Result<Self, Outcome> {
        let Element::Pipe { link, length_m, .. } = element else {
            return Err(Outcome::Unsupported {
                element: element.link().id.clone(),
            });
        };
        let forward = link.from == node;
        let length = length_m.metres();
        Ok(Self {
            link,
            length,
            forward,
            position: Position {
                time_s,
                distance_m,
                pipe: link.id.clone(),
                offset_m: if forward { 0.0 } else { length },
                node: Some(node.to_owned()),
            },
        })
    }

    fn remaining(&self) -> f64 {
        if self.forward {
            self.length - self.position.offset_m
        } else {
            self.position.offset_m
        }
    }

    // Consume only the part of this interval up to the next physical endpoint.
    fn advance(&mut self, until: f64, speed: f64) -> Result<(), StudyError> {
        let remaining = self.remaining();
        let p = &mut self.position;
        let crossing = p.time_s + remaining / speed;
        let precision =
            || StudyError::input("speeds", "time or distance outside numerical resolution");
        if crossing <= p.time_s {
            return Err(precision());
        }
        let distance = if crossing <= until {
            p.time_s = crossing;
            p.node = Some(if self.forward {
                self.link.to.clone()
            } else {
                self.link.from.clone()
            });
            p.offset_m = if self.forward { self.length } else { 0.0 };
            remaining
        } else {
            let distance = speed * (until - p.time_s);
            let offset = if self.forward {
                p.offset_m + distance
            } else {
                p.offset_m - distance
            };
            if !(0.0 < offset && offset < self.length) || offset == p.offset_m {
                return Err(precision());
            }
            p.time_s = until;
            p.node = None;
            p.offset_m = offset;
            distance
        };
        let total = p.distance_m + distance;
        if !total.is_finite() || total <= p.distance_m {
            return Err(precision());
        }
        p.distance_m = total;
        Ok(())
    }

    fn leave_junction(
        &self,
        junctions: &Junctions<'a>,
        plan: &TrackingPlan,
        used: &mut Vec<usize>,
    ) -> Result<Self, Outcome> {
        let p = &self.position;
        let node = p.node.as_deref().expect("pipe endpoint");
        let incident = &junctions[node];
        let mut choices = incident.values().copied().filter(|e| e.link().id != p.pipe);
        let Some(first) = choices.next() else {
            return Err(Outcome::DeadEnd);
        };
        let next = if choices.next().is_none() {
            first
        } else {
            let index = plan
                .observations
                .binary_search_by(|obs| obs.time_s.total_cmp(&p.time_s))
                .ok()
                .filter(|&i| {
                    let obs = &plan.observations[i];
                    obs.node == node && obs.incoming_pipe == p.pipe
                });
            let Some(i) = index else {
                return Err(Outcome::Ambiguous {
                    candidates: incident
                        .keys()
                        .copied()
                        .filter(|&id| id != p.pipe)
                        .map(str::to_owned)
                        .collect(),
                });
            };
            used.push(i);
            incident[plan.observations[i].outgoing_pipe.as_str()]
        };
        Self::enter(next, node, p.time_s, p.distance_m)
    }
}

/// Follow a point pig at constant speed within each interval. Stop before taking
/// an unobserved fork or passing equipment without a physical pipe length.
/// Invalid inputs fail even when the bad interval follows a potential arrival.
pub fn track(network: &Network, plan: &TrackingPlan) -> Result<Track, StudyError> {
    let junctions = topology(network, plan)?;
    let start = junctions
        .get(plan.launch_node.as_str())
        .and_then(|edges| edges.get(plan.first_pipe.as_str()))
        .ok_or_else(|| {
            StudyError::input("first_pipe", "expected a pipe incident to the launch node")
        })?;
    let mut cursor = Cursor::enter(start, &plan.launch_node, 0.0, 0.0)
        .map_err(|_| StudyError::input("first_pipe", "expected a physical pipe"))?;
    let mut report = Track {
        positions: vec![cursor.position.clone()],
        used_observations: Vec::new(),
        outcome: Outcome::Horizon,
    };
    let mut reverse = false;
    let mut visited = BTreeSet::from([(cursor.link.id.as_str(), cursor.forward)]);
    for &SpeedInterval { until_s, speed_m_s } in &plan.speeds {
        if speed_m_s == 0.0 {
            cursor.position.time_s = until_s;
            report.positions.push(cursor.position.clone());
            continue;
        }
        if reverse != (speed_m_s < 0.0) {
            reverse = !reverse;
            cursor.forward = !cursor.forward;
            visited.clear();
            visited.insert((cursor.link.id.as_str(), cursor.forward));
        }
        while cursor.position.time_s < until_s {
            if cursor.remaining() == 0.0 {
                cursor =
                    match cursor.leave_junction(&junctions, plan, &mut report.used_observations) {
                        Ok(next) => next,
                        Err(outcome) => {
                            report.outcome = outcome;
                            return Ok(report);
                        }
                    };
                if !visited.insert((cursor.link.id.as_str(), cursor.forward)) {
                    report.outcome = Outcome::Cycle;
                    return Ok(report);
                }
            }
            cursor.advance(until_s, speed_m_s.abs())?;
            report.positions.push(cursor.position.clone());
            if cursor.position.node.as_ref() == Some(&plan.receiver_node) {
                report.outcome = Outcome::Received;
                return Ok(report);
            }
        }
    }
    Ok(report)
}
