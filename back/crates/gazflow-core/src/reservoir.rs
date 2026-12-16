//! Standalone inventory and pressure model for a fixed-volume isothermal ideal-gas reservoir.
//!
//! Port requests are constant on each declared phase. Injection and withdrawal are positive
//! magnitudes, and the change in inventory is injection minus withdrawal.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::units::{Pressure, Temperature};

/// Maximum rates at one inventory in the piecewise-linear operating envelope.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CapacityPoint {
    pub inventory_kg: f64,
    pub max_injection_kg_s: f64,
    pub max_withdrawal_kg_s: f64,
}

/// Requested rates over a constant phase. A cut sets the relevant request to zero.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Phase {
    pub duration_s: f64,
    pub injection_kg_s: f64,
    pub withdrawal_kg_s: f64,
}

/// Reservoir state at a declared time, with absolute pressure.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct ReservoirState {
    pub inventory_kg: f64,
    pub pressure_pa_abs: Pressure,
}

/// Operating constraint on stock or on a requested port rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Constraint {
    MinimumInventory,
    MaximumInventory,
    InjectionCapacity,
    WithdrawalCapacity,
}

/// First contact with an operating constraint, in seconds since the first phase began.
#[derive(Clone, Debug, Serialize)]
pub struct ConstraintEvent {
    pub time_s: f64,
    /// Lower endpoint of the reporting interval around the calculated crossing.
    pub earliest_s: f64,
    /// Upper endpoint of the reporting interval around the calculated crossing.
    pub latest_s: f64,
    /// Constraints active at this instant in the first phase that reaches it.
    pub constraints: Vec<Constraint>,
}

/// Integrated masses and state at the end of one phase.
#[derive(Clone, Debug, Serialize)]
pub struct PhaseResult {
    pub end_time_s: f64,
    pub state: ReservoirState,
    pub injected_kg: f64,
    pub withdrawn_kg: f64,
    pub unaccepted_injection_kg: f64,
    pub unserved_withdrawal_kg: f64,
}

/// Reservoir states and first constraint over the supplied history.
#[derive(Clone, Debug, Serialize)]
pub struct ReservoirRun {
    pub initial: ReservoirState,
    pub phases: Vec<PhaseResult>,
    pub first_constraint: Option<ConstraintEvent>,
}

#[derive(Clone, Copy, Debug, Error, PartialEq)]
pub enum ReservoirError {
    #[error("{0}: invalid reservoir input")]
    Invalid(&'static str),
    #[error("inventory {0} kg is outside the operating envelope")]
    InventoryOutsideEnvelope(f64),
    #[error("reservoir computation exceeds floating-point range")]
    NumericalRange,
}

/// Rigid, perfectly mixed reservoir containing a single ideal gas at fixed temperature.
#[derive(Clone, Debug)]
pub struct Reservoir {
    pressure_per_kg: f64,
    envelope: Vec<CapacityPoint>,
}

#[derive(Clone, Copy)]
struct Rates {
    injection: f64,
    withdrawal: f64,
}

impl Rates {
    fn net(self) -> f64 {
        self.injection - self.withdrawal
    }
}

impl Reservoir {
    /// Builds the ideal-gas model. The first and last inventory knots are the operating limits.
    ///
    /// The minimum inventory must be positive. The volume is in m³ and the specific gas
    /// constant is in J/(kg·K).
    pub fn ideal(
        volume_m3: f64,
        temperature: Temperature,
        specific_gas_constant_j_kg_k: f64,
        envelope: Vec<CapacityPoint>,
    ) -> Result<Self, ReservoirError> {
        positive(volume_m3, "volume_m3")?;
        positive(specific_gas_constant_j_kg_k, "specific_gas_constant_j_kg_k")?;
        if envelope.len() < 2
            || envelope
                .windows(2)
                .any(|p| p[0].inventory_kg >= p[1].inventory_kg)
        {
            return Err(ReservoirError::Invalid("inventory knots must increase"));
        }
        let pressure_per_kg = (specific_gas_constant_j_kg_k / volume_m3) * temperature.kelvin();
        positive(pressure_per_kg, "pressure_per_kg")?;
        for point in &envelope {
            positive(point.inventory_kg, "inventory_kg")?;
            nonnegative(point.max_injection_kg_s, "max_injection_kg_s")?;
            nonnegative(point.max_withdrawal_kg_s, "max_withdrawal_kg_s")?;
            Pressure::from_pascals(pressure_per_kg * point.inventory_kg)
                .map_err(|_| ReservoirError::NumericalRange)?;
        }
        Ok(Self {
            pressure_per_kg,
            envelope,
        })
    }

