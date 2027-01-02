//! Piecewise physical boundary conditions for a transient study.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    events::{ConditionalEvent, EventAction},
    quality::TransportBoundary,
};
use crate::{
    gas::composition::Composition,
    network::{
        RegulationControl, SimulationConditions, StationControl, StationSetpoint,
        regulation::ServiceControl,
    },
    units::{MassFlow, NormalVolumeFlow, Pressure, Temperature},
};

/// Interpolation of the interval ending at a knot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transition {
    /// Hold the preceding command until this knot, then apply the new one.
    Hold,
    /// Ramp continuously from the preceding knot to this one.
    Linear,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryKnot {
    pub time_s: f64,
    pub conditions: SimulationConditions,
    pub transition: Transition,
}

/// A held replacement of the injection recipe overrides at this physical instant.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InjectionCompositionKnot {
    pub time_s: f64,
    /// Omitted nodes keep their base input recipe. An empty map restores every base recipe.
    pub injection_composition: BTreeMap<String, Composition>,
}

/// A held replacement of the injection temperature overrides at this physical instant.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InjectionTemperatureKnot {
    pub time_s: f64,
    /// Omitted nodes keep their base input value. An empty map restores every base temperature.
    pub injection_temperature_k: BTreeMap<String, Temperature>,
}

#[derive(Clone, Debug, Error)]
#[error("{0}")]
pub struct ScheduleError(String);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(try_from = "ScheduleInput")]
pub struct BoundarySchedule {
    knots: Vec<BoundaryKnot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    left_limits: Vec<SimulationConditions>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    injection_composition_knots: Vec<InjectionCompositionKnot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    injection_temperature_knots: Vec<InjectionTemperatureKnot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    conditional_events: Vec<ConditionalEvent>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScheduleInput {
    knots: Vec<BoundaryKnot>,
    #[serde(default)]
    left_limits: Vec<SimulationConditions>,
    #[serde(default)]
    injection_composition_knots: Vec<InjectionCompositionKnot>,
    #[serde(default)]
    injection_temperature_knots: Vec<InjectionTemperatureKnot>,
    #[serde(default)]
    conditional_events: Vec<ConditionalEvent>,
}

impl TryFrom<ScheduleInput> for BoundarySchedule {
    type Error = ScheduleError;

    fn try_from(input: ScheduleInput) -> Result<Self, Self::Error> {
        let schedule = if input.left_limits.is_empty() {
            Self::new(input.knots)?
        } else {
            Self::with_left_limits(input.knots, input.left_limits)?
        };
        schedule
            .with_injection_composition(input.injection_composition_knots)?
            .with_injection_temperature(input.injection_temperature_knots)?
            .with_conditional_events(input.conditional_events)
    }
}

impl BoundarySchedule {
    pub fn new(knots: Vec<BoundaryKnot>) -> Result<Self, ScheduleError> {
        Self::checked(knots, Vec::new())
    }

    /// Builds a schedule that can ramp and jump at the same instant, for example when
    /// a pressure ramp crosses a mass-flow step. Each entry describes the interval's
    /// left-hand value before applying the corresponding knot's right-hand conditions.
    /// Entry zero is the command before departure, including when resuming a saved state.
    pub fn with_left_limits(
        knots: Vec<BoundaryKnot>,
        left_limits: Vec<SimulationConditions>,
    ) -> Result<Self, ScheduleError> {
        if left_limits.len() != knots.len() {
            return Err(ScheduleError("expected one left limit per knot".into()));
        }
        Self::checked(knots, left_limits)
    }

    fn checked(
        knots: Vec<BoundaryKnot>,
        left_limits: Vec<SimulationConditions>,
    ) -> Result<Self, ScheduleError> {
        if knots.first().is_none_or(|first| first.time_s != 0.0) {
            return Err(ScheduleError("boundary schedule must start at 0 s".into()));
        }
        for (index, pair) in knots.windows(2).enumerate() {
            let [from, to] = [&pair[0], &pair[1]];
            if !to.time_s.is_finite() || to.time_s <= from.time_s {
                return Err(ScheduleError(
                    "boundary times must increase strictly".into(),
                ));
            }
            if to.transition == Transition::Linear {
                let left = left_limits.get(index + 1).unwrap_or(&to.conditions);
                blend(&from.conditions, left, 0.5).map_err(|error| {
                    ScheduleError(format!("linear segment ending at {} s: {error}", to.time_s))
                })?;
            }
        }
        Ok(Self {
            knots,
            left_limits,
            injection_composition_knots: Vec::new(),
            injection_temperature_knots: Vec::new(),
            conditional_events: Vec::new(),
        })
    }

