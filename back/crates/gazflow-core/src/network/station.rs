//! Boundary commands for a compressor station, fixed for the duration of a steady study.
use super::{Element, NetworkError};
use crate::units::{MassFlow, Pressure, Temperature};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A study-specific direction restriction on the bypass, e.g. a selected GasLib CDF decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StationBypassDirection {
    Forward,
    Backward,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum StationControl {
    Stopped,
    ForcedBypass,
    InService(StationService),
    Simplified(SimplifiedStation),
}

/// One boundary point of an aggregate compressor envelope, in port mass flow and shaft W.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvelopePoint {
    pub ratio: f64,
    pub min_kg_s: f64,
    pub max_kg_s: f64,
    pub max_power_w: f64,
}

/// An ideal unit, or an equivalent machine with an efficiency and piecewise linear limits.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SimplifiedModel {
    Free {},
    Generic {
        adiabatic_efficiency: f64,
        envelope: Vec<EnvelopePoint>,
    },
}

/// Explicit screening model without an equipment catalogue or fuel withdrawal.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimplifiedStation {
    pub configuration_id: String,
    pub setpoint: StationSetpoint,
    pub model: SimplifiedModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_sharing: Option<f64>,
}

impl SimplifiedStation {
    pub(crate) fn check(&self) -> Result<(), &'static str> {
        if self.configuration_id.trim().is_empty() {
            return Err("missing simplified configuration identifier");
        }
        if self.load_sharing.is_some_and(|weight| {
            !weight.is_finite() || weight <= 0.0 || self.setpoint.pressure_group().is_none()
        }) {
            return Err("invalid simplified pressure sharing weight");
        }
        match &self.setpoint {
            StationSetpoint::InletMassFlowKgS { value } if value.kg_per_second() < 0. => {
                return Err("negative simplified flow target");
            }
            StationSetpoint::PressureRatio { value } if !value.is_finite() || *value < 1. => {
                return Err("compression ratio below one");
            }
            StationSetpoint::SpeedPerS { .. } => {
                return Err("simplified station has no shaft speed");
            }
            _ => {}
        }
        if let SimplifiedModel::Generic {
            adiabatic_efficiency,
            envelope,
        } = &self.model
        {
            if !(*adiabatic_efficiency > 0. && *adiabatic_efficiency <= 1.) {
                return Err("generic adiabatic efficiency outside (0,1]");
            }
            if envelope.len() < 2
                || envelope[0].ratio != 1.
                || envelope.windows(2).any(|p| p[0].ratio >= p[1].ratio)
                || envelope.iter().any(|p| {
                    !p.ratio.is_finite()
                        || !p.min_kg_s.is_finite()
                        || p.min_kg_s < 0.
                        || !p.max_kg_s.is_finite()
                        || p.max_kg_s <= p.min_kg_s
                        || !p.max_power_w.is_finite()
                        || p.max_power_w <= 0.
                })
            {
                return Err("invalid generic limits or ratio grid (strictly increasing from 1)");
            }
        }
        Ok(())
    }
}

