//! Optional one-step screening for free linear waves after a jump.
//! This diagnostic never changes the integrator. It assumes a horizontal,
//! uniform, frictionless pipe, isothermal acoustics without convection and
//! fixed incoming characteristics. It cannot certify boundary or network
//! behavior, reflections, cumulative overshoot or a fitted step of another size.

use std::f64::consts::SQRT_2;

use super::{FRONT_MIN_CHANGE, IMPLICIT_WEIGHT};
use crate::{elements::pipe::cross_section, transient::PipePointState};

// Experimental range budget fixed in validation/front90/protocol.md.
const EXCURSION_FRACTION: f64 = 0.05;

/// Uniform geometry and nominal TR-BDF2 step. Use the actual cell length.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub diameter_m: f64,
    pub cell_m: f64,
    pub speed_m_s: f64,
    pub step_s: f64,
}

/// Input or scalar-stage failure. No conclusion can be drawn on refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("invalid front geometry, profile or numerical range")]
    Invalid,
    #[error("nominal TR-BDF2 stage does not clear the inverse Courant floor")]
    InverseCourant,
}

/// Predicted departure from one characteristic's current range, in pressure units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Excursion {
    pub range_pa: f64,
    pub above_pa: f64,
    pub below_pa: f64,
}

/// Both signs are relative to the stored pipe orientation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forecast {
    pub forward: Excursion,
    pub backward: Excursion,
    pub mean_pressure_pa_abs: f64,
}

impl Forecast {
    /// Flag a predicted excursion above 5% of a significant component's range.
    /// The budget is an experimental screen, independent of production smoothing.
    pub fn at_risk(&self) -> bool {
        [self.forward, self.backward].into_iter().any(|e| {
            e.range_pa > FRONT_MIN_CHANGE * self.mean_pressure_pa_abs
                && e.above_pa.max(e.below_pa) > EXCURSION_FRACTION * e.range_pa
        })
    }
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.
}

impl Screen {
    /// Subtract the pre-jump reference at matching mesh points in storage
    /// order. Only pressure and signed mass flow enter the decomposition.
    pub fn assess(
        self,
        current: &[PipePointState],
        reference: &[PipePointState],
    ) -> Result<Forecast, Refusal> {
        if current.len() < 2
            || current.len() != reference.len()
            || ![self.cell_m, self.diameter_m, self.speed_m_s, self.step_s]
                .into_iter()
                .all(positive)
        {
            return Err(Refusal::Invalid);
        }
        let impedance = self.speed_m_s / cross_section(self.diameter_m);
        let stage = IMPLICIT_WEIGHT * self.step_s * self.speed_m_s / self.cell_m;
        if !positive(impedance) || !positive(stage) {
            return Err(Refusal::Invalid);
        }
        if stage <= 0.5 {
            return Err(Refusal::InverseCourant);
        }
        let mut sum = 0.;
        for (now, before) in current.iter().zip(reference) {
            if !positive(now.pressure_pa_abs) || !positive(before.pressure_pa_abs) {
                return Err(Refusal::Invalid);
            }
            sum += now.pressure_pa_abs;
        }
        if !sum.is_finite() {
            return Err(Refusal::Invalid);
        }
        let wave = |sign: f64| {
            current.iter().zip(reference).map(move |(now, before)| {
                let dp = now.pressure_pa_abs - before.pressure_pa_abs;
                let dq = now.mass_flow_kg_s - before.mass_flow_kg_s;
                0.5 * (dp + sign * impedance * dq)
            })
        };
        Ok(Forecast {
            forward: sweep(wave(1.), stage)?,
            backward: sweep(wave(-1.).rev(), stage)?,
            mean_pressure_pa_abs: sum / current.len() as f64,
        })
    }
}

