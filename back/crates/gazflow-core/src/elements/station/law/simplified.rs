//! Free and generic aggregate models for screening at fixed operating commands.
//! No machine speed, driver energy or fuel withdrawal is inferred from an envelope.

use super::*;
use crate::network::{EnvelopePoint, SimplifiedModel};

/// The ideal free model reports reversible work. The generic model uses the stated efficiency.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SimplifiedKind {
    Free,
    Generic,
}

/// Aggregate compressor operating point, inside the station terminal losses.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct SimplifiedPoint<R> {
    pub kind: SimplifiedKind,
    pub pressure_ratio: R,
    pub adiabatic_efficiency: R,
    pub head_j_kg: R,
    pub shaft_power_w: R,
}

/// Evaluate a validated grid. Endpoint values only extend Newton trial points.
/// The ratio and head inequalities remain signed, so an extrapolated point cannot pass.
fn limits<R: Real>(grid: &[EnvelopePoint], ratio: R) -> [R; 3] {
    let i = grid
        .partition_point(|p| p.ratio < ratio.value())
        .clamp(1, grid.len() - 1);
    let (a, b) = (&grid[i - 1], &grid[i]);
    let w = if ratio.value() < a.ratio {
        R::from_f64(0.)
    } else if ratio.value() > b.ratio {
        R::from_f64(1.)
    } else {
        (ratio - R::from_f64(a.ratio)) / R::from_f64(b.ratio - a.ratio)
    };
    let blend = |x, y| R::from_f64(x) + w * R::from_f64(y - x);
    [
        blend(a.min_kg_s, b.min_kg_s),
        blend(a.max_kg_s, b.max_kg_s),
        blend(a.max_power_w, b.max_power_w),
    ]
}

impl StationLaw {
    pub(super) fn simplified<'a, R: Real, E: Eos + ?Sized>(
        &self,
        command: &'a SimplifiedStation,
        losses: (PortLoss, PortLoss),
        ports: StationPorts<R>,
        gas: &IsothermalGas<'_, E>,
        method: NcpMethod,
        residuals: &mut [R],
    ) -> Result<Worked<'a, R>, StationError> {
        use StationEquation as Eqn;
        use StationMarginUnit as Unit;
        let s = self.scales;
        let zero = R::from_f64(0.);
        let mass = ports.m_in_kg_s;
        let target = self.setpoint_margin(&command.setpoint, None, ports, &[])?;
        let mut margins = self.port_margins(ports, mass, target);
        let t = R::from_f64(gas.temperature().kelvin());
        let p1 = ports.p_in_pa_abs - losses.0.evaluate(gas, ports.p_in_pa_abs, t, mass)?;
        let p2 = ports.p_out_pa_abs + losses.1.evaluate(gas, ports.p_out_pa_abs, t, mass)?;
        let inlet = gas.suction(p1, t)?;
        let head = inlet.head(p2)?;
        let ratio = p2 / p1;
        let (kind, eta) = match &command.model {
            SimplifiedModel::Free {} => (SimplifiedKind::Free, 1.),
            SimplifiedModel::Generic {
                adiabatic_efficiency,
                ..
            } => (SimplifiedKind::Generic, *adiabatic_efficiency),
        };
        let efficiency = R::from_f64(eta);
        let power = head.max(zero) * mass.max(zero) / efficiency;
        let id = Some(command.configuration_id.as_str());
        margins.push(Margin::new(
            Eqn::NonnegativeHead,
            id,
            head,
            s.head,
            Unit::JoulePerKilogram,
            Role::Check,
        ));
        if let SimplifiedModel::Generic { envelope, .. } = &command.model {
            let [low, high, cap] = limits(envelope, ratio);
            let ceiling = R::from_f64(envelope[envelope.len() - 1].ratio);
            margins.extend([
                Margin::new(
                    Eqn::MaximumRatio,
                    id,
                    ceiling - ratio,
                    1.,
                    Unit::Ratio,
                    Role::Control,
                ),
                Margin::new(
                    Eqn::MinimumInletFlow,
                    id,
                    mass - low,
                    s.flow,
                    Unit::KilogramPerSecond,
                    Role::Check,
                ),
                Margin::new(
                    Eqn::MaximumInletFlow,
                    id,
                    high - mass,
                    s.flow,
                    Unit::KilogramPerSecond,
                    Role::Control,
                ),
                Margin::new(
                    Eqn::MaximumPower,
                    id,
                    cap - power,
                    s.power,
                    Unit::Watt,
                    Role::Control,
                ),
            ]);
        }
        let delivered = mass / R::from_f64(s.flow);
        let equation = Self::command_row(&margins, delivered, method, residuals)?;
        let closed = margins.iter().any(|m| {
            m.role == Role::Control && m.normalized().value() < -delivered.value().max(0.)
        });
        let mut work = Worked::idle(StationMode::Compression, equation, mass);
        work.margins = margins;
        if closed {
            work.mode = StationMode::Stopped;
            work.closed = true;
        } else {
            work.temperature = Some(gas.discharge_temperature(inlet, p2, efficiency)?);
            work.simplified_point = Some(SimplifiedPoint {
                kind,
                pressure_ratio: ratio,
                adiabatic_efficiency: efficiency,
                head_j_kg: head,
                shaft_power_w: power,
            });
        }
        Ok(work)
    }
}
