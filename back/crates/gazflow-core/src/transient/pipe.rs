//! Implicit Euler box with separate pressure and oriented mass flow at both ports.

use crate::{
    elements::pipe::{ElementError, IsothermalGas, PipeCell, cross_section},
    gas::eos::Eos,
    real::{Dual, Real},
};

/// Absolute pressure and signed mass flow, in pipe orientation from inlet to outlet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipePorts<R> {
    pub pressure_pa_abs: [R; 2],
    pub mass_flow_kg_s: [R; 2],
}

/// Endpoint densities and mass flows from an accepted step.
///
/// Stored densities are used directly for the next mass balance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeHistory {
    pub density_kg_m3: [f64; 2],
    pub mass_flow_kg_s: [f64; 2],
}

impl PipeHistory {
    /// Evaluates the endpoint densities with the supplied closure when accepting a state.
    pub fn from_ports(
        ports: PipePorts<f64>,
        gas: &IsothermalGas<'_, impl Eos + ?Sized>,
    ) -> Result<Self, ElementError> {
        let [left, right] = ports.pressure_pa_abs;
        let history = Self {
            density_kg_m3: [gas.density(left)?.0, gas.density(right)?.0],
            mass_flow_kg_s: ports.mass_flow_kg_s,
        };
        history.validate()?;
        Ok(history)
    }

    /// Mass represented by the two half-volumes of this cell, in kg.
    pub fn linepack_kg(self, cell: &PipeCell) -> Result<f64, ElementError> {
        self.validate()?;
        if !(cell.diameter_m.is_finite()
            && cell.diameter_m > 0.0
            && cell.length_m.is_finite()
            && cell.length_m > 0.0)
        {
            return Err(ElementError::InvalidParameter("pipe linepack geometry"));
        }
        let [left, right] = self.density_kg_m3;
        let mass = cross_section(cell.diameter_m) * cell.length_m * (0.5 * left + 0.5 * right);
        if !mass.is_finite() {
            return Err(ElementError::InvalidParameter("nonfinite pipe linepack"));
        }
        Ok(mass)
    }

    fn validate(self) -> Result<(), ElementError> {
        if self
            .density_kg_m3
            .iter()
            .any(|&value| !value.is_finite() || value <= 0.0)
            || self.mass_flow_kg_s.iter().any(|value| !value.is_finite())
        {
            return Err(ElementError::InvalidParameter(
                "stored pipe density or flow",
            ));
        }
        Ok(())
    }
}

/// Physically scaled local Euler residuals before global normalization.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeBoxResidual<R> {
    /// Increase of cell mass per second plus net outward mass flow.
    pub continuity_kg_s: R,
    /// Fitted momentum residual in the same orientation as the stationary pipe law.
    pub momentum_pa_squared: R,
    pub(crate) continuity_scale_kg_s: f64,
}

/// Dynamic or algebraic treatment of the momentum equation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MomentumModel {
    /// Retains inertia and, when selected, the convective momentum flux.
    Inertial { convective: bool },
    /// Omits transient momentum terms while retaining both half-cell masses.
    QuasiSteady,
}

/// Reverse-Courant bound from the slowest characteristic at the two flux points.
pub fn inverse_cfl_bound_seconds(
    cell: &PipeCell,
    current: PipePorts<f64>,
    gas: &IsothermalGas<'_, impl Eos + ?Sized>,
    model: MomentumModel,
) -> Result<f64, ElementError> {
    let MomentumModel::Inertial { convective } = model else {
        return Ok(0.0);
    };
    let area = cross_section(cell.diameter_m);
    if !(area.is_finite() && area > 0.0 && cell.length_m.is_finite() && cell.length_m > 0.0) {
        return Err(ElementError::InvalidParameter("inverse CFL pipe geometry"));
    }
    let mut characteristic = f64::INFINITY;
    for (pressure, flow) in current
        .pressure_pa_abs
        .into_iter()
        .zip(current.mass_flow_kg_s)
    {
        let density = gas.density(Dual::<1>::variable(pressure, 0))?.0;
        let sound_speed = density.gradient()[0].recip().sqrt();
        let velocity = flow.abs() / (area * density.value());
        if !(sound_speed.is_finite() && sound_speed > velocity) {
            return Err(ElementError::InvalidParameter(
                "subsonic isothermal characteristic speed",
            ));
        }
        let speed = if convective {
            sound_speed - velocity
        } else {
            sound_speed
        };
        characteristic = characteristic.min(speed);
    }
    Ok(0.5 * cell.length_m / characteristic)
}

