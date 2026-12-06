//! Installed valve characteristics and operating commands, in the network's SI convention.

use super::StationBypassDirection;
use crate::elements::cv_valve::{CvError, CvValve, InstalledFactors};
use crate::units::{MassFlow, Pressure};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ServiceControl {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pressure_setpoint_pa_abs: Option<Pressure>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow_setpoint_kg_s: Option<MassFlow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_flow_kg_s: Option<MassFlow>,
    pub droop_pa_per_kg_s: f64,
    /// Upstream pressure setpoint, held while the flow can be adjusted to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inlet_pressure_setpoint_pa_abs: Option<Pressure>,
    /// Active lower limit of the upstream pressure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_inlet_pressure_pa_abs: Option<Pressure>,
    /// Active upper limit of the downstream pressure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_outlet_pressure_pa_abs: Option<Pressure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case", deny_unknown_fields)]
pub enum RegulationControl {
    InService(ServiceControl),
    ForcedBypass,
    DirectedBypass { direction: StationBypassDirection },
    ForcedClosed,
    EffectiveCv { cv: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CvFactors {
    pub x_t: f64,
    pub x_tp: f64,
    pub piping_factor: f64,
}

impl CvFactors {
    fn installed(self) -> Result<InstalledFactors, CvError> {
        InstalledFactors::new(self.x_t, self.x_tp, self.piping_factor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CvSizing {
    pub diameter_mm: f64,
    pub forward: CvFactors,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse: Option<CvFactors>,
}

impl CvSizing {
    pub fn valve(self, nominal_cv: f64) -> Result<CvValve, CvError> {
        CvValve::new(
            nominal_cv,
            self.diameter_mm,
            self.forward.installed()?,
            self.reverse.map(CvFactors::installed).transpose()?,
        )
    }
}

/// Documented operating point for calibrating a fixed terminal loss to a quadratic law.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LossReference {
    pub mass_flow_kg_s: MassFlow,
    pub source: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RegulatorLossData {
    /// Optional quadratic calibration for the inlet. Without it, a fixed loss stays fixed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inlet_reference: Option<LossReference>,
    /// Optional quadratic calibration for the outlet. Without it, a fixed loss stays fixed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outlet_reference: Option<LossReference>,
    /// Native wide-open law in Pa/(kg/s)² where no terminal loss has been supplied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quadratic_pa_per_kg_s_squared: Option<f64>,
}

impl RegulatorLossData {
    pub fn is_empty(&self) -> bool {
        self.inlet_reference.is_none()
            && self.outlet_reference.is_none()
            && self.quadratic_pa_per_kg_s_squared.is_none()
    }
}
