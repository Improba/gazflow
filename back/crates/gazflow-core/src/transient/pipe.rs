//! Implicit Euler box with separate pressure and oriented mass flow at both ports.

use crate::{
    elements::pipe::{ElementError, IsothermalGas, PipeCell, cross_section},
    gas::eos::Eos,
    real::Real,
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
}

/// Dynamic or algebraic treatment of the momentum equation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MomentumModel {
    /// Retains inertia and, when selected, the convective momentum flux.
    Inertial { convective: bool },
    /// Omits transient momentum terms while retaining both half-cell masses.
    QuasiSteady,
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
    let continuity =
        R::from_f64(0.5 * area * cell.length_m / seconds) * density_change + (m_out - m_in);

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
    if !continuity.value().is_finite() || !momentum.value().is_finite() {
        return Err(ElementError::InvalidParameter(
            "nonfinite Euler box residual",
        ));
    }
    Ok(PipeBoxResidual {
        continuity_kg_s: continuity,
        momentum_pa_squared: momentum,
    })
}
