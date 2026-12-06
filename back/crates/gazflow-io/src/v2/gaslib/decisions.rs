//! Selection of explicit GasLib combined decisions, including signed bypass restrictions.
use super::xml;
use crate::v2::ImportError;
use gazflow_core::{
    network::{RegulationControl, SimulationConditions, StationBypassDirection, StationControl},
    nova::enumerate::{Alternative, Switch},
};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchKind {
    Valve,
    Regulator,
    CompressorStation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenMode {
    Active,
    Bypass,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct SwitchSetting {
    pub kind: SwitchKind,
    pub open: bool,
    pub mode: Option<OpenMode>,
    pub direction: Option<StationBypassDirection>,
}

/// The decisions are contextual and identified by (group, decision), not by decision alone.
#[derive(Clone, Debug, Serialize)]
pub struct SelectedDecisions {
    pub choices: BTreeMap<String, String>,
    pub switches: BTreeMap<String, SwitchSetting>,
}

impl SelectedDecisions {
    /// Projects the station direction restrictions. Other switch states stay available in switches.
    pub fn station_bypass_directions(&self) -> BTreeMap<String, StationBypassDirection> {
        self.switches
            .iter()
            .filter(|(_, s)| {
                s.kind == SwitchKind::CompressorStation
                    && s.open
                    && s.mode != Some(OpenMode::Active)
            })
            .filter_map(|(id, s)| s.direction.map(|d| (id.clone(), d)))
            .collect()
    }
}

/// Reads the switch settings of one decision, in file order.
fn read_decision(
    group: &str,
    decision: &xml::Tag,
) -> Result<Vec<(String, SwitchSetting)>, ImportError> {
    let mut settings = Vec::new();
    for sw in &decision.children {
        let id = sw.required_attr(group, "id")?;
        let kind = match sw.name.as_str() {
            "valve" => SwitchKind::Valve,
            "controlValve" => SwitchKind::Regulator,
            "compressorStation" => SwitchKind::CompressorStation,
            _ => return Err(ImportError::new(id, "kind", "unknown switch type")),
        };
        let open = match sw.required_attr(id, "value")? {
            "1" | "true" => true,
            "0" | "false" => false,
            _ => return Err(ImportError::new(id, "value", "expected an XML boolean")),
        };
        let direction = match sw.attr("flowDirection") {
            Some("forward" | "0") => Some(StationBypassDirection::Forward),
            Some("backward" | "1") => Some(StationBypassDirection::Backward),
            None => None,
            _ => {
                return Err(ImportError::new(
                    id,
                    "flowDirection",
                    "unknown GasLib flow direction",
                ));
            }
        };
        let mode = match sw.attr("mode") {
            Some("active") if kind != SwitchKind::Valve => Some(OpenMode::Active),
            Some("bypass") if kind != SwitchKind::Valve => Some(OpenMode::Bypass),
            None => None,
            _ => return Err(ImportError::new(id, "mode", "invalid switch mode")),
        };
        settings.push((
            id.to_owned(),
            SwitchSetting {
                kind,
                open,
                mode,
                direction,
            },
        ));
    }
    Ok(settings)
}

/// Read the selected state of each decision group. Each group needs an explicit choice.
/// Group validity predicates must first be evaluated by the study that selects the decisions.
pub fn select_combined_decisions(
    text: &str,
    choices: &BTreeMap<String, String>,
) -> Result<SelectedDecisions, ImportError> {
    let root = xml::parse(text, "combinedDecisions")?;
    let mut groups = BTreeSet::new();
    let mut switches = BTreeMap::new();
    for g in &root.children {
        if g.name != "decisionGroup" {
            return Err(ImportError::new(
                &g.name,
                "decisionGroup",
                "unexpected group element",
            ));
        }
        let group = g.required_attr("cdf", "id")?;
        if !groups.insert(group) {
            return Err(ImportError::new(group, "id", "duplicate decision group"));
        }
        let chosen = choices
            .get(group)
            .ok_or_else(|| ImportError::new(group, "decision", "explicit choice required"))?;
        let mut selected = None;
        let mut ids = BTreeSet::new();
        for d in g.children.iter().filter(|el| el.name == "decision") {
            let id = d.required_attr(group, "id")?;
            if !ids.insert(id) {
                return Err(ImportError::new(group, "id", "duplicate decision id"));
            }
            if id == chosen {
                selected = Some(d);
            }
        }
        let decision = selected.ok_or_else(|| {
            ImportError::new(group, "decision", format!("unknown choice {chosen}"))
        })?;
        for (id, setting) in read_decision(group, decision)? {
            if switches
                .insert(id.clone(), setting.clone())
                .is_some_and(|earlier| earlier != setting)
            {
                return Err(ImportError::new(
                    &id,
                    "decision",
                    "selected groups impose conflicting settings",
                ));
            }
        }
    }
    if let Some(id) = choices.keys().find(|id| !groups.contains(id.as_str())) {
        return Err(ImportError::new(id, "decisionGroup", "unknown group"));
    }
    Ok(SelectedDecisions {
        choices: choices.clone(),
        switches,
    })
}

/// Turns every GasLib decision group into a group of study alternatives, one per decision.
///
/// The group keeps its `.cdf` identifier and the decisions keep their file order, except that the
/// ids listed in `priority` for a group come first, in the given order. Mapping of a decision:
/// - a valve opens or closes (the flow direction of a valve is not modeled and is ignored);
/// - a closed regulator is `ForcedClosed`; an open one with `mode="bypass"` is `ForcedBypass`;
/// - a closed station is `Stopped`; an open one with `mode="bypass"` is `ForcedBypass` with the
///   published direction;
/// - any other open regulator or station (`mode="active"` or no mode) takes the command already
///   present in `defaults` for it, and the station's bypass direction applies only when that
///   command is not an active service. A station or regulator without a default command is an
///   error. A default `ForcedBypass` on a regulator whose file allows `active` remains an
///   imposed by-pass: the active fixed-loss mode is not assemblable, so the decision does not
///   choose between the two.
pub fn decision_alternatives(
    text: &str,
    defaults: &SimulationConditions,
    priority: &BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<String, Vec<Alternative>>, ImportError> {
    let root = xml::parse(text, "combinedDecisions")?;
    let mut groups = BTreeMap::new();
    for g in &root.children {
        if g.name != "decisionGroup" {
            return Err(ImportError::new(
                &g.name,
                "decisionGroup",
                "unexpected group element",
            ));
        }
        let group = g.required_attr("cdf", "id")?;
        let mut alternatives: Vec<Alternative> = Vec::new();
        for d in g.children.iter().filter(|el| el.name == "decision") {
            let id = d.required_attr(group, "id")?;
            if alternatives.iter().any(|a| a.id == id) {
                return Err(ImportError::new(group, "id", "duplicate decision id"));
            }
            let mut switches = BTreeMap::new();
            for (element, setting) in read_decision(group, d)? {
                let missing = |what: &str| {
                    ImportError::new(&element, "decision", format!("no default {what} command"))
                };
                let switch = match (setting.kind, setting.open, setting.mode) {
                    (SwitchKind::Valve, open, _) => Switch::Valve { open },
                    (SwitchKind::Regulator, false, _) => {
                        Switch::Regulator(RegulationControl::ForcedClosed)
                    }
                    (SwitchKind::Regulator, true, Some(OpenMode::Bypass)) => {
                        Switch::Regulator(RegulationControl::ForcedBypass)
                    }
                    (SwitchKind::Regulator, true, _) => Switch::Regulator(
                        *defaults
                            .regulation
                            .get(&element)
                            .ok_or_else(|| missing("regulator"))?,
                    ),
                    (SwitchKind::CompressorStation, false, _) => Switch::Station {
                        command: StationControl::Stopped,
                        bypass_direction: None,
                    },
                    (SwitchKind::CompressorStation, true, mode) => {
                        let command = if mode == Some(OpenMode::Bypass) {
                            StationControl::ForcedBypass
                        } else {
                            defaults
                                .stations
                                .get(&element)
                                .ok_or_else(|| missing("station"))?
                                .clone()
                        };
                        let bypassing = !matches!(command, StationControl::InService(_));
                        Switch::Station {
                            bypass_direction: setting.direction.filter(|_| bypassing),
                            command,
                        }
                    }
                };
                switches.insert(element, switch);
            }
            alternatives.push(Alternative {
                id: id.to_owned(),
                switches,
            });
        }
        if alternatives.is_empty() {
            return Err(ImportError::new(group, "decision", "empty decision group"));
        }
        if groups.contains_key(group) {
            return Err(ImportError::new(group, "id", "duplicate decision group"));
        }
        let first = priority.get(group).map(Vec::as_slice).unwrap_or_default();
        let mut ordered = Vec::with_capacity(alternatives.len());
        for id in first {
            let at = alternatives
                .iter()
                .position(|a| a.id == *id)
                .ok_or_else(|| {
                    ImportError::new(group, "priority", format!("unknown decision {id}"))
                })?;
            ordered.push(alternatives.remove(at));
        }
        ordered.extend(alternatives);
        groups.insert(group.to_owned(), ordered);
    }
    if let Some(id) = priority
        .keys()
        .find(|id| !groups.contains_key(id.as_str()))
    {
        return Err(ImportError::new(id, "decisionGroup", "unknown group"));
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    const CDF: &str = r#"<combinedDecisions><decisionGroup id="g1">
       <decision id="d1"><compressorStation id="CS" value="1" mode="bypass" flowDirection="1"/></decision>
       <decision id="d2"><compressorStation id="CS" value="1" mode="active" flowDirection="0"/></decision>
       </decisionGroup></combinedDecisions>"#;
    const SMALL: &str = r#"<combinedDecisions>
      <decisionGroup id="g1">
        <decision id="a"><valve id="v" value="0"/><compressorStation id="CS" value="0"/></decision>
        <decision id="b"><valve id="v" value="1" flowDirection="0"/>
          <compressorStation id="CS" value="1" mode="bypass" flowDirection="1"/></decision>
        <decision id="c"><valve id="v" value="1"/>
          <compressorStation id="CS" value="1" flowDirection="0"/></decision>
      </decisionGroup>
      <decisionGroup id="g2">
        <decision id="x"><controlValve id="R" value="0"/></decision>
        <decision id="y"><controlValve id="R" value="1" mode="active"/></decision>
      </decisionGroup></combinedDecisions>"#;

    fn small_defaults() -> SimulationConditions {
        let mut d = SimulationConditions::default();
        d.stations.insert("CS".into(), StationControl::ForcedBypass);
        d.regulation.insert("R".into(), RegulationControl::ForcedBypass);
        d
    }

    #[test]
    fn every_decision_group_becomes_a_group_of_alternatives_in_a_documented_order() {
        let groups = decision_alternatives(SMALL, &small_defaults(), &BTreeMap::new()).unwrap();
        let ids = |g: &str| groups[g].iter().map(|a| a.id.as_str()).collect::<Vec<_>>();
        assert_eq!((ids("g1"), ids("g2")), (vec!["a", "b", "c"], vec!["x", "y"]));
        let a = &groups["g1"][0].switches;
        assert_eq!(a["v"], Switch::Valve { open: false });
        assert_eq!(
            a["CS"],
            Switch::Station {
                command: StationControl::Stopped,
                bypass_direction: None
            }
        );
        // Explicit by-pass keeps its published direction; a direction without a mode is kept
        // only because the default command of this station is a by-pass.
        assert_eq!(
            groups["g1"][1].switches["CS"],
            Switch::Station {
                command: StationControl::ForcedBypass,
                bypass_direction: Some(StationBypassDirection::Backward)
            }
        );
        assert_eq!(
            groups["g1"][2].switches["CS"],
            Switch::Station {
                command: StationControl::ForcedBypass,
                bypass_direction: Some(StationBypassDirection::Forward)
            }
        );
        assert_eq!(
            groups["g2"][0].switches["R"],
            Switch::Regulator(RegulationControl::ForcedClosed)
        );
        assert_eq!(
            groups["g2"][1].switches["R"],
            Switch::Regulator(RegulationControl::ForcedBypass)
        );
        let priority = BTreeMap::from([("g1".to_owned(), vec!["c".to_owned(), "a".to_owned()])]);
        let reordered = decision_alternatives(SMALL, &small_defaults(), &priority).unwrap();
        let order: Vec<_> = reordered["g1"].iter().map(|a| a.id.as_str()).collect();
        assert_eq!(order, ["c", "a", "b"]);
        let unknown = BTreeMap::from([("g1".to_owned(), vec!["zz".to_owned()])]);
        assert!(decision_alternatives(SMALL, &small_defaults(), &unknown).is_err());
        let unknown = BTreeMap::from([("zz".to_owned(), vec![])]);
        assert!(decision_alternatives(SMALL, &small_defaults(), &unknown).is_err());
        assert!(decision_alternatives(SMALL, &SimulationConditions::default(), &BTreeMap::new()).is_err());
    }

    #[test]
    fn bypass_direction_is_read_only_from_an_explicitly_selected_open_mode() {
        let choose = |id: &str| BTreeMap::from([("g1".to_owned(), id.to_owned())]);
        let backward = select_combined_decisions(CDF, &choose("d1")).unwrap();
        assert_eq!(
            backward.station_bypass_directions()["CS"],
            StationBypassDirection::Backward
        );
        let service = select_combined_decisions(CDF, &choose("d2")).unwrap();
        assert!(service.station_bypass_directions().is_empty());
        assert_eq!(service.switches["CS"].mode, Some(OpenMode::Active));
        assert!(select_combined_decisions(CDF, &BTreeMap::new()).is_err());
        assert!(select_combined_decisions(CDF, &choose("missing")).is_err());
        let bad = CDF.replace("flowDirection=\"1\"", "flowDirection=\"symmetric\"");
        assert!(select_combined_decisions(&bad, &choose("d1")).is_err());
    }
}
