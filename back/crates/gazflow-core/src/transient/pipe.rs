//! Time-discrete pipe boxes with separate pressure and oriented mass flow at both ports.

use crate::{
    elements::pipe::{ElementError, IsothermalGas, PipeCell, ThermalResponse, cross_section},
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

/// Loi de stockage d'un port de maille sur un étage implicite (`model_options.pipe_storage`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum StorageLaw {
    /// `ρ(p, T_réf)`.
    #[default]
    Isothermal,
    /// Isentrope issue de `(origin_pa, T_réf)`.
    Isentropic { origin_pa: f64 },
    /// `ρ(p, T_réf + θ(p))` avec la réponse en température de l'étage.
    Relaxation(ThermalResponse),
}

/// Loi de stockage enregistrée dans l'état accepté pour les deux côtés d'une maille.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum CellStorage {
    #[default]
    Isothermal,
    /// Origines isentropiques des deux ports.
    Isentropic([f64; 2]),
    /// Écarts de température `θ` des deux côtés, en K.
    Relaxation([f64; 2]),
}

impl CellStorage {
    /// Loi figée à l'état enregistré : sa masse volumique au port est celle de cet état.
    pub(crate) fn frozen(self, side: usize, pressure_pa: f64) -> StorageLaw {
        match self {
            Self::Isothermal => StorageLaw::Isothermal,
            Self::Isentropic(origin) => StorageLaw::Isentropic {
                origin_pa: origin[side],
            },
            Self::Relaxation(offset) => {
                StorageLaw::Relaxation(ThermalResponse::frozen(pressure_pa, offset[side]))
            }
        }
    }
}