/// Common control data used by the network, independently of the level of detail.
pub(crate) struct Operation<'a> {
    pub configuration_id: &'a str,
    pub setpoint: &'a StationSetpoint,
    pub load_sharing: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StationService {
    pub configuration_id: String,
    pub setpoint: StationSetpoint,
    /// Relative inlet-flow share when parallel stations use the same pressure setpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_sharing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient_temperature_k: Option<Temperature>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuel_lhv_j_kg: Option<f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub electric_efficiency: BTreeMap<String, f64>,
    /// Individual shaft settings supplied by the operator to resolve load sharing.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fixed_machine_speed_per_s: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cooler_setpoint_k: Option<Temperature>,
    /// Start-up or shut-down fraction `w` in `[0, 1]` that scales the setpoint margin
    /// (`10-organes-pilotes.md`, section 5.3). Absent is one; refused with a speed setpoint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ramp_fraction: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "quantity", rename_all = "snake_case", deny_unknown_fields)]
pub enum StationSetpoint {
    OutletPressurePaAbs { value: Pressure },
    InletPressurePaAbs { value: Pressure },
    InletMassFlowKgS { value: MassFlow },
    PressureRatio { value: f64 },
    SpeedPerS { machine_id: String, value: f64 },
}

impl StationControl {
    pub(crate) fn operation(&self) -> Option<Operation<'_>> {
        let (id, setpoint, load_sharing) = match self {
            Self::InService(s) => (&s.configuration_id, &s.setpoint, s.load_sharing),
            Self::Simplified(s) => (&s.configuration_id, &s.setpoint, s.load_sharing),
            Self::Stopped | Self::ForcedBypass => return None,
        };
        Some(Operation {
            configuration_id: id,
            setpoint,
            load_sharing,
        })
    }

    /// Validates a proposed command against the installed equipment and selected configuration.
    pub fn validate(&self, id: &str, element: &Element) -> Result<(), NetworkError> {
        let invalid = |field, message| NetworkError::new(id, field, message);
        let Element::CompressorStation {
            limits,
            equipment,
            gas_cooler_existing,
            ..
        } = element
        else {
            return Err(invalid("stations", "command requires a compressor station"));
        };
        match self {
            Self::Stopped => Ok(()),
            Self::ForcedBypass if limits.internal_bypass_required != Some(true) => Err(invalid(
                "internal_bypass_required",
                "no declared internal bypass",
            )),
            Self::ForcedBypass => Ok(()),
            Self::Simplified(s) => s.check().map_err(|why| invalid("stations", why)),
            Self::InService(service) => {
                if service.load_sharing.is_some_and(|weight| {
                    !weight.is_finite()
                        || weight <= 0.0
                        || service.setpoint.pressure_group().is_none()
                }) {
                    return Err(invalid(
                        "load_sharing",
                        "expected a positive weight and a pressure setpoint",
                    ));
                }
                let equipment = equipment
                    .as_ref()
                    .ok_or_else(|| invalid("equipment", "missing station equipment"))?;
                let configuration = equipment
                    .configurations
                    .iter()
                    .find(|c| c.id == service.configuration_id)
                    .ok_or_else(|| invalid("configuration_id", "unknown station configuration"))?;
                let active_machine = |id: &str| {
                    configuration
                        .stages
                        .iter()
                        .flat_map(|s| &s.parallel_units)
                        .any(|c| c.compressor_id == id)
                };
                if service
                    .fixed_machine_speed_per_s
                    .iter()
                    .any(|(m, n)| !active_machine(m) || !n.is_finite() || *n <= 0.0)
                {
                    return Err(invalid(
                        "fixed_machine_speed_per_s",
                        "unknown unit or invalid speed",
                    ));
                }
                if service.electric_efficiency.iter().any(|(id, efficiency)| {
                    !(*efficiency > 0.0
                        && *efficiency <= 1.0
                        && equipment.drives.iter().any(|drive| {
                            drive.id == *id && drive.kind == super::DriveKind::ElectricMotor
                        }))
                }) {
                    return Err(invalid(
                        "electric_efficiency",
                        "unknown electric drive or invalid efficiency",
                    ));
                }
                if service
                    .fuel_lhv_j_kg
                    .is_some_and(|x| !(x.is_finite() && x > 0.0))
                {
                    return Err(invalid(
                        "fuel_lhv_j_kg",
                        "expected a positive mass-specific lower heating value",
                    ));
                }
                if let Some(w) = service.ramp_fraction {
                    if !(0.0..=1.0).contains(&w) {
                        return Err(invalid(
                            "ramp_fraction",
                            "expected a ramp fraction in [0, 1]",
                        ));
                    }
                    if matches!(service.setpoint, StationSetpoint::SpeedPerS { .. }) {
                        return Err(invalid(
                            "ramp_fraction",
                            "a speed setpoint has no ramp: no characteristic at zero speed",
                        ));
                    }
                }
                if service.cooler_setpoint_k.is_some() && *gas_cooler_existing != Some(true) {
                    return Err(invalid("cooler_setpoint_k", "no declared outlet cooler"));
                }
                match &service.setpoint {
                    StationSetpoint::InletMassFlowKgS { value } if value.kg_per_second() < 0.0 => {
                        Err(invalid(
                            "setpoint",
                            "compressor flow setpoint must be nonnegative",
                        ))
                    }
                    StationSetpoint::PressureRatio { value }
                        if !value.is_finite() || *value < 1.0 =>
                    {
                        Err(invalid(
                            "setpoint",
                            "compression ratio must be at least one",
                        ))
                    }
                    StationSetpoint::SpeedPerS { machine_id, value }
                        if !active_machine(machine_id)
                            || !value.is_finite()
                            || *value <= 0.0
                            || service.fixed_machine_speed_per_s.contains_key(machine_id) =>
                    {
                        Err(invalid(
                            "setpoint",
                            "unknown unit, invalid speed, or duplicate shaft control",
                        ))
                    }
                    _ => Ok(()),
                }
            }
        }
    }
}

impl StationSetpoint {
    pub(crate) fn pressure_group(&self) -> Option<(u8, u64)> {
        let (kind, target) = match *self {
            Self::OutletPressurePaAbs { value } => (0, value.pascals()),
            Self::InletPressurePaAbs { value } => (1, value.pascals()),
            Self::PressureRatio { value } => (2, value),
            _ => return None,
        };
        Some((kind, target.to_bits()))
    }
}