    /// Adds threshold events. Identifiers must be unique; each declaration is checked alone.
    pub fn with_conditional_events(
        mut self,
        events: Vec<ConditionalEvent>,
    ) -> Result<Self, ScheduleError> {
        for (index, event) in events.iter().enumerate() {
            event.check().map_err(ScheduleError)?;
            if events[..index].iter().any(|other| other.id == event.id) {
                return Err(ScheduleError(format!("duplicate event {}", event.id)));
            }
        }
        self.conditional_events = events;
        Ok(self)
    }

    pub fn conditional_events(&self) -> &[ConditionalEvent] {
        &self.conditional_events
    }

    /// The schedule with commands applied from their instants on, each as a declared
    /// discontinuity: a knot is inserted at the instant when none exists, and the command is
    /// applied to that knot and to every later knot (and left limit), so that later knots do
    /// not undo it. Commands at the same instant follow the declaration order, even after
    /// different delays.
    pub(crate) fn with_actions(
        &self,
        actions: &[(f64, usize, &EventAction)],
    ) -> Result<Self, ScheduleError> {
        let initial = self.knots[0].conditions.clone();
        let mut knots = self.knots.clone();
        let mut lefts: Vec<SimulationConditions> = knots
            .iter()
            .enumerate()
            .map(|(i, knot)| {
                self.left_limits
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| knot.conditions.clone())
            })
            .collect();
        let mut ordered: Vec<_> = actions.to_vec();
        ordered.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (time_s, _, action) in ordered {
            check_time(time_s)?;
            let mut index = knots.partition_point(|knot| knot.time_s < time_s);
            if knots.get(index).is_none_or(|knot| knot.time_s != time_s) {
                let current = Self {
                    knots: knots.clone(),
                    left_limits: lefts.clone(),
                    injection_composition_knots: Vec::new(),
                    injection_temperature_knots: Vec::new(),
                    conditional_events: Vec::new(),
                };
                let left = current.sample_side(time_s, true)?;
                let right = current.sample_side(time_s, false)?;
                // Inside a ramp the new knot keeps ramping up to the instant, then jumps.
                let transition = if knots
                    .get(index)
                    .is_some_and(|knot| knot.transition == Transition::Linear)
                {
                    Transition::Linear
                } else {
                    Transition::Hold
                };
                knots.insert(
                    index,
                    BoundaryKnot {
                        time_s,
                        conditions: right,
                        transition,
                    },
                );
                lefts.insert(index, left);
            }
            index = knots.partition_point(|knot| knot.time_s < time_s);
            for (j, knot) in knots.iter_mut().enumerate().skip(index) {
                action.apply(&mut knot.conditions, &initial);
                if j > index {
                    action.apply(&mut lefts[j], &initial);
                }
            }
        }
        let mut next = Self::with_left_limits(knots, lefts)?;
        next.injection_composition_knots
            .clone_from(&self.injection_composition_knots);
        next.injection_temperature_knots
            .clone_from(&self.injection_temperature_knots);
        next.conditional_events.clone_from(&self.conditional_events);
        Ok(next)
    }

    /// Adds right-continuous recipe overrides, held until the next composition knot.
    pub fn with_injection_composition(
        mut self,
        knots: Vec<InjectionCompositionKnot>,
    ) -> Result<Self, ScheduleError> {
        validate_source_times(knots.iter().map(|knot| knot.time_s))?;
        self.injection_composition_knots = knots;
        Ok(self)
    }

    /// Adds right-continuous temperature overrides, held until the next temperature knot.
    pub fn with_injection_temperature(
        mut self,
        knots: Vec<InjectionTemperatureKnot>,
    ) -> Result<Self, ScheduleError> {
        validate_source_times(knots.iter().map(|knot| knot.time_s))?;
        self.injection_temperature_knots = knots;
        Ok(self)
    }

