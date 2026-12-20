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
    // Colebrook (1939), DOI 10.1680/ijoti.1939.13150, equation in x = 1/√λ.
    // A bitwise fixed point repeats exactly for scalar arithmetic. Equal primal
    // values do not imply equal derivatives, so always propagate all five dual steps.
    let a = roughness / R::from_f64(3.7);
    let b = R::from_f64(2.51) / re;
    let c = R::from_f64(2.0 / LN_10);
    let mut x = hofer_inverse_sqrt(re, roughness);
    for _ in 0..5 {
        let argument = a + b * x;
        let next = x - (x + c * argument.ln()) / (R::from_f64(1.0) + c * b / argument);
        if R::DERIVATIVE_ORDER == 0 && next.value().to_bits() == x.value().to_bits() {
            break;
        }
        x = next;
    }
    x.powi(-2)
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

    #[test]
    fn scalar_colebrook_matches_five_unconditional_steps_bit_for_bit() {
        for roughness in [0., 1e-10, 1e-6, 0.00015, 0.01, 0.1, 0.9] {
            for i in 0..=512 {
                let re = 2000.0 * 10_f64.powf(f64::from(i) / 64.0);
                let full = colebrook(Dual::<2>::variable(re, 0), Dual::variable(roughness, 1));
                assert_eq!(colebrook(re, roughness).to_bits(), full.value().to_bits());
                assert!(full.gradient().iter().all(|v| v.is_finite()));
            }
        }
    }
}
