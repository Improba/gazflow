//! Positive-displacement compressor in nominal operation.
use crate::{
    network::{Compressor, CompressorKind},
    real::Real,
    units::Pressure,
};
use serde::Serialize;

use super::thermo::{CompressionPoint, MachineError, Suction};

#[derive(Clone, Copy, Debug)]
pub struct Piston {
    operating_volume_m3: f64,
    min_speed_per_s: f64,
    max_speed_per_s: f64,
    max_torque_nm: f64,
    max_compression_ratio: Option<f64>,
    adiabatic_efficiency: f64,
    additional_volume_flow_reduction: Option<f64>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct PistonMargins {
    pub speed_min_per_s: f64,
    pub speed_max_per_s: f64,
    pub compression_ratio_max: Option<f64>,
    pub torque_max_nm: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum PistonDiagnostic {
    /// GasLib includes records with a zero maximalTorque and a separate compression-ratio limit.
    UnspecifiedZeroMaximumTorque,
    /// GasLib supplies a factor but no reduced-displacement or reduced-power equation.
    UndocumentedReducedFlow { factor: f64 },
}

#[derive(Clone, Debug, Serialize)]
pub struct PistonPoint {
    pub compression: CompressionPoint,
    pub volume_flow_residual_m3_s: f64,
    /// Crankshaft torque on the nominal displacement law.
    pub shaft_torque_nm: f64,
    /// Nonnegative margins satisfy their declared bounds.
    pub margins: PistonMargins,
    /// Unresolved limits or regimes. The point alone does not certify their feasibility.
    pub diagnostics: Vec<PistonDiagnostic>,
}

impl Piston {
    pub fn new(record: &Compressor) -> Result<Self, MachineError> {
        let CompressorKind::Piston {
            operating_volume_m3,
            max_torque_nm,
            max_compression_ratio,
            adiabatic_efficiency,
            additional_volume_flow_reduction,
        } = record.machine
        else {
            return Err(MachineError::Invalid("piston compressor kind"));
        };
        let (Some(min_speed_per_s), Some(max_speed_per_s)) =
            (record.speed_bounds_per_s.min, record.speed_bounds_per_s.max)
        else {
            return Err(MachineError::Invalid("piston shaft speed bounds"));
        };
        if !(min_speed_per_s >= 0.0
            && max_speed_per_s.is_finite()
            && max_speed_per_s >= min_speed_per_s)
        {
            return Err(MachineError::Invalid("piston shaft speed bounds"));
        }
        if !(operating_volume_m3.is_finite() && operating_volume_m3 > 0.0) {
            return Err(MachineError::Invalid("piston operating volume"));
        }
        if !(max_torque_nm.is_finite() && max_torque_nm >= 0.0) {
            return Err(MachineError::Invalid("piston maximum torque"));
        }
        if max_compression_ratio.is_some_and(|ratio| !ratio.is_finite() || ratio < 1.0) {
            return Err(MachineError::Invalid("piston maximum compression ratio"));
        }
        let adiabatic_efficiency = adiabatic_efficiency
            .filter(|&value| value > 0.0 && value <= 1.0)
            .ok_or(MachineError::Invalid("piston adiabatic efficiency"))?;
        if additional_volume_flow_reduction
            .is_some_and(|factor| !factor.is_finite() || factor < 0.0)
        {
            return Err(MachineError::Invalid(
                "piston additional volume flow reduction",
            ));
        }
        if !(operating_volume_m3 * max_speed_per_s).is_finite() {
            return Err(MachineError::Invalid("piston maximum volume flow"));
        }
        Ok(Self {
            operating_volume_m3,
            min_speed_per_s,
            max_speed_per_s,
            max_torque_nm,
            max_compression_ratio,
            adiabatic_efficiency,
            additional_volume_flow_reduction,
        })
    }

    /// The nominal displacement relation Q1 = Vop n, with n in revolutions per second.
    pub fn volume_flow_residual<R: Real>(&self, inlet_flow_m3_s: R, speed_per_s: R) -> R {
        inlet_flow_m3_s - R::from_f64(self.operating_volume_m3) * speed_per_s
    }

    /// Evaluate nominal equations and technical limits without clamping the operating point.
    pub fn evaluate(
        &self,
        suction: &Suction,
        outlet: Pressure,
        flow_kg_s: f64,
        speed_per_s: f64,
    ) -> Result<PistonPoint, MachineError> {
        if !(speed_per_s.is_finite() && speed_per_s >= 0.0) {
            return Err(MachineError::Invalid("piston shaft speed"));
        }
        let compression = suction.compression(outlet, flow_kg_s, self.adiabatic_efficiency)?;
        let ratio = outlet.pascals() / suction.pressure().pascals();
        let torque =
            compression.adiabatic_head_j_kg * suction.density_kg_m3() * self.operating_volume_m3
                / (std::f64::consts::TAU * self.adiabatic_efficiency);
        let volume_residual =
            self.volume_flow_residual(compression.inlet_volume_flow_m3_s, speed_per_s);
        if !(ratio.is_finite() && torque.is_finite() && volume_residual.is_finite()) {
            return Err(MachineError::Invalid(
                "unrepresentable piston operating point",
            ));
        }

        let mut diagnostics = Vec::new();
        if self.max_torque_nm == 0.0 && torque > 0.0 {
            diagnostics.push(PistonDiagnostic::UnspecifiedZeroMaximumTorque);
        }
        if let Some(factor) = self.additional_volume_flow_reduction {
            let nominal_minimum = self.operating_volume_m3 * self.min_speed_per_s;
            if compression.inlet_volume_flow_m3_s < nominal_minimum {
                diagnostics.push(PistonDiagnostic::UndocumentedReducedFlow { factor });
            }
        }
        Ok(PistonPoint {
            compression,
            volume_flow_residual_m3_s: volume_residual,
            shaft_torque_nm: torque,
            margins: PistonMargins {
                speed_min_per_s: speed_per_s - self.min_speed_per_s,
                speed_max_per_s: self.max_speed_per_s - speed_per_s,
                compression_ratio_max: self.max_compression_ratio.map(|limit| limit - ratio),
                torque_max_nm: (self.max_torque_nm > 0.0).then_some(self.max_torque_nm - torque),
            },
            diagnostics,
        })
    }
}
