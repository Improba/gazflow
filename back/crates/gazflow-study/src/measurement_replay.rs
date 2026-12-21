//! Deterministic, offline observation replay. The hydraulic models and clocks of the
//! host system are not consulted.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    ops::Range,
};

use gazflow_core::result::Fingerprint;
use serde::{Deserialize, Serialize};
use time::{Date, Month, PrimitiveDateTime, Time, UtcOffset};

mod synthetic;
pub use synthetic::{SyntheticOptions, SyntheticScenario, TruthArchive, TruthPoint, generate};

#[cfg(test)]
mod tests;

/// Version of the normalized, offline replay archive.
pub const SCHEMA_VERSION: &str = "gazflow-measurements/v1";

/// Errors indicate either invalid archive data or an invalid logical clock operation.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ReplayError {
    #[error("{0}")]
    Invalid(String),
    #[error("l’horloge ne peut pas reculer sans une reprise explicite")]
    Backwards,
    #[error("empreinte d’archive différente lors de la reprise")]
    DifferentArchive,
}

type Result<T> = std::result::Result<T, ReplayError>;

fn invalid(reason: impl Into<String>) -> ReplayError {
    ReplayError::Invalid(reason.into())
}

/// Provenance of an individual series, including how its values were obtained.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Provenance {
    OpenMeasurement { reference: String, license: String },
    OpenSimulation { reference: String, license: String },
    Synthetic { generator: String, seed: u64 },
}

impl Provenance {
    fn check(&self) -> bool {
        match self {
            Self::OpenMeasurement { reference, license }
            | Self::OpenSimulation { reference, license } => {
                !reference.trim().is_empty() && !license.trim().is_empty()
            }
            Self::Synthetic { generator, .. } => !generator.trim().is_empty(),
        }
    }
}

/// Declared units. Pressure units always refer to absolute pressure. Energy values
/// have an optional observation window whose end is the measurement timestamp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    PaAbs,
    BarAbs,
    Kg,
    KgS,
    KgH,
    Kelvin,
    Celsius,
    Joule,
    Kwh,
    Watt,
}

impl Unit {
    /// Canonical unit exposed to study callers.
    pub fn canonical(self) -> Self {
        match self {
            Self::BarAbs => Self::PaAbs,
            Self::KgH => Self::KgS,
            Self::Celsius => Self::Kelvin,
            Self::Kwh => Self::Joule,
            unit => unit,
        }
    }

    fn factor(self) -> f64 {
        match self {
            Self::BarAbs => 100_000.0,
            Self::KgH => 1.0 / 3600.0,
            Self::Kwh => 3_600_000.0,
            _ => 1.0,
        }
    }

    fn value(self, raw: f64) -> f64 {
        raw * self.factor() + if self == Self::Celsius { 273.15 } else { 0.0 }
    }
}

/// Availability as declared by the producing series.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quality {
    Good,
    Suspect,
    Bad,
    Missing,
}

impl Quality {
    /// Good and suspect readings can be examined by a caller; neither replaces its own policy.
    pub fn observable(self) -> bool {
        matches!(self, Self::Good | Self::Suspect)
    }
}

/// Periodic expectation in physical time. Without a declaration no gap is inferred.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cadence {
    pub anchor_utc_ms: i64,
    pub step_ms: u64,
    pub grace_ms: u64,
}

/// Metadata that apply to every measurement of a series.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sensor {
    pub id: String,
    pub location: String,
    pub unit: Unit,
    pub provenance: Provenance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cadence: Option<Cadence>,
}

/// Optional local clock characterisation supplied with the archive. Offsets apply
/// from their transition instant, with the initial offset before the first change.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CivilClock {
    pub name: String,
    pub initial_offset_minutes: i16,
    pub transitions: Vec<OffsetChange>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OffsetChange {
    pub utc_ms: i64,
    pub offset_minutes: i16,
}

/// Original local timestamp. The offset is always supplied explicitly, including
/// for local hours which occur twice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CivilTimestamp {
    pub local: String,
    pub offset_minutes: i16,
}

