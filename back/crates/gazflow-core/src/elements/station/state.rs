//! Differentiated suction properties using the EOS or interpolant selected by this study.
use crate::elements::pipe::{ElementError, IsothermalGas};
use crate::gas::eos::{Eos, EosState};
use crate::real::{Dual, Real};
use crate::units::{Pressure, Temperature};

#[derive(Clone, Copy, Debug)]
pub struct StationSuction<R> {
    pub pressure_pa_abs: R,
    pub temperature_k: R,
    pub density_kg_m3: R,
    pub isentropic_exponent: R,
}

impl<R: Real> StationSuction<R> {
    fn log_ratio(self, outlet: R) -> Result<R, ElementError> {
        if !(outlet.value().is_finite() && outlet.value() > 0.) {
            return Err(ElementError::InvalidParameter(
                "absolute station discharge pressure",
            ));
        }
        Ok(((outlet - self.pressure_pa_abs) / self.pressure_pa_abs).ln_1p())
    }

    /// The signed extension for Newton trial pressures preserves the derivatives at zero lift.
    /// A reported operating point separately checks that the machine has nonnegative head.
    pub fn head(self, outlet: R) -> Result<R, ElementError> {
        let log_ratio = self.log_ratio(outlet)?;
        let e = R::from_f64(1.) - R::from_f64(1.) / self.isentropic_exponent;
        let x = e * log_ratio;
        // Taylor expansion of expm1(x)/x through second order, including its limit at x=0.
        let factor = if x.value().abs() < f64::EPSILON.sqrt() {
            R::from_f64(1.) + x * R::from_f64(0.5) + x * x / R::from_f64(6.)
        } else {
            x.exp_m1() / x
        };
        Ok(self.pressure_pa_abs / self.density_kg_m3 * log_ratio * factor)
    }

    pub fn discharge_temperature(self, outlet: R, efficiency: R) -> Result<R, ElementError> {
        if !(efficiency.value() > 0. && efficiency.value() <= 1.) {
            return Err(ElementError::InvalidParameter(
                "station adiabatic efficiency",
            ));
        }
        let e = R::from_f64(1.) - R::from_f64(1.) / self.isentropic_exponent;
        Ok(self.temperature_k
            * (R::from_f64(1.) + (e * self.log_ratio(outlet)?).exp_m1() / efficiency))
    }
}

impl<E: Eos + ?Sized> IsothermalGas<'_, E> {
    pub fn suction<R: Real>(
        &self,
        pressure: R,
        temperature: R,
    ) -> Result<StationSuction<R>, ElementError> {
        let [density, kappa, _] = self.station_fields(pressure, temperature)?;
        Ok(StationSuction {
            pressure_pa_abs: pressure,
            temperature_k: temperature,
            density_kg_m3: density,
            isentropic_exponent: kappa,
        })
    }

    fn station_fields<R: Real>(&self, pressure: R, temperature: R) -> Result<[R; 3], ElementError> {
        let fields = |s: EosState| {
            [
                s.values.density_kg_m3,
                s.values.isentrope_exponent,
                s.values.enthalpy_j_kg,
            ]
        };
        let (p, t) = (pressure.value(), temperature.value());
        let at = |p, t| {
            let p = Pressure::from_pascals(p)
                .map_err(|_| ElementError::InvalidParameter("station pressure"))?;
            let t = Temperature::from_kelvin(t)
                .map_err(|_| ElementError::InvalidParameter("station temperature"))?;
            Ok::<_, ElementError>(self.eos.evaluate(p, t, self.composition)?)
        };
        if !(p.is_finite() && p > 0. && t.is_finite() && t > 0.) {
            return Err(ElementError::InvalidParameter("station suction state"));
        }
        self.check_calibrated_domain(p, t)?;
        if let Some((table, fractions)) = self.table {
            return Ok(table.station_properties(pressure, temperature, fractions)?);
        }
        if let Some((cp, r)) = self
            .eos
            .specification()
            .and_then(|spec| spec.ideal_parameters(self.composition))
        {
            if !(cp > r && r > 0.0) {
                return Err(ElementError::InvalidParameter(
                    "calorically perfect gas properties",
                ));
            }
            return Ok([
                pressure / (R::from_f64(r) * temperature),
                R::from_f64(cp / (cp - r)),
                R::from_f64(cp) * temperature,
            ]);
        }
        let state = at(p, t)?;
        let values = fields(state);
        if R::DERIVATIVE_ORDER == 0 {
            return Ok(values.map(R::from_f64));
        }
        // Centered first differences balance truncation O(h²) and rounding O(eps/h).
        // Second differences have rounding O(eps/h²) and need a larger step.
        let step = if R::DERIVATIVE_ORDER == 1 {
            f64::EPSILON.cbrt()
        } else {
            f64::EPSILON.sqrt().sqrt()
        };
        let (hp, ht) = (p * step, t * step);
        let (left, right) = (fields(at(p - hp, t)?), fields(at(p + hp, t)?));
        let (low, high) = (fields(at(p, t - ht)?), fields(at(p, t + ht)?));
        let mixed = if R::DERIVATIVE_ORDER >= 2 {
            let (ll, lh, rl, rh) = (
                fields(at(p - hp, t - ht)?),
                fields(at(p - hp, t + ht)?),
                fields(at(p + hp, t - ht)?),
                fields(at(p + hp, t + ht)?),
            );
            std::array::from_fn(|i| ((rh[i] - lh[i]) - (rl[i] - ll[i])) / (4. * hp * ht))
        } else {
            [0.; 3]
        };
        Ok(std::array::from_fn(|i| {
            let gradient = if i == 0 {
                [
                    state.density_gradient.pressure,
                    state.density_gradient.temperature,
                ]
            } else {
                [
                    (right[i] - left[i]) / (2. * hp),
                    (high[i] - low[i]) / (2. * ht),
                ]
            };
            let pp = ((right[i] - values[i]) + (left[i] - values[i])) / (hp * hp);
            let tt = ((high[i] - values[i]) + (low[i] - values[i])) / (ht * ht);
            R::compose_external(
                values[i],
                &gradient,
                &[[pp, mixed[i]], [mixed[i], tt]],
                &[pressure, temperature],
            )
        }))
    }
}

