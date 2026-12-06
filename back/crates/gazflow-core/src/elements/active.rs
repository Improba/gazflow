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
                Some(RegulationControl::ForcedBypass | RegulationControl::DirectedBypass { .. }) => {
                    use crate::network::StationBypassDirection::{Backward, Forward};
                    let mut minimum = link.mass_flow_bounds_kg_s.min.map(|q| q.kg_per_second());
                    let mut maximum = link.mass_flow_bounds_kg_s.max.map(|q| q.kg_per_second());
                    match command {
                        Some(RegulationControl::DirectedBypass { direction: Forward }) =>
                            minimum = Some(minimum.map_or(0.0, |q| q.max(0.0))),
                        Some(RegulationControl::DirectedBypass { direction: Backward }) =>
                            maximum = Some(maximum.map_or(0.0, |q| q.min(0.0))),
                        _ => {}
                    }
                    (RegulatorCommand::ForcedBypass(Bypass {
                        internal_available: limits.internal_bypass_required == Some(true),
                        min_flow_kg_s: minimum,
                        max_flow_kg_s: maximum,
                    }),
                    [0.0; 2])
                }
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
    let inlet = terminal(limits.inlet_loss, data.inlet_reference.as_ref())?;
    let outlet = terminal(limits.outlet_loss, data.outlet_reference.as_ref())?;
    let open_loss = OpenLoss::quadratic(
        data.quadratic_pa_per_kg_s_squared.unwrap_or(0.0) + inlet.quadratic + outlet.quadratic,
    )?
    .with_fixed_pressure_loss(inlet.fixed_pa + outlet.fixed_pa)?;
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
            inlet_pressure_setpoint_pa_abs: control
                .inlet_pressure_setpoint_pa_abs
                .map(|p| p.pascals()),
            min_inlet_pressure_pa_abs: control.min_inlet_pressure_pa_abs.map(|p| p.pascals()),
            max_outlet_pressure_pa_abs: control.max_outlet_pressure_pa_abs.map(|p| p.pascals()),
            open_loss,
            limits: ServiceLimits {
                min_inlet_pressure_pa_abs: limits.inlet_min_pressure_pa_abs.map(|p| p.pascals()),
                max_outlet_pressure_pa_abs: limits.outlet_max_pressure_pa_abs.map(|p| p.pascals()),
                min_pressure_drop_pa: differential.min,
                max_pressure_drop_pa: differential.max,
            },
        }),
        [inlet.drag, outlet.drag],
    ))
}

#[derive(Default)]
struct TerminalModel {
    fixed_pa: f64,
    quadratic: f64,
    drag: f64,
}