    /// The injection temperature overrides at a physical instant, including a knot at that instant.
    pub fn sample_injection_temperature(
        &self,
        time_s: f64,
    ) -> Result<Option<&BTreeMap<String, Temperature>>, ScheduleError> {
        check_time(time_s)?;
        Ok(self.injection_temperature_side(time_s, false))
    }

    pub(crate) fn interval_end_injection_temperature(
        &self,
        time_s: f64,
    ) -> Option<&BTreeMap<String, Temperature>> {
        self.injection_temperature_side(time_s, true)
    }

    fn injection_temperature_side(
        &self,
        time_s: f64,
        left_limit: bool,
    ) -> Option<&BTreeMap<String, Temperature>> {
        let next = self
            .injection_temperature_knots
            .partition_point(|knot| knot.time_s < time_s || (!left_limit && knot.time_s == time_s));
        next.checked_sub(1)
            .map(|index| &self.injection_temperature_knots[index].injection_temperature_k)
    }

    /// The injection recipe overrides at a physical instant, including a knot at that instant.
    pub fn sample_injection_composition(
        &self,
        time_s: f64,
    ) -> Result<Option<&BTreeMap<String, Composition>>, ScheduleError> {
        check_time(time_s)?;
        Ok(self.injection_composition_side(time_s, false))
    }

    pub(crate) fn interval_end_injection_composition(
        &self,
        time_s: f64,
    ) -> Option<&BTreeMap<String, Composition>> {
        self.injection_composition_side(time_s, true)
    }

    fn injection_composition_side(
        &self,
        time_s: f64,
        left_limit: bool,
    ) -> Option<&BTreeMap<String, Composition>> {
        let next = self
            .injection_composition_knots
            .partition_point(|knot| knot.time_s < time_s || (!left_limit && knot.time_s == time_s));
        next.checked_sub(1)
            .map(|index| &self.injection_composition_knots[index].injection_composition)
    }

    /// Transport at 0+. Keep the original boundary for later resets to the base
    /// input. Only an effective change needs a copy and an Euler restart.
    pub(super) fn initial_transport_change(
        &self,
        base: &TransportBoundary,
    ) -> Option<TransportBoundary> {
        let mut right = None;
        let recipes = self.injection_composition_side(0.0, false);
        for (id, mix) in recipes.into_iter().flatten() {
            if base.recipes.get(id) != Some(mix) {
                let changed = right.get_or_insert_with(|| base.clone());
                changed.recipes.insert(id.clone(), *mix);
            }
        }
        let temperatures = self.injection_temperature_side(0.0, false);
        for (id, t) in temperatures.into_iter().flatten() {
            if base.temperatures.get(id) != Some(t) {
                let changed = right.get_or_insert_with(|| base.clone());
                changed.temperatures.insert(id.clone(), *t);
            }
        }
        right
    }

    /// The right-continuous schedule, including extrapolation of the final held value.
    pub fn sample(&self, time_s: f64) -> Result<SimulationConditions, ScheduleError> {
        self.sample_side(time_s, false)
    }

    pub(crate) fn interval_end(&self, time_s: f64) -> Result<SimulationConditions, ScheduleError> {
        self.sample_side(time_s, true)
    }

    fn sample_side(
        &self,
        time_s: f64,
        left_limit: bool,
    ) -> Result<SimulationConditions, ScheduleError> {
        check_time(time_s)?;
        let next = self
            .knots
            .partition_point(|knot| knot.time_s < time_s || (!left_limit && knot.time_s == time_s));
        if next == 0 {
            return Ok(self
                .left_limits
                .first()
                .unwrap_or(&self.knots[0].conditions)
                .clone());
        }
        let from = &self.knots[next - 1];
        match self.knots.get(next) {
            Some(to) if to.transition == Transition::Linear && from.time_s < time_s => {
                let left = self.left_limits.get(next).unwrap_or(&to.conditions);
                if time_s == to.time_s {
                    return Ok(left.clone());
                }
                let fraction = (time_s - from.time_s) / (to.time_s - from.time_s);
                blend(&from.conditions, left, fraction)
            }
            _ => Ok(from.conditions.clone()),
        }
    }