#[cfg(test)]
thread_local! {
    pub(crate) static STORAGE_EVALUATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Masse volumique du terme de stockage à un port selon sa loi.
#[inline]
pub(crate) fn storage_density<R: Real, E: Eos + ?Sized>(
    gas: &IsothermalGas<'_, E>,
    pressure: R,
    law: &StorageLaw,
) -> Result<R, ElementError> {
    #[cfg(test)]
    STORAGE_EVALUATIONS.with(|count| count.set(count.get() + 1));
    match law {
        StorageLaw::Isothermal => gas.density_only(pressure),
        StorageLaw::Isentropic { origin_pa } => gas.isentropic_density(pressure, *origin_pa),
        StorageLaw::Relaxation(response) => gas.relaxed_density(pressure, response),
    }
}

/// Reverse-Courant bound from the slowest characteristic at the two flux points.
pub fn inverse_cfl_bound_seconds(
    cell: &PipeCell,
    current: PipePorts<f64>,
    gas: &IsothermalGas<'_, impl Eos + ?Sized>,
    model: MomentumModel,
) -> Result<f64, ElementError> {
    inverse_cfl_bound_with_storage(cell, current, gas, model, [StorageLaw::Isothermal; 2])
}

/// Même borne avec la loi de stockage des deux ports, dont dépend la célérité. Avec la
/// relaxation thermique, la borne retient la célérité la plus rapide possible,
/// `c_s(p, T_réf)`, et le contrôle subsonique la plus lente, `c_T`.
pub(crate) fn inverse_cfl_bound_with_storage(
    cell: &PipeCell,
    current: PipePorts<f64>,
    gas: &IsothermalGas<'_, impl Eos + ?Sized>,
    model: MomentumModel,
    laws: [StorageLaw; 2],
) -> Result<f64, ElementError> {
    inverse_cfl_bound_by(cell, current, model, |port, p| {
        cfl_properties(gas, p, &laws[port])
    })
}

#[inline]
fn cfl_properties(
    gas: &IsothermalGas<'_, impl Eos + ?Sized>,
    pressure: f64,
    law: &StorageLaw,
) -> Result<CflProperties, ElementError> {
    // Bound waves from the same reference volume as the storage law.
    // The momentum and enthalpy models still use the caloric temperature.
    let volume_gas = gas.volume_reference();
    let gas = volume_gas.as_ref().unwrap_or(gas);
    let isothermal = if let StorageLaw::Relaxation(_) = law {
        &StorageLaw::Isothermal
    } else {
        law
    };
    let density = storage_density(gas, Dual::<1>::variable(pressure, 0), isothermal)?;
    let speed = density.gradient()[0].recip().sqrt();
    let floor_speed = if let StorageLaw::Relaxation(_) = law {
        gas.density(pressure)?.1.speed_of_sound_m_s
    } else {
        speed
    };
    Ok(CflProperties {
        density: density.value(),
        floor_speed,
        domain_speed: speed,
    })
}

/// Density and the two sound speeds of one port: the floor uses the fastest speed the law
/// allows, the subsonic check the slowest.
#[derive(Clone, Copy)]
struct CflProperties {
    density: f64,
    floor_speed: f64,
    domain_speed: f64,
}

/// Last port of one ordered run of cells, bound to one immutable gas table.
/// Only density and sound speed depend on pressure alone. Geometry, flow and
/// the subsonic check still apply separately at both ports of every cell.
pub(crate) struct CflSweep<'a, 'gas, E: Eos + ?Sized> {
    gas: &'a IsothermalGas<'gas, E>,
    /// Isothermal or, for the thermal relaxation, adiabatic sound speed.
    law: StorageLaw,
    last: Option<(u64, CflProperties)>,
    #[cfg(test)]
    evaluations: usize,
}

impl<'a, 'gas, E: Eos + ?Sized> CflSweep<'a, 'gas, E> {
    #[cfg(test)]
    pub(crate) fn new(gas: &'a IsothermalGas<'gas, E>) -> Self {
        Self::with_law(gas, StorageLaw::Isothermal)
    }

    /// Sweep for a law whose sound speed depends on pressure alone.
    pub(crate) fn with_law(gas: &'a IsothermalGas<'gas, E>, law: StorageLaw) -> Self {
        debug_assert!(gas.has_pressure_spline());
        debug_assert!(!matches!(law, StorageLaw::Isentropic { .. }));
        Self {
            gas,
            law,
            last: None,
            #[cfg(test)]
            evaluations: 0,
        }
    }

    pub(crate) fn bound(
        &mut self,
        cell: &PipeCell,
        current: PipePorts<f64>,
        model: MomentumModel,
    ) -> Result<f64, ElementError> {
        inverse_cfl_bound_by(cell, current, model, |_, p| {
            if let Some((bits, properties)) = self.last
                && bits == p.to_bits()
            {
                return Ok(properties);
            }
            #[cfg(test)]
            {
                self.evaluations += 1;
            }
            let properties = cfl_properties(self.gas, p, &self.law)?;
            self.last = Some((p.to_bits(), properties));
            Ok(properties)
        })
    }
}

#[inline]
fn inverse_cfl_bound_by(
    cell: &PipeCell,
    current: PipePorts<f64>,
    model: MomentumModel,
    mut properties: impl FnMut(usize, f64) -> Result<CflProperties, ElementError>,
) -> Result<f64, ElementError> {
    let MomentumModel::Inertial { convective } = model else {
        return Ok(0.0);
    };
    let area = cross_section(cell.diameter_m);
    if !(area.is_finite() && area > 0.0 && cell.length_m.is_finite() && cell.length_m > 0.0) {
        return Err(ElementError::InvalidParameter("inverse CFL pipe geometry"));
    }
    let mut characteristic = f64::INFINITY;
    for (port, (pressure, flow)) in current
        .pressure_pa_abs
        .into_iter()
        .zip(current.mass_flow_kg_s)
        .enumerate()
    {
        let port = properties(port, pressure)?;
        let velocity = flow.abs() / (area * port.density);
        if !(port.domain_speed.is_finite()
            && port.domain_speed > velocity
            && port.floor_speed.is_finite())
        {
            return Err(ElementError::InvalidParameter(
                "subsonic isothermal characteristic speed",
            ));
        }
        let speed = if convective {
            port.floor_speed - velocity
        } else {
            port.floor_speed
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
        &PipeForcing::euler(previous, None, seconds),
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
    /// Mass already in excess of the integrated flows, in the same history combination.
    mass_defect_kg: f64,
    density_scale: f64,
    seconds: Option<f64>,
    old_flux: f64,
    old_momentum_rate: f64,
    /// Loi de stockage des deux ports sur cet étage.
    storage: [StorageLaw; 2],
}

impl PipeForcing {
    pub fn euler(history: PipeHistory, pressures: Option<[f64; 2]>, seconds: f64) -> Self {
        Self {
            history,
            latest_pressures: pressures,
            pressure_correction: [0.0; 2],
            density_correction: [0.0; 2],
            flow_correction: [0.0; 2],
            mass_defect_kg: 0.0,
            density_scale: history.density_kg_m3.into_iter().sum(),
            seconds: Some(seconds),
            old_flux: 0.0,
            old_momentum_rate: 0.0,
            storage: [StorageLaw::Isothermal; 2],
        }
    }

    /// Fixe la loi de stockage des deux ports (`model_options.pipe_storage`).
    pub(crate) fn with_storage(mut self, storage: [StorageLaw; 2]) -> Self {
        self.storage = storage;
        self
    }

    pub(crate) fn storage(&self) -> &[StorageLaw; 2] {
        &self.storage
    }

    /// Storage must be the same function of pressure on both sides of the point.
    pub(crate) fn shares_outlet_law(&self, previous: &Self) -> bool {
        match (&self.storage[0], &previous.storage[1]) {
            (StorageLaw::Isothermal, StorageLaw::Isothermal) => true,
            (StorageLaw::Relaxation(a), StorageLaw::Relaxation(b)) => {
                a.same_tabulated_response(b)
            }
            _ => false,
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

    /// Makes this stage absorb the defect committed by the accepted steps.
    pub fn carrying(mut self, mass_defect_kg: f64) -> Self {
        self.mass_defect_kg = mass_defect_kg;
        self
    }

    /// Defect left by published densities and flows, including the carried part.
    /// It is a restart quantity, so it uses the stored values and not the solver's scaled ones.
    pub fn remaining_defect_kg(&self, cell: &PipeCell, current: PipeHistory) -> f64 {
        let Some(seconds) = self.seconds else {
            return 0.0;
        };
        let half_volume = 0.5 * cross_section(cell.diameter_m) * cell.length_m;
        let mut total = super::CompensatedSum::default();
        for i in 0..2 {
            total.add(
                half_volume * (current.density_kg_m3[i] - self.history.density_kg_m3[i]),
            );
            total.add(-half_volume * self.density_correction[i]);
        }
        let [inlet, outlet] = current.mass_flow_kg_s;
        total.add(seconds * (outlet - inlet));
        total.add(seconds * self.old_flux);
        total.add(self.mass_defect_kg);
        total.value()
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
        &self,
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

/// Primal terms at one set of ports. A caller may offer these only for
/// the same pipe, model and fixed gas. Density (and therefore convective
/// flux) can change at fixed pressure when the storage law changes.
#[derive(Clone, Copy)]
pub(crate) struct PipeSpatial {
    ports: PipePorts<f64>,
    density: [f64; 2],
    isothermal: bool,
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
    forcing: &PipeForcing,
    gas: &IsothermalGas<'_, E>,
    model: MomentumModel,
    cached: Option<&PipeSpatial>,
) -> Result<(PipeBoxResidual<R>, PipeSpatial), ElementError> {
    box_with_inlet(cell, current, forcing, gas, model, cached, None)
        .map(|(result, terms, _)| (result, terms))
}

/// The optional inlet density must have the same gas, pressure, storage
/// law and derivative seeds. Return the outlet density for the next box.
pub(crate) fn box_with_inlet<R: Real, E: Eos + ?Sized>(
    cell: &PipeCell,
    current: PipePorts<R>,
    forcing: &PipeForcing,
    gas: &IsothermalGas<'_, E>,
    model: MomentumModel,
    cached: Option<&PipeSpatial>,
    inlet_density: Option<R>,
) -> Result<(PipeBoxResidual<R>, PipeSpatial, R), ElementError> {
    if forcing.seconds.is_some_and(|s| !s.is_finite() || s <= 0.0) {
        return Err(ElementError::InvalidParameter("implicit box time step"));
    }
    let [p_in, p_out] = current.pressure_pa_abs;
    let [m_in, m_out] = current.mass_flow_kg_s;
    let cached = cached.filter(|old| R::DERIVATIVE_ORDER == 0 && old.matches(current));
    let isothermal = forcing
        .storage
        .iter()
        .all(|law| *law == StorageLaw::Isothermal);
    // At fixed port pressures and flows a new stage can relax towards the
    // wall or use a different isentrope. Never reuse that old density.
    let density = if let Some(old) = cached.filter(|old| old.isothermal && isothermal) {
        old.density.map(R::from_f64)
    } else {
        let [inlet, outlet] = &forcing.storage;
        [
            inlet_density.map_or_else(|| storage_density(gas, p_in, inlet), Ok)?,
            storage_density(gas, p_out, outlet)?,
        ]
    };
    // Only the convective flux reads the storage densities. Momentum
    // without convection still uses the fixed gas at the mean pressure.
    let (spatial, inertia, area) = if let Some(old) = cached.filter(|old| {
        !matches!(model, MomentumModel::Inertial { convective: true })
            || old.density.map(f64::to_bits) == density.map(|rho| rho.value().to_bits())
    }) {
        (R::from_f64(old.spatial), R::from_f64(old.inertia), old.area)
    } else {
        spatial_momentum(cell, current, density, gas, model)?
    };
    // The ideal isothermal shortcut ρ = p/χ holds only for the isothermal storage.
    let ideal_chi = isothermal
        .then(|| gas.ideal_isothermal_coefficient())
        .flatten();
    let density_change = forcing.density_change(current.pressure_pa_abs, density, ideal_chi);
    let half_volume_per_second = forcing
        .seconds
        .map_or(0.0, |seconds| 0.5 * area * cell.length_m / seconds);
    let stock_rate = R::from_f64(half_volume_per_second) * density_change;
    let mut continuity = stock_rate + (m_out - m_in) + R::from_f64(forcing.old_flux);
    if forcing.mass_defect_kg != 0.0
        && let Some(seconds) = forcing.seconds
    {
        continuity = continuity + R::from_f64(forcing.mass_defect_kg / seconds);
    }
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
            isothermal,
            spatial: spatial.value(),
            inertia: inertia.value(),
            area,
        },
        density[1],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        elements::pipe::PipeFriction,
        gas::{
            composition::{Component, Composition},
            eos::{Gerg2008, IdealGas},
            table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
        },
        units::Temperature,
    };

    #[test]
    fn unchanged_ports_do_not_freeze_a_new_storage_law() {
        let t = Temperature::from_kelvin(300.).unwrap();
        let mix = Composition::pure(Component::Methane);
        let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
        let gas = IsothermalGas::new(&eos, &mix, t);
        let cell = PipeCell {
            length_m: 1000.,
            diameter_m: 0.8,
            roughness_m: 1e-5,
            elevation_change_m: 0.,
            efficiency: 1.,
            friction: PipeFriction::Frictionless,
        };
        let ports = PipePorts {
            pressure_pa_abs: [3e6; 2],
            mass_flow_kg_s: [10.; 2],
        };
        let history = PipeHistory::from_ports(ports, &gas).unwrap();
        let base = PipeForcing::euler(history, Some(ports.pressure_pa_abs), 60.);
        let warm = |offset| {
            base.with_storage([
                StorageLaw::Relaxation(ThermalResponse::frozen(3e6, offset)),
                StorageLaw::Relaxation(ThermalResponse::frozen(3e6, 0.)),
            ])
        };
        // One half-volume at 305 K instead of 300 K. The hydraulic
        // ports have identical bits and the net outward flow is zero.
        let expected = 0.5 * cross_section(0.8) * 1000. * (3e6 / (500. * 305.) - 20.) / 60.;
        for convective in [false, true] {
            let model = MomentumModel::Inertial { convective };
            let evaluate = |forcing, previous: Option<&PipeSpatial>| {
                box_with_forcing(&cell, ports, &forcing, &gas, model, previous)
            };
            let (cold, mut cache) = evaluate(base, None).unwrap();
            let (heated, _) = evaluate(warm(5.), None).unwrap();
            assert!((heated.continuity_kg_s - expected).abs() < 1e-12);
            assert_eq!(
                cold.momentum_pa_squared != heated.momentum_pa_squared,
                convective
            );
            for forcing in [
                warm(5.),
                warm(1.),
                base,
                base.with_storage([StorageLaw::Isentropic { origin_pa: 2.9e6 }; 2]),
                base,
            ] {
                let (fresh, _) = evaluate(forcing, None).unwrap();
                let (reused, updated) = evaluate(forcing, Some(&cache)).unwrap();
                assert_eq!(fresh, reused);
                cache = updated;
            }
            assert!(evaluate(warm(1e6), Some(&cache)).is_err());
        }
    }

    #[test]
    fn inverse_cfl_evaluates_shared_pressure_once_and_checks_each_flow() {
        let t = Temperature::from_kelvin(288.15).unwrap();
        let mix = Composition::pure(Component::Methane);
        let table = GasTable::build(
            &Gerg2008,
            &TableSpec {
                pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
                temperature: TemperatureGrid::Isothermal(t),
                sources: vec![mix],
                simplex_degree: 0,
            },
        )
        .unwrap();
        let gas = IsothermalGas::new(&Gerg2008, &mix, t)
            .with_table(&table, &[1.0])
            .unwrap();
        let cell = PipeCell {
            length_m: 1000.,
            diameter_m: 0.8,
            roughness_m: 1e-5,
            elevation_change_m: 0.,
            efficiency: 1.,
            friction: PipeFriction::Frictionless,
        };
        for convective in [false, true] {
            let model = MomentumModel::Inertial { convective };
            let mut sweep = CflSweep::new(&gas);
            let mut ports = PipePorts {
                pressure_pa_abs: [6e6, 6e6],
                mass_flow_kg_s: [0., 0.],
            };
            for i in 1..=64 {
                let q = f64::from(i);
                ports.pressure_pa_abs = [ports.pressure_pa_abs[1], 6e6 - 500. * q];
                ports.mass_flow_kg_s = [ports.mass_flow_kg_s[1], 32. - q];
                let cold = inverse_cfl_bound_seconds(&cell, ports, &gas, model).unwrap();
                assert_eq!(
                    sweep.bound(&cell, ports, model).unwrap().to_bits(),
                    cold.to_bits()
                );
            }
            assert_eq!(sweep.evaluations, 65); // 128 ports, 63 shared
            ports.pressure_pa_abs[0] = ports.pressure_pa_abs[1].next_up();
            sweep.bound(&cell, ports, model).unwrap();
            assert_eq!(sweep.evaluations, 67);

            ports.pressure_pa_abs[0] = ports.pressure_pa_abs[1];
            ports.mass_flow_kg_s[0] = 1e10;
            assert_eq!(
                sweep.bound(&cell, ports, model).unwrap_err(),
                inverse_cfl_bound_seconds(&cell, ports, &gas, model).unwrap_err()
            );
            assert_eq!(sweep.evaluations, 67);
            assert_eq!(
                sweep.bound(&cell, ports, MomentumModel::QuasiSteady),
                Ok(0.)
            );
            ports.pressure_pa_abs[0] = f64::NAN;
            assert_eq!(
                sweep.bound(&cell, ports, model).unwrap_err(),
                inverse_cfl_bound_seconds(&cell, ports, &gas, model).unwrap_err()
            );
        }
    }
}