impl<E: Eos + ?Sized> IsothermalGas<'_, E> {
    /// Outlet temperature after throttling each stream to one pressure and mixing at constant total enthalpy.
    pub fn mixed_temperature_from_states<R: Real>(
        &self,
        outlet_pressure: R,
        streams: &[(R, R, R)],
    ) -> Result<R, ElementError> {
        let zero = R::from_f64(0.);
        let mut total_mass = zero;
        let mut energy = zero;
        let mut mass_temperature = zero;
        for &(mass, p, t) in streams {
            if !(mass.value().is_finite() && mass.value() >= 0.) {
                return Err(ElementError::InvalidParameter(
                    "negative or nonfinite station mixer stream",
                ));
            }
            total_mass = total_mass + mass;
            energy = energy + mass * self.station_fields(p, t)?[2];
            mass_temperature = mass_temperature + mass * t;
        }
        if !(total_mass.value() > 0. && total_mass.value().is_finite()) {
            return Err(ElementError::InvalidParameter(
                "station mixing requires positive total mass flow",
            ));
        }
        let target = energy / total_mass;
        let average = mass_temperature / total_mass;
        let derivative = |t: f64| -> Result<(f64, f64), ElementError> {
            let p = Dual::<1>::from_f64(outlet_pressure.value());
            let h = self.station_fields(p, Dual::variable(t, 0))?[2];
            Ok((h.value(), h.gradient()[0]))
        };
        let mut current = average.value();
        for _ in 0..50 {
            let (h, slope) = derivative(current)?;
            let diff = h - target.value();
            // The enthalpy zero is arbitrary. Scale the roundoff check by the actual observations.
            let roundoff = 32. * f64::EPSILON * h.abs().max(target.value().abs()).max(1.);
            if slope <= 0. || !slope.is_finite() {
                if self.table.is_some_and(|(table, _)| {
                    matches!(
                        table.specification().temperature,
                        crate::gas::table::TemperatureGrid::Isothermal(_)
                    )
                }) && streams.iter().all(|&(_, p, t)| {
                    p.value() == outlet_pressure.value() && t.value() == self.temperature().kelvin()
                }) && diff.abs() <= roundoff
                {
                    return Ok(R::from_f64(self.temperature().kelvin()));
                }
                return Err(ElementError::InvalidParameter(
                    "mixing requires increasing enthalpy with temperature",
                ));
            }
            if diff.abs() <= roundoff || (diff / slope).abs() <= 8. * f64::EPSILON * current {
                // Starting at the converged primal, two Newton corrections recover first
                // and second implicit derivatives, including inlet mass and pressure dependence.
                let mut temperature = R::from_f64(current);
                for _ in 0..R::DERIVATIVE_ORDER {
                    let enthalpy = self.station_fields(outlet_pressure, temperature)?[2];
                    temperature = temperature - (enthalpy - target) / R::from_f64(slope);
                }
                return Ok(temperature);
            }
            let mut change = -diff / slope;
            let mut next = None;
            for _ in 0..32 {
                let t = current + change;
                if t > 0.
                    && self
                        .station_fields(outlet_pressure.value(), t)
                        .is_ok_and(|fields| (fields[2] - target.value()).abs() < diff.abs())
                {
                    next = Some(t);
                    break;
                }
                change *= 0.5;
            }
            current = next.ok_or(ElementError::InvalidParameter(
                "station enthalpy mixing step failed",
            ))?;
        }
        Err(ElementError::InvalidParameter(
            "station enthalpy mixing did not converge",
        ))
    }
}