impl CivilTimestamp {
    /// Convert a canonical millisecond civil time and an explicit offset to UTC.
    pub fn utc_ms(&self) -> Result<i64> {
        let local = self.local.as_bytes();
        let digit = |range: Range<usize>| {
            local
                .get(range)
                .filter(|field| field.iter().all(u8::is_ascii_digit))
                .and_then(|field| std::str::from_utf8(field).ok())
                .and_then(|field| field.parse::<u16>().ok())
                .ok_or_else(|| invalid("date locale invalide"))
        };
        if local.len() != 23
            || [
                local[4], local[7], local[10], local[13], local[16], local[19],
            ] != *b"--T::."
        {
            return Err(invalid(
                "heure locale attendue au format AAAA-MM-JJThh:mm:ss.sss",
            ));
        }
        let month = Month::try_from(digit(5..7)? as u8).map_err(|why| invalid(why.to_string()))?;
        let date = Date::from_calendar_date(i32::from(digit(0..4)?), month, digit(8..10)? as u8)
            .map_err(|why| invalid(why.to_string()))?;
        let time = Time::from_hms_milli(
            digit(11..13)? as u8,
            digit(14..16)? as u8,
            digit(17..19)? as u8,
            digit(20..23)?,
        )
        .map_err(|why| invalid(why.to_string()))?;
        let time =
            PrimitiveDateTime::new(date, time).assume_offset(utc_offset(self.offset_minutes)?);
        i64::try_from(time.unix_timestamp_nanos() / 1_000_000)
            .map_err(|_| invalid("heure locale hors domaine UTC"))
    }
}

fn utc_offset(minutes: i16) -> Result<UtcOffset> {
    if !(-1439..=1439).contains(&minutes) {
        return Err(invalid("décalage civil hors de l’intervalle ±23 h 59"));
    }
    UtcOffset::from_whole_seconds(i32::from(minutes) * 60).map_err(|why| invalid(why.to_string()))
}

impl CivilClock {
    fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty() {
            return Err(invalid("nom de l’horloge civile manquant"));
        }
        utc_offset(self.initial_offset_minutes)?;
        for change in &self.transitions {
            utc_offset(change.offset_minutes)?;
        }
        if self
            .transitions
            .windows(2)
            .any(|p| p[0].utc_ms >= p[1].utc_ms)
        {
            return Err(invalid("transitions civiles non strictement ordonnées"));
        }
        Ok(())
    }

    fn offset_at(&self, utc_ms: i64) -> i16 {
        let index = self
            .transitions
            .partition_point(|change| change.utc_ms <= utc_ms);
        index
            .checked_sub(1)
            .map_or(self.initial_offset_minutes, |i| {
                self.transitions[i].offset_minutes
            })
    }
}

/// One arrival. The logical sample key is (sensor, measured_utc_ms).
/// Retransmissions can have different arrival timestamps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: String,
    pub sensor: String,
    pub measured_utc_ms: i64,
    pub received_utc_ms: i64,
    pub revision: u32,
    pub quality: Quality,
    #[serde(deserialize_with = "Option::deserialize")]
    pub value: Option<f64>,
    pub uncertainty_stddev: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_start_utc_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub civil: Option<CivilTimestamp>,
}

impl Event {
    fn same_data(&self, other: &Self) -> bool {
        self.sensor == other.sensor
            && self.measured_utc_ms == other.measured_utc_ms
            && self.revision == other.revision
            && self.quality == other.quality
            && self.value == other.value
            && self.uncertainty_stddev == other.uncertainty_stddev
            && self.window_start_utc_ms == other.window_start_utc_ms
            && self.civil == other.civil
    }

