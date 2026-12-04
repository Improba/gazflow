//! Translate installed equipment and a per-study command into a local hydraulic law.

use super::check_valve::{CheckValve, CheckValveMode};
use super::complementarity::Scales;
use super::cv_valve::{CvMode, CvValve};
use super::pipe::ElementError;
use super::regulator::{
    Bypass, OpenLoss, Regulator, RegulatorCommand, RegulatorMode, RegulatorService, ServiceLimits,
};
use crate::network::regulation::{LossReference, ServiceControl};
use crate::network::{
    ActiveLimits, Bounds, Element, Link, RegulationControl, RegulatorLossData, TerminalLoss,
};
use crate::units::Pressure;

#[derive(Clone, Debug)]
pub(crate) enum ActiveDevice {
    Check(CheckValve),
    Regulator {
        law: Regulator,
        terminal_drag: [f64; 2],
    },
    Cv {
        valve: CvValve,
        effective_cv: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "element", content = "mode", rename_all = "snake_case")]
pub enum ActiveMode {
    CheckValve(CheckValveMode),
    Regulator(RegulatorMode),
    CvValve(CvMode),
}

pub(crate) fn prepare_active(
    element: &Element,
    control: Option<&RegulationControl>,
    scales: Scales,
) -> Result<ActiveDevice, ElementError> {
    match (element, control) {
        (Element::CheckValve { .. }, None) => Ok(ActiveDevice::Check(CheckValve::new(scales))),
        (
            Element::CvValve { cv, sizing, .. },
            Some(RegulationControl::EffectiveCv { cv: effective }),
        ) => {
            if !(0.0..=*cv).contains(effective) {
                return Err(ElementError::InvalidParameter(
                    "effective Cv outside rated interval",
                ));
            }
            let valve = sizing
                .ok_or(ElementError::InvalidParameter(
                    "missing installed Cv characteristics",
                ))?
                .valve(*cv)?;
            Ok(ActiveDevice::Cv {
                valve,
                effective_cv: *effective,
            })
        }
        (
            Element::Regulator {
                link,
                limits,
                differential_bounds_pa,
                pressure_set_pa_abs,
                open_loss,
                ..
            },
            command,
        ) => {
            let (command, terminal_drag) = match command {
                Some(RegulationControl::ForcedClosed) => (RegulatorCommand::ForcedClosed, [0.0; 2]),
                Some(RegulationControl::ForcedBypass) => (
                    RegulatorCommand::ForcedBypass(Bypass {
                        internal_available: limits.internal_bypass_required == Some(true),
                        min_flow_kg_s: link.mass_flow_bounds_kg_s.min.map(|q| q.kg_per_second()),
                        max_flow_kg_s: link.mass_flow_bounds_kg_s.max.map(|q| q.kg_per_second()),
                    }),
                    [0.0; 2],
                ),
                Some(RegulationControl::InService(service)) => service_law(
                    *service,
                    link,
                    *pressure_set_pa_abs,
                    limits,
                    differential_bounds_pa,
                    open_loss,
                )?,
                None if pressure_set_pa_abs.is_some() => service_law(
                    ServiceControl::default(),
                    link,
                    *pressure_set_pa_abs,
                    limits,
                    differential_bounds_pa,
                    open_loss,
                )?,
                _ => {
                    return Err(ElementError::InvalidParameter(
                        "missing or incompatible regulator command",
                    ));
                }
            };
            Ok(ActiveDevice::Regulator {
                law: Regulator::new(scales, command)?,
                terminal_drag,
            })
        }
        _ => Err(ElementError::InvalidParameter(
            "missing or incompatible active element command",
        )),
    }
}

