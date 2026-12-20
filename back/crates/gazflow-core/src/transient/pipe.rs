//! Time-discrete pipe boxes with separate pressure and oriented mass flow at both ports.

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
            density_kg_m3: [gas.density_only(left)?, gas.density_only(right)?],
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
    pub(crate) dynamic_scale_kg_s: f64,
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
        let density = gas.density_only(Dual::<1>::variable(pressure, 0))?;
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
    previous.validate()?;
    box_with_forcing(
        cell,
        current,
        PipeForcing::euler(previous, None, seconds),
        gas,
        model,
        None,
    )
    .map(|(result, _)| result)
}

/// Accepted pipe states supplying history to one implicit stage.
#[derive(Clone, Copy)]
pub(crate) struct PipeForcing {
    history: PipeHistory,
    latest_pressures: Option<[f64; 2]>,
    pressure_correction: [f64; 2],
    density_correction: [f64; 2],
    flow_correction: [f64; 2],
    density_scale: f64,
    seconds: Option<f64>,
    old_flux: f64,
    old_momentum_rate: f64,
}

impl PipeForcing {
    pub fn euler(history: PipeHistory, pressures: Option<[f64; 2]>, seconds: f64) -> Self {
        Self {
            history,
            latest_pressures: pressures,
            pressure_correction: [0.0; 2],
            density_correction: [0.0; 2],
            flow_correction: [0.0; 2],
            density_scale: history.density_kg_m3.into_iter().sum(),
            seconds: Some(seconds),
            old_flux: 0.0,
            old_momentum_rate: 0.0,
        }
    }

    pub fn equilibrium(history: PipeHistory) -> Self {
        Self {
            seconds: None,
            ..Self::euler(history, None, 1.0)
        }
    }

    pub fn trapezoid(mut self, previous_momentum_rate: f64) -> Self {
        self.old_flux = self.history.mass_flow_kg_s[1] - self.history.mass_flow_kg_s[0];
        self.old_momentum_rate = previous_momentum_rate;
        self
    }

    pub fn with_earlier(mut self, earlier: PipeHistory, pressures: [f64; 2], weight: f64) -> Self {
        let latest = self
            .latest_pressures
            .expect("BDF stage has two accepted pressure histories");
        self.pressure_correction = std::array::from_fn(|i| weight * (pressures[i] - latest[i]));
        self.density_correction = std::array::from_fn(|i| {
            weight * (earlier.density_kg_m3[i] - self.history.density_kg_m3[i])
        });
        self.flow_correction = std::array::from_fn(|i| {
            weight * (earlier.mass_flow_kg_s[i] - self.history.mass_flow_kg_s[i])
        });
        self.density_scale = (1.0 - weight).abs() * self.density_scale
            + weight.abs() * earlier.density_kg_m3.into_iter().sum::<f64>();
        self
    }

    fn density_change<R: Real>(
        self,
        current: [R; 2],
        density: [R; 2],
        ideal_chi: Option<f64>,
    ) -> R {
        let terms: [R; 2] = std::array::from_fn(|i| {
            let old = self.history.density_kg_m3[i];
            if let Some((latest, chi)) = self.latest_pressures.zip(ideal_chi) {
                let latest_correction = latest[i] / chi - old;
                let earlier_correction =
                    self.pressure_correction[i] / chi - self.density_correction[i];
                (current[i] - R::from_f64(latest[i])) / R::from_f64(chi)
                    - R::from_f64(self.pressure_correction[i] / chi)
                    + R::from_f64(latest_correction + earlier_correction)
            } else {
                (density[i] - R::from_f64(old)) - R::from_f64(self.density_correction[i])
            }
        });
        terms[0] + terms[1]
    }
}

fn spatial_momentum<R: Real, E: Eos + ?Sized>(
    cell: &PipeCell,
    current: PipePorts<R>,
    density: [R; 2],
    gas: &IsothermalGas<'_, E>,
    model: MomentumModel,
) -> Result<(R, R, f64), ElementError> {
    let [m_in, m_out] = current.mass_flow_kg_s;
    let fitted = cell.fitted_momentum(current.pressure_pa_abs, m_in, Some(m_out), gas)?;
    let area = fitted.area_m2;
    let inertia_factor = fitted.inertia_factor(current.pressure_pa_abs);
    let spatial = if matches!(model, MomentumModel::Inertial { convective: true }) {
        fitted.convective_residual(
            cell.length_m,
            inertia_factor,
            current.mass_flow_kg_s,
            density,
        )
    } else {
        fitted.residual_pa_squared
    };
    Ok((spatial, inertia_factor, area))
}

/// Primal terms independent of step length, forcing, and solver scales.
/// A caller may offer these only for the same pipe, model and fixed gas.
#[derive(Clone, Copy)]
pub(crate) struct PipeSpatial {
    ports: PipePorts<f64>,
    density: [f64; 2],
    spatial: f64,
    inertia: f64,
    area: f64,
}