    fn check(&self, sensor: &Sensor, archive: &Archive) -> Result<()> {
        let error = |why: &str| invalid(format!("événement {} : {why}", self.id));
        if self.id.trim().is_empty() || self.revision == 0 {
            return Err(error("identifiant et révision positive requis"));
        }
        if self.measured_utc_ms < archive.window_start_utc_ms
            || self.measured_utc_ms >= archive.window_end_utc_ms
            || self.received_utc_ms < self.measured_utc_ms
            || self.received_utc_ms > archive.replay_end_utc_ms
        {
            return Err(error("instants de mesure ou de réception hors fenêtre"));
        }
        if self
            .window_start_utc_ms
            .is_some_and(|start| start >= self.measured_utc_ms)
        {
            return Err(error("fenêtre de mesure vide ou inversée"));
        }
        if let Some(civil) = &self.civil {
            if civil.utc_ms().map_err(|why| error(&why.to_string()))? != self.measured_utc_ms {
                return Err(error("heure civile incompatible avec l’instant UTC"));
            }
            if archive
                .civil_clock
                .as_ref()
                .is_some_and(|clock| clock.offset_at(self.measured_utc_ms) != civil.offset_minutes)
            {
                return Err(error(
                    "décalage civil incompatible avec la transition déclarée",
                ));
            }
        }
        if (self.quality == Quality::Missing) != self.value.is_none() {
            return Err(error(
                "la qualité missing exige une valeur nulle, les autres une valeur numérique",
            ));
        }
        if !self.uncertainty_stddev.is_finite()
            || self.uncertainty_stddev < 0.0
            || !(self.uncertainty_stddev * sensor.unit.factor()).is_finite()
        {
            return Err(error("écart-type fini et positif ou nul requis"));
        }
        if let Some(raw) = self.value {
            let value = sensor.unit.value(raw);
            let accepted_absolute = !self.quality.observable()
                || !matches!(sensor.unit.canonical(), Unit::PaAbs | Unit::Kelvin)
                || value > 0.0;
            if !value.is_finite() || !accepted_absolute {
                return Err(error("valeur normalisée hors domaine"));
            }
        }
        Ok(())
    }
}

/// Complete input for offline replay. The observation window is half-open.
/// Arrivals can continue through the replay end, inclusive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Archive {
    pub schema_version: String,
    pub source: String,
    pub window_start_utc_ms: i64,
    pub window_end_utc_ms: i64,
    pub replay_end_utc_ms: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub civil_clock: Option<CivilClock>,
    pub sensors: Vec<Sensor>,
    pub events: Vec<Event>,
}

impl Archive {
    /// Decode and check both the file format and the invariants across records.
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        let archive: Self =
            serde_json::from_slice(bytes).map_err(|why| invalid(why.to_string()))?;
        archive.validate()?;
        Ok(archive)
    }

    /// Check the registry, timestamps, values and consistency of retransmissions.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != SCHEMA_VERSION || self.source.trim().is_empty() {
            return Err(invalid("version ou provenance de l’archive invalide"));
        }
        if self.window_start_utc_ms >= self.window_end_utc_ms
            || self.window_end_utc_ms > self.replay_end_utc_ms
        {
            return Err(invalid("fenêtres UTC incohérentes"));
        }
        if let Some(clock) = &self.civil_clock {
            clock.validate()?;
        }
        let mut sensors = HashMap::new();
        for sensor in &self.sensors {
            if sensor.id.trim().is_empty()
                || sensor.location.trim().is_empty()
                || !sensor.provenance.check()
                || sensors.insert(sensor.id.as_str(), sensor).is_some()
                || sensor.cadence.is_some_and(|value| value.step_ms == 0)
            {
                return Err(invalid(format!(
                    "capteur {} : métadonnées invalides ou dupliquées",
                    sensor.id
                )));
            }
        }
        if sensors.is_empty() {
            return Err(invalid("au moins un capteur est requis"));
        }
        let mut ids = HashMap::<&str, &Event>::new();
        let mut keys = HashMap::<(&str, i64, u32), &Event>::new();
        for event in &self.events {
            let sensor = sensors.get(event.sensor.as_str()).ok_or_else(|| {
                invalid(format!(
                    "événement {} : capteur inconnu {}",
                    event.id, event.sensor
                ))
            })?;
            event.check(sensor, self)?;
            if ids
                .insert(&event.id, event)
                .is_some_and(|old| !old.same_data(event))
            {
                return Err(invalid(format!(
                    "événement {} : retransmission contradictoire",
                    event.id
                )));
            }
            if keys
                .insert(
                    (&event.sensor, event.measured_utc_ms, event.revision),
                    event,
                )
                .is_some_and(|old| !old.same_data(event))
            {
                return Err(invalid(format!(
                    "capteur {} : données contradictoires pour une même révision",
                    event.sensor
                )));
            }
        }
        Ok(())
    }
}

