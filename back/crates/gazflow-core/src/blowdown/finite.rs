//! A well-mixed ideal gas exchanging heat with a bath held at its initial temperature.
use super::{Blowdown, BlowdownError, Outlet, State, positive, representable};

/// Finite conductance, constant effective area and fixed downstream pressure.
#[derive(Clone, Copy, Debug)]
pub struct WallBlowdown {
    initial: Blowdown,
    area: f64,
    back: f64,
    scale: f64,
    lambda: f64,
    gas: Gas,
}

/// Heat is positive into the vessel. Enthalpy and discharged mass are positive out.
#[derive(Clone, Copy, Debug)]
pub struct WallReport {
    pub state: State,
    pub discharged_mass_kg: f64,
    pub discharged_energy_j: f64,
    pub wall_heat_j: f64,
    pub sonic_end_s: Option<f64>,
}

// x=m/m0, y=p/p0=U/U0, deficit=x-y retains small temperature differences.
#[derive(Clone, Copy, Debug)]
struct Gas {
    x: f64,
    deficit: f64,
}

impl Gas {
    fn pressure(self) -> f64 {
        self.x - self.deficit
    }
}

#[derive(Clone, Copy)]
struct Transfer {
    end: Gas,
    heat: f64,
    enthalpy: f64,
}

impl WallBlowdown {
    /// Start a discharge with the bath at the current gas temperature.
    pub fn new(
        initial: Blowdown,
        area_m2: f64,
        back_pressure_pa_abs: f64,
        wall_conductance_w_k: f64,
    ) -> Result<Self, BlowdownError> {
        positive(area_m2, "area_m2")?;
        positive(wall_conductance_w_k, "wall_conductance_w_k")?;
        initial.outlet(area_m2, back_pressure_pa_abs)?;
        let t = initial.state.temperature_k;
        let scale =
            representable(initial.volume_m3 / (area_m2 * (initial.gamma * initial.r * t).sqrt()))?;
        let lambda =
            representable(wall_conductance_w_k * scale * t / initial.state.internal_energy_j)?;
        Ok(Self {
            initial,
            area: area_m2,
            back: back_pressure_pa_abs,
            scale,
            lambda,
            gas: Gas {
                x: 1.0,
                deficit: 0.0,
            },
        })
    }

    /// Uniform state after the last accepted step.
    pub fn state(&self) -> State {
        let s = self.initial.state;
        let y = self.gas.pressure();
        State {
            pressure_pa_abs: (s.pressure_pa_abs * y).max(self.back),
            temperature_k: s.temperature_k * (y / self.gas.x),
            mass_kg: s.mass_kg * self.gas.x,
            internal_energy_j: s.internal_energy_j * y,
        }
    }

    /// Instantaneous outflow, evaluated by the same nozzle law as the two limits.
    pub fn outlet(&self) -> Result<Outlet, BlowdownError> {
        Blowdown {
            state: self.state(),
            ..self.initial
        }
        .outlet(self.area, self.back)
    }

    fn nozzle(&self, gas: Gas, b: f64) -> f64 {
        let y = gas.pressure();
        if y <= b {
            return 0.0;
        }
        let (_, mach) = self.initial.throat(y, b);
        let d = self.initial.half_delta();
        (gas.x * y).sqrt() * mach * (1.0 + d * mach * mach).powf(-(1.0 + d) / (2.0 * d))
    }

    // Backward Euler stage. The only unknown is L, the mass removed divided
    // by m0. Increasing L decreases both mass and pressure, hence the nozzle
    // rate. Bracket L and use fixed-point updates only inside the bracket.
    fn stage(&self, h: f64) -> Result<Transfer, BlowdownError> {
        let start = self.gas;
        let gamma = self.initial.gamma;
        let bath = h * self.lambda;
        let b = self.back / self.initial.state.pressure_pa_abs;
        let mut lo = 0.0;
        let mut hi = (start.x - b).max(0.0).min(h * start.x);
        let mut loss = 0.0;
        for i in 0..72 {
            let x = start.x - loss;
            let cooling = (start.deficit + (gamma - 1.0) * loss) / (x + gamma * loss + bath);
            let mut end = Gas {
                x,
                deficit: x * cooling,
            };
            let y = end.pressure();
            let rate = self.nozzle(end, b);
            let next = h * rate;
            let tol = 16.0 * f64::EPSILON * start.x;
            if (next - loss).abs() <= f64::EPSILON * loss
                || hi - lo <= f64::EPSILON * start.x * 0.125
            {
                if !(x > 0.0
                    && y > 0.0
                    && y >= b - tol
                    && y <= start.pressure() + tol
                    && cooling.is_finite())
                {
                    return Err(BlowdownError::NumericalRange);
                }
                // Resolve pressure ties only at roundoff, never project a finite overshoot.
                end.deficit = end
                    .deficit
                    .clamp((x - start.pressure().max(b)).max(0.0), (x - b).max(0.0));
                return Ok(Transfer {
                    end,
                    heat: bath * cooling,
                    enthalpy: gamma * loss * (1.0 - cooling),
                });
            }
            if next > loss {
                lo = loss
            } else {
                hi = loss
            }
            loss = if i < 10 && lo < next && next < hi {
                next
            } else {
                0.5 * (lo + hi)
            };
        }
        Err(BlowdownError::NumericalRange)
    }

