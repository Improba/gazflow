//! E06 research models of ideal-gas vessels with a converging nozzle.
//! Independent of the pipe solver. No accident or safety qualification.
use thiserror::Error;

mod finite;
pub use finite::{WallBlowdown, WallReport};

/// A linear ramp of effective throat area against a fixed absolute pressure.
/// Use successive segments for changes of back pressure or discontinuous openings.
#[derive(Clone, Copy, Debug)]
pub struct Segment {
    pub duration_s: f64,
    pub area_start_m2: f64,
    pub area_end_m2: f64,
    pub back_pressure_pa_abs: f64,
}

/// Uniform vessel state. Internal energy uses zero at 0 K.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub pressure_pa_abs: f64,
    pub temperature_k: f64,
    pub mass_kg: f64,
    pub internal_energy_j: f64,
}

/// Throat regime. At the critical pressure ratio the throat is choked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    Closed,
    EqualPressure,
    Subsonic,
    Choked,
}

/// Outward rates. The energy flux includes pressure work and kinetic energy.
#[derive(Clone, Copy, Debug)]
pub struct Outlet {
    pub regime: Regime,
    pub mach: f64,
    pub mass_flow_kg_s: f64,
    pub energy_flow_w: f64,
}

/// Final state, transfers and first crossings in seconds since this segment began.
#[derive(Clone, Copy, Debug)]
pub struct Report {
    pub state: State,
    pub discharged_mass_kg: f64,
    pub discharged_energy_j: f64,
    /// End of the choked pressure range, excluding interruption by closure.
    pub sonic_end_s: Option<f64>,
    /// First contact with back pressure, including an initial equality.
    pub equalization_s: Option<f64>,
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum BlowdownError {
    #[error("invalid blowdown parameter: {0}")]
    Invalid(&'static str),
    #[error("back pressure exceeds vessel pressure at an open nozzle")]
    ReverseFlow,
    #[error("blowdown calculation exceeds floating-point range")]
    NumericalRange,
    #[error("more than one million subsonic time steps requested")]
    StepLimit,
}

/// Rigid, perfectly mixed, insulated vessel containing a calorically perfect gas.
#[derive(Clone, Copy, Debug)]
pub struct Blowdown {
    volume_m3: f64,
    r: f64,
    gamma: f64,
    state: State,
}

fn positive(value: f64, field: &'static str) -> Result<(), BlowdownError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(BlowdownError::Invalid(field))
    }
}

fn representable(value: f64) -> Result<f64, BlowdownError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(BlowdownError::NumericalRange)
    }
}

impl Blowdown {
    /// Initialize with positive SI quantities and a constant cp/cv in [1.1, 5/3].
    pub fn new(
        volume_m3: f64,
        gas_constant_j_kg_k: f64,
        gamma: f64,
        pressure_pa_abs: f64,
        temperature_k: f64,
    ) -> Result<Self, BlowdownError> {
        positive(volume_m3, "volume_m3")?;
        positive(gas_constant_j_kg_k, "gas_constant_j_kg_k")?;
        positive(pressure_pa_abs, "pressure_pa_abs")?;
        positive(temperature_k, "temperature_k")?;
        if !(1.1..=5.0 / 3.0).contains(&gamma) {
            return Err(BlowdownError::Invalid("gamma"));
        }
        let pv = pressure_pa_abs * volume_m3;
        let r = gas_constant_j_kg_k;
        let state = State {
            pressure_pa_abs,
            temperature_k,
            mass_kg: representable(pv / (r * temperature_k))?,
            internal_energy_j: representable(pv / (gamma - 1.0))?,
        };
        Ok(Self {
            volume_m3,
            r,
            gamma,
            state,
        })
    }

    /// Current uniform state before the next segment.
    pub fn state(&self) -> State {
        self.state
    }

    fn half_delta(&self) -> f64 {
        (self.gamma - 1.0) / 2.0
    }

    fn critical_ratio(&self) -> f64 {
        (1.0 + self.half_delta()).powf(-self.gamma / (self.gamma - 1.0))
    }

    // Pressures can be expressed in any common unit.
    fn throat(&self, p: f64, back_pressure_pa_abs: f64) -> (Regime, f64) {
        let d = self.half_delta();
        if back_pressure_pa_abs <= p * self.critical_ratio() {
            (Regime::Choked, 1.0)
        } else {
            let log_ratio = ((p - back_pressure_pa_abs) / back_pressure_pa_abs).ln_1p();
            let mach_sq = (2.0 * d / self.gamma * log_ratio).exp_m1() / d;
            (Regime::Subsonic, mach_sq.sqrt().min(1.0))
        }
    }

