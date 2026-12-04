//! Selection of explicit GasLib combined decisions, including signed bypass restrictions.
use super::xml;
use crate::v2::ImportError;
use gazflow_core::network::StationBypassDirection;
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
            let setting = SwitchSetting {
                kind,
                open,
                mode,
                direction,
            };
            if switches
                .insert(id.to_owned(), setting.clone())
                .is_some_and(|earlier| earlier != setting)
            {
                return Err(ImportError::new(
                    id,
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

#[cfg(test)]
mod tests {
    use super::*;
    const CDF: &str = r#"<combinedDecisions><decisionGroup id="g1">
       <decision id="d1"><compressorStation id="CS" value="1" mode="bypass" flowDirection="1"/></decision>
       <decision id="d2"><compressorStation id="CS" value="1" mode="active" flowDirection="0"/></decision>
       </decisionGroup></combinedDecisions>"#;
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