/// A reading normalized in its canonical unit. Availability begins at reception,
/// including for a correction of a historical sample.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Reading {
    pub sensor: String,
    pub measured_utc_ms: i64,
    pub received_utc_ms: i64,
    pub window_start_utc_ms: Option<i64>,
    pub revision: u32,
    pub event_id: String,
    pub unit: Unit,
    pub value: Option<f64>,
    pub uncertainty_stddev: f64,
    pub quality: Quality,
}

/// Disposition of each arrival, including retransmissions and out-of-order revisions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Disposition {
    Applied,
    Corrected {
        previous_event_id: String,
        previous_revision: u32,
    },
    Duplicate {
        previous_event_id: String,
    },
    StaleRevision {
        current_event_id: String,
        current_revision: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Arrival {
    pub event_id: String,
    pub sensor: String,
    pub measured_utc_ms: i64,
    pub received_utc_ms: i64,
    pub delay_ms: u64,
    pub revision: u32,
    pub disposition: Disposition,
}

/// Missing cadence slots compressed into maximal runs, with inclusive first and last sample times.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Gap {
    pub first_utc_ms: i64,
    pub last_utc_ms: i64,
    pub samples: u64,
}

/// A self-contained, validated logical clock and archive identity for cold replay.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    archive_sha256: Fingerprint,
    utc_ms: i64,
    paused: bool,
    numerator: u32,
    denominator: u32,
    remainder: u32,
}

/// Offline replay state. The same validated archive and clock commands produce
/// the same readings and journal, independent of host timing.
pub struct Replay {
    archive: Archive,
    sensors: BTreeMap<String, Sensor>,
    active: BTreeMap<String, BTreeMap<i64, Reading>>,
    journal: Vec<Arrival>,
    received_ids: HashSet<String>,
    cursor: usize,
    clock: Checkpoint,
}

impl Replay {
    /// Prepare a replay positioned at the start of the observation window.
    pub fn new(mut archive: Archive) -> Result<Self> {
        archive.validate()?;
        let encoded = serde_json::to_vec(&archive).map_err(|why| invalid(why.to_string()))?;
        let utc_ms = archive.window_start_utc_ms;
        archive.events.sort_by(|a, b| {
            (a.received_utc_ms, a.id.as_str()).cmp(&(b.received_utc_ms, b.id.as_str()))
        });
        let sensors = archive
            .sensors
            .iter()
            .map(|sensor| (sensor.id.clone(), sensor.clone()))
            .collect();
        let mut replay = Self {
            archive,
            sensors,
            active: BTreeMap::new(),
            journal: Vec::new(),
            received_ids: HashSet::new(),
            cursor: 0,
            clock: Checkpoint {
                archive_sha256: Fingerprint::from_bytes(&encoded),
                utc_ms,
                numerator: 1,
                denominator: 1,
                remainder: 0,
                paused: false,
            },
        };
        replay.deliver();
        Ok(replay)
    }

    /// Rebuild the exact historical prefix and restore the logical clock.
    pub fn resume(archive: Archive, checkpoint: Checkpoint) -> Result<Self> {
        let mut replay = Self::new(archive)?;
        if replay.clock.archive_sha256 != checkpoint.archive_sha256 {
            return Err(ReplayError::DifferentArchive);
        }
        if checkpoint.utc_ms < replay.archive.window_start_utc_ms
            || checkpoint.utc_ms > replay.archive.replay_end_utc_ms
            || checkpoint.numerator == 0
            || checkpoint.denominator == 0
            || checkpoint.remainder >= checkpoint.denominator
        {
            return Err(invalid("horloge de reprise invalide"));
        }
        replay.clock = checkpoint;
        replay.deliver();
        Ok(replay)
    }

