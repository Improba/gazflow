//! Deterministic bounded enumeration of explicitly supplied discrete equipment decisions.
use crate::network::{
    Element, Network, RegulationControl, SimulationConditions, StationBypassDirection,
    StationControl,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(tag = "equipment", content = "settings", rename_all = "snake_case")]
pub enum Switch {
    Valve {
        open: bool,
    },
    Regulator(RegulationControl),
    Station {
        command: StationControl,
        bypass_direction: Option<StationBypassDirection>,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Alternative {
    pub id: String,
    pub switches: BTreeMap<String, Switch>,
}

#[derive(Debug, Error)]
pub enum EnumerationError {
    #[error("invalid decision group or alternative: {0}")]
    InvalidChoice(String),
    #[error("incompatible decisions on equipment {0}")]
    Incompatible(String),
    #[error("configuration budget must be positive")]
    ZeroBudget,
}

#[derive(Debug)]
pub struct Enumeration<W> {
    pub witness: Option<(BTreeMap<String, String>, W)>,
    pub examined: usize,
    pub conflicting_combinations: usize,
    /// True when another combination exists after the last one examined.
    pub remaining: bool,
}

/// Visits choices in group-key order, retaining the caller's priority within each group.
/// The callback returns a witness only after verification. The empty product visits the base once.
pub fn enumerate<W>(
    network: &Network,
    base: &SimulationConditions,
    groups: &BTreeMap<String, Vec<Alternative>>,
    budget: usize,
    mut visit: impl FnMut(&SimulationConditions) -> Option<W>,
) -> Result<Enumeration<W>, EnumerationError> {
    enumerate_choices(network, base, groups, budget, |_, c| visit(c))
}

/// [`enumerate`] whose callback also receives the choice of each group (group to alternative).
///
/// Order: the product of the groups is walked like an odometer. Groups are sorted by key and
/// the last group varies fastest; within a group the alternatives follow the caller's order.
/// Combinations whose alternatives give two different settings to one element are counted as
/// conflicts and not visited; they consume budget.
pub fn enumerate_choices<W>(
    network: &Network,
    base: &SimulationConditions,
    groups: &BTreeMap<String, Vec<Alternative>>,
    budget: usize,
    mut visit: impl FnMut(&BTreeMap<String, String>, &SimulationConditions) -> Option<W>,
) -> Result<Enumeration<W>, EnumerationError> {
    if budget == 0 {
        return Err(EnumerationError::ZeroBudget);
    }
    let elements: BTreeMap<_, _> = network
        .elements
        .iter()
        .map(|e| (e.link().id.as_str(), e))
        .collect();
    let groups: Vec<_> = groups.iter().collect();
    for (group, alternatives) in &groups {
        let mut ids = BTreeSet::new();
        if group.is_empty() || alternatives.is_empty() {
            return Err(EnumerationError::InvalidChoice(group.to_string()));
        }
        for alt in *alternatives {
            if alt.id.is_empty() || !ids.insert(&alt.id) {
                return Err(EnumerationError::InvalidChoice(alt.id.clone()));
            }
            for (id, switch) in &alt.switches {
                let fits = matches!(
                    (elements.get(id.as_str()), switch),
                    (Some(Element::Valve { .. }), Switch::Valve { .. })
                        | (
                            Some(Element::Regulator { .. }),
                            Switch::Regulator(
                                RegulationControl::InService(_)
                                    | RegulationControl::ForcedClosed
                                    | RegulationControl::ForcedBypass
                                    | RegulationControl::DirectedBypass { .. }
                            )
                        )
                        | (
                            Some(Element::CompressorStation { .. }),
                            Switch::Station { .. }
                        )
                );
                if !fits {
                    return Err(EnumerationError::Incompatible(id.clone()));
                }
            }
        }
    }
    let mut index = vec![0; groups.len()];
    let mut examined = 0;
    let mut conflicting_combinations = 0;
    loop {
        let mut conditions = base.clone();
        let mut choices = BTreeMap::new();
        let mut selected = BTreeMap::new();
        let mut conflict = false;
        for ((group, alts), i) in groups.iter().zip(&index) {
            let alternative = &alts[*i];
            choices.insert((*group).clone(), alternative.id.clone());
            for (id, switch) in &alternative.switches {
                if selected
                    .insert(id, switch)
                    .is_some_and(|previous| previous != switch)
                {
                    conflict = true;
                    break;
                }
                match switch {
                    Switch::Valve { open: false } => {
                        conditions.closed_elements.insert(id.clone());
                    }
                    Switch::Valve { open: true } => {
                        conditions.closed_elements.remove(id);
                    }
                    Switch::Regulator(command) => {
                        conditions.closed_elements.remove(id);
                        conditions.regulation.insert(id.clone(), *command);
                    }
                    Switch::Station {
                        command,
                        bypass_direction,
                    } => {
                        conditions.closed_elements.remove(id);
                        conditions.stations.insert(id.clone(), command.clone());
                        conditions.bypass_directions.remove(id);
                        if let Some(direction) = bypass_direction {
                            conditions.bypass_directions.insert(id.clone(), *direction);
                        }
                    }
                }
            }
        }
        let witness = if conflict {
            conflicting_combinations += 1;
            None
        } else {
            visit(&choices, &conditions).map(|w| (choices, w))
        };
        examined += 1;
        let pivot = (0..index.len())
            .rev()
            .find(|&i| index[i] + 1 < groups[i].1.len());
        if witness.is_some() || examined == budget || pivot.is_none() {
            return Ok(Enumeration {
                witness,
                examined,
                conflicting_combinations,
                remaining: pivot.is_some(),
            });
        }
        let i = pivot.expect("remaining combination");
        index[i] += 1;
        index[i + 1..].fill(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn empty_product_limits_and_first_witness_follow_explicit_order() {
        let n:Network=serde_json::from_value(json!({"nodes":[{"id":"a","kind":"entry","elevation_m":0},{"id":"b","kind":"exit","elevation_m":0}],
            "edges":[{"id":"v","kind":"valve","from":"a","to":"b"}]})).unwrap();
        let base = SimulationConditions::default();
        assert_eq!(
            enumerate(&n, &base, &BTreeMap::new(), 1, |_| Some(()))
                .unwrap()
                .examined,
            1
        );
        let alternatives = [false, true]
            .map(|open| Alternative {
                id: open.to_string(),
                switches: [("v".into(), Switch::Valve { open })].into(),
            })
            .to_vec();
        let groups = BTreeMap::from([("valves".into(), alternatives.clone())]);
        let run = |budget| {
            enumerate(&n, &base, &groups, budget, |c| {
                (!c.closed_elements.contains("v")).then_some(42)
            })
            .unwrap()
        };
        assert!(run(1).remaining && run(1).witness.is_none());
        let reached = run(2);
        let (choices, w) = reached.witness.unwrap();
        assert_eq!(
            (
                w,
                choices["valves"].as_str(),
                reached.examined,
                reached.remaining
            ),
            (42, "true", 2, false)
        );
        let conflicts = BTreeMap::from([
            ("one".into(), alternatives.clone()),
            ("two".into(), alternatives),
        ]);
        let overlap = enumerate(&n, &base, &conflicts, 4, |_| None::<()>).unwrap();
        assert_eq!((overlap.examined, overlap.conflicting_combinations), (4, 2));
    }
}