// Apply E (implicit Euler over one stage duration) twice along the pipe.
// R_TR = E² + √2 (E² - E), holding the incoming value fixed. Each sweep
// needs only the previous point, so both can advance in a single pass.
fn sweep(mut wave: impl Iterator<Item = f64>, stage: f64) -> Result<Excursion, Refusal> {
    let first = wave.next().ok_or(Refusal::Invalid)?;
    let (mut lo, mut hi, mut next_lo, mut next_hi) = (first, first, first, first);
    let (mut previous, mut e, mut ee) = (first, first, first);
    for value in wave {
        let next_e = e + (0.5 * (previous + value) - e) / (stage + 0.5);
        ee += (0.5 * (e + next_e) - ee) / (stage + 0.5);
        e = next_e;
        previous = value;
        let predicted = ee + SQRT_2 * (ee - e);
        if !predicted.is_finite() {
            return Err(Refusal::Invalid);
        }
        lo = lo.min(value);
        hi = hi.max(value);
        next_lo = next_lo.min(predicted);
        next_hi = next_hi.max(predicted);
    }
    let range_pa = hi - lo;
    let above_pa = (next_hi - hi).max(0.);
    let below_pa = (lo - next_lo).max(0.);
    if ![range_pa, above_pa, below_pa]
        .into_iter()
        .all(f64::is_finite)
    {
        return Err(Refusal::Invalid);
    }
    Ok(Excursion {
        range_pa,
        above_pa,
        below_pa,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transient::integrator::INITIAL_BDF_WEIGHT;

    #[test]
    fn two_euler_sweeps_match_the_trapezoid_and_bdf_stages() {
        for u in [
            [3.0_f64, -2., 1., 1., 1., 4., -1.],
            [4., -2., -2., -2., -2., -2., -2.],
            [-2., 4., 4., 4., 4., 4., 4.],
        ] {
            for s in [0.50001, 0.8, 1., 3., 12.] {
                let (mut middle, mut end) = (u[0], u[0]);
                let (mut lo, mut hi) = (end, end);
                for pair in u.windows(2) {
                    let mean = 0.5 * (pair[0] + pair[1]);
                    let mid = (mean - s * (pair[1] - pair[0]) + (s - 0.5) * middle) / (s + 0.5);
                    let rhs = (1. - INITIAL_BDF_WEIGHT) * 0.5 * (middle + mid)
                        + INITIAL_BDF_WEIGHT * mean;
                    end = (rhs + (s - 0.5) * end) / (s + 0.5);
                    middle = mid;
                    lo = lo.min(end);
                    hi = hi.max(end);
                }
                let e = sweep(u.into_iter(), s).unwrap();
                assert_eq!(e.range_pa, 6.);
                assert!((e.above_pa - (hi - 4.).max(0.)).abs() < 1e-13);
                assert!((e.below_pa - (-2. - lo).max(0.)).abs() < 1e-13);
            }
        }
    }

    fn rest() -> PipePointState {
        PipePointState {
            pressure_pa_abs: 5e6,
            mass_flow_kg_s: 0.,
            density_kg_m3: 30.,
        }
    }

    const SCREEN: Screen = Screen {
        diameter_m: 0.5,
        cell_m: 50.,
        speed_m_s: 400.,
        step_s: 0.25,
    };

    #[test]
    fn one_way_step_has_no_cell_cutoff_and_is_invariant_to_orientation() {
        for n in [1, 2, 19, 20, 21, 22, 120] {
            let before = vec![rest(); n + 1];
            let mut now = before.clone();
            assert!(!SCREEN.assess(&now, &before).unwrap().at_risk());
            now[0].pressure_pa_abs += 1000.;
            now[0].mass_flow_kg_s = 1000. * cross_section(0.5) / SCREEN.speed_m_s;
            let right = SCREEN.assess(&now, &before).unwrap();
            assert!(right.at_risk());
            assert!(right.forward.above_pa > 50.);
            assert!(right.backward.range_pa < 1e-10);
            now.reverse();
            now[n].mass_flow_kg_s *= -1.;
            let left = SCREEN.assess(&now, &before).unwrap();
            assert_eq!(right.forward, left.backward);
            assert_eq!(right.backward, left.forward);
            now[n].pressure_pa_abs -= 999.;
            now[n].mass_flow_kg_s *= 0.001;
            assert!(!SCREEN.assess(&now, &before).unwrap().at_risk());
        }
    }

    #[test]
    fn invalid_inputs_and_inadmissible_courant_are_not_safe_forecasts() {
        let before = [rest(), rest()];
        let assess = |screen: Screen| screen.assess(&before, &before);
        assert_eq!(SCREEN.assess(&before, &before[..1]), Err(Refusal::Invalid));
        assert_eq!(
            assess(Screen {
                cell_m: 0.,
                ..SCREEN
            }),
            Err(Refusal::Invalid)
        );
        assert_eq!(
            assess(Screen {
                step_s: 0.125,
                ..SCREEN
            }),
            Err(Refusal::InverseCourant)
        );
        for index in 0..2 {
            let mut now = before;
            now[index].mass_flow_kg_s = f64::NAN;
            assert_eq!(SCREEN.assess(&now, &before), Err(Refusal::Invalid));
        }
    }
}
