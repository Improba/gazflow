//! Single-phase inversion of mass-specific enthalpy at fixed pressure and composition.

use crate::{
    gas::{composition::Composition, eos::Eos},
    units::{Pressure, Temperature},
};

pub(super) fn caloric_state(
    eos: &dyn Eos,
    mix: &Composition,
    pressure: Pressure,
    temperature: Temperature,
) -> Result<(f64, f64), String> {
    let point = eos
        .evaluate(pressure, temperature, mix)
        .map_err(|why| why.to_string())?
        .values;
    if !point.enthalpy_j_kg.is_finite() || !(point.cp_j_kg_k.is_finite() && point.cp_j_kg_k > 0.0) {
        return Err("caloric inversion requires finite enthalpy and positive heat capacity".into());
    }
    Ok((point.enthalpy_j_kg, point.cp_j_kg_k))
}

/// Finds the temperature at fixed absolute pressure, composition and specific enthalpy.
///
/// Newton uses the EOS heat capacity at constant pressure. The damped step keeps the
/// temperature positive and reduces the enthalpy residual within the EOS domain.
pub fn temperature_at_enthalpy(
    eos: &dyn Eos,
    mix: &Composition,
    pressure: Pressure,
    target_h_j_kg: f64,
    guess: Temperature,
) -> Result<Temperature, String> {
    if !target_h_j_kg.is_finite() {
        return Err("finite target enthalpy required".into());
    }
    let mut temperature = guess;
    let (mut h, mut cp) = caloric_state(eos, mix, pressure, temperature)?;
    for _ in 0..48 {
        let residual = h - target_h_j_kg;
        let tolerance = 1e-8 + 4.0 * f64::EPSILON * h.abs().max(target_h_j_kg.abs());
        if residual.abs() <= tolerance {
            return Ok(temperature);
        }
        let current = temperature.kelvin();
        let delta = (-residual / cp).clamp(-0.5 * current, current);
        let mut damping = 1.0;
        let mut next = None;
        for _ in 0..24 {
            if let Ok(candidate) = Temperature::from_kelvin(current + damping * delta)
                && let Ok((candidate_h, candidate_cp)) =
                    caloric_state(eos, mix, pressure, candidate)
                && (candidate_h - target_h_j_kg).abs() < residual.abs()
            {
                next = Some((candidate, candidate_h, candidate_cp));
                break;
            }
            damping *= 0.5;
        }
        (temperature, h, cp) = next.ok_or_else(|| {
            format!("enthalpy inversion stalled at {current} K with residual {residual} J/kg")
        })?;
    }
    Err(format!(
        "enthalpy inversion did not converge: residual {} J/kg",
        h - target_h_j_kg
    ))
}