    pub(crate) fn next_break(&self, time_s: f64) -> Option<f64> {
        let next = self.knots.partition_point(|knot| knot.time_s <= time_s);
        let next_composition = self
            .injection_composition_knots
            .partition_point(|knot| knot.time_s <= time_s);
        let next_temperature = self
            .injection_temperature_knots
            .partition_point(|knot| knot.time_s <= time_s);
        self.knots
            .get(next)
            .map(|knot| knot.time_s)
            .into_iter()
            .chain(
                self.injection_composition_knots
                    .get(next_composition)
                    .map(|knot| knot.time_s),
            )
            .chain(
                self.injection_temperature_knots
                    .get(next_temperature)
                    .map(|knot| knot.time_s),
            )
            .reduce(f64::min)
    }

    pub(crate) fn pressure_slope_break(&self, time: f64) -> bool {
        let i = self.knots.partition_point(|knot| knot.time_s < time);
        let Some(knot) = self.knots.get(i).filter(|knot| knot.time_s == time) else {
            return false;
        };
        let slope = |i: usize, node: &str| {
            let from = &self.knots[i];
            let Some(to) = self.knots.get(i + 1).filter(|to| to.transition == Transition::Linear) else {
                return 0.0;
            };
            let left = self.left_limits.get(i + 1).unwrap_or(&to.conditions);
            from.conditions.pressure_pa_abs.get(node).zip(left.pressure_pa_abs.get(node))
                .map_or(0.0, |(p0, p1)| (p1.pascals() - p0.pascals()) / (to.time_s - from.time_s))
        };
        knot.conditions.pressure_pa_abs.keys().any(|id| {
            let a = i.checked_sub(1).map_or(0.0, |j| slope(j, id));
            let b = slope(i, id);
            (a - b).abs() > 16.0 * f64::EPSILON * a.abs().max(b.abs()).max(1.0)
        })
    }

    pub(crate) fn jumps_at(&self, time_s: f64) -> bool {
        if time_s == 0.0 {
            return self
                .left_limits
                .first()
                .is_some_and(|left| *left != self.knots[0].conditions);
        }
        let next = self.knots.partition_point(|knot| knot.time_s < time_s);
        let hydraulic_jump = next > 0
            && self.knots.get(next).is_some_and(|knot| {
                knot.time_s == time_s
                    && match knot.transition {
                        Transition::Hold => knot.conditions != self.knots[next - 1].conditions,
                        Transition::Linear => self
                            .left_limits
                            .get(next)
                            .is_some_and(|left| *left != knot.conditions),
                    }
            });
        let recipe = |left_limit| {
            self.injection_composition_side(time_s, left_limit)
                .filter(|overrides| !overrides.is_empty())
        };
        let temperature = |left_limit| {
            self.injection_temperature_side(time_s, left_limit)
                .filter(|overrides| !overrides.is_empty())
        };
        hydraulic_jump
            || (time_s > 0.0
                && (recipe(true) != recipe(false) || temperature(true) != temperature(false)))
    }

    pub(crate) fn injection_composition_knots(&self) -> &[InjectionCompositionKnot] {
        &self.injection_composition_knots
    }

    pub(crate) fn injection_temperature_knots(&self) -> &[InjectionTemperatureKnot] {
        &self.injection_temperature_knots
    }

    pub(crate) fn knots(&self) -> &[BoundaryKnot] {
        &self.knots
    }
}

fn validate_source_times(times: impl Iterator<Item = f64>) -> Result<(), ScheduleError> {
    let mut previous = f64::NEG_INFINITY;
    for time in times {
        if !(time.is_finite() && time >= 0.0 && time > previous) {
            return Err(ScheduleError(
                "injection override times must be finite, nonnegative and strictly increasing"
                    .into(),
            ));
        }
        previous = time;
    }
    Ok(())
}

fn check_time(time_s: f64) -> Result<(), ScheduleError> {
    if !time_s.is_finite() || time_s < 0.0 {
        return Err(ScheduleError("invalid boundary sampling time".into()));
    }
    Ok(())
}

