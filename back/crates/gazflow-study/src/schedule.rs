use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::{
    network::{
        Element, Network, RegulationControl, SimulationConditions, StationControl, StationSetpoint,
    },
    transient::{BoundaryKnot, BoundarySchedule, Transition},
    units::{MassFlow, Pressure},
};
use serde::{Deserialize, Serialize};

use crate::{Result, StudyError as Problem};

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Profiles {
    #[serde(default)]
    pressure_pa_abs: BTreeMap<String, Profile<Pressure>>,
    #[serde(default)]
    mass_injection_kg_s: BTreeMap<String, Profile<MassFlow>>,
    // Historical studies sign the serialized input. Preserve their bytes when absent.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    station_speed_per_s: BTreeMap<String, Profile<f64>>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Profile<T> {
    interpolation: Interpolation,
    points: Vec<Point<T>>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Interpolation {
    Step,
    Linear,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Point<T> {
    time_s: f64,
    value: T,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Event {
    time_s: f64,
    element_id: String,
    #[serde(deserialize_with = "read_action")]
    action: Action,
    #[serde(skip_serializing_if = "Option::is_none")]
    regulation: Option<RegulationControl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    control: Option<StationControl>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Open,
    Close,
    Regulate,
    Station,
}

fn read_action<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> std::result::Result<Action, D::Error> {
    let action = String::deserialize(input)?;
    if action == "rupture" {
        return Err(serde::de::Error::custom(
            "L’action rupture est hors domaine. Le calcul suppose une conduite intacte.",
        ));
    }
    Action::deserialize(serde::de::IntoDeserializer::into_deserializer(action))
}

impl Profiles {
    pub(super) fn pressure_control(
        &mut self,
        id: &str,
        time_s: f64,
        frozen_until_s: f64,
    ) -> Result<&mut Pressure> {
        control(&mut self.pressure_pa_abs, id, time_s, frozen_until_s)
    }

    pub(super) fn injection_control(
        &mut self,
        id: &str,
        time_s: f64,
        frozen_until_s: f64,
    ) -> Result<&mut MassFlow> {
        control(&mut self.mass_injection_kg_s, id, time_s, frozen_until_s)
    }

    // Restore only the editable withdrawals before checking the rest of the study byte for byte.
    pub(super) fn restore_withdrawals(&mut self, original: &Self, id: &str, cut: f64) {
        if let (Some(new), Some(old)) = (
            self.mass_injection_kg_s.get_mut(id),
            original.mass_injection_kg_s.get(id),
        ) {
            let mut previous = None;
            for (point, before) in new.points.iter_mut().zip(&old.points) {
                if point.time_s > cut
                    && (matches!(new.interpolation, Interpolation::Step)
                        || previous.is_some_and(|time| time >= cut))
                    && point.value.kg_per_second() <= 0.0
                    && before.value.kg_per_second() <= 0.0
                {
                    point.value = before.value;
                }
                previous = Some(point.time_s);
            }
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.pressure_pa_abs.is_empty()
            && self.mass_injection_kg_s.is_empty()
            && self.station_speed_per_s.is_empty()
    }

    pub(super) fn check_event_target(&self, id: &str) -> Result<()> {
        if self.station_speed_per_s.contains_key(id) {
            return Err(speed_error(
                id,
                "une station pilotée en vitesse ne peut recevoir un événement",
            ));
        }
        Ok(())
    }

    pub(super) fn dispatch(
        linear: BTreeMap<String, Vec<(f64, f64)>>,
        held: BTreeMap<String, Vec<(f64, f64)>>,
    ) -> Result<Self> {
        let mass_injection_kg_s = linear
            .into_iter()
            .map(|(id, points)| (id, points, Interpolation::Linear))
            .chain(
                held.into_iter()
                    .map(|(id, points)| (id, points, Interpolation::Step)),
            )
            .map(|(id, points, interpolation)| {
                let points = points
                    .into_iter()
                    .map(|(time_s, rate)| {
                        MassFlow::from_kg_per_second(rate)
                            .map(|value| Point { time_s, value })
                            .map_err(|why| {
                                Problem::input("dispatch.mass_injection_kg_s", why.to_string())
                                    .with_object(id.clone())
                            })
                    })
                    .collect::<Result<Vec<_>>>()?;
                Ok((
                    id,
                    Profile {
                        interpolation,
                        points,
                    },
                ))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            mass_injection_kg_s,
            ..Self::default()
        })
    }

    // Both the preflight count and actual expansion must use the same union.
    // This stage retains only times and event references, never network states.
    pub(super) fn schedule_times<'a>(
        &self,
        network: &Network,
        base: &SimulationConditions,
        events: &'a [Event],
        output_times: &[f64],
        duration: f64,
    ) -> Result<(Vec<f64>, Vec<&'a Event>)> {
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
        for (id, knots) in Self::times(&self.station_speed_per_s, duration)? {
            let element = elements
                .get(id)
                .ok_or_else(|| speed_error(id, "station inconnue"))?;
            self.station_speed_per_s[id].validate_speed(id, element, base)?;
            times.extend(knots);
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
            self.check_event_target(&event.element_id)?;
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
            if matches!(event.action, Action::Station) != event.control.is_some() {
                return Err(Problem::input(
                    "events.control",
                    "commande requise uniquement avec l’action station",
                )
                .with_object(event.element_id.clone()));
            }
            if let Some(command) = &event.control {
                command.validate(&event.element_id, element)?;
                if event.time_s >= duration {
                    return Err(Problem::input(
                        "events.time_s",
                        "une commande de station doit précéder la fin du calcul",
                    )
                    .with_object(event.element_id.clone()));
                }
            }
            times.push(event.time_s);
        }
        for &time in output_times {
            check_time("output_times_s", time, duration)?;
            times.push(time);
        }
        times.sort_by(f64::total_cmp);
        times.dedup_by(|a, b| a == b);
        Ok((times, events))
    }

    pub(super) fn schedule(
        &self,
        network: &Network,
        base: &SimulationConditions,
        events: &[Event],
        output_times: &[f64],
        duration: f64,
    ) -> Result<BoundarySchedule> {
        let (times, events) = self.schedule_times(network, base, events, output_times, duration)?;
        let mut commands = base.clone();
        let mut events = events.into_iter().peekable();
        let mut knots = Vec::with_capacity(times.len());
        let mut left_limits = Vec::with_capacity(times.len());
        for time_s in times {
            // Before the first profile value the initial command still applies.
            // An omitted mass boundary already means zero at a free node.
            let left = if time_s == 0.0 {
                let mut initial = commands.clone();
                for id in self.mass_injection_kg_s.keys() {
                    initial
                        .mass_injection_kg_s
                        .entry(id.clone())
                        .or_insert_with(|| MassFlow::from_kg_per_second(0.0).expect("zero rate"));
                }
                initial
            } else {
                self.conditions(&commands, time_s, true)?
            };
            let mut station_change = false;
            while events.peek().is_some_and(|event| event.time_s == time_s) {
                let event = events.next().expect("peeked event");
                station_change |= matches!(event.action, Action::Station);
                event.apply(&mut commands, base)?;
            }
            let conditions = self.conditions(&commands, time_s, false)?;
            if station_change {
                network.validate_simulation(&conditions)?;
            }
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
        for (id, profile) in &self.station_speed_per_s {
            let Some(StationControl::InService(service)) = conditions.stations.get_mut(id) else {
                return Err(speed_error(id, "station hors service"));
            };
            let StationSetpoint::SpeedPerS { value, .. } = &mut service.setpoint else {
                return Err(speed_error(id, "consigne de vitesse requise"));
            };
            *value = profile.at(time, left, std::convert::identity);
        }
        Ok(conditions)
    }
}

fn control<'a, T>(
    profiles: &'a mut BTreeMap<String, Profile<T>>,
    id: &str,
    time_s: f64,
    cut: f64,
) -> Result<&'a mut T> {
    profiles
        .get_mut(id)
        .filter(|profile| matches!(profile.interpolation, Interpolation::Linear))
        .and_then(|profile| {
            let i = profile
                .points
                .iter()
                .position(|point| point.time_s == time_s)?;
            if i == 0 || profile.points[i - 1].time_s < cut {
                return None;
            }
            Some(&mut profile.points[i].value)
        })
        .ok_or_else(|| {
            Problem::input(
                "pilotage",
                "point de rampe absent ou début de rampe dans le passé",
            )
            .with_object(id.into())
        })
}

fn speed_error(id: &str, reason: &str) -> Problem {
    Problem::input("boundary_profiles.station_speed_per_s", reason).with_object(id.to_owned())
}

impl Profile<f64> {
    fn validate_speed(
        &self,
        id: &str,
        element: &Element,
        base: &SimulationConditions,
    ) -> Result<()> {
        let Some(command @ StationControl::InService(service)) = base.stations.get(id) else {
            return Err(speed_error(id, "station en service requise"));
        };
        command.validate(id, element)?;
        let StationSetpoint::SpeedPerS { machine_id, value } = &service.setpoint else {
            return Err(speed_error(id, "consigne initiale de vitesse requise"));
        };
        if base.closed_elements.contains(id)
            || !matches!(self.interpolation, Interpolation::Linear)
            || self.points.first().is_none_or(|p| p.value != *value)
        {
            return Err(speed_error(
                id,
                "station ouverte et profil linéaire partant de la vitesse initiale requis",
            ));
        }
        let Element::CompressorStation {
            equipment: Some(equipment),
            ..
        } = element
        else {
            return Err(speed_error(id, "station équipée requise"));
        };
        let bounds = equipment
            .compressors
            .iter()
            .find(|c| c.id == *machine_id)
            .ok_or_else(|| speed_error(id, "machine absente"))?
            .speed_bounds_per_s;
        if self.points.iter().any(|p| {
            !p.value.is_finite()
                || p.value <= 0.
                || bounds.min.is_some_and(|min| p.value < min)
                || bounds.max.is_some_and(|max| p.value > max)
        }) {
            return Err(speed_error(
                id,
                "vitesse hors des limites de la machine en tours par seconde",
            ));
        }
        Ok(())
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
    pub(super) fn element_id(&self) -> &str {
        &self.element_id
    }

    pub(super) fn availability(time_s: f64, element_id: String, available: bool) -> Self {
        Self {
            time_s,
            element_id,
            action: if available {
                Action::Open
            } else {
                Action::Close
            },
            regulation: None,
            control: None,
        }
    }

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
                    if !matches!(command, StationControl::Stopped) {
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
            Action::Station => {
                conditions.closed_elements.remove(id);
                conditions.stations.insert(
                    id.clone(),
                    self.control.clone().expect("checked station command"),
                );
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scheduled_actions_preserve_their_commands_on_round_trip() {
        for value in [
            json!({"time_s":1.0, "element_id":"valve", "action":"open"}),
            json!({"time_s":2.0, "element_id":"valve", "action":"close"}),
            json!({"time_s":3.0, "element_id":"regulator", "action":"regulate",
                   "regulation":{"command":"forced_bypass"}}),
            json!({"time_s":4.0, "element_id":"station", "action":"station",
                   "control":{"command":"stopped"}}),
        ] {
            let event: Event = serde_json::from_value(value.clone()).unwrap();
            assert_eq!(serde_json::to_value(event).unwrap(), value);
        }
    }

    fn network() -> Network {
        serde_json::from_value(json!({
            "nodes": [
                {"id":"a","kind":"entry","elevation_m":0},
                {"id":"b","kind":"exit","elevation_m":0}
            ],
            "edges": [
                {"id":"station","kind":"compressor_station","from":"a","to":"b"},
                {"id":"pipe","kind":"pipe","from":"a","to":"b","length_m":1000,"diameter_m":0.5,"roughness_m":0.00001},
                {"id":"valve","kind":"valve","from":"a","to":"b"}
            ]
        })).unwrap()
    }

    fn initial() -> SimulationConditions {
        serde_json::from_value(json!({
            "pressure_pa_abs": {"a": 5e6},
            "stations": {"station": {"command":"stopped"}}
        }))
        .unwrap()
    }

    fn switch(time_s: f64, element_id: &str) -> Event {
        serde_json::from_value(json!({
            "action":"station", "time_s":time_s, "element_id":element_id,
            "control":{"command":"simplified","configuration_id":"candidate",
                       "model":{"kind":"free"}, "setpoint":{"quantity":"pressure_ratio","value":1.1}}
        })).unwrap()
    }

    #[test]
    fn schedule_times_count_overlaps_and_scheduled_actions_once() {
        let profiles: Profiles = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":{"interpolation":"linear","points":[
                {"time_s":0.0,"value":5e6},{"time_s":100.0,"value":5e6}]}},
            "mass_injection_kg_s":{"b":{"interpolation":"step","points":[
                {"time_s":0.0,"value":-1.0},{"time_s":200.0,"value":-2.0}]}}
        })).unwrap();
        let actions = [switch(300.0, "station")];
        let (times, _) = profiles
            .schedule_times(&network(), &initial(), &actions, &[-0.0, 100.0, 400.0], 600.0)
            .unwrap();
        assert_eq!(times, [0.0, 100.0, 200.0, 300.0, 400.0]);
    }

    #[test]
    fn initial_profile_preserves_the_preceding_command_on_the_left() {
        let profiles: Profiles = serde_json::from_value(json!({
            "mass_injection_kg_s":{"b":{"interpolation":"step","points":[
                {"time_s":0.0,"value":-2.0},{"time_s":120.0,"value":1.0}]}}
        }))
        .unwrap();
        let plan = profiles
            .schedule(&network(), &initial(), &[], &[], 240.0)
            .unwrap();
        let left = serde_json::to_value(&plan).unwrap()["left_limits"].clone();
        assert_eq!(left[0]["mass_injection_kg_s"]["b"], 0.0);
        assert_eq!(left[1]["mass_injection_kg_s"]["b"], -2.0);
        assert_eq!(
            plan.sample(0.0).unwrap().mass_injection_kg_s["b"].kg_per_second(),
            -2.0
        );
        assert_eq!(
            plan.sample(120.0).unwrap().mass_injection_kg_s["b"].kg_per_second(),
            1.0
        );
    }

    #[test]
    fn scheduled_station_control_does_not_change_the_prefix() {
        let schedule = Profiles::default()
            .schedule(&network(), &initial(), &[switch(300.0, "station")], &[200.0], 600.0)
            .unwrap();
        for time in [0.0, 200.0, 299.0] {
            assert!(matches!(schedule.sample(time).unwrap().stations["station"], StationControl::Stopped));
        }
        let current = schedule.sample(300.0).unwrap();
        let StationControl::Simplified(active) = &current.stations["station"] else {
            panic!("new configuration expected at the change instant");
        };
        assert_eq!(active.configuration_id, "candidate");
    }

    #[test]
    fn invalid_station_targets_and_incompatible_boundaries_are_rejected() {
        let network = network();
        let profiles = Profiles::default();
        for event in [switch(300.0, "valve"), switch(600.0, "station")] {
            assert!(profiles.schedule(&network, &initial(), &[event], &[], 600.0).is_err());
        }
        let mut no_reference = initial();
        no_reference.pressure_pa_abs.clear();
        assert!(profiles.schedule(&network, &no_reference, &[switch(300.0, "station")], &[], 600.0).is_err());
        let mismatched: Event = serde_json::from_value(json!({
            "action":"close", "time_s":300, "element_id":"valve", "control":{"command":"stopped"}
        })).unwrap();
        assert!(profiles.schedule(&network, &initial(), &[mismatched], &[], 600.0).is_err());
    }

    #[test]
    fn legacy_profile_bytes_and_fingerprints_are_unchanged() {
        let bytes = br#"{"pressure_pa_abs":{},"mass_injection_kg_s":{}}"#;
        for data in [json!({}), json!({"station_speed_per_s":{}})] {
            let input: Profiles = serde_json::from_value(data).unwrap();
            assert!(input.is_empty());
            assert_eq!(serde_json::to_vec(&input).unwrap(), bytes.as_slice());
            assert_eq!(
                crate::fingerprint(&input).unwrap(),
                gazflow_core::result::Fingerprint::from_bytes(bytes)
            );
        }
    }

    #[test]
    fn station_speed_is_linear_and_keeps_all_other_commands() {
        let mut net = network();
        let Element::CompressorStation { equipment, .. } = &mut net.elements[0] else {
            panic!()
        };
        // Only command validation and interpolation are exercised on this unit fixture.
        *equipment = Some(serde_json::from_value(json!({
            "compressors":[{"id":"m","kind":"turbo","drive_id":"d",
                "speed_bounds_per_s":{"min":50.,"max":100.},"characteristic":[],"surge_line":[]}],
            "drives":[],
            "configurations":[{"id":"c","stages":[{"number":1,"parallel_units":[{"compressor_id":"m"}]}]}]
        })).unwrap());
        let mut base = initial();
        base.stations.insert(
            "station".into(),
            serde_json::from_value(json!({
                "command":"in_service","configuration_id":"c",
                "setpoint":{"quantity":"speed_per_s","machine_id":"m","value":70.}
            }))
            .unwrap(),
        );
        let input = json!({"station_speed_per_s":{"station":{"interpolation":"linear","points":[
            {"time_s":0.,"value":70.},{"time_s":120.,"value":90.}]}}});
        let profiles: Profiles = serde_json::from_value(input.clone()).unwrap();
        assert_eq!(
            serde_json::to_value(&profiles).unwrap()["station_speed_per_s"],
            input["station_speed_per_s"]
        );
        assert!(!profiles.is_empty());
        let outputs = [60., 120.];
        assert_eq!(
            profiles
                .schedule_times(&net, &base, &[], &outputs, 300.)
                .unwrap()
                .0,
            [0., 60., 120.]
        );
        let plan = profiles.schedule(&net, &base, &[], &outputs, 300.).unwrap();
        for (t, speed) in [(0., 70.), (30., 75.), (60., 80.), (120., 90.), (240., 90.)] {
            let mut expected = base.clone();
            let Some(StationControl::InService(s)) = expected.stations.get_mut("station") else {
                panic!()
            };
            s.setpoint = StationSetpoint::SpeedPerS {
                machine_id: "m".into(),
                value: speed,
            };
            assert_eq!(plan.sample(t).unwrap(), expected);
        }
        assert!(profiles.schedule(&net, &initial(), &[], &[], 300.).is_err());
        assert!(
            profiles
                .schedule(&net, &base, &[switch(60., "station")], &[], 300.)
                .is_err()
        );
        assert!(profiles.check_event_target("station").is_err());
        assert!(profiles.check_event_target("valve").is_ok());
        for (path, replacement) in [
            ("/points/0/value", json!(71.)),
            ("/points/1/value", json!(49.)),
            ("/points/1/value", json!(101.)),
            ("/points/1/time_s", json!(0.)),
            ("/points/1/time_s", json!(301.)),
            ("/interpolation", json!("step")),
            ("/points", json!([])),
        ] {
            let mut bad = input.clone();
            *bad["station_speed_per_s"]["station"]
                .pointer_mut(path)
                .unwrap() = replacement;
            let bad: Profiles = serde_json::from_value(bad).unwrap();
            assert!(bad.schedule(&net, &base, &[], &[], 300.).is_err());
        }
    }
}
