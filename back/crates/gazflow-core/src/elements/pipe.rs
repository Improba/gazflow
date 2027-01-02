//! One cell of the isothermal pipe momentum equation in SI units.

use std::f64::consts::PI;

use thiserror::Error;

use crate::gas::composition::{Composition, MOLE_FRACTION_SUM_TOLERANCE};
use crate::gas::eos::{Eos, EosError, EosValues};
use crate::gas::table::{GasTable, PressureSpline, TableError};
use crate::gas::transport::{LeeGonzalezEakin, TransportError, ViscosityModel};
use crate::real::Real;
use crate::units::{Pressure, Temperature};

use super::cv_valve::PortState;
pub use super::friction::PipeFriction;
use super::friction::{
    FrictionError, darcy_mass_weight, darcy_mass_weight_with_roughness, reynolds,
};

// Standard acceleration of gravity, 3rd CGPM (1901), BIPM declaration.
pub(crate) const STANDARD_GRAVITY_M_S2: f64 = 9.80665;

/// Failure of local parameter validation or physical state evaluation.
#[derive(Clone, Copy, Debug, Error, PartialEq)]
pub enum ElementError {
    #[error(transparent)]
    Cv(#[from] super::cv_valve::CvError),
    #[error("invalid element parameter or state: {0}")]
    InvalidParameter(&'static str),
    #[error(transparent)]
    EquationOfState(#[from] EosError),
    #[error(transparent)]
    PropertyTable(#[from] TableError),
    #[error(transparent)]
    Transport(#[from] TransportError),
    #[error(transparent)]
    Friction(#[from] FrictionError),
}

/// Fixed gas composition and temperature for one isothermal calculation.
pub struct IsothermalGas<'a, E: Eos + ?Sized> {
    pub(super) eos: &'a E,
    pub(super) composition: &'a Composition,
    temperature: Temperature,
    // Optional volume moment for ideal-gas transient storage only.
    pub(crate) volume_temperature: Option<Temperature>,
    viscosity: ViscosityModel,
    constant_viscosity_pa_s: Option<f64>,
    pub(super) table: Option<(&'a GasTable, &'a [f64])>,
    pressure_spline: Option<PressureSpline<'a>>,
    prepared_viscosity: Option<LeeGonzalezEakin>,
    stationary_convection: bool,
    #[cfg(feature = "nlp-ipopt")]
    calibrated_domain_only: bool,
}

impl<'a, E: Eos + ?Sized> IsothermalGas<'a, E> {
    /// Uses the selected EOS and the core transport model for this composition.
    pub fn new(eos: &'a E, composition: &'a Composition, temperature: Temperature) -> Self {
        Self {
            eos,
            composition,
            temperature,
            volume_temperature: None,
            viscosity: ViscosityModel::from_composition(composition),
            constant_viscosity_pa_s: None,
            table: None,
            pressure_spline: None,
            prepared_viscosity: None,
            stationary_convection: false,
            #[cfg(feature = "nlp-ipopt")]
            calibrated_domain_only: false,
        }
    }

    /// Direct ideal-gas reference for the optional acoustic bound.
    pub(crate) fn volume_reference(&self) -> Option<Self> {
        self.volume_temperature.map(|t| Self::new(self.eos, self.composition, t))
    }

    pub(crate) fn storage_temperature(&self) -> Temperature {
        self.volume_temperature.unwrap_or(self.temperature)
    }

    pub fn temperature(&self) -> Temperature {
        self.temperature
    }

    pub fn composition(&self) -> &Composition {
        self.composition
    }

    pub(crate) fn with_stationary_convection(mut self, enabled: bool) -> Self {
        self.stationary_convection = enabled;
        self
    }

    /// Holds viscosity at a prescribed value, for analytical and differential references.
    pub fn with_constant_viscosity(mut self, mu_pa_s: f64) -> Result<Self, ElementError> {
        validate_positive(mu_pa_s, "constant viscosity, Pa·s")?;
        self.constant_viscosity_pa_s = Some(mu_pa_s);
        Ok(self)
    }

    /// Selects one fixed table interpolant, with its exact density derivatives.
    pub fn with_table(
        mut self,
        table: &'a GasTable,
        fractions: &'a [f64],
    ) -> Result<Self, ElementError> {
        let composition = table.composition_at(self.temperature, fractions)?;
        if composition
            .fractions()
            .iter()
            .zip(self.composition.fractions())
            .any(|(a, b)| (a - b).abs() > MOLE_FRACTION_SUM_TOLERANCE)
        {
            return Err(ElementError::InvalidParameter("table gas composition"));
        }
        self.table = Some((table, fractions));
        // Rebinding the gas also invalidates a previously selected row.
        self.pressure_spline = table.pressure_spline();
        self.prepared_viscosity = self
            .pressure_spline
            .and_then(|_| LeeGonzalezEakin::prepare(self.temperature, self.composition));
        Ok(self)
    }

    #[cfg(feature = "nlp-ipopt")]
    pub(crate) fn calibrated_domain_only(mut self) -> Self {
        self.calibrated_domain_only = true;
        self
    }

    pub(super) fn check_calibrated_domain(
        &self,
        pressure: f64,
        temperature: f64,
    ) -> Result<(), ElementError> {
        #[cfg(feature = "nlp-ipopt")]
        if self.calibrated_domain_only
            && let Some((table, _)) = self.table
        {
            use crate::gas::table::TemperatureGrid;
            let specification = table.specification();
            let [p_min, p_max] = specification.pressure.endpoints();
            let valid_temperature = match specification.temperature {
                TemperatureGrid::Isothermal(t) => (temperature - t.kelvin()).abs() <= 1e-8,
                TemperatureGrid::Thermal(axis) => {
                    let [min, max] = axis.endpoints();
                    (min..=max).contains(&temperature)
                }
            };
            if !(p_min..=p_max).contains(&pressure) || !valid_temperature {
                return Err(ElementError::InvalidParameter(
                    "trial outside the calibrated EOS interpolant",
                ));
            }
        }
        let _ = (pressure, temperature);
        Ok(())
    }

    pub(crate) fn density<R: Real>(&self, pressure: R) -> Result<(R, EosValues), ElementError> {
        let p = absolute_pressure(pressure.value())?;
        self.check_calibrated_domain(p.pascals(), self.temperature.kelvin())?;
        if R::DERIVATIVE_ORDER == 0
            && let Some(spline) = self.pressure_spline
        {
            let values = spline.values(p)?;
            return Ok((R::from_f64(values.density_kg_m3), values));
        }
        if let Some((table, fractions)) = self.table {
            let point = table.evaluate(p, self.temperature, fractions)?;
            let rho = pressure.map_unary(
                point.values.density_kg_m3,
                point.density.pressure,
                point.density.pressure_pressure,
            );
            return Ok((rho, point.values));
        }
        let state = self.eos.evaluate(p, self.temperature, self.composition)?;
        if self
            .eos
            .specification()
            .and_then(|spec| spec.ideal_parameters(self.composition))
            .is_some()
        {
            return Ok((
                pressure.map_unary(
                    state.values.density_kg_m3,
                    state.density_gradient.pressure,
                    0.0,
                ),
                state.values,
            ));
        }
        let rho = pressure.try_map_unary_with_curvature(
            state.values.density_kg_m3,
            state.density_gradient.pressure,
            || {
                // For an external EOS, differentiate its analytic dρ/dp. A centered
                // difference has O(h² + ε/h) relative error at a smooth interior point.
                let h = p.pascals() * f64::EPSILON.cbrt();
                let low = absolute_pressure(p.pascals() - h)?;
                let high = absolute_pressure(p.pascals() + h)?;
                let slope = |p| {
                    self.eos
                        .evaluate(p, self.temperature, self.composition)
                        .map(|state| state.density_gradient.pressure)
                };
                Ok::<f64, ElementError>(
                    (slope(high)? - slope(low)?) / (high.pascals() - low.pascals()),
                )
            },
        )?;
        Ok((rho, state.values))
    }

    #[inline]
    pub(crate) fn density_only<R: Real>(&self, pressure: R) -> Result<R, ElementError> {
        if R::DERIVATIVE_ORDER < 2
            && let Some(spline) = self.pressure_spline
        {
            return Ok(spline.density(pressure)?);
        }
        if let Some((table, fractions)) = self.table {
            return Ok(table.density_at_pressure(pressure, self.temperature, fractions)?);
        }
        Ok(self.density(pressure)?.0)
    }

    pub(crate) fn has_pressure_spline(&self) -> bool {
        self.pressure_spline.is_some()
    }

    pub(crate) fn ideal_isothermal_coefficient(&self) -> Option<f64> {
        if self.table.is_some() {
            return None;
        }
        self.eos
            .specification()?
            .ideal_isothermal_coefficient(self.temperature, self.composition)
    }

    /// Mass density and the isentropic exponent κ = ρc²/p at one valve port.
    ///
    /// κ governs the isentropic expansion and the choking of a real gas (ISO 5167-1,
    /// ISO 9300). It equals cp/cv only for a perfect gas, where cp/cv is kept to the bit.
    pub(crate) fn cv_port<R: Real>(
        &self,
        pressure: R,
        derivatives: bool,
    ) -> Result<PortState<R>, ElementError> {
        let (density_kg_m3, values) = self.density(pressure)?;
        let ideal = self.table.is_none()
            && self
                .eos
                .specification()
                .and_then(|spec| spec.ideal_parameters(self.composition))
                .is_some();
        // For a perfect gas κ = cp/cv exactly; keep the historical ratio bit for bit.
        let kappa = if ideal {
            values.cp_j_kg_k / values.cv_j_kg_k
        } else {
            values.isentrope_exponent
        };
        let isentropic_exponent = if !derivatives {
            R::from_f64(kappa)
        } else if let Some((table, fractions)) = self.table {
            // Same interpolant and pressure derivatives as the station suction state.
            let temperature = R::from_f64(self.temperature.kelvin());
            let [_, kappa, _] = table.station_properties(pressure, temperature, fractions)?;
            kappa
        } else if ideal {
            R::from_f64(kappa)
        } else {
            // The direct EOS exposes density and Z gradients but no gradient of κ.
            // Differentiate the same EOS at fixed temperature and composition.
            let p = pressure.value();
            let h = p * f64::EPSILON.sqrt().sqrt();
            let evaluate = |pa| {
                let state = self.eos.evaluate(
                    absolute_pressure(pa)?,
                    self.temperature,
                    self.composition,
                )?;
                Ok::<f64, ElementError>(state.values.isentrope_exponent)
            };
            let lower = evaluate(p - h)?;
            let upper = evaluate(p + h)?;
            let [value, first, second] = [
                kappa,
                (upper - lower) / (2. * h),
                (upper - 2. * kappa + lower) / h.powi(2),
            ];
            if ![value, first, second].into_iter().all(f64::is_finite) {
                return Err(ElementError::InvalidParameter(
                    "nonfinite Cv isentropic exponent derivatives",
                ));
            }
            pressure.map_unary(value, first, second)
        };
        Ok(PortState {
            pressure_pa_abs: pressure,
            density_kg_m3,
            isentropic_exponent,
        })
    }

    fn dynamic_viscosity<R: Real>(&self, density_kg_m3: R) -> Result<R, ElementError> {
        match (self.constant_viscosity_pa_s, self.prepared_viscosity) {
            (Some(mu), _) => Ok(R::from_f64(mu)),
            (None, Some(lge)) => Ok(lge.evaluate(density_kg_m3)?),
            (None, None) => Ok(self.viscosity.evaluate_real(
                self.temperature,
                density_kg_m3,
                self.composition,
            )?),
        }
    }
}

/// Geometry and friction closure of one pipe cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeCell {
    /// Cell length along the pipe, in m.
    pub length_m: f64,
    /// Inner diameter, in m.
    pub diameter_m: f64,
    /// Absolute roughness, in m.
    pub roughness_m: f64,
    /// Terminal elevation minus initial elevation, in m.
    pub elevation_change_m: f64,
    /// Hydraulic efficiency η in (0, 1], with λ_eff = λ/η².
    pub efficiency: f64,
    /// Darcy closure used by this cell.
    pub friction: PipeFriction,
}

/// Line state and dimensionless indicators reported at the cell's mean pressure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PipeDiagnostics {
    pub mean_pressure_pa: f64,
    pub density_kg_m3: f64,
    pub viscosity_pa_s: f64,
    pub reynolds: f64,
    /// Effective Darcy factor, including efficiency. The dynamic factor is absent at zero
    /// flow or when its near-zero divergence exceeds the finite f64 range.
    pub darcy_factor: Option<f64>,
    /// Velocity with the sign of the mass flow in the chosen orientation.
    pub velocity_m_s: f64,
    /// Magnitude of velocity divided by the EOS speed of sound, both at the mean pressure.
    pub mach: f64,
    /// Magnitude of the velocity at the low-pressure end of the cell, where the density is
    /// smallest and the velocity largest. Warning thresholds apply to this value.
    pub maximum_velocity_m_s: f64,
    /// Mach number at the low-pressure end of the cell (velocity and speed of sound at
    /// min(p₁, p₂)). Warning thresholds apply to this value.
    pub maximum_mach: f64,
}

pub(crate) struct FittedMomentum<R> {
    pub residual_pa_squared: R,
    pub effective_length_m: R,
    pub area_m2: f64,
}

impl<R: Real> FittedMomentum<R> {
    pub(crate) fn inertia_factor(&self, [p_from, p_to]: [R; 2]) -> R {
        let pressure_mean = R::from_f64(0.5) * (p_from + p_to);
        pressure_mean * self.effective_length_m / R::from_f64(self.area_m2)
    }

    pub(crate) fn convective_residual(
        &self,
        length_m: f64,
        inertia_factor: R,
        [m_from, m_to]: [R; 2],
        [rho_from, rho_to]: [R; 2],
    ) -> R {
        let flux_change = m_to * m_to / rho_to - m_from * m_from / rho_from;
        let weight = R::from_f64(2.0 / (length_m * self.area_m2));
        self.residual_pa_squared - weight * inertia_factor * flux_change
    }
}

impl PipeCell {
    /// Evaluates the stationary limit of the exponentially fitted cell in Pa².
    ///
    /// The local state contains absolute initial pressure, absolute terminal
    /// pressure (Pa), and signed mass flow (kg/s).
    pub fn residual<R: Real, E: Eos + ?Sized>(
        &self,
        state: &[R; 3],
        gas: &IsothermalGas<'_, E>,
    ) -> Result<R, ElementError> {
        self.stationary_residual(state, gas, None)
    }

    pub(crate) fn residual_with_parameters<R: Real, E: Eos + ?Sized>(
        &self,
        state: &[R; 3],
        gas: &IsothermalGas<'_, E>,
        roughness_m: R,
        efficiency: R,
    ) -> Result<R, ElementError> {
        self.stationary_residual(state, gas, Some((roughness_m, efficiency)))
    }

    fn stationary_residual<R: Real, E: Eos + ?Sized>(
        &self,
        &[p_from, p_to, mass]: &[R; 3],
        gas: &IsothermalGas<'_, E>,
        calibrated: Option<(R, R)>,
    ) -> Result<R, ElementError> {
        let pressures = [p_from, p_to];
        let fitted = self.momentum(pressures, mass, None, gas, calibrated)?;
        if !gas.stationary_convection {
            return Ok(fitted.residual_pa_squared);
        }
        let density = [gas.density_only(p_from)?, gas.density_only(p_to)?];
        let residual = fitted.convective_residual(
            self.length_m,
            fitted.inertia_factor(pressures),
            [mass; 2],
            density,
        );
        if !residual.value().is_finite() {
            return Err(ElementError::InvalidParameter("nonfinite pipe residual"));
        }
        Ok(residual)
    }

    /// The stationary momentum terms, with either uniform flow or separate port flows.
    pub(crate) fn fitted_momentum<R: Real, E: Eos + ?Sized>(
        &self,
        pressures: [R; 2],
        inlet: R,
        outlet: Option<R>,
        gas: &IsothermalGas<'_, E>,
    ) -> Result<FittedMomentum<R>, ElementError> {
        self.momentum(pressures, inlet, outlet, gas, None)
    }

    fn momentum<R: Real, E: Eos + ?Sized>(
        &self,
        [p_from, p_to]: [R; 2],
        inlet: R,
        outlet: Option<R>,
        gas: &IsothermalGas<'_, E>,
        calibrated: Option<(R, R)>,
    ) -> Result<FittedMomentum<R>, ElementError> {
        let (roughness, efficiency) = calibrated
            .unwrap_or_else(|| (R::from_f64(self.roughness_m), R::from_f64(self.efficiency)));
        Self::residual_efficiency(efficiency.value())?;
        let mean = self.property_pressure(&[p_from, p_to, inlet])?;
        let rho = gas.density_only(mean)?;
        let mu = gas.dynamic_viscosity(rho)?;
        let chi = mean / rho; // At the evaluated state, p/ρ = Z R_s T.
        let s = R::from_f64(2.0 * STANDARD_GRAVITY_M_S2 * self.elevation_change_m) / chi;
        let effective_length_m = R::from_f64(self.length_m) * exprel(s);
        let area_m2 = cross_section(self.diameter_m);
        let friction_numerator = |mass: R| {
            darcy_mass_weight_with_roughness(mass, self.diameter_m, roughness, mu, self.friction)
                .map(|weight| chi * effective_length_m * weight * mass)
        };
        let mut numerator = friction_numerator(inlet)?;
        if let Some(outlet) = outlet {
            if !outlet.value().is_finite() {
                return Err(ElementError::InvalidParameter("terminal mass flow"));
            }
            numerator = R::from_f64(0.5) * (numerator + friction_numerator(outlet)?);
        }
        let denominator = calibrated.map_or_else(
            || R::from_f64(self.diameter_m * (area_m2 * self.efficiency).powi(2)),
            |_| R::from_f64(self.diameter_m) * (R::from_f64(area_m2) * efficiency).powi(2),
        );
        let friction = numerator / denominator;
        // Use the factored square difference and exp_m1 to preserve small pressure drops.
        let residual_pa_squared =
            (p_from - p_to) * (p_from + p_to) - s.exp_m1() * p_to.powi(2) - friction;
        if !residual_pa_squared.value().is_finite() {
            return Err(ElementError::InvalidParameter("nonfinite pipe residual"));
        }
        Ok(FittedMomentum {
            residual_pa_squared,
            effective_length_m,
            area_m2,
        })
    }

    fn residual_efficiency(efficiency: f64) -> Result<(), ElementError> {
        if efficiency > 0.0 && efficiency <= 1.0 {
            Ok(())
        } else {
            Err(ElementError::InvalidParameter("pipe efficiency"))
        }
    }

    /// Evaluates the same pipe and gas models for output diagnostics.
    pub fn diagnostics<E: Eos + ?Sized>(
        &self,
        state: &[f64; 3],
        gas: &IsothermalGas<'_, E>,
    ) -> Result<PipeDiagnostics, ElementError> {
        Self::residual_efficiency(self.efficiency)?;
        let (mean_pressure_pa, density_kg_m3, viscosity_pa_s, values) =
            self.gas_state(state, gas)?;
        let mass = state[2];
        let re = reynolds(mass, self.diameter_m, viscosity_pa_s);
        let weight = darcy_mass_weight(
            mass,
            self.diameter_m,
            self.roughness_m,
            viscosity_pa_s,
            self.friction,
        )?;
        let darcy_factor = match self.friction {
            PipeFriction::Constant(lambda) => Some(lambda / self.efficiency.powi(2)),
            PipeFriction::Frictionless => Some(0.0),
            _ if mass != 0.0 => {
                let lambda = weight / mass.abs();
                lambda.is_finite().then(|| lambda / self.efficiency.powi(2))
            }
            _ => None,
        };
        let velocity_m_s = mass / (density_kg_m3 * cross_section(self.diameter_m));
        let mach = velocity_m_s.abs() / values.speed_of_sound_m_s;
        let [p_from, p_to, _] = *state;
        let (low_density, low_values) = gas.density(p_from.min(p_to))?;
        let maximum_velocity_m_s = mass.abs() / (low_density * cross_section(self.diameter_m));
        let maximum_mach = maximum_velocity_m_s / low_values.speed_of_sound_m_s;
        if !mach.is_finite()
            || !maximum_mach.is_finite()
            || !re.is_finite()
            || darcy_factor.is_some_and(|x| !x.is_finite())
        {
            return Err(ElementError::InvalidParameter("nonfinite pipe diagnostic"));
        }
        Ok(PipeDiagnostics {
            mean_pressure_pa,
            density_kg_m3,
            viscosity_pa_s,
            reynolds: re,
            darcy_factor,
            velocity_m_s,
            mach,
            maximum_velocity_m_s,
            maximum_mach,
        })
    }

    fn gas_state<R: Real, E: Eos + ?Sized>(
        &self,
        state: &[R; 3],
        gas: &IsothermalGas<'_, E>,
    ) -> Result<(R, R, R, EosValues), ElementError> {
        let mean = self.property_pressure(state)?;
        let (density, values) = gas.density(mean)?;
        let viscosity = gas.dynamic_viscosity(density)?;
        Ok((mean, density, viscosity, values))
    }

    fn property_pressure<R: Real>(&self, state: &[R; 3]) -> Result<R, ElementError> {
        validate_positive(self.length_m, "pipe length")?;
        validate_positive(self.diameter_m, "pipe diameter")?;
        if !self.elevation_change_m.is_finite() || self.elevation_change_m.abs() > self.length_m {
            return Err(ElementError::InvalidParameter("pipe elevation change"));
        }
        validate_state(state)?;
        let [p_from, p_to, _] = *state;
        Ok(R::from_f64(2.0 / 3.0) * (p_from + p_to - p_from * p_to / (p_from + p_to)))
    }
}

fn exprel<R: Real>(s: R) -> R {
    if s.value().abs() < 1e-6 {
        R::from_f64(1.0)
            + s * (R::from_f64(0.5)
                + s * (R::from_f64(1.0 / 6.0)
                    + s * (R::from_f64(1.0 / 24.0) + s * R::from_f64(1.0 / 120.0))))
    } else {
        s.exp_m1() / s
    }
}

fn absolute_pressure(pa: f64) -> Result<Pressure, ElementError> {
    Pressure::from_pascals(pa).map_err(|_| ElementError::InvalidParameter("absolute pressure"))
}

pub(super) fn validate_positive(value: f64, parameter: &'static str) -> Result<(), ElementError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(ElementError::InvalidParameter(parameter))
    }
}

pub(super) fn validate_state<R: Real>(state: &[R; 3]) -> Result<(), ElementError> {
    validate_positive(state[0].value(), "initial absolute pressure")?;
    validate_positive(state[1].value(), "terminal absolute pressure")?;
    if !state[2].value().is_finite() {
        return Err(ElementError::InvalidParameter("mass flow"));
    }
    Ok(())
}

pub(crate) fn cross_section(diameter: f64) -> f64 {
    PI * diameter.powi(2) / 4.0
}

mod isentropic;
mod relaxation;

pub(crate) use relaxation::ThermalResponse;
pub use relaxation::{
    CONDUCTION_NUSSELT, ExchangeRates, FREE_CONVECTION_COEFFICIENT, GAS_PRANDTL,
    MAX_TEMPERATURE_OFFSET_K,
};

#[cfg(test)]
mod manufactured92;
#[cfg(test)]
mod prepared_tests;
