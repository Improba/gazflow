//! Darcy friction in the regular form λ |ṁ|.

use std::f64::consts::{LN_10, PI};

use serde::Serialize;
use thiserror::Error;

use crate::options::FrictionLaw;
use crate::real::Real;

/// Friction closure selected for a conduit cell.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PipeFriction {
    /// Physical Darcy model, with the L4 laminar and transitional regimes.
    Dynamic(FrictionLaw),
    /// Fixed Darcy factor for closed-form verification and reproduction of published cases.
    Constant(f64),
    /// Explicit inviscid limit for acoustic and analytical reference cases.
    Frictionless,
    /// pandapipes 0.12.0 gas comparison law: laminar term plus fully rough term.
    PandapipesNikuradse,
}

/// Invalid input to the friction closure.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum FrictionError {
    #[error("invalid friction parameter: {0}")]
    InvalidParameter(&'static str),
    #[error("nonfinite Darcy flow weight")]
    InvalidWeight,
}

// Plan noyau v2 §4.2 (uses the C² raccord required in L4).
const LAMINAR_END: f64 = 2000.0;
const TURBULENT_START: f64 = 4000.0;

/// Actual Reynolds number for a circular conduit at the supplied viscosity.
pub fn reynolds<R: Real>(mass_flow_kg_s: R, diameter_m: f64, viscosity_pa_s: R) -> R {
    R::from_f64(4.0 / (PI * diameter_m)) * mass_flow_kg_s.abs() / viscosity_pa_s
}

/// Returns the product λ |ṁ| in kg/s, before applying conduit efficiency.
///
/// At zero flow, the physical models return the finite laminar limit 16πDμ.
pub fn darcy_mass_weight<R: Real>(
    mass_flow_kg_s: R,
    diameter_m: f64,
    roughness_m: f64,
    viscosity_pa_s: R,
    law: PipeFriction,
) -> Result<R, FrictionError> {
    darcy_mass_weight_with_roughness(
        mass_flow_kg_s,
        diameter_m,
        R::from_f64(roughness_m),
        viscosity_pa_s,
        law,
    )
}

pub(super) fn darcy_mass_weight_with_roughness<R: Real>(
    mass_flow_kg_s: R,
    diameter_m: f64,
    roughness_m: R,
    viscosity_pa_s: R,
    law: PipeFriction,
) -> Result<R, FrictionError> {
    for (parameter, value) in [
        ("diameter_m", diameter_m),
        ("viscosity_pa_s", viscosity_pa_s.value()),
    ] {
        if !value.is_finite() || value <= 0.0 {
            return Err(FrictionError::InvalidParameter(parameter));
        }
    }
    let relative_roughness = roughness_m / R::from_f64(diameter_m);
    if !(0.0..1.0).contains(&relative_roughness.value()) {
        return Err(FrictionError::InvalidParameter("roughness_m"));
    }
    if !mass_flow_kg_s.value().is_finite() {
        return Err(FrictionError::InvalidParameter("mass_flow_kg_s"));
    }
    let abs_flow = mass_flow_kg_s.abs();
    let laminar = R::from_f64(16.0 * PI * diameter_m) * viscosity_pa_s;
    if !laminar.value().is_finite() {
        return Err(FrictionError::InvalidWeight);
    }
    let weight = match law {
        PipeFriction::Frictionless => R::from_f64(0.0),
        PipeFriction::Constant(lambda) => {
            if !lambda.is_finite() || lambda <= 0.0 {
                return Err(FrictionError::InvalidParameter("constant Darcy factor"));
            }
            R::from_f64(lambda) * abs_flow
        }
        PipeFriction::PandapipesNikuradse => {
            // pandapipes v0.12.0, derivative_toolbox.py, calc_lambda_nikuradse_comp_np.
            let rough_term =
                (R::from_f64(-2.0) * relative_roughness.log10() + R::from_f64(1.14)).powi(-2);
            laminar + rough_term * abs_flow
        }
        PipeFriction::Dynamic(law) => {
            let re = reynolds(mass_flow_kg_s, diameter_m, viscosity_pa_s);
            if re.value() <= LAMINAR_END {
                return Ok(laminar);
            }
            let lambda = match law {
                FrictionLaw::ColebrookWhite => colebrook(re, relative_roughness),
                FrictionLaw::Hofer => hofer(re, relative_roughness),
                FrictionLaw::Nikuradse => fully_rough(relative_roughness)?,
            };
            let turbulent = lambda * abs_flow;
            if re.value() >= TURBULENT_START {
                turbulent
            } else {
                let t =
                    (re - R::from_f64(LAMINAR_END)) / R::from_f64(TURBULENT_START - LAMINAR_END);
                // Quintic interpolant with value, slope and curvature matched at both ends.
                let blend = t.powi(3)
                    * (R::from_f64(10.0) + t * (R::from_f64(-15.0) + R::from_f64(6.0) * t));
                laminar + blend * (turbulent - laminar)
            }
        }
    };
    if weight.value().is_finite() {
        Ok(weight)
    } else {
        Err(FrictionError::InvalidWeight)
    }
}

