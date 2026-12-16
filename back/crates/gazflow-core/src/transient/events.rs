//! Conditional events of a transient scenario: a threshold crossing of a computed quantity
//! triggers an existing command on an element (`07-numerics.md`, « Événements conditionnels »).

use serde::{Deserialize, Serialize};

use crate::network::{
    Element, Network, RegulationControl, SimulationConditions, StationControl,
};

use super::study::TransientState;

/// Computed quantity that an event reads at the end of each accepted step.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EventQuantity {
    /// Absolute pressure of a node, in Pa.
    NodePressure { node_id: String },
    /// Mass flow at the inlet of an element, in kg/s, positive from `from` to `to`.
    ElementFlow { element_id: String },
}

/// Side of the threshold that triggers the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrossingDirection {
    Above,
    Below,
}

/// Command applied on an element when an event acts. These are the commands of the scheduled
/// maneuvers (`open`, `close`, `regulate` of the transient API) and the station command.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum EventAction {
    /// Reopens the element; a regulator or station command is restored from the first knot.
    Open { element_id: String },
    /// Closes the element and drops its regulator or station command.
    Close { element_id: String },
    /// Replaces the regulation command of the element.
    Regulate {
        element_id: String,
        regulation: RegulationControl,
    },
    /// Replaces the station command, including `Stopped`.
    Station {
        element_id: String,
        control: StationControl,
    },
}

impl EventAction {
    pub fn element_id(&self) -> &str {
        match self {
            Self::Open { element_id }
            | Self::Close { element_id }
            | Self::Regulate { element_id, .. }
            | Self::Station { element_id, .. } => element_id,
        }
    }

    /// Applies the command to the conditions. `initial` is the first knot of the schedule.
    pub(crate) fn apply(&self, conditions: &mut SimulationConditions, initial: &SimulationConditions) {
        match self {
            Self::Open { element_id: id } => {
                conditions.closed_elements.remove(id);
                if let Some(command) = initial.regulation.get(id)
                    && !matches!(command, RegulationControl::ForcedClosed)
                {
                    conditions.regulation.insert(id.clone(), *command);
                }
                if let Some(command) = initial.stations.get(id)
                    && !matches!(command, StationControl::Stopped)
                {
                    conditions.stations.insert(id.clone(), command.clone());
                }
            }
            Self::Close { element_id: id } => {
                conditions.regulation.remove(id);
                conditions.stations.remove(id);
                conditions.closed_elements.insert(id.clone());
            }
            Self::Regulate {
                element_id: id,
                regulation,
            } => {
                conditions.closed_elements.remove(id);
                conditions.regulation.insert(id.clone(), *regulation);
            }
            Self::Station {
                element_id: id,
                control,
            } => {
                conditions.closed_elements.remove(id);
                conditions.stations.insert(id.clone(), control.clone());
            }
        }
    }
}

/// A threshold event. It is armed when the condition is false; it triggers when the quantity
/// crosses `threshold` in `direction`, and is armed again only when the quantity has gone back
/// past `rearm_threshold`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionalEvent {
    pub id: String,
    pub quantity: EventQuantity,
    pub direction: CrossingDirection,
    /// Threshold in the unit of the quantity (Pa or kg/s).
    pub threshold: f64,
    /// Rearm threshold on the safe side: at most `threshold` for `above`, at least it for
    /// `below`. When omitted it equals `threshold`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rearm_threshold: Option<f64>,
    /// The crossing is bracketed between two accepted states at most this far apart.
    pub time_tolerance_s: f64,
    /// Delay between the trigger instant and the action.
    #[serde(default)]
    pub delay_s: f64,
    pub action: EventAction,
}

impl ConditionalEvent {
    /// Checks the declaration alone, without the network.
    pub fn check(&self) -> Result<(), String> {
        let id = &self.id;
        if id.is_empty() {
            return Err("event without identifier".into());
        }
        if !self.threshold.is_finite() {
            return Err(format!("event {id}: threshold must be finite"));
        }
        if let Some(rearm) = self.rearm_threshold {
            let ordered = match self.direction {
                CrossingDirection::Above => rearm <= self.threshold,
                CrossingDirection::Below => rearm >= self.threshold,
            };
            if !rearm.is_finite() || !ordered {
                return Err(format!(
                    "event {id}: the rearm threshold must lie on the safe side of the threshold"
                ));
            }
        }
        if !(self.time_tolerance_s.is_finite() && self.time_tolerance_s > 0.0) {
            return Err(format!("event {id}: time_tolerance_s must be positive"));
        }
        if !(self.delay_s.is_finite() && self.delay_s >= 0.0) {
            return Err(format!("event {id}: delay_s must be nonnegative"));
        }
        Ok(())
    }