/// Constant drop or coefficient of q² or q²/rho for one terminal, in SI.
fn terminal(
    terminal: TerminalLoss,
    reference: Option<&LossReference>,
) -> Result<TerminalModel, ElementError> {
    let fixed = terminal.pressure_loss_pa.unwrap_or(0.0);
    let zeta = terminal.drag_factor.unwrap_or(0.0);
    if fixed > 0.0 && zeta > 0.0 {
        return Err(ElementError::InvalidParameter(
            "ambiguous fixed and drag losses for the same terminal",
        ));
    }
    if fixed > 0.0 {
        return match reference {
            Some(point) => Ok(TerminalModel {
                quadratic: OpenLoss::from_fixed_loss(
                    fixed,
                    point.mass_flow_kg_s.kg_per_second(),
                    point.source.as_str(),
                )?
                .coefficient(),
                ..Default::default()
            }),
            None => Ok(TerminalModel {
                fixed_pa: fixed,
                ..Default::default()
            }),
        };
    }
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
    Ok(TerminalModel {
        drag,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::complementarity::NcpMethod;
    use crate::real::{Dual, Real};
    use serde_json::json;

    fn limits_fixture() -> serde_json::Value {
        json!({"kind":"regulator", "id":"r","from":"a","to":"b",
            "limits":{"internal_bypass_required":true,
                "inlet_loss":{"pressure_loss_pa":10000.0},
                "outlet_loss":{"pressure_loss_pa":20000.0}}})
    }

    #[test]
    fn undeclared_reference_leaves_the_fixed_losses_active_only_in_service() {
        let regulator: Element = serde_json::from_value(limits_fixture()).unwrap();
        let scales = Scales::new(1.0, 100000.0).unwrap();
        for (command, state) in [
            (
                RegulationControl::InService(ServiceControl::default()),
                [2e6, 1.97e6, 2.0],
            ),
            (RegulationControl::ForcedBypass, [2e6, 2e6, -2.0]),
            (RegulationControl::ForcedClosed, [2e6, 1.95e6, 0.0]),
        ] {
            let ActiveDevice::Regulator { law, terminal_drag } =
                prepare_active(&regulator, Some(&command), scales).unwrap()
            else {
                panic!("expected regulator");
            };
            assert_eq!(terminal_drag, [0.0; 2]);
            assert_eq!(law.residual(&state, NcpMethod::Min).unwrap(), 0.0);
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

    /// Relative check of the AD gradient of `law` against central differences.
    fn assert_jacobian_matches_central_differences(
        law: &Regulator,
        state: [f64; 3],
        steps: [f64; 3],
    ) {
        let dual = std::array::from_fn(|i| Dual::<3>::variable(state[i], i));
        let exact = law.residual(&dual, NcpMethod::Min).unwrap().gradient().to_owned();
        for (i, step) in steps.into_iter().enumerate() {
            let mut low = state;
            let mut high = state;
            low[i] -= step;
            high[i] += step;
            let fd = (law.residual(&high, NcpMethod::Min).unwrap()
                - law.residual(&low, NcpMethod::Min).unwrap())
                / (2.0 * step);
            assert!(
                (fd / exact[i] - 1.0).abs() < 1e-7,
                "state {state:?}, derivative {i}: AD {}, FD {fd}",
                exact[i]
            );
        }
    }

    #[test]
    fn calibrated_terminal_loss_jacobian_matches_central_differences() {
        // With a calibration reference the terminal losses are quadratic in the flow
        // (10 kPa at 1 kg/s inlet, 20 kPa at 2 kg/s outlet): the law is smooth for ṁ > 0.
        let mut fixture = limits_fixture();
        fixture["open_loss"] = json!({
            "inlet_reference":{"mass_flow_kg_s":1.0,"source":"inlet test"},
            "outlet_reference":{"mass_flow_kg_s":2.0,"source":"outlet test"}
        });
        let regulator = serde_json::from_value(fixture).unwrap();
        let service = RegulationControl::InService(ServiceControl::default());
        let ActiveDevice::Regulator { law, .. } =
            prepare_active(&regulator, Some(&service), Scales::new(1.0, 1e5).unwrap()).unwrap()
        else {
            panic!("expected regulator");
        };
        // A negative pressure margin selects the pressure equation of the wide-open branch.
        for flow in [0.5, 2.0, 5.0] {
            assert_jacobian_matches_central_differences(
                &law,
                [2e6, 1.9e6, flow],
                [1000.0, 1000.0, 1e-4],
            );
        }
    }

    #[test]
    fn uncalibrated_fixed_terminal_loss_is_a_constant_of_the_service_branch() {
        // Since 7334517 the fixed loss is exact: it does not depend on the flow, so the
        // residual and its flow derivative are identical on both sides of zero flow and
        // the pressure derivatives match central differences.
        let regulator = serde_json::from_value(limits_fixture()).unwrap();
        let service = RegulationControl::InService(ServiceControl::default());
        let ActiveDevice::Regulator { law, .. } =
            prepare_active(&regulator, Some(&service), Scales::new(1.0, 1e5).unwrap()).unwrap()
        else {
            panic!("expected regulator");
        };
        let reference = law.residual(&[2e6, 1.9e6, 1.0], NcpMethod::Min).unwrap();
        for flow in [-1e-10, 0.0, 1e-10, 3e-10, 1.0] {
            let state = [2e6, 1.9e6, flow];
            let dual = std::array::from_fn(|i| Dual::<3>::variable(state[i], i));
            let residual = law.residual(&dual, NcpMethod::Min).unwrap();
            assert_eq!(residual.value(), reference, "flow {flow}");
            assert_eq!(residual.gradient()[2], 0.0, "flow {flow}");
            for (i, step) in [1000.0, 1000.0].into_iter().enumerate() {
                let mut low = state;
                let mut high = state;
                low[i] -= step;
                high[i] += step;
                let fd = (law.residual(&high, NcpMethod::Min).unwrap()
                    - law.residual(&low, NcpMethod::Min).unwrap())
                    / (2.0 * step);
                assert!(
                    (fd / residual.gradient()[i] - 1.0).abs() < 1e-7,
                    "flow {flow}, derivative {i}"
                );
            }
        }
    }

    #[test]
    fn bidirectional_fixed_loss_resistor_keeps_its_regularized_jacobian() {
        use crate::elements::passive::PassiveElement;
        use crate::elements::pipe::IsothermalGas;
        use crate::gas::composition::{Component, Composition};
        use crate::gas::eos::IdealGas;
        use crate::network::Resistance;
        use crate::units::Temperature;
        let composition = Composition::pure(Component::Methane);
        let ideal = IdealGas::new(2200.0).unwrap();
        let gas = IsothermalGas::new(
            &ideal,
            &composition,
            Temperature::from_kelvin(288.15).unwrap(),
        );
        let resistor = PassiveElement::Resistor(Resistance::FixedLoss {
            pressure_loss_pa: 40_000.0,
        });
        let m_ref = 1.0;
        // Both sides of the regularization region ε = 1e-10 ṁ_ref, then ordinary flows.
        for flow in [-1e-9, -1e-10, -3e-11, 0.0, 3e-11, 1e-10, 1e-9, 1.0, -1.0] {
            let state = [4.04e6, 4e6, flow];
            let dual = std::array::from_fn(|i| Dual::<3>::variable(state[i], i));
            let exact = resistor.residual(&dual, &gas, m_ref).unwrap().gradient().to_owned();
            let steps = [1.0, 1.0, 1e-12_f64.min(1e-3 * flow.abs().max(1e-11))];
            for (i, step) in steps.into_iter().enumerate() {
                let mut low = state;
                let mut high = state;
                low[i] -= step;
                high[i] += step;
                let fd = (resistor.residual(&high, &gas, m_ref).unwrap()
                    - resistor.residual(&low, &gas, m_ref).unwrap())
                    / (2.0 * step);
                // Far from zero flow the flow derivative ~ ξ·ε²/ṁ³ is below f64 resolution.
                assert!(
                    (fd - exact[i]).abs() <= 1e-5 * exact[i].abs() + 1e-9,
                    "flow {flow}, derivative {i}: AD {}, FD {fd}",
                    exact[i]
                );
            }
        }
    }
}