    /// Current logical arrival time, in milliseconds since the Unix epoch.
    pub fn now_utc_ms(&self) -> i64 {
        self.clock.utc_ms
    }

    /// Return the archive identity and logical clock settings.
    pub fn checkpoint(&self) -> Checkpoint {
        self.clock.clone()
    }

    /// Pause automatic advancement. Explicit seeks remain available.
    pub fn set_paused(&mut self, paused: bool) {
        self.clock.paused = paused;
    }

    /// Set the factor applied to future elapsed ticks, as positive integers.
    pub fn set_rate(&mut self, numerator: u32, denominator: u32) -> Result<()> {
        if numerator == 0 || denominator == 0 {
            return Err(invalid("vitesse de rejeu strictement positive requise"));
        }
        self.clock.numerator = numerator;
        self.clock.denominator = denominator;
        self.clock.remainder = 0;
        Ok(())
    }

    /// Advance directly to a logical timestamp, saturating at the declared end.
    pub fn advance_to(&mut self, utc_ms: i64) -> Result<&[Arrival]> {
        if utc_ms < self.clock.utc_ms {
            return Err(ReplayError::Backwards);
        }
        self.clock.utc_ms = utc_ms.min(self.archive.replay_end_utc_ms);
        self.clock.remainder = 0;
        Ok(self.deliver())
    }

    /// Advance by caller-supplied elapsed milliseconds, with rational speed and pause.
    pub fn elapse(&mut self, elapsed_ms: u64) -> &[Arrival] {
        if self.clock.paused {
            return &self.journal[self.journal.len()..];
        }
        let scaled = u128::from(elapsed_ms) * u128::from(self.clock.numerator)
            + u128::from(self.clock.remainder);
        let divisor = u128::from(self.clock.denominator);
        let utc_ms = i128::from(self.clock.utc_ms) + (scaled / divisor) as i128;
        self.clock.utc_ms = utc_ms.min(i128::from(self.archive.replay_end_utc_ms)) as i64;
        self.clock.remainder = if self.clock.utc_ms == self.archive.replay_end_utc_ms {
            0
        } else {
            (scaled % divisor) as u32
        };
        self.deliver()
    }

    /// Read all arrival evidence in deterministic reception order.
    pub fn journal(&self) -> &[Arrival] {
        &self.journal
    }

    /// Look up the unit, location and provenance of a series.
    pub fn sensor(&self, id: &str) -> Option<&Sensor> {
        self.sensors.get(id)
    }

    /// Look up the latest received revision of a logical sample.
    pub fn reading(&self, sensor: &str, measured_utc_ms: i64) -> Option<&Reading> {
        self.active.get(sensor)?.get(&measured_utc_ms)
    }

    /// Read the most recently measured available sample and its declared quality.
    pub fn latest(&self, sensor: &str) -> Option<&Reading> {
        self.active
            .get(sensor)?
            .last_key_value()
            .map(|(_, reading)| reading)
    }

    /// Iterate over the readings received so far within a measurement-time interval.
    pub fn readings(
        &self,
        sensor: &str,
        range: Range<i64>,
    ) -> Result<impl Iterator<Item = &Reading>> {
        if range.start > range.end {
            return Err(invalid("fenêtre de lecture inversée"));
        }
        if !self.sensors.contains_key(sensor) {
            return Err(invalid(format!("capteur inconnu {sensor}")));
        }
        Ok(self
            .active
            .get(sensor)
            .into_iter()
            .flat_map(move |samples| samples.range(range.clone()).map(|(_, reading)| reading)))
    }

