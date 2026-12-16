//! Selection of explicit GasLib combined decisions, including signed bypass restrictions.
use super::xml;
use crate::v2::ImportError;
use gazflow_core::{
    network::{
        Element, Network, RegulationControl, SimulationConditions, StationBypassDirection,
        StationControl,
    },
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub configuration_id: Option<String>,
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
    let mut ids = BTreeSet::new();
    for sw in &decision.children {
        let id = sw.required_attr(group, "id")?;
        if !ids.insert(id) {
            return Err(ImportError::new(id, "id", "duplicate switch in decision"));
        }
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
        let configuration_id = match sw.attr("config") {
            Some(config) if kind == SwitchKind::CompressorStation => Some(config.to_owned()),
            Some(_) => {
                return Err(ImportError::new(id, "config", "expected a compressor station"));
            }
            None => None,
        };
        settings.push((
            id.to_owned(),
            SwitchSetting {
                kind,
                open,
                mode,
                direction,
                configuration_id,
            },
        ));
    }
    Ok(settings)
}

struct PublishedDecision {
    id: String,
    switches: Vec<(String, SwitchSetting)>,
}

fn ordered_decisions(
    text: &str,
    priority: &BTreeMap<String, Vec<String>>,
    require_unconditional: bool,
) -> Result<BTreeMap<String, Vec<PublishedDecision>>, ImportError> {
    let root = xml::parse(text, "combinedDecisions")?;
    let mut groups = BTreeMap::new();
    for group in &root.children {
        if group.name != "decisionGroup" {
            return Err(ImportError::new(
                &group.name,
                "decisionGroup",
                "unexpected group element",
            ));
        }
        let id = group.required_attr("cdf", "id")?;
        if require_unconditional && group.children.iter().any(|el| el.name == "validity") {
            return Err(ImportError::new(
                id,
                "validity",
                "conditional decision groups must first be selected for study conditions",
            ));
        }
        let mut decisions: Vec<PublishedDecision> = Vec::new();
        for decision in group.children.iter().filter(|el| el.name == "decision") {
            let choice = decision.required_attr(id, "id")?;
            if decisions.iter().any(|d| d.id == choice) {
                return Err(ImportError::new(id, "id", "duplicate decision id"));
            }
            decisions.push(PublishedDecision {
                id: choice.to_owned(),
                switches: read_decision(id, decision)?,
            });
        }
        if decisions.is_empty() {
            return Err(ImportError::new(id, "decision", "empty decision group"));
        }
        let first = priority.get(id).map(Vec::as_slice).unwrap_or_default();
        let mut ordered = Vec::with_capacity(decisions.len());
        for choice in first {
            let at = decisions
                .iter()
                .position(|d| d.id == *choice)
                .ok_or_else(|| {
                    ImportError::new(id, "priority", format!("unknown decision {choice}"))
                })?;
            ordered.push(decisions.remove(at));
        }
        ordered.extend(decisions);
        if groups.insert(id.to_owned(), ordered).is_some() {
            return Err(ImportError::new(id, "id", "duplicate decision group"));
        }
    }
    if let Some(id) = priority.keys().find(|id| !groups.contains_key(id.as_str())) {
        return Err(ImportError::new(id, "decisionGroup", "unknown group"));
    }
    Ok(groups)
}