    // Implicit midpoint by reflection of the half step. On stiff relaxation
    // and near the pressure floor use the dissipative backward Euler step.
    fn step(&self, h: f64) -> Result<Transfer, BlowdownError> {
        if h * self.lambda < self.gas.x {
            let mid = self.stage(0.5 * h)?;
            let end = Gas {
                x: mid.end.x + (mid.end.x - self.gas.x),
                deficit: mid.end.deficit + (mid.end.deficit - self.gas.deficit),
            };
            let b = self.back / self.initial.state.pressure_pa_abs;
            // The exact pressure decreases. An extrapolation can cross the
            // pressure nullcline while staying above back pressure. Do not
            // accept a state that will start the next interval by reheating
            // at a higher pressure.
            if end.deficit >= 0.0
                && end.pressure() >= b
                && end.pressure() <= self.gas.pressure()
                && self.initial.gamma * self.nozzle(end, b) * end.pressure()
                    >= self.lambda * end.deficit
            {
                return Ok(Transfer {
                    end,
                    heat: 2.0 * mid.heat,
                    enthalpy: 2.0 * mid.enthalpy,
                });
            }
        }
        let full = self.stage(h)?;
        if h * self.lambda >= self.gas.x {
            // In the stiff thermal limit the midpoint rule can oscillate.
            // Extrapolate two L-stable backward Euler paths instead. Keep
            // the unextrapolated solution at a positivity or pressure bound.
            let first = self.stage(0.5 * h)?;
            let second = Self {
                gas: first.end,
                ..*self
            }
            .stage(0.5 * h)?;
            let end = Gas {
                x: 2.0 * second.end.x - full.end.x,
                deficit: 2.0 * second.end.deficit - full.end.deficit,
            };
            let heat = 2.0 * (first.heat + second.heat) - full.heat;
            let enthalpy = 2.0 * (first.enthalpy + second.enthalpy) - full.enthalpy;
            let b = self.back / self.initial.state.pressure_pa_abs;
            if heat >= 0.0
                && enthalpy >= 0.0
                && end.x <= self.gas.x
                && end.deficit >= 0.0
                && end.pressure() >= b
                && end.pressure() <= self.gas.pressure()
                && self.initial.gamma * self.nozzle(end, b) * end.pressure()
                    >= self.lambda * end.deficit
            {
                return Ok(Transfer {
                    end,
                    heat,
                    enthalpy,
                });
            }
        }
        Ok(full)
    }

    /// Advance atomically. The upper step bound is also capped at one 256th
    /// of V/(A a0). Pressure equilibrium with a warm wall is asymptotic.
    pub fn advance(
        &mut self,
        duration_s: f64,
        max_step_s: f64,
    ) -> Result<WallReport, BlowdownError> {
        positive(duration_s, "duration_s")?;
        positive(max_step_s, "max_step_s")?;
        let n = (duration_s / max_step_s.min(self.scale / 256.0))
            .ceil()
            .max(1.0);
        if n > 1_000_000.0 {
            return Err(BlowdownError::StepLimit);
        }
        let dt = duration_s / n;
        let h = representable(dt / self.scale)?;
        let mut trial = *self;
        let mut heat = 0.0;
        let mut enthalpy = 0.0;
        let mut sonic_end_s = None;
        let critical = self.initial.critical_ratio();
        for index in 0..n as usize {
            let transfer = trial.step(h)?;
            if sonic_end_s.is_none()
                && trial.state().pressure_pa_abs * critical >= self.back
                && transfer.end.pressure() * self.initial.state.pressure_pa_abs * critical
                    < self.back
            {
                let (mut lo, mut hi) = (0.0, h);
                for _ in 0..48 {
                    let mid = 0.5 * (lo + hi);
                    if trial.step(mid)?.end.pressure()
                        * self.initial.state.pressure_pa_abs
                        * critical
                        >= self.back
                    {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                sonic_end_s = Some((index as f64 * dt + hi * self.scale).min(duration_s));
            }
            trial.gas = transfer.end;
            heat += transfer.heat;
            enthalpy += transfer.enthalpy;
        }
        let state = trial.state();
        let initial_energy = self.initial.state.internal_energy_j;
        let report = WallReport {
            state,
            discharged_mass_kg: self.state().mass_kg - state.mass_kg,
            discharged_energy_j: enthalpy * initial_energy,
            wall_heat_j: heat * initial_energy,
            sonic_end_s,
        };
        representable(state.pressure_pa_abs)?;
        representable(state.temperature_k)?;
        representable(state.mass_kg)?;
        representable(state.internal_energy_j)?;
        if !(report.wall_heat_j.is_finite() && report.discharged_energy_j.is_finite()) {
            return Err(BlowdownError::NumericalRange);
        }
        *self = trial;
        Ok(report)
    }
}