    /// Instantaneous discharge at an effective area and a given downstream pressure.
    pub fn outlet(&self, area_m2: f64, back_pressure_pa_abs: f64) -> Result<Outlet, BlowdownError> {
        positive(back_pressure_pa_abs, "back_pressure_pa_abs")?;
        if !area_m2.is_finite() || area_m2 < 0.0 {
            return Err(BlowdownError::Invalid("area_m2"));
        }
        let p = self.state.pressure_pa_abs;
        if area_m2 == 0.0 || p == back_pressure_pa_abs {
            return Ok(Outlet {
                regime: if area_m2 == 0.0 {
                    Regime::Closed
                } else {
                    Regime::EqualPressure
                },
                mach: 0.0,
                mass_flow_kg_s: 0.0,
                energy_flow_w: 0.0,
            });
        }
        if p < back_pressure_pa_abs {
            return Err(BlowdownError::ReverseFlow);
        }
        let d = self.half_delta();
        let (regime, mach) = self.throat(p, back_pressure_pa_abs);
        let rt = self.r * self.state.temperature_k;
        let factor = (1.0 + d * mach * mach).powf(-(1.0 + d) / (2.0 * d));
        let flow = representable(area_m2 * p * (self.gamma / rt).sqrt() * mach * factor)?;
        Ok(Outlet {
            regime,
            mach,
            mass_flow_kg_s: flow,
            energy_flow_w: representable(flow * self.gamma * rt / (2.0 * d))?,
        })
    }

    /// Advance one segment, leaving the vessel unchanged on any error.
    /// The positive time step limit applies to the numerical subsonic phase only.
    pub fn advance(&mut self, segment: Segment, max_step_s: f64) -> Result<Report, BlowdownError> {
        positive(segment.duration_s, "duration_s")?;
        positive(max_step_s, "max_step_s")?;
        let pb = segment.back_pressure_pa_abs;
        self.outlet(segment.area_start_m2, pb)?;
        self.outlet(segment.area_end_m2, pb)?;
        let p = self.state.pressure_pa_abs;
        let mut report = Report {
            state: self.state,
            discharged_mass_kg: 0.0,
            discharged_energy_j: 0.0,
            sonic_end_s: None,
            equalization_s: (pb == p).then_some(0.0),
        };
        if p == pb || (segment.area_start_m2 == 0.0 && segment.area_end_m2 == 0.0) {
            return Ok(report);
        }

        let d = self.half_delta();
        let n = self.gamma / d;
        let speed = representable((self.gamma * self.r * self.state.temperature_k).sqrt())?;
        let area_time = representable(segment.area_time(segment.duration_s))?;
        let log_ratio = representable(((p - pb) / pb).ln_1p())?;
        let mut subsonic_start = 0.0;
        let mut y0 = (2.0 * log_ratio / n).exp_m1().sqrt();
        let critical = p * self.critical_ratio();
        if pb <= critical {
            // In choked flow (p_start / p)^(1/n) grows linearly with integrated area.
            let b =
                representable(d * speed / self.volume_m3 * (1.0 + d).powf(-(1.0 + d) / (2.0 * d)))?;
            let to_transition = (((critical - pb) / pb).ln_1p() / n).exp_m1() / b;
            if to_transition > area_time {
                let pressure = p * (-n * (b * area_time).ln_1p()).exp();
                return self.finish(report, pressure.max(pb));
            }
            subsonic_start = segment.time_at(to_transition, area_time);
            report.sonic_end_s = Some(subsonic_start);
            y0 = d.sqrt();
        }

        // y = sqrt(d) * Mach stays regular as the pressures equalize.
        let c = representable(d.sqrt() * speed * (-log_ratio / n).exp() / self.volume_m3)?;
        let (y, contact) = segment.subsonic(subsonic_start, max_step_s, y0, c, 0.5 / d - 1.0)?;
        report.equalization_s = contact;
        let pressure = pb * (0.5 * n * (y * y).ln_1p()).exp();
        self.finish(report, pressure)
    }

    fn finish(&mut self, mut report: Report, pressure: f64) -> Result<Report, BlowdownError> {
        let start = self.state;
        let pressure_pa_abs = representable(pressure)?.min(start.pressure_pa_abs);
        let ratio = pressure_pa_abs / start.pressure_pa_abs;
        // Exact integrals of dU = cp T dm and U = m cv T.
        let state = State {
            pressure_pa_abs,
            temperature_k: representable(start.temperature_k * ratio.powf(1.0 - 1.0 / self.gamma))?,
            mass_kg: representable(start.mass_kg * ratio.powf(1.0 / self.gamma))?,
            internal_energy_j: representable(start.internal_energy_j * ratio)?,
        };
        report.discharged_mass_kg = start.mass_kg - state.mass_kg;
        report.discharged_energy_j = start.internal_energy_j - state.internal_energy_j;
        report.state = state;
        self.state = state;
        Ok(report)
    }
}