/// Read the published decision identifiers without applying any equipment commands.
pub fn published_decision_ids(
    text: &str,
    priority: &BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<String, Vec<String>>, ImportError> {
    Ok(ordered_decisions(text, priority, false)?
        .into_iter()
        .map(|(group, decisions)| (group, decisions.into_iter().map(|d| d.id).collect()))
        .collect())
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
/// - a closed regulator is `ForcedClosed`; an explicit bypass keeps its published direction;
/// - a closed station is `Stopped`; an open one with `mode="bypass"` is `ForcedBypass` with the
///   published direction;
/// - any other open regulator or station (`mode="active"` or no mode) takes the command already
///   present in `defaults` for it, and the station's bypass direction applies only when that
///   command is not an active service. A station or regulator without a default command is an
///   error.
pub fn decision_alternatives(
    text: &str,
    defaults: &SimulationConditions,
    priority: &BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<String, Vec<Alternative>>, ImportError> {
    let mut groups = BTreeMap::new();
    for (group, decisions) in ordered_decisions(text, priority, false)? {
        let mut alternatives = Vec::with_capacity(decisions.len());
        for PublishedDecision {
            id,
            switches: published,
        } in decisions
        {
            let mut switches = BTreeMap::new();
            for (element, setting) in published {
                let missing = |what: &str| {
                    ImportError::new(&element, "decision", format!("no default {what} command"))
                };
                let switch = match (setting.kind, setting.open, setting.mode) {
                    (SwitchKind::Valve, open, _) => Switch::Valve { open },
                    (kind, false, _) => closed_switch(kind),
                    (SwitchKind::Regulator, true, Some(OpenMode::Bypass)) => {
                        regulator_bypass(setting.direction)
                    }
                    (SwitchKind::Regulator, true, _) => Switch::Regulator(
                        *defaults
                            .regulation
                            .get(&element)
                            .ok_or_else(|| missing("regulator"))?,
                    ),
                    (SwitchKind::CompressorStation, true, mode) => {
                        let mut command = if mode == Some(OpenMode::Bypass) {
                            StationControl::ForcedBypass
                        } else {
                            defaults
                                .stations
                                .get(&element)
                                .ok_or_else(|| missing("station"))?
                                .clone()
                        };
                        if let (StationControl::InService(service), Some(config)) =
                            (&mut command, setting.configuration_id)
                        {
                            service.configuration_id = config;
                        }
                        let bypassing = matches!(command, StationControl::Stopped | StationControl::ForcedBypass);
                        Switch::Station {
                            bypass_direction: setting.direction.filter(|_| bypassing),
                            command,
                        }
                    }
                };
                switches.insert(element, switch);
            }
            alternatives.push(Alternative { id, switches });
        }
        groups.insert(group, alternatives);
    }
    Ok(groups)
}

/// Enumerate equipment variants allowed by the published switches and station equipment.
///
/// The published identifier is kept on the first variant. A suffixed identifier records every
/// different command. An open switch with no mode allows either an available bypass or service.
/// A configuration is never created without an explicitly supplied station service command.
/// Any published group validity must be evaluated before passing the unconditional groups here.
pub fn study_alternatives(
    network: &Network,
    text: &str,
    defaults: &SimulationConditions,
    priority: &BTreeMap<String, Vec<String>>,
) -> Result<BTreeMap<String, Vec<Alternative>>, ImportError> {
    let elements: BTreeMap<_, _> = network
        .elements
        .iter()
        .map(|e| (e.link().id.as_str(), e))
        .collect();
    let mut groups = BTreeMap::new();
    let mut governed = BTreeSet::new();
    for (id, decisions) in ordered_decisions(text, priority, true)? {
        let mut first = Vec::new();
        let mut others = Vec::new();
        for PublishedDecision {
            id: decision_id,
            switches,
        } in decisions
        {
            let mut variants = vec![Alternative {
                id: decision_id,
                switches: BTreeMap::new(),
            }];
            for (equipment, setting) in switches {
                let element = elements
                    .get(equipment.as_str())
                    .ok_or_else(|| ImportError::new(&equipment, "decision", "unknown equipment"))?;
                let kind_matches = matches!(
                    (setting.kind, *element),
                    (SwitchKind::Valve, Element::Valve { .. })
                        | (SwitchKind::Regulator, Element::Regulator { .. })
                        | (SwitchKind::CompressorStation, Element::CompressorStation { .. })
                );
                if !kind_matches {
                    return Err(ImportError::new(
                        &equipment,
                        "kind",
                        "CDF switch type differs from network equipment",
                    ));
                }
                governed.insert(equipment.clone());
                let settings = if setting.open {
                    let config = setting.configuration_id.as_deref();
                    if let (Some(config), Element::CompressorStation { equipment: catalog, .. }) =
                        (config, *element)
                        && setting.mode != Some(OpenMode::Bypass)
                        && !catalog.as_ref().is_some_and(|catalog| {
                            catalog.configurations.iter().any(|c| c.id == config)
                        })
                    {
                        return Err(ImportError::new(
                            &equipment,
                            "config",
                            format!("unknown station configuration {config}"),
                        ));
                    }
                    open_variants(
                        element,
                        defaults,
                        setting.mode,
                        setting.direction,
                        config,
                    )
                } else {
                    vec![("closed".to_owned(), closed_switch(setting.kind))]
                };
                if settings.is_empty() {
                    let reason = if setting.mode == Some(OpenMode::Bypass) {
                        "CDF bypass requires an available internal bypass in the network"
                    } else {
                        "open mode needs an available bypass or explicit service command"
                    };
                    return Err(ImportError::new(
                        &equipment,
                        "decision",
                        reason,
                    ));
                }
                let mut next = Vec::new();
                for variant in variants {
                    for (index, (name, switch)) in settings.iter().enumerate() {
                        let mut variant = variant.clone();
                        if index != 0 {
                            variant.id.push_str(&format!(":{equipment}={name}"));
                        }
                        variant.switches.insert(equipment.clone(), switch.clone());
                        next.push(variant);
                    }
                }
                variants = next;
            }
            let mut variants = variants.into_iter();
            first.extend(variants.next());
            others.extend(variants);
        }
        first.extend(others);
        groups.insert(id, first);
    }
    for element in &network.elements {
        let id = &element.link().id;
        if !matches!(
            element,
            Element::Regulator { .. } | Element::CompressorStation { .. }
        ) || governed.contains(id)
        {
            continue;
        }
        let variants = open_variants(element, defaults, None, None, None);
        if !variants.is_empty() {
            // These groups are slower-varying than published decisions: try the published
            // decision family before varying equipment outside the file.
            groups.insert(
                format!("@equipment:{id}"),
                variants
                    .into_iter()
                    .map(|(name, switch)| Alternative {
                        id: name,
                        switches: BTreeMap::from([(id.clone(), switch)]),
                    })
                    .collect(),
            );
        }
    }
    Ok(groups)
}

fn closed_switch(kind: SwitchKind) -> Switch {
    match kind {
        SwitchKind::Valve => Switch::Valve { open: false },
        SwitchKind::Regulator => Switch::Regulator(RegulationControl::ForcedClosed),
        SwitchKind::CompressorStation => Switch::Station {
            command: StationControl::Stopped,
            bypass_direction: None,
        },
    }
}

fn regulator_bypass(direction: Option<StationBypassDirection>) -> Switch {
    let control = direction.map_or(RegulationControl::ForcedBypass, |direction| {
        RegulationControl::DirectedBypass { direction }
    });
    Switch::Regulator(control)
}

fn open_variants(
    element: &Element,
    defaults: &SimulationConditions,
    mode: Option<OpenMode>,
    direction: Option<StationBypassDirection>,
    configuration: Option<&str>,
) -> Vec<(String, Switch)> {
    let mut result = Vec::new();
    match element {
        Element::Valve { .. } => result.push(("open".into(), Switch::Valve { open: true })),
        Element::Regulator { link, limits, .. } => {
            if mode != Some(OpenMode::Bypass)
                && let Some(control @ RegulationControl::InService(_)) =
                    defaults.regulation.get(&link.id)
            {
                result.push(("active".into(), Switch::Regulator(*control)));
            }
            if mode != Some(OpenMode::Active) && limits.internal_bypass_required == Some(true) {
                result.push(("bypass".into(), regulator_bypass(direction)));
            }
        }
        Element::CompressorStation {
            link,
            limits,
            equipment,
            ..
        } => {
            if mode != Some(OpenMode::Bypass)
                && let (Some(StationControl::InService(service)), Some(equipment)) =
                    (defaults.stations.get(&link.id), equipment)
            {
                let mut identifiers: Vec<_> = equipment
                    .configurations
                    .iter()
                    .map(|c| &c.id)
                    .filter(|id| configuration.is_none_or(|config| config == id.as_str()))
                    .collect();
                identifiers.sort_by_key(|id| (*id != &service.configuration_id, id.as_str()));
                for id in identifiers {
                    let mut command = service.clone();
                    command.configuration_id = id.clone();
                    let control = StationControl::InService(command);
                    if control.validate(&link.id, element).is_ok() {
                        result.push((
                            id.clone(),
                            Switch::Station {
                                command: control,
                                bypass_direction: None,
                            },
                        ));
                    }
                }
            }
            if mode != Some(OpenMode::Active) && limits.internal_bypass_required == Some(true) {
                result.push((
                    "bypass".into(),
                    Switch::Station {
                        command: StationControl::ForcedBypass,
                        bypass_direction: direction,
                    },
                ));
            }
        }
        _ => {}
    }
    result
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
        d.regulation
            .insert("R".into(), RegulationControl::ForcedBypass);
        d
    }

    #[test]
    fn every_decision_group_becomes_a_group_of_alternatives_in_a_documented_order() {
        let groups = decision_alternatives(SMALL, &small_defaults(), &BTreeMap::new()).unwrap();
        let ids = |g: &str| groups[g].iter().map(|a| a.id.as_str()).collect::<Vec<_>>();
        assert_eq!(
            (ids("g1"), ids("g2")),
            (vec!["a", "b", "c"], vec!["x", "y"])
        );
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
        assert!(
            decision_alternatives(SMALL, &SimulationConditions::default(), &BTreeMap::new())
                .is_err()
        );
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