fn blend(
    a: &SimulationConditions,
    b: &SimulationConditions,
    w: f64,
) -> Result<SimulationConditions, ScheduleError> {
    if a.closed_elements != b.closed_elements || a.bypass_directions != b.bypass_directions {
        return Err(ScheduleError(
            "topology and bypass direction changes require a hold interval".into(),
        ));
    }
    let pressure = |a: Pressure, b: Pressure| {
        Pressure::from_pascals(lerp(a.pascals(), b.pascals(), w))
            .map_err(|error| ScheduleError(error.to_string()))
    };
    let mass = |a: MassFlow, b: MassFlow| {
        MassFlow::from_kg_per_second(lerp(a.kg_per_second(), b.kg_per_second(), w))
            .map_err(|error| ScheduleError(error.to_string()))
    };
    Ok(SimulationConditions {
        pressure_pa_abs: map(&a.pressure_pa_abs, &b.pressure_pa_abs, |a, b| {
            pressure(*a, *b)
        })?,
        mass_injection_kg_s: map(&a.mass_injection_kg_s, &b.mass_injection_kg_s, |a, b| {
            mass(*a, *b)
        })?,
        // A ramp stays in normal volume: the step converts it with the local gas it meets.
        normal_volume_flow: map(&a.normal_volume_flow, &b.normal_volume_flow, |a, b| {
            if a.reference() != b.reference() {
                return Err(ScheduleError(
                    "a normal-volume ramp needs one reference between its knots".into(),
                ));
            }
            NormalVolumeFlow::from_cubic_metres_per_second(
                lerp(a.cubic_metres_per_second(), b.cubic_metres_per_second(), w),
                a.reference(),
            )
            .map_err(|error| ScheduleError(error.to_string()))
        })?,
        regulation: map(&a.regulation, &b.regulation, |a, b| {
            Ok(match (*a, *b) {
                (RegulationControl::InService(a), RegulationControl::InService(b)) => {
                    RegulationControl::InService(ServiceControl {
                        pressure_setpoint_pa_abs: optional(
                            a.pressure_setpoint_pa_abs,
                            b.pressure_setpoint_pa_abs,
                            pressure,
                        )?,
                        flow_setpoint_kg_s: optional(
                            a.flow_setpoint_kg_s,
                            b.flow_setpoint_kg_s,
                            mass,
                        )?,
                        max_flow_kg_s: optional(a.max_flow_kg_s, b.max_flow_kg_s, mass)?,
                        droop_pa_per_kg_s: lerp(a.droop_pa_per_kg_s, b.droop_pa_per_kg_s, w),
                        inlet_pressure_setpoint_pa_abs: optional(
                            a.inlet_pressure_setpoint_pa_abs,
                            b.inlet_pressure_setpoint_pa_abs,
                            pressure,
                        )?,
                        min_inlet_pressure_pa_abs: optional(
                            a.min_inlet_pressure_pa_abs,
                            b.min_inlet_pressure_pa_abs,
                            pressure,
                        )?,
                        max_outlet_pressure_pa_abs: optional(
                            a.max_outlet_pressure_pa_abs,
                            b.max_outlet_pressure_pa_abs,
                            pressure,
                        )?,
                    })
                }
                (
                    RegulationControl::EffectiveCv { cv: a },
                    RegulationControl::EffectiveCv { cv: b },
                ) => RegulationControl::EffectiveCv { cv: lerp(a, b, w) },
                _ if a == b => *a,
                _ => return Err(incompatible()),
            })
        })?,
        stations: map(&a.stations, &b.stations, |a, b| {
            if a == b {
                return Ok(a.clone());
            }
            let (Some(start), Some(end)) = (a.operation(), b.operation()) else {
                return Err(incompatible());
            };
            let setpoint = match (start.setpoint, end.setpoint) {
                (
                    StationSetpoint::OutletPressurePaAbs { value: a },
                    StationSetpoint::OutletPressurePaAbs { value: b },
                ) => StationSetpoint::OutletPressurePaAbs {
                    value: pressure(*a, *b)?,
                },
                (
                    StationSetpoint::InletPressurePaAbs { value: a },
                    StationSetpoint::InletPressurePaAbs { value: b },
                ) => StationSetpoint::InletPressurePaAbs {
                    value: pressure(*a, *b)?,
                },
                (
                    StationSetpoint::InletMassFlowKgS { value: a },
                    StationSetpoint::InletMassFlowKgS { value: b },
                ) => StationSetpoint::InletMassFlowKgS {
                    value: mass(*a, *b)?,
                },
                (
                    StationSetpoint::PressureRatio { value: a },
                    StationSetpoint::PressureRatio { value: b },
                ) => StationSetpoint::PressureRatio {
                    value: lerp(*a, *b, w),
                },
                (
                    StationSetpoint::SpeedPerS {
                        machine_id,
                        value: a,
                    },
                    StationSetpoint::SpeedPerS {
                        machine_id: other,
                        value: b,
                    },
                ) if machine_id == other => StationSetpoint::SpeedPerS {
                    machine_id: machine_id.clone(),
                    value: lerp(*a, *b, w),
                },
                _ => return Err(incompatible()),
            };
            if let (StationControl::Simplified(a), StationControl::Simplified(b)) = (a, b) {
                if a.configuration_id != b.configuration_id || a.model != b.model || a.load_sharing != b.load_sharing {
                    return Err(incompatible());
                }
                let mut intermediate = a.clone();
                intermediate.setpoint = setpoint;
                return Ok(StationControl::Simplified(intermediate));
            }
            let (StationControl::InService(a), StationControl::InService(b)) = (a, b) else {
                return Err(incompatible());
            };
            let mut intermediate = a.clone();
            intermediate.setpoint = b.setpoint.clone();
            intermediate.ramp_fraction = b.ramp_fraction;
            if intermediate != *b {
                return Err(ScheduleError(
                    "station configuration or auxiliary setting changes require a hold interval"
                        .into(),
                ));
            }
            intermediate.setpoint = setpoint;
            // Absent is one; two absent values stay absent.
            intermediate.ramp_fraction = match (a.ramp_fraction, b.ramp_fraction) {
                (None, None) => None,
                (a, b) => {
                    let (a, b) = (a.unwrap_or(1.0), b.unwrap_or(1.0));
                    Some(lerp(a, b, w))
                }
            };
            Ok(StationControl::InService(intermediate))
        })?,
        closed_elements: a.closed_elements.clone(),
        bypass_directions: a.bypass_directions.clone(),
    })
}