impl Segment {
    fn area_time(self, t: f64) -> f64 {
        let f = 0.5 * (t / self.duration_s);
        t * ((1.0 - f) * self.area_start_m2 + f * self.area_end_m2)
    }

    // Stable inverse of the area integral, including ramps from and to zero.
    fn time_at(self, integral: f64, total: f64) -> f64 {
        let f = (integral / total).min(1.0);
        if f == 0.0 {
            return 0.0;
        }
        let scale = self.area_start_m2.max(self.area_end_m2);
        let a = self.area_start_m2 / scale;
        let b = self.area_end_m2 / scale;
        let at_contact = (a * (1.0 - f).sqrt()).hypot(b * f.sqrt());
        self.duration_s * (f * ((a + b) / (a + at_contact))).min(1.0)
    }

    fn subsonic(
        self,
        start: f64,
        max_step: f64,
        mut y: f64,
        c: f64,
        exponent: f64,
    ) -> Result<(f64, Option<f64>), BlowdownError> {
        let duration = self.duration_s - start;
        let steps = (duration / max_step).ceil().max(1.0);
        if steps > 1_000_000.0 {
            return Err(BlowdownError::StepLimit);
        }
        let total = self.area_time(self.duration_s);
        let mut previous = self.area_time(start);
        for i in 1..=steps as usize {
            let next = if i == steps as usize {
                total
            } else {
                self.area_time(start + duration * (i as f64 / steps))
            };
            let delta = c * (next - previous);
            let mut used = 0.0;
            while used < delta {
                // Bound the RK4 increment even for a very long requested time step.
                let h = (delta - used).min(0.05);
                let candidate = rk4(y, h, exponent);
                if candidate <= 0.0 {
                    let (mut lo, mut hi) = (0.0, h);
                    for _ in 0..55 {
                        let mid = 0.5 * (lo + hi);
                        if rk4(y, mid, exponent) > 0.0 {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    let time = self.time_at(previous + (used + hi) / c, total);
                    return Ok((0.0, Some(time)));
                }
                y = candidate;
                used += h;
            }
            previous = next;
        }
        Ok((y, None))
    }
}

// One step of dy/dχ = -(1+y²)^(-exponent), χ = c ∫ A dt.
fn rk4(y: f64, h: f64, exponent: f64) -> f64 {
    let slope = |x: f64| -(1.0 + x * x).powf(-exponent);
    let k1 = slope(y);
    let k2 = slope(y + 0.5 * h * k1);
    let k3 = slope(y + 0.5 * h * k2);
    let k4 = slope(y + h * k3);
    y + h * (k1 + 2.0 * (k2 + k3) + k4) / 6.0
}

/// Transfers for an isothermal segment. Times are relative to its start.
#[derive(Clone, Copy, Debug)]
pub struct IsothermalReport {
    pub state: State,
    pub discharged_mass_kg: f64,
    /// Outgoing stagnation enthalpy integrated over this segment.
    pub discharged_energy_j: f64,
    /// Heat supplied to the gas to maintain its initial temperature.
    pub wall_heat_j: f64,
    pub sonic_end_s: Option<f64>,
    pub equalization_s: Option<f64>,
}

/// Distinct ideal limit with an unlimited heat supply maintaining constant T.
/// Only the state, geometry and nozzle law are shared with the insulated case.
#[derive(Clone, Copy, Debug)]
pub struct IsothermalBlowdown(Blowdown);

impl IsothermalBlowdown {
    /// Initialize with positive SI quantities and a constant cp/cv in [1.1, 5/3].
    pub fn new(
        volume_m3: f64,
        gas_constant_j_kg_k: f64,
        gamma: f64,
        pressure_pa_abs: f64,
        temperature_k: f64,
    ) -> Result<Self, BlowdownError> {
        Blowdown::new(
            volume_m3,
            gas_constant_j_kg_k,
            gamma,
            pressure_pa_abs,
            temperature_k,
        )
        .map(Self)
    }

    /// Current uniform state before the next segment.
    pub fn state(&self) -> State {
        self.0.state
    }

    /// Instantaneous discharge through the same isentropic nozzle.
    pub fn outlet(&self, area_m2: f64, back_pressure_pa_abs: f64) -> Result<Outlet, BlowdownError> {
        self.0.outlet(area_m2, back_pressure_pa_abs)
    }

    /// Solve the isothermal mass balance by separation of variables, without time stepping.
    /// No state change on error.
    pub fn advance(&mut self, segment: Segment) -> Result<IsothermalReport, BlowdownError> {
        positive(segment.duration_s, "duration_s")?;
        let pb = segment.back_pressure_pa_abs;
        self.outlet(segment.area_start_m2, pb)?;
        self.outlet(segment.area_end_m2, pb)?;
        let start = self.state();
        let p = start.pressure_pa_abs;
        let mut report = IsothermalReport {
            state: start,
            discharged_mass_kg: 0.0,
            discharged_energy_j: 0.0,
            wall_heat_j: 0.0,
            sonic_end_s: None,
            equalization_s: (pb == p).then_some(0.0),
        };
        if p == pb || (segment.area_start_m2 == 0.0 && segment.area_end_m2 == 0.0) {
            return Ok(report);
        }

        let pressure = self.solve_pressure(segment, &mut report)?;
        let pressure_pa_abs = representable(pressure)?.clamp(pb, p);
        let ratio = pressure_pa_abs / p;
        report.state = State {
            pressure_pa_abs,
            temperature_k: start.temperature_k,
            mass_kg: representable(start.mass_kg * ratio)?,
            internal_energy_j: representable(start.internal_energy_j * ratio)?,
        };
        if pressure_pa_abs < p {
            report.wall_heat_j = representable(self.0.volume_m3 * (p - pressure_pa_abs))?;
            report.discharged_mass_kg =
                representable(report.wall_heat_j / (self.0.r * start.temperature_k))?;
            report.discharged_energy_j =
                representable(report.wall_heat_j * (self.0.gamma / (self.0.gamma - 1.0)))?;
        }
        self.0.state = report.state;
        Ok(report)
    }

    fn solve_pressure(
        &self,
        segment: Segment,
        report: &mut IsothermalReport,
    ) -> Result<f64, BlowdownError> {
        let p = self.state().pressure_pa_abs;
        let pb = segment.back_pressure_pa_abs;
        let total = representable(segment.area_time(segment.duration_s))?;
        let gamma = self.0.gamma;
        let d = self.0.half_delta();
        let s = representable(
            (gamma * self.0.r * self.state().temperature_k).sqrt() / self.0.volume_m3,
        )?;
        let critical = p * self.0.critical_ratio();
        let (offset, y0) = if pb <= critical {
            let k = representable(s * (1.0 + d).powf(-(1.0 + d) / (2.0 * d)))?;
            let log_drop = ((critical - pb) / pb).ln_1p();
            if !log_drop.is_finite() {
                return Err(BlowdownError::NumericalRange);
            }
            let transition = log_drop / k;
            if transition > total {
                return Ok(p * (-k * total).exp());
            }
            report.sonic_end_s = Some(segment.time_at(transition, total));
            (transition, d.sqrt())
        } else {
            let log_ratio = ((p - pb) / pb).ln_1p();
            (0.0, (2.0 * d / gamma * log_ratio).exp_m1().sqrt())
        };

        // For constant T the subsonic exponent differs from the insulated case.
        let c = representable(s * d.sqrt() / gamma)?;
        let exponent = 1.0 / (gamma - 1.0) - 0.5;
        let initial = primitive(y0, exponent);
        let remaining = initial - c * (total - offset);
        if remaining <= 0.0 {
            report.equalization_s = Some(segment.time_at(offset + initial / c, total));
            return Ok(pb);
        }
        let (mut lo, mut hi) = (0.0, y0);
        for _ in 0..55 {
            let mid = 0.5 * (lo + hi);
            if primitive(mid, exponent) < remaining {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let y = 0.5 * (lo + hi);
        Ok(pb * (gamma / (2.0 * d) * (y * y).ln_1p()).exp())
    }
}

// Integral from 0 to y of (1+x²)^exponent by the binomial series.
// y² <= 1/3 and 1 <= exponent <= 9.5. Beyond k=10 terms contract by at least 3.
fn primitive(y: f64, exponent: f64) -> f64 {
    let mut term = y;
    let mut sum = term;
    for k in 1..=48 {
        term *= y * y * (exponent - (k - 1) as f64) / k as f64;
        sum += term / (2 * k + 1) as f64;
        if term.abs() <= f64::EPSILON * sum {
            break;
        }
    }
    sum
}