fn service_law(
    control: ServiceControl,
    link: &Link,
    local: Option<Pressure>,
    limits: &ActiveLimits,
    differential: &Bounds<f64>,
    data: &RegulatorLossData,
) -> Result<(RegulatorCommand, [f64; 2]), ElementError> {
    let (inlet_k, inlet_drag) = terminal(limits.inlet_loss, data.inlet_reference.as_ref())?;
    let (outlet_k, outlet_drag) = terminal(limits.outlet_loss, data.outlet_reference.as_ref())?;
    let open_loss = OpenLoss::quadratic(
        data.quadratic_pa_per_kg_s_squared.unwrap_or(0.0) + inlet_k + outlet_k,
    )?;
    let installation_limit = link.mass_flow_bounds_kg_s.max.map(|q| q.kg_per_second());
    let command_limit = control.max_flow_kg_s.map(|q| q.kg_per_second());
    let max_flow = match (installation_limit, command_limit) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    Ok((
        RegulatorCommand::InService(RegulatorService {
            pressure_setpoint_pa_abs: control
                .pressure_setpoint_pa_abs
                .or(local)
                .map(|p| p.pascals()),
            flow_setpoint_kg_s: control.flow_setpoint_kg_s.map(|q| q.kg_per_second()),
            max_flow_kg_s: max_flow,
            droop_pa_per_kg_s: control.droop_pa_per_kg_s,
            open_loss,
            limits: ServiceLimits {
                min_inlet_pressure_pa_abs: limits.inlet_min_pressure_pa_abs.map(|p| p.pascals()),
                max_outlet_pressure_pa_abs: limits.outlet_max_pressure_pa_abs.map(|p| p.pascals()),
                min_pressure_drop_pa: differential.min,
                max_pressure_drop_pa: differential.max,
            },
        }),
        [inlet_drag, outlet_drag],
    ))
}

/// Fixed-loss coefficient and coefficient of q²/rho for one terminal, in SI.
fn terminal(
    terminal: TerminalLoss,
    reference: Option<&LossReference>,
) -> Result<(f64, f64), ElementError> {
    let fixed = terminal.pressure_loss_pa.unwrap_or(0.0);
    let zeta = terminal.drag_factor.unwrap_or(0.0);
    if fixed > 0.0 && zeta > 0.0 {
        return Err(ElementError::InvalidParameter(
            "ambiguous fixed and drag losses for the same terminal",
        ));
    }
    let quadratic = if fixed > 0.0 {
        let point = reference.ok_or(ElementError::InvalidParameter(
            "positive fixed regulator loss requires a reference flow and source",
        ))?;
        OpenLoss::from_fixed_loss(
            fixed,
            point.mass_flow_kg_s.kg_per_second(),
            point.source.as_str(),
        )?
        .coefficient()
    } else {
        0.0
    };
    let drag = if zeta > 0.0 {
        let diameter = terminal
            .diameter_m
            .ok_or(ElementError::InvalidParameter(
                "terminal drag requires its bore",
            ))?
            .metres();
        let area = std::f64::consts::PI * diameter.powi(2) / 4.0;
        zeta / (2.0 * area.powi(2))
    } else {
        0.0
    };
    if !drag.is_finite() {
        return Err(ElementError::InvalidParameter(
            "terminal drag coefficient not representable",
        ));
    }
    Ok((quadratic, drag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::complementarity::NcpMethod;
    use serde_json::json;

    fn limits_fixture() -> serde_json::Value {
        json!({"kind":"regulator", "id":"r","from":"a","to":"b",
            "limits":{"internal_bypass_required":true,
                "inlet_loss":{"pressure_loss_pa":10000.0},
                "outlet_loss":{"pressure_loss_pa":20000.0}}})
    }

    #[test]
    fn missing_fixed_loss_reference_is_named_only_when_loss_is_active() {
        let regulator: Element = serde_json::from_value(limits_fixture()).unwrap();
        let scales = Scales::new(1.0, 100000.0).unwrap();
        let service = RegulationControl::InService(ServiceControl::default());
        let error = prepare_active(&regulator, Some(&service), scales).unwrap_err();
        assert!(error.to_string().contains("reference flow"));
        for command in [
            RegulationControl::ForcedBypass,
            RegulationControl::ForcedClosed,
        ] {
            assert!(prepare_active(&regulator, Some(&command), scales).is_ok());
        }
    }

    #[test]
    fn each_terminal_uses_its_own_documented_calibration_flow() {
        let mut fixture = limits_fixture();
        fixture["open_loss"] = json!({
            "inlet_reference":{"mass_flow_kg_s":1.0,"source":"inlet test"},
            "outlet_reference":{"mass_flow_kg_s":2.0,"source":"outlet test"}
        });
        let regulator = serde_json::from_value(fixture).unwrap();
        let service = RegulationControl::InService(ServiceControl::default());
        let ActiveDevice::Regulator { law, terminal_drag } =
            prepare_active(&regulator, Some(&service), Scales::new(1.0, 1e5).unwrap()).unwrap()
        else {
            panic!("expected regulator");
        };
        // At 2 kg/s, the inlet loses 40 kPa and the outlet loses 20 kPa.
        let state = [2e6, 1.94e6, 2.0];
        assert_eq!(terminal_drag, [0.0, 0.0]);
        assert!(law.residual(&state, NcpMethod::Min).unwrap().abs() < 1e-14);
    }
}
