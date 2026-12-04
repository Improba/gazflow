use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::{
    network::{Element, Network, RegulationControl, SimulationConditions},
    transient::{BoundaryKnot, BoundarySchedule, Transition},
    units::{MassFlow, Pressure},
};
use serde::{Deserialize, Serialize};

use super::{Problem, Result};

#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profiles {
    #[serde(default)]
    pressure_pa_abs: BTreeMap<String, Profile<Pressure>>,
    #[serde(default)]
    mass_injection_kg_s: BTreeMap<String, Profile<MassFlow>>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Profile<T> {
    interpolation: Interpolation,
    points: Vec<Point<T>>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Interpolation {
    Step,
    Linear,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Point<T> {
    time_s: f64,
    value: T,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    time_s: f64,
    element_id: String,
    action: Action,
    regulation: Option<RegulationControl>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Open,
    Close,
    Regulate,
}

impl Profiles {
    pub(super) fn schedule(
        &self,
        network: &Network,
        base: &SimulationConditions,
        events: &[Event],
        output_times: &[f64],
        duration: f64,
    ) -> Result<BoundarySchedule> {
        let nodes: BTreeSet<_> = network.nodes.iter().map(|node| node.id.as_str()).collect();
        let elements: BTreeMap<_, _> = network
            .elements
            .iter()
            .map(|element| (element.link().id.as_str(), element))
            .collect();
        let mut times = vec![0.0];
        for (field, map) in [
            (
                "pressure_pa_abs",
                Self::times(&self.pressure_pa_abs, duration)?,
            ),
            (
                "mass_injection_kg_s",
                Self::times(&self.mass_injection_kg_s, duration)?,
            ),
        ] {
            for (id, knots) in map {
                if !nodes.contains(id) {
                    return Err(Problem::input(
                        format!("boundary_profiles.{field}"),
                        "nœud inconnu",
                    )
                    .with_object(id.into()));
                }
                times.extend(knots);
            }
        }
        let mut events: Vec<_> = events.iter().collect();
        events.sort_by(|a, b| {
            a.time_s
                .total_cmp(&b.time_s)
                .then_with(|| a.element_id.cmp(&b.element_id))
        });
        for pair in events.windows(2) {
            if pair[0].time_s == pair[1].time_s && pair[0].element_id == pair[1].element_id {
                return Err(
                    Problem::input("events", "deux commandes simultanées sur un ouvrage")
                        .with_object(pair[0].element_id.clone()),
                );
            }
        }
        for event in &events {
            check_time("events.time_s", event.time_s, duration)?;
            let element = elements.get(event.element_id.as_str()).ok_or_else(|| {
                Problem::input("events.element_id", "ouvrage inconnu")
                    .with_object(event.element_id.clone())
            })?;
            if matches!(element, Element::Pipe { .. }) {
                return Err(Problem::input(
                    "events.element_id",
                    "utiliser un organe distinct pour isoler une conduite et conserver son stock",
                )
                .with_object(event.element_id.clone()));
            }
            if matches!(event.action, Action::Regulate) != event.regulation.is_some() {
                return Err(Problem::input(
                    "events.regulation",
                    "consigne requise uniquement avec l’action regulate",
                ));
            }
            times.push(event.time_s);
        }
        for &time in output_times {
            check_time("output_times_s", time, duration)?;
            times.push(time);
        }
        let mut sorted_outputs = output_times.to_vec();
        sorted_outputs.sort_by(f64::total_cmp);
        if sorted_outputs.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(Problem::input(
                "output_times_s",
                "instants distincts attendus",
            ));
        }
        times.sort_by(f64::total_cmp);
        times.dedup_by(|a, b| a == b);

        let mut commands = base.clone();
        let mut events = events.into_iter().peekable();
        let mut knots = Vec::with_capacity(times.len());
        let mut left_limits = Vec::with_capacity(times.len());
        for time_s in times {
            let left = self.conditions(&commands, time_s, true)?;
            while events.peek().is_some_and(|event| event.time_s == time_s) {
                let event = events.next().expect("peeked event");
                event.apply(&mut commands, base)?;
            }
            let conditions = self.conditions(&commands, time_s, false)?;
            left_limits.push(left);
            knots.push(BoundaryKnot {
                time_s,
                conditions,
                transition: Transition::Linear,
            });
        }
        BoundarySchedule::with_left_limits(knots, left_limits)
            .map_err(|error| Problem::input("boundary_profiles", error.to_string()))
    }

    fn times<T>(
        profiles: &BTreeMap<String, Profile<T>>,
        duration: f64,
    ) -> Result<Vec<(&str, Vec<f64>)>> {
        profiles
            .iter()
            .map(|(id, profile)| {
                let times: Vec<_> = profile.points.iter().map(|point| point.time_s).collect();
                if times.first() != Some(&0.0) || times.windows(2).any(|pair| pair[0] >= pair[1]) {
                    return Err(Problem::input(
                        "boundary_profiles",
                        "instants strictement croissants commençant à zéro",
                    )
                    .with_object(id.clone()));
                }
                for &time in &times {
                    check_time("boundary_profiles.points.time_s", time, duration)?;
                }
                Ok((id.as_str(), times))
            })
            .collect()
    }

    fn conditions(
        &self,
        base: &SimulationConditions,
        time: f64,
        left: bool,
    ) -> Result<SimulationConditions> {
        let mut conditions = base.clone();
        for (id, profile) in &self.pressure_pa_abs {
            let value = profile.at(time, left, Pressure::pascals);
            let value = Pressure::from_pascals(value).map_err(|error| {
                Problem::input("boundary_profiles.pressure_pa_abs", error.to_string())
                    .with_object(id.clone())
            })?;
            conditions.pressure_pa_abs.insert(id.clone(), value);
        }
        for (id, profile) in &self.mass_injection_kg_s {
            let value = profile.at(time, left, MassFlow::kg_per_second);
            let value = MassFlow::from_kg_per_second(value).map_err(|error| {
                Problem::input("boundary_profiles.mass_injection_kg_s", error.to_string())
                    .with_object(id.clone())
            })?;
            conditions.mass_injection_kg_s.insert(id.clone(), value);
        }
        Ok(conditions)
    }
}

impl<T: Copy> Profile<T> {
    fn at(&self, time: f64, left: bool, number: impl Fn(T) -> f64) -> f64 {
        let index = self
            .points
            .partition_point(|point| point.time_s < time || (!left && point.time_s == time));
        let Some(previous) = index.checked_sub(1).map(|i| &self.points[i]) else {
            return number(self.points[0].value);
        };
        match (&self.interpolation, self.points.get(index)) {
            (Interpolation::Linear, Some(next)) if time == next.time_s => number(next.value),
            (Interpolation::Linear, Some(next)) => {
                let fraction = (time - previous.time_s) / (next.time_s - previous.time_s);
                (1.0 - fraction) * number(previous.value) + fraction * number(next.value)
            }
            _ => number(previous.value),
        }
    }
}

impl Event {
    fn apply(
        &self,
        conditions: &mut SimulationConditions,
        initial: &SimulationConditions,
    ) -> Result<()> {
        let id = &self.element_id;
        match self.action {
            Action::Open => {
                conditions.closed_elements.remove(id);
                if let Some(command) = initial.regulation.get(id) {
                    if !matches!(command, RegulationControl::ForcedClosed) {
                        conditions.regulation.insert(id.clone(), *command);
                    }
                }
                if let Some(command) = initial.stations.get(id) {
                    if !matches!(command, gazflow_core::network::StationControl::Stopped) {
                        conditions.stations.insert(id.clone(), command.clone());
                    }
                }
            }
            Action::Close => {
                conditions.regulation.remove(id);
                conditions.stations.remove(id);
                conditions.closed_elements.insert(id.clone());
            }
            Action::Regulate => {
                conditions.closed_elements.remove(id);
                conditions
                    .regulation
                    .insert(id.clone(), self.regulation.expect("checked regulation"));
            }
        }
        Ok(())
    }
}

fn check_time(field: &str, time: f64, duration: f64) -> Result<()> {
    if !time.is_finite() || !(0.0..=duration).contains(&time) {
        return Err(Problem::input(field, "instant hors de la durée déclarée"));
    }
    Ok(())
}