    /// Returns the pressure at an inventory inside the operating interval.
    pub fn state(&self, inventory_kg: f64) -> Result<ReservoirState, ReservoirError> {
        let (min, max) = self.inventory_bounds();
        if !(min..=max).contains(&inventory_kg) {
            return Err(ReservoirError::InventoryOutsideEnvelope(inventory_kg));
        }
        Ok(ReservoirState {
            inventory_kg,
            pressure_pa_abs: Pressure::from_pascals(inventory_kg * self.pressure_per_kg)
                .map_err(|_| ReservoirError::NumericalRange)?,
        })
    }

    /// Returns the inclusive minimum and maximum operating inventory in kg.
    pub fn inventory_bounds(&self) -> (f64, f64) {
        (
            self.envelope[0].inventory_kg,
            self.envelope.last().unwrap().inventory_kg,
        )
    }

    /// Interpolates the uncapped port capacities at a valid inventory.
    ///
    /// The stock limit can further reduce a rate during simulation.
    pub fn capacity_at(&self, inventory_kg: f64) -> Result<CapacityPoint, ReservoirError> {
        self.state(inventory_kg)?;
        Ok(self.interpolate(inventory_kg))
    }

    /// Evolves the inventory and integrates port masses over constant-request phases.
    ///
    /// Contact includes equality. An inventory limit is active even with zero net flow;
    /// a zero rate request does not activate a port limit. Saturation can sustain both flows
    /// up to their common minimum at a stock boundary. The given time resolution specifies
    /// the width of the reported crossing interval.
    pub fn simulate(
        &self,
        initial_inventory_kg: f64,
        phases: &[Phase],
        time_resolution_s: f64,
    ) -> Result<ReservoirRun, ReservoirError> {
        positive(time_resolution_s, "time_resolution_s")?;
        let initial = self.state(initial_inventory_kg)?;
        let mut horizon = 0.0;
        for phase in phases {
            positive(phase.duration_s, "duration_s")?;
            nonnegative(phase.injection_kg_s, "injection_kg_s")?;
            nonnegative(phase.withdrawal_kg_s, "withdrawal_kg_s")?;
            let next = horizon + phase.duration_s;
            if !next.is_finite() || next <= horizon {
                return Err(ReservoirError::NumericalRange);
            }
            horizon = next;
        }
        if time_resolution_s < 8.0 * (horizon - horizon.next_down()) {
            return Err(ReservoirError::Invalid(
                "time_resolution_s below floating-point resolution",
            ));
        }

        let mut first_constraint = None;
        let mut mass = initial_inventory_kg;
        let mut time = 0.0;
        let mut results = Vec::with_capacity(phases.len());
        for &phase in phases {
            let phase_start = mass;
            let breakpoints = self.breakpoints(phase);
            let mut duration = 0.0;
            let mut injected = 0.0;
            let mut withdrawn = 0.0;
            let mut contact = Some(true);
            loop {
                if let Some(exact_time) = contact
                    && first_constraint.is_none()
                {
                    let constraints = self.constraints(mass, phase);
                    if !constraints.is_empty() {
                        let time_s = time + duration;
                        let half = if exact_time {
                            0.0
                        } else {
                            time_resolution_s / 2.0
                        };
                        first_constraint = Some(ConstraintEvent {
                            time_s,
                            earliest_s: (time_s - half).max(0.0),
                            latest_s: (time_s + half).min(horizon),
                            constraints,
                        });
                    }
                }
                let remaining = phase.duration_s - duration;
                if remaining <= 0.0 {
                    break;
                }
                let rates = self.rates(mass, phase);
                let to = Self::next_inventory(&breakpoints, mass, rates.net());
                let (seconds, next_mass, average, reached) = if let Some(to) = to {
                    let end_rates = self.rates(to, phase);
                    let interval = AffineInterval::new(mass, to, rates, end_rates);
                    interval.advance(remaining)?
                } else {
                    // Outward net transfer stops at a hard inventory boundary. Opposing
                    // transfers can still occur at the same rate without changing the stock.
                    let common = rates.injection.min(rates.withdrawal);
                    (
                        remaining,
                        mass,
                        Rates {
                            injection: common,
                            withdrawal: common,
                        },
                        false,
                    )
                };
                injected += seconds * average.injection;
                withdrawn += seconds * average.withdrawal;
                let next_duration = duration + seconds;
                if next_duration <= duration {
                    return Err(ReservoirError::NumericalRange);
                }
                duration = if seconds == remaining {
                    phase.duration_s
                } else {
                    next_duration
                };
                contact = reached.then_some(false);
                mass = next_mass;
            }

            let injection_request = phase.duration_s * phase.injection_kg_s;
            let withdrawal_request = phase.duration_s * phase.withdrawal_kg_s;
            // A rounded difference of large simultaneous port totals can contradict
            // the independently integrated inventory. Bound the error on the stock
            // scale, allowing for accumulation across the affine intervals.
            let roundoff =
                64.0 * f64::EPSILON * (breakpoints.len() + 1) as f64 * phase_start.max(mass);
            if ((injected - withdrawn) - (mass - phase_start)).abs() > roundoff
                || !injected.is_finite()
                || !withdrawn.is_finite()
                || !injection_request.is_finite()
                || !withdrawal_request.is_finite()
            {
                return Err(ReservoirError::NumericalRange);
            }
            time += phase.duration_s;
            results.push(PhaseResult {
                end_time_s: time,
                state: self.state(mass)?,
                injected_kg: injected,
                withdrawn_kg: withdrawn,
                unaccepted_injection_kg: (injection_request - injected).max(0.0),
                unserved_withdrawal_kg: (withdrawal_request - withdrawn).max(0.0),
            });
        }
        Ok(ReservoirRun {
            initial,
            phases: results,
            first_constraint,
        })
    }