fn colebrook<R: Real>(re: R, roughness: R) -> R {
    colebrook_updates(re, roughness).0
}

// Colebrook (1939), DOI 10.1680/ijoti.1939.13150, equation in x = 1/√λ.
// A fixed primal can still have a changing derivative. Only stop when
// the whole state repeats under this same, deterministic Newton map.
#[inline]
fn colebrook_updates<R: Real>(re: R, roughness: R) -> (R, usize) {
    let a = roughness / R::from_f64(3.7);
    let b = R::from_f64(2.51) / re;
    let c = R::from_f64(2.0 / LN_10);
    let mut x = hofer_inverse_sqrt(re, roughness);
    for iteration in 1..=5 {
        let argument = a + b * x;
        let next = x - (x + c * argument.ln()) / (R::from_f64(1.0) + c * b / argument);
        if iteration < 5 && next.same_iteration_state(x) {
            return (next.powi(-2), iteration);
        }
        x = next;
    }
    (x.powi(-2), 5)
}

fn hofer<R: Real>(re: R, roughness: R) -> R {
    hofer_inverse_sqrt(re, roughness).powi(-2)
}

fn hofer_inverse_sqrt<R: Real>(re: R, roughness: R) -> R {
    // Hofer (1973), as transcribed by Pambour et al. (2016), Eq. 8.
    let arg = R::from_f64(4.518 / LN_10) * (re / R::from_f64(7.0)).ln() / re
        + roughness / R::from_f64(3.71);
    R::from_f64(-2.0 / LN_10) * arg.ln()
}

fn fully_rough<R: Real>(relative_roughness: R) -> Result<R, FrictionError> {
    if relative_roughness.value() == 0.0 {
        return Err(FrictionError::InvalidParameter(
            "positive roughness required by the fully rough law",
        ));
    }
    // Fully rough limit of Colebrook.
    Ok((R::from_f64(-2.0) * (relative_roughness / R::from_f64(3.7)).log10()).powi(-2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::real::Dual;

    fn five_steps<const N: usize>(re: Dual<N>, roughness: Dual<N>) -> Dual<N> {
        let a = roughness / Dual::from_f64(3.7);
        let b = Dual::from_f64(2.51) / re;
        let c = Dual::from_f64(2.0 / LN_10);
        let mut x = hofer_inverse_sqrt(re, roughness);
        for _ in 0..5 {
            let argument = a + b * x;
            x = x - (x + c * argument.ln()) / (Dual::from_f64(1.0) + c * b / argument);
        }
        x.powi(-2)
    }

    #[test]
    fn equal_primal_is_insufficient_and_signed_zeros_are_distinct() {
        let a = Dual::<4>::variable(1., 0);
        let b = Dual::<4>::variable(1., 3);
        assert!(a.same_iteration_state(a));
        assert!(!a.same_iteration_state(b));
        assert!(!0.0.same_iteration_state(-0.0));
        assert!(!Dual::<4>::from_f64(1.).same_iteration_state(-Dual::from_f64(-1.)));
        assert!(
            !crate::real::Dual2::<2>::from_f64(1.)
                .same_iteration_state(crate::real::Dual2::from_f64(1.))
        );
    }

    #[test]
    fn colebrook_matches_five_unconditional_steps_and_implicit_slopes() {
        let mut counts = [0_usize; 5];
        let mut max_relative: f64 = 0.;
        for r in [0., 1e-10, 1e-6, 0.00015, 0.01, 0.1, 0.9] {
            for i in 0..=512 {
                let re = 2000.0 * 10_f64.powf(f64::from(i) / 64.0);
                let reynolds = Dual::<4>::variable(re, 0);
                let roughness = Dual::variable(r, 3);
                let full = five_steps(reynolds, roughness);
                let (fast, iterations) = colebrook_updates(reynolds, roughness);
                counts[iterations - 1] += 1;
                assert_eq!(colebrook(re, r).to_bits(), full.value().to_bits());
                assert_eq!(fast.value().to_bits(), full.value().to_bits());
                assert_eq!(
                    fast.gradient().map(f64::to_bits),
                    full.gradient().map(f64::to_bits)
                );
                // Implicit differentiation of x + c ln(r/3.7 + 2.51 x/Re) = 0.
                let x = fast.value().sqrt().recip();
                let c = 2.0 / LN_10;
                let b = 2.51 / re;
                let scale = 2.0 * c / (x.powi(3) * (r / 3.7 + b * x + c * b));
                for (lane, expected) in [(0, -scale * b * x / re), (3, scale / 3.7)] {
                    let relative = ((fast.gradient()[lane] - expected) / expected).abs();
                    assert!(
                        relative < 1e-12,
                        "Re={re}, r={r}, lane={lane}, error={relative}"
                    );
                    max_relative = max_relative.max(relative);
                }
            }
        }
        assert!(counts[..4].iter().sum::<usize>() > 0);
        println!(
            "Colebrook updates by count {counts:?}, max relative slope error {max_relative:e}"
        );
    }
}