    /// Checks the identifiers against the network.
    pub fn check_network(&self, network: &Network) -> Result<(), (String, String)> {
        let id = &self.id;
        match &self.quantity {
            EventQuantity::NodePressure { node_id } => {
                if !network.nodes.iter().any(|node| &node.id == node_id) {
                    return Err((format!("event {id}: unknown node"), node_id.clone()));
                }
            }
            EventQuantity::ElementFlow { element_id } => {
                if !network.elements.iter().any(|e| &e.link().id == element_id) {
                    return Err((format!("event {id}: unknown element"), element_id.clone()));
                }
            }
        }
        let target = self.action.element_id();
        match network.elements.iter().find(|e| e.link().id == target) {
            None => Err((format!("event {id}: unknown element of the action"), target.into())),
            Some(Element::Pipe { .. }) => Err((
                format!("event {id}: a pipe keeps its storage and cannot be commanded"),
                target.into(),
            )),
            Some(_) => Ok(()),
        }
    }

    /// The quantity read on an accepted state, if present there.
    pub(crate) fn value(&self, state: &TransientState) -> Option<f64> {
        match &self.quantity {
            EventQuantity::NodePressure { node_id } => state.pressure_pa_abs.get(node_id),
            EventQuantity::ElementFlow { element_id } => {
                state.element_inlet_flow_kg_s.get(element_id)
            }
        }
        .copied()
        .filter(|value| value.is_finite())
    }

    pub(crate) fn triggered(&self, value: f64) -> bool {
        match self.direction {
            CrossingDirection::Above => value > self.threshold,
            CrossingDirection::Below => value < self.threshold,
        }
    }

    pub(crate) fn rearmed(&self, value: f64) -> bool {
        let rearm = self.rearm_threshold.unwrap_or(self.threshold);
        match self.direction {
            CrossingDirection::Above => value <= rearm,
            CrossingDirection::Below => value >= rearm,
        }
    }
}

/// Instants of one firing of an event, published with the series.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EventRecord {
    pub event_id: String,
    /// End of the first accepted step on the triggered side of the threshold.
    pub trigger_time_s: f64,
    /// Last accepted instant on the other side: the crossing lies in this interval.
    pub bracket_start_s: f64,
    /// False when the step could not be reduced down to the declared tolerance.
    pub tolerance_met: bool,
    /// `trigger_time_s` plus the delay.
    pub action_time_s: f64,
    /// Value of the quantity at `trigger_time_s`.
    pub trigger_value: f64,
}

/// Strength of the threshold evidence on the integrated part of the study.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventMonitoringStatus {
    /// Assessment at numerical observations. Continuous compliance remains unknown.
    #[default]
    Sampled,
    /// At least one crossing lacks the required temporal resolution or confirmation.
    Unresolved,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UnresolvedEventReason {
    /// Opposite accepted endpoints, with a bracket wider than the requested tolerance.
    TimeTolerance,
    /// A solver stage indicates a crossing, without a triggered accepted endpoint.
    InteriorWitness,
    /// The monitored quantity is missing at an accepted endpoint.
    MissingObservation,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnresolvedEventInterval {
    pub event_id: String,
    pub start_time_s: f64,
    pub end_time_s: f64,
    pub reason: UnresolvedEventReason,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct EventMonitoring {
    pub status: EventMonitoringStatus,
    pub unresolved_intervals: Vec<UnresolvedEventInterval>,
}

impl EventMonitoring {
    pub(crate) fn record(
        &mut self,
        event: &ConditionalEvent,
        start_time_s: f64,
        end_time_s: f64,
        reason: UnresolvedEventReason,
    ) {
        self.status = EventMonitoringStatus::Unresolved;
        self.unresolved_intervals.push(UnresolvedEventInterval {
            event_id: event.id.clone(),
            start_time_s,
            end_time_s,
            reason,
        });
    }
}