    fn interpolate(&self, mass: f64) -> CapacityPoint {
        let upper = self.envelope.partition_point(|p| p.inventory_kg < mass);
        let b = self.envelope[upper];
        if b.inventory_kg == mass {
            return b;
        }
        let a = self.envelope[upper - 1];
        let fraction = (mass - a.inventory_kg) / (b.inventory_kg - a.inventory_kg);
        CapacityPoint {
            inventory_kg: mass,
            max_injection_kg_s: mix(a.max_injection_kg_s, b.max_injection_kg_s, fraction),
            max_withdrawal_kg_s: mix(a.max_withdrawal_kg_s, b.max_withdrawal_kg_s, fraction),
        }
    }

    fn rates(&self, mass: f64, phase: Phase) -> Rates {
        let capacity = self.interpolate(mass);
        Rates {
            injection: phase.injection_kg_s.min(capacity.max_injection_kg_s),
            withdrawal: phase.withdrawal_kg_s.min(capacity.max_withdrawal_kg_s),
        }
    }

    fn breakpoints(&self, phase: Phase) -> Vec<f64> {
        let mut masses: Vec<_> = self.envelope.iter().map(|p| p.inventory_kg).collect();
        for pair in self.envelope.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            for (target, left, right) in [
                (
                    phase.injection_kg_s,
                    a.max_injection_kg_s,
                    b.max_injection_kg_s,
                ),
                (
                    phase.withdrawal_kg_s,
                    a.max_withdrawal_kg_s,
                    b.max_withdrawal_kg_s,
                ),
            ] {
                if left.min(right) < target && target < left.max(right) {
                    let fraction = (target - left) / (right - left);
                    masses.push(mix(a.inventory_kg, b.inventory_kg, fraction));
                }
            }
        }
        masses.sort_by(f64::total_cmp);
        masses.dedup();
        masses
    }

    fn next_inventory(breakpoints: &[f64], mass: f64, net: f64) -> Option<f64> {
        if net > 0.0 {
            breakpoints
                .get(breakpoints.partition_point(|p| *p <= mass))
                .copied()
        } else if net < 0.0 {
            breakpoints
                .partition_point(|p| *p < mass)
                .checked_sub(1)
                .map(|i| breakpoints[i])
        } else {
            None
        }
    }