    /// Compute missing observable slots whose grace period has elapsed. None means
    /// that the sensor does not have a declared cadence.
    pub fn gaps(&self, sensor: &str, range: Range<i64>) -> Result<Option<Vec<Gap>>> {
        if range.start > range.end {
            return Err(invalid("fenêtre d’observation inversée"));
        }
        let sensor = self
            .sensors
            .get(sensor)
            .ok_or_else(|| invalid(format!("capteur inconnu {sensor}")))?;
        let Some(cadence) = sensor.cadence else {
            return Ok(None);
        };
        let start = i128::from(
            range
                .start
                .max(self.archive.window_start_utc_ms)
                .max(cadence.anchor_utc_ms),
        );
        let end = i128::from(range.end.min(self.archive.window_end_utc_ms))
            .min(i128::from(self.clock.utc_ms) + 1 - i128::from(cadence.grace_ms));
        if start >= end {
            return Ok(Some(Vec::new()));
        }
        let anchor = i128::from(cadence.anchor_utc_ms);
        let step = i128::from(cadence.step_ms);
        let mut next = start + (anchor - start).rem_euclid(step);
        let mut gaps = Vec::new();
        if let Some(samples) = self.active.get(&sensor.id) {
            for (&time, reading) in samples.range((start as i64)..(end as i64)) {
                let time = i128::from(time);
                if reading.quality.observable() && (time - anchor).rem_euclid(step) == 0 {
                    push_gap(&mut gaps, next, time, step);
                    next = time + step;
                }
            }
        }
        push_gap(&mut gaps, next, end, step);
        Ok(Some(gaps))
    }

    fn deliver(&mut self) -> &[Arrival] {
        let start = self.journal.len();
        while let Some(event) = self.archive.events.get(self.cursor) {
            if event.received_utc_ms > self.clock.utc_ms {
                break;
            }
            self.cursor += 1;
            let unit = self.sensors[&event.sensor].unit;
            let samples = self.active.entry(event.sensor.clone()).or_default();
            let disposition = if !self.received_ids.insert(event.id.clone()) {
                Disposition::Duplicate {
                    previous_event_id: event.id.clone(),
                }
            } else {
                match samples.get(&event.measured_utc_ms) {
                    Some(reading) if event.revision < reading.revision => {
                        Disposition::StaleRevision {
                            current_event_id: reading.event_id.clone(),
                            current_revision: reading.revision,
                        }
                    }
                    Some(reading) if event.revision == reading.revision => Disposition::Duplicate {
                        previous_event_id: reading.event_id.clone(),
                    },
                    Some(reading) => Disposition::Corrected {
                        previous_event_id: reading.event_id.clone(),
                        previous_revision: reading.revision,
                    },
                    None => Disposition::Applied,
                }
            };
            if matches!(
                disposition,
                Disposition::Applied | Disposition::Corrected { .. }
            ) {
                samples.insert(
                    event.measured_utc_ms,
                    Reading {
                        sensor: event.sensor.clone(),
                        measured_utc_ms: event.measured_utc_ms,
                        received_utc_ms: event.received_utc_ms,
                        window_start_utc_ms: event.window_start_utc_ms,
                        revision: event.revision,
                        event_id: event.id.clone(),
                        unit: unit.canonical(),
                        value: event.value.map(|raw| unit.value(raw)),
                        uncertainty_stddev: event.uncertainty_stddev * unit.factor(),
                        quality: event.quality,
                    },
                );
            }
            self.journal.push(Arrival {
                event_id: event.id.clone(),
                sensor: event.sensor.clone(),
                measured_utc_ms: event.measured_utc_ms,
                received_utc_ms: event.received_utc_ms,
                delay_ms: event.received_utc_ms.abs_diff(event.measured_utc_ms),
                revision: event.revision,
                disposition,
            });
        }
        &self.journal[start..]
    }
}

fn push_gap(gaps: &mut Vec<Gap>, first: i128, end: i128, step: i128) {
    if first < end {
        let count = (end - first - 1) / step + 1;
        gaps.push(Gap {
            first_utc_ms: first as i64,
            last_utc_ms: (first + (count - 1) * step) as i64,
            samples: count as u64,
        });
    }
}