fn lerp(a: f64, b: f64, w: f64) -> f64 {
    // A linear schedule may hold one command while another changes.
    // Rounding two separate products can perturb even a constant command.
    if a == b { a } else { (1.0 - w) * a + w * b }
}

fn incompatible() -> ScheduleError {
    ScheduleError("boundary identities and command types must agree along a ramp".into())
}

fn map<T>(
    a: &BTreeMap<String, T>,
    b: &BTreeMap<String, T>,
    value: impl Fn(&T, &T) -> Result<T, ScheduleError>,
) -> Result<BTreeMap<String, T>, ScheduleError> {
    if a.len() != b.len() {
        return Err(incompatible());
    }
    a.iter()
        .map(|(key, a)| {
            let b = b.get(key).ok_or_else(incompatible)?;
            value(a, b)
                .map(|v| (key.clone(), v))
                .map_err(|error| ScheduleError(format!("{key}: {error}")))
        })
        .collect()
}

fn optional<T>(
    a: Option<T>,
    b: Option<T>,
    value: impl Fn(T, T) -> Result<T, ScheduleError>,
) -> Result<Option<T>, ScheduleError> {
    match (a, b) {
        (Some(a), Some(b)) => value(a, b).map(Some),
        (None, None) => Ok(None),
        _ => Err(incompatible()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_commands_are_fixed_points_of_linear_interpolation() {
        for magnitude in [
            0.0,
            f64::from_bits(1),
            f64::MIN_POSITIVE,
            1.0e-12,
            0.3,
            7.41,
            101_325.0,
            4_121_559.0,
            f64::MAX,
        ] {
            for a in [magnitude, -magnitude] {
                for k in 0..=73 {
                    let w = f64::from(k) / 73.0;
                    assert_eq!(lerp(a, a, w).to_bits(), a.to_bits());
                    for b in [a.next_up(), -a, 17.0] {
                        if b.is_finite() && a != b {
                            let old = (1.0 - w) * a + w * b;
                            assert_eq!(lerp(a, b, w).to_bits(), old.to_bits());
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn varying_withdrawal_does_not_move_fixed_pressure_or_flow() {
        let knot = |time_s, rate| {
            let mut conditions = SimulationConditions::default();
            conditions.pressure_pa_abs.insert(
                "s".into(),
                Pressure::from_pascals(4_121_559.0).unwrap(),
            );
            for (id, flow) in [("entry", 7.41), ("exit", rate)] {
                conditions
                    .mass_injection_kg_s
                    .insert(id.into(), MassFlow::from_kg_per_second(flow).unwrap());
            }
            BoundaryKnot {
                time_s,
                conditions,
                transition: Transition::Linear,
            }
        };
        let plan = BoundarySchedule::new(vec![knot(0., -1.), knot(73., -3.)]).unwrap();
        for time in 1..73 {
            let t = f64::from(time);
            let state = plan.sample(t).unwrap();
            assert_eq!(state.pressure_pa_abs["s"].pascals(), 4_121_559.0);
            assert_eq!(state.mass_injection_kg_s["entry"].kg_per_second(), 7.41);
            let flow = state.mass_injection_kg_s["exit"].kg_per_second();
            assert!((flow + 1.0 + 2.0 * (t / 73.0)).abs() <= 4.0 * f64::EPSILON);
        }
    }

    #[test]
    fn a_zero_time_knot_can_describe_both_sides_of_a_restart() {
        let left = SimulationConditions::default();
        let mut right = left.clone();
        right
            .mass_injection_kg_s
            .insert("a".into(), MassFlow::from_kg_per_second(2.0).unwrap());
        for transition in [Transition::Hold, Transition::Linear] {
            let first = BoundaryKnot {
                time_s: 0.0,
                conditions: right.clone(),
                transition,
            };
            let plan = BoundarySchedule::with_left_limits(vec![first.clone()], vec![left.clone()])
                .unwrap();
            assert_eq!(plan.interval_end(0.0).unwrap(), left);
            assert_eq!(plan.sample(0.0).unwrap(), right);
            assert_eq!(plan.interval_end(120.0).unwrap(), right);
            assert!(plan.jumps_at(0.0));
            let implicit = BoundarySchedule::new(vec![first]).unwrap();
            assert_eq!(implicit.interval_end(0.0).unwrap(), right);
            assert!(!implicit.jumps_at(0.0));
        }
    }

    #[test]
    fn initial_transport_distinguishes_a_temperature_jump_from_a_repeated_input() {
        let plan = BoundarySchedule::new(vec![BoundaryKnot {
            time_s: 0.0,
            conditions: SimulationConditions::default(),
            transition: Transition::Hold,
        }])
        .unwrap();
        let initial = Temperature::from_kelvin(300.0).unwrap();
        let hotter = Temperature::from_kelvin(310.0).unwrap();
        let base = TransportBoundary {
            temperatures: [("a".into(), initial)].into(),
            ..Default::default()
        };
        for (time_s, value, jump) in [
            (0.0, initial, false),
            (0.0, hotter, true),
            (1.0, hotter, false),
        ] {
            let scheduled = plan
                .clone()
                .with_injection_temperature(vec![InjectionTemperatureKnot {
                    time_s,
                    injection_temperature_k: [("a".into(), value)].into(),
                }])
                .unwrap();
            let right = scheduled.initial_transport_change(&base);
            assert_eq!(right.map(|r| r.temperatures["a"]), jump.then_some(hotter));
            assert_eq!(base.temperatures["a"], initial);
        }
    }

    #[test]
    fn equal_action_times_use_declaration_order_even_if_trigger_order_differs() {
        let open = EventAction::Open { element_id: "gate".into() };
        let close = EventAction::Close { element_id: "gate".into() };
        let schedule = BoundarySchedule::new(vec![BoundaryKnot {
            time_s: 0.0,
            conditions: SimulationConditions::default(),
            transition: Transition::Hold,
        }])
        .unwrap();
        // The second declaration triggered first, but both commands take effect at 10 s.
        let rebuilt = schedule.with_actions(&[(10.0, 1, &close), (10.0, 0, &open)]).unwrap();
        assert!(!rebuilt.interval_end(10.0).unwrap().closed_elements.contains("gate"));
        assert!(rebuilt.sample(10.0).unwrap().closed_elements.contains("gate"));
    }
}