    fn constraints(&self, mass: f64, phase: Phase) -> Vec<Constraint> {
        let (min, max) = self.inventory_bounds();
        let capacity = self.interpolate(mass);
        let exhausted = |requested: f64, available: f64| {
            // Interpolating a manufactured breakpoint can round the rate a few ulps.
            requested > 0.0 && available - requested <= 8.0 * f64::EPSILON * requested
        };
        [
            (mass == min, Constraint::MinimumInventory),
            (mass == max, Constraint::MaximumInventory),
            (
                exhausted(phase.injection_kg_s, capacity.max_injection_kg_s),
                Constraint::InjectionCapacity,
            ),
            (
                exhausted(phase.withdrawal_kg_s, capacity.max_withdrawal_kg_s),
                Constraint::WithdrawalCapacity,
            ),
        ]
        .into_iter()
        .filter_map(|(active, constraint)| active.then_some(constraint))
        .collect()
    }
}

struct AffineInterval {
    start: f64,
    end: f64,
    rates: Rates,
    end_rates: Rates,
}

impl AffineInterval {
    fn new(start: f64, end: f64, rates: Rates, end_rates: Rates) -> Self {
        Self {
            start,
            end,
            rates,
            end_rates,
        }
    }

    fn advance(&self, remaining: f64) -> Result<(f64, f64, Rates, bool), ReservoirError> {
        let distance = self.end - self.start;
        let velocity = self.rates.net();
        let end_velocity = self.end_rates.net();
        let slope = (end_velocity - velocity) / distance;
        if !slope.is_finite() {
            return Err(ReservoirError::NumericalRange);
        }
        // An equilibrium inside this interval, including at the far endpoint, cannot
        // be crossed in finite time by the exact autonomous scalar solution.
        let crossing_s = if end_velocity == 0.0 || velocity.signum() != end_velocity.signum() {
            f64::INFINITY
        } else {
            let change = (end_velocity - velocity) / velocity;
            let speed_ratio = end_velocity / velocity;
            if change.abs() < 1e-6 {
                distance / velocity * (1.0 - change / 2.0 + change * change / 3.0)
            } else if speed_ratio.is_normal() {
                speed_ratio.ln() / slope
            } else {
                (end_velocity.abs().ln() - velocity.abs().ln()) / slope
            }
        };
        let seconds = remaining.min(crossing_s);
        if seconds <= 0.0 || !seconds.is_finite() {
            return Err(ReservoirError::NumericalRange);
        }
        let z = slope * seconds;
        let (fraction, mean_fraction) = if z.abs() < 1e-3 {
            let scaled = (velocity / distance) * seconds;
            // Taylor series of expm1(z)/z and (expm1(z)/z - 1)/z.
            (
                scaled * (1.0 + z * (0.5 + z * (1.0 / 6.0 + z * (1.0 / 24.0 + z / 120.0)))),
                scaled * (0.5 + z * (1.0 / 6.0 + z * (1.0 / 24.0 + z * (1.0 / 120.0 + z / 720.0)))),
            )
        } else if z < -50.0 {
            let equilibrium_fraction = -(velocity / distance) / slope;
            let forgetting = -z.exp_m1();
            (
                equilibrium_fraction * forgetting,
                equilibrium_fraction * (1.0 + forgetting / z),
            )
        } else {
            let relative = z.exp_m1();
            (
                ((velocity / distance) / slope) * relative,
                ((velocity / distance) / slope) * (relative / z - 1.0),
            )
        };
        if !fraction.is_finite() || !mean_fraction.is_finite() {
            return Err(ReservoirError::NumericalRange);
        }
        let reached = crossing_s <= remaining;
        let mut mass = if reached {
            self.end
        } else {
            mix(self.start, self.end, fraction.clamp(0.0, 1.0))
        };
        if !reached && mass == self.end {
            mass = if distance > 0.0 {
                self.end.next_down()
            } else {
                self.end.next_up()
            };
        }
        let mean = mean_fraction.clamp(0.0, 1.0);
        let average = Rates {
            injection: mix(self.rates.injection, self.end_rates.injection, mean),
            withdrawal: mix(self.rates.withdrawal, self.end_rates.withdrawal, mean),
        };
        Ok((seconds, mass, average, reached))
    }
}

fn mix(from: f64, to: f64, fraction: f64) -> f64 {
    (to - from)
        .mul_add(fraction, from)
        .clamp(from.min(to), from.max(to))
}

fn positive(value: f64, name: &'static str) -> Result<(), ReservoirError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(ReservoirError::Invalid(name))
    }
}

fn nonnegative(value: f64, name: &'static str) -> Result<(), ReservoirError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(ReservoirError::Invalid(name))
    }
}