impl PipeSpatial {
    fn matches<R: Real>(&self, ports: PipePorts<R>) -> bool {
        let bits = |x: R| x.value().to_bits();
        self.ports.pressure_pa_abs.map(f64::to_bits) == ports.pressure_pa_abs.map(bits)
            && self.ports.mass_flow_kg_s.map(f64::to_bits) == ports.mass_flow_kg_s.map(bits)
    }
}

pub(crate) fn previous_momentum_rate<E: Eos + ?Sized>(
    cell: &PipeCell,
    ports: PipePorts<f64>,
    history: PipeHistory,
    gas: &IsothermalGas<'_, E>,
    model: MomentumModel,
    cached: Option<&PipeSpatial>,
) -> Result<f64, ElementError> {
    if model == MomentumModel::QuasiSteady {
        return Ok(0.0);
    }
    // A restart may supply different stored densities, including at a shared port.
    let rate = if let Some(old) = cached.filter(|old| {
        old.matches(ports)
            && old.density.map(f64::to_bits) == history.density_kg_m3.map(f64::to_bits)
    }) {
        old.spatial / old.inertia
    } else {
        let (spatial, inertia, _) =
            spatial_momentum(cell, ports, history.density_kg_m3, gas, model)?;
        spatial / inertia
    };
    if !rate.is_finite() {
        return Err(ElementError::InvalidParameter(
            "nonfinite prior momentum rate",
        ));
    }
    Ok(rate)
}

pub(crate) fn box_with_forcing<R: Real, E: Eos + ?Sized>(
    cell: &PipeCell,
    current: PipePorts<R>,
    forcing: PipeForcing,
    gas: &IsothermalGas<'_, E>,
    model: MomentumModel,
    cached: Option<&PipeSpatial>,
) -> Result<(PipeBoxResidual<R>, PipeSpatial), ElementError> {
    if forcing.seconds.is_some_and(|s| !s.is_finite() || s <= 0.0) {
        return Err(ElementError::InvalidParameter("implicit box time step"));
    }
    let [p_in, p_out] = current.pressure_pa_abs;
    let [m_in, m_out] = current.mass_flow_kg_s;
    let (density, spatial, inertia, area) = if R::DERIVATIVE_ORDER == 0
        && let Some(old) = cached.filter(|old| old.matches(current))
    {
        (
            old.density.map(R::from_f64),
            R::from_f64(old.spatial),
            R::from_f64(old.inertia),
            old.area,
        )
    } else {
        let density = [gas.density_only(p_in)?, gas.density_only(p_out)?];
        let (spatial, inertia, area) = spatial_momentum(cell, current, density, gas, model)?;
        (density, spatial, inertia, area)
    };
    let density_change = forcing.density_change(
        current.pressure_pa_abs,
        density,
        gas.ideal_isothermal_coefficient(),
    );
    let half_volume_per_second = forcing
        .seconds
        .map_or(0.0, |seconds| 0.5 * area * cell.length_m / seconds);
    let stock_rate = R::from_f64(half_volume_per_second) * density_change;
    let continuity = stock_rate + (m_out - m_in) + R::from_f64(forcing.old_flux);
    let boundary_scale = m_in.value().abs() + m_out.value().abs() + forcing.old_flux.abs();
    let dynamic_scale_kg_s = stock_rate.value().abs() + boundary_scale;
    let continuity_scale_kg_s = half_volume_per_second
        * (density[0].value() + density[1].value() + forcing.density_scale)
        + boundary_scale;

    let momentum = if matches!(model, MomentumModel::Inertial { .. }) {
        let [old_in, old_out] = forcing.history.mass_flow_kg_s.map(R::from_f64);
        let correction = R::from_f64(forcing.flow_correction.into_iter().sum::<f64>());
        let flow_change = ((m_in - old_in) + (m_out - old_out)) - correction;
        let derivative = forcing.seconds.map_or(R::from_f64(0.0), |seconds| {
            flow_change / R::from_f64(seconds)
        });
        spatial - inertia * (derivative - R::from_f64(forcing.old_momentum_rate))
    } else {
        spatial
    };
    if ![
        continuity.value(),
        momentum.value(),
        continuity_scale_kg_s,
        dynamic_scale_kg_s,
    ]
    .into_iter()
    .all(f64::is_finite)
    {
        return Err(ElementError::InvalidParameter(
            "nonfinite implicit box residual",
        ));
    }
    Ok((
        PipeBoxResidual {
            continuity_kg_s: continuity,
            momentum_pa_squared: momentum,
            continuity_scale_kg_s,
            dynamic_scale_kg_s,
        },
        PipeSpatial {
            ports: PipePorts {
                pressure_pa_abs: current.pressure_pa_abs.map(Real::value),
                mass_flow_kg_s: current.mass_flow_kg_s.map(Real::value),
            },
            density: density.map(Real::value),
            spatial: spatial.value(),
            inertia: inertia.value(),
            area,
        },
    ))
}
