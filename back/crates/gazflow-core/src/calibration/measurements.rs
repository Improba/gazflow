//! Strict metrology and one-to-one binding to declared operating instants.

use std::collections::{BTreeMap, BTreeSet};

use time::{OffsetDateTime, format_description::well_known::Rfc3339};

use super::*;

#[derive(Clone, Copy)]
pub(super) enum Sensor {
    Pressure,
    Flow,
}

pub(super) struct Observation {
    pub row: usize,
    pub object_id: String,
    pub time: String,
    pub quantity: MeasurementQuantity,
    pub sensor: Sensor,
    pub value: f64,
    pub sigma: f64,
}

pub(super) struct PreparedMeasurements {
    pub accepted: usize,
    pub by_time: Vec<(usize, Vec<Observation>)>,
    pub rejected: Vec<RejectedRow>,
}

fn timestamp(text: &str) -> Result<i128, String> {
    OffsetDateTime::parse(text, &Rfc3339)
        .map(OffsetDateTime::unix_timestamp_nanos)
        .map_err(|why| format!("timestamp must use RFC 3339: {why}"))
}

fn normalize(row: &Measurement, config: &SteadyConfig<'_>) -> Result<(Sensor, f64, f64), String> {
    let input_sigma = row.standard_deviation.ok_or("missing standard deviation")?;
    if !(input_sigma > 0.0 && input_sigma.is_finite() && row.value.is_finite()) {
        return Err("measurement and strictly positive standard deviation must be finite".into());
    }
    let unit = row.unit.ok_or("missing measurement unit")?;
    let (sensor, factor, offset) = match row.quantity {
        MeasurementQuantity::Pressure => {
            if row.normal_reference.is_some() {
                return Err("normal-volume reference cannot be used with pressure".into());
            }
            let factor = match unit {
                MeasurementUnit::Pascal => 1.0,
                MeasurementUnit::Bar => 100_000.0,
                _ => return Err("pressure requires Pa or bar".into()),
            };
            let offset = match row.pressure_basis.ok_or("missing pressure basis")? {
                PressureBasis::Absolute if row.atmospheric_pressure_pa_abs.is_none() => 0.0,
                PressureBasis::Absolute => {
                    return Err("absolute pressure cannot include an atmospheric offset".into());
                }
                PressureBasis::Gauge => row
                    .atmospheric_pressure_pa_abs
                    .filter(|&p| p > 0.0 && p.is_finite())
                    .ok_or(
                        "gauge pressure needs an explicit atmospheric reference in Pa absolute",
                    )?,
            };
            (Sensor::Pressure, factor, offset)
        }
        quantity => {
            if row.pressure_basis.is_some() || row.atmospheric_pressure_pa_abs.is_some() {
                return Err("pressure basis cannot be used on a flow measurement".into());
            }
            let density = match (quantity, unit, row.normal_reference) {
                (MeasurementQuantity::MassFlow, MeasurementUnit::KgPerS, None) => 1.0,
                (
                    MeasurementQuantity::NormalVolumeFlow,
                    MeasurementUnit::M3PerS,
                    Some(reference),
                ) => {
                    config
                        .eos
                        .evaluate(
                            reference.pressure_pa,
                            reference.temperature_k,
                            config.composition,
                        )
                        .map_err(|why| format!("normal reference gas density: {why}"))?
                        .values
                        .density_kg_m3
                }
                (MeasurementQuantity::MassFlow, _, _) => {
                    return Err("mass flow requires kg/s without a normal reference".into());
                }
                _ => {
                    return Err(
                        "normal volume flow requires m3/s and a stated normal reference".into(),
                    );
                }
            };
            (Sensor::Flow, density, 0.0)
        }
    };
    let value = row.value * factor + offset;
    let sigma = input_sigma * factor;
    if !(value.is_finite() && sigma.is_finite() && sigma > 0.0)
        || (matches!(sensor, Sensor::Pressure) && value <= 0.0)
    {
        return Err("measurement or uncertainty is outside its SI domain".into());
    }
    Ok((sensor, value, sigma))
}

pub(super) fn prepare(
    network: &Network,
    points: &[OperatingPoint],
    measurements: &[Measurement],
    config: &SteadyConfig<'_>,
) -> Result<PreparedMeasurements, CalibrationError> {
    let mut time_to_point = BTreeMap::new();
    for (i, p) in points.iter().enumerate() {
        let instant = timestamp(&p.time)
            .map_err(|why| CalibrationError::Input(format!("operating point {}: {why}", i + 1)))?;
        if time_to_point.insert(instant, i).is_some() {
            return Err(CalibrationError::Input(format!(
                "duplicate operating instant {}",
                p.time
            )));
        }
    }
    let nodes: BTreeSet<_> = network.nodes.iter().map(|n| n.id.as_str()).collect();
    let elements: BTreeSet<_> = network
        .elements
        .iter()
        .map(|e| e.link().id.as_str())
        .collect();
    let mut data = BTreeMap::<i128, Vec<Observation>>::new();
    let mut rejected = Vec::new();
    let mut accepted = 0;
    for (i, m) in measurements.iter().enumerate() {
        let row = i + 1;
        let converted = (|| {
            let time = m.time.as_deref().ok_or("missing timestamp")?;
            let instant = timestamp(time)?;
            if !time_to_point.contains_key(&instant) {
                return Err("no operating point at this timestamp".into());
            }
            let (sensor, value, sigma) = normalize(m, config)?;
            let known = match sensor {
                Sensor::Pressure => nodes.contains(m.object_id.as_str()),
                Sensor::Flow => elements.contains(m.object_id.as_str()),
            };
            if !known {
                return Err("unknown measurement object for this quantity".into());
            }
            Ok((
                instant,
                Observation {
                    row,
                    object_id: m.object_id.clone(),
                    time: time.to_owned(),
                    quantity: m.quantity,
                    sensor,
                    value,
                    sigma,
                },
            ))
        })();
        match converted {
            Ok((instant, m)) => {
                data.entry(instant).or_default().push(m);
                accepted += 1;
            }
            Err(reason) => rejected.push(RejectedRow {
                row,
                object_id: m.object_id.clone(),
                time: m.time.clone(),
                reason,
            }),
        }
    }
    let by_time = data
        .into_iter()
        .map(|(instant, values)| (time_to_point[&instant], values))
        .collect();
    Ok(PreparedMeasurements {
        accepted,
        by_time,
        rejected,
    })
}