/// Evaluates one implicit Euler box on a pipe cell with absolute SI pressures.
pub fn euler_box<R: Real, E: Eos + ?Sized>(
    cell: &PipeCell,
    current: PipePorts<R>,
    previous: PipeHistory,
    seconds: f64,
    gas: &IsothermalGas<'_, E>,
    convective: bool,
) -> Result<PipeBoxResidual<R>, ElementError> {
    euler_box_with_momentum(
        cell,
        current,
        previous,
        seconds,
        gas,
        MomentumModel::Inertial { convective },
    )
}

/// Evaluates an Euler box with the declared treatment of momentum.
pub fn euler_box_with_momentum<R: Real, E: Eos + ?Sized>(
    cell: &PipeCell,
    current: PipePorts<R>,
    previous: PipeHistory,
    seconds: f64,
    gas: &IsothermalGas<'_, E>,
    model: MomentumModel,
) -> Result<PipeBoxResidual<R>, ElementError> {
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err(ElementError::InvalidParameter("Euler box time step"));
    }
    previous.validate()?;
    let [p_in, p_out] = current.pressure_pa_abs;
    let [m_in, m_out] = current.mass_flow_kg_s;
    let [rho_in, rho_out] = [gas.density(p_in)?.0, gas.density(p_out)?.0];
    let fitted = cell.fitted_momentum(current.pressure_pa_abs, m_in, Some(m_out), gas)?;
    let area = fitted.area_m2;
    let [old_in, old_out] = previous.density_kg_m3.map(R::from_f64);
    let density_change = (rho_in - old_in) + (rho_out - old_out);
    let half_volume_per_second = 0.5 * area * cell.length_m / seconds;
    let continuity = R::from_f64(half_volume_per_second) * density_change + (m_out - m_in);
    // Relative residual of the discrete balance before subtracting the two stocks.
    let continuity_scale_kg_s = half_volume_per_second
        * (rho_in.value() + rho_out.value() + old_in.value() + old_out.value())
        + m_in.value().abs()
        + m_out.value().abs();

    let mut momentum = fitted.residual_pa_squared;
    if let MomentumModel::Inertial { convective } = model {
        let [old_in, old_out] = previous.mass_flow_kg_s.map(R::from_f64);
        let flow_change = (m_in - old_in) + (m_out - old_out);
        let pressure_mean = R::from_f64(0.5) * (p_in + p_out);
        let effective_length = fitted.effective_length_m;
        let inertia = pressure_mean * effective_length * flow_change / R::from_f64(area * seconds);
        momentum = momentum - inertia;
        if convective {
            let flux_change = m_out * m_out / rho_out - m_in * m_in / rho_in;
            let weight = R::from_f64(2.0 / (cell.length_m * area.powi(2)));
            momentum = momentum - weight * pressure_mean * effective_length * flux_change;
        }
    }
    if !continuity.value().is_finite()
        || !momentum.value().is_finite()
        || !continuity_scale_kg_s.is_finite()
    {
        return Err(ElementError::InvalidParameter(
            "nonfinite Euler box residual",
        ));
    }
    Ok(PipeBoxResidual {
        continuity_kg_s: continuity,
        momentum_pa_squared: momentum,
        continuity_scale_kg_s,
    })
}
