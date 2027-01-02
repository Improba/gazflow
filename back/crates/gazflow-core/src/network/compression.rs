//! Données de machines et d'entraînements des stations de compression.

use serde::{Deserialize, Serialize};

use crate::units::Temperature;

use super::Bounds;

/// Stable serialized description of a station bypass. Retain the original
/// variant names for stored studies and downstream Rust clients. Equation
/// assembly uses [BypassLaw], independently of the source of the equipment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StationBypassCharacteristic {
    #[default]
    NativeCheckValve,
    /// GasLib group in bypass mode, Pfetsch et al. §2.3 and equation (12).
    GasLibOpenValve,
}

/// Hydraulic relation of an engaged bypass, before any study-specific
/// direction and signed flow bounds are imposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BypassLaw {
    /// q ≥ 0, p_out − p_in ≥ 0 and q (p_out − p_in) = 0.
    CheckValve,
    /// p_out = p_in, with either flow direction.
    OpenValve,
}

impl StationBypassCharacteristic {
    pub const fn law(self) -> BypassLaw {
        match self {
            Self::NativeCheckValve => BypassLaw::CheckValve,
            Self::GasLibOpenValve => BypassLaw::OpenValve,
        }
    }
}

impl From<BypassLaw> for StationBypassCharacteristic {
    fn from(law: BypassLaw) -> Self {
        match law {
            BypassLaw::CheckValve => Self::NativeCheckValve,
            BypassLaw::OpenValve => Self::GasLibOpenValve,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StationEquipment {
    #[serde(default)]
    pub bypass_characteristic: StationBypassCharacteristic,
    /// An installed recycle circuit is explicitly declared by the equipment owner.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recycle_installed: bool,
    pub compressors: Vec<Compressor>,
    pub drives: Vec<Drive>,
    pub configurations: Vec<StationConfiguration>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Compressor {
    pub id: String,
    pub drive_id: String,
    pub speed_bounds_per_s: Bounds<f64>,
    #[serde(flatten)]
    pub machine: CompressorKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CompressorKind {
    Turbo {
        /// Coefficients dans la base polynomiale et les unités du format GasLib.
        head_coefficients: Option<Box<[f64; 9]>>,
        efficiency_coefficients: Option<Box<[f64; 9]>>,
        surge_coefficients: Option<[f64; 3]>,
        choke_coefficients: Option<[f64; 3]>,
        choke_efficiency: Option<f64>,
        characteristic: Vec<CompressorMeasurement>,
        surge_line: Vec<CompressorMeasurement>,
    },
    Piston {
        operating_volume_m3: f64,
        max_torque_nm: f64,
        max_compression_ratio: Option<f64>,
        adiabatic_efficiency: Option<f64>,
        additional_volume_flow_reduction: Option<f64>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompressorMeasurement {
    pub speed_per_s: f64,
    pub inlet_flow_m3_s: f64,
    pub adiabatic_head_j_kg: f64,
    pub efficiency: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriveKind {
    GasTurbine,
    GasDrivenMotor,
    ElectricMotor,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Drive {
    pub id: String,
    pub kind: DriveKind,
    /// Coefficients dans la base polynomiale et les unités du format GasLib.
    pub max_power_coefficients: Option<Vec<f64>>,
    pub energy_rate_coefficients: Option<Vec<f64>>,
    pub max_power_measurements: Vec<PowerMeasurement>,
    pub energy_consumption_measurements: Vec<EnergyConsumptionMeasurement>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PowerMeasurement {
    pub speed_per_s: f64,
    pub ambient_temperature_k: Option<Temperature>,
    pub max_power_w: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnergyConsumptionMeasurement {
    pub compressor_power_w: f64,
    pub fuel_consumption_w: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StationConfiguration {
    pub id: String,
    /// Ordre série croissant. Chaque étage contient les références des unités en parallèle.
    pub stages: Vec<CompressorStage>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompressorStage {
    pub number: usize,
    pub parallel_units: Vec<ParallelCompressor>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ParallelCompressor {
    pub compressor_id: String,
    pub nominal_speed_per_s: Option<f64>,
}
