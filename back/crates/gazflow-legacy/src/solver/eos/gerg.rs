//! Adaptateur de la composition historique vers l'EOS de gaz du noyau.

use std::cell::Cell;

use gazflow_core::gas::eos::{Eos, EosError, EosState, Gerg2008};
use gazflow_core::units::{Pressure, Temperature};

use super::super::gas_properties::{GasComposition, STANDARD_PRESSURE_BAR, STANDARD_TEMPERATURE_K};

type CachedEosPoint = (GasComposition, f64, f64, EosState);

thread_local! {
    static REFERENCE_POINT: Cell<Option<CachedEosPoint>> = const { Cell::new(None) };
    static LAST_LINE_POINT: Cell<Option<CachedEosPoint>> = const { Cell::new(None) };
}

pub(crate) fn evaluate(
    composition: GasComposition,
    pressure_bar: f64,
    temperature_k: f64,
) -> Result<EosState, EosError> {
    // The hydraulic laws reuse the reference density and the last exact line state.
    let cache = if pressure_bar == STANDARD_PRESSURE_BAR && temperature_k == STANDARD_TEMPERATURE_K
    {
        &REFERENCE_POINT
    } else {
        &LAST_LINE_POINT
    };
    cache.with(|last| {
        if let Some((gas, p, t, state)) = last.get()
            && gas == composition
            && p == pressure_bar
            && t == temperature_k
        {
            return Ok(state);
        }
        let state = evaluate_direct(composition, pressure_bar, temperature_k)?;
        last.set(Some((composition, pressure_bar, temperature_k, state)));
        Ok(state)
    })
}

fn evaluate_direct(
    composition: GasComposition,
    pressure_bar: f64,
    temperature_k: f64,
) -> Result<EosState, EosError> {
    let composition = composition
        .checked_composition()
        .map_err(|_| EosError::InvalidParameter("composition"))?;
    let pressure = Pressure::from_bar_abs(pressure_bar)
        .map_err(|_| EosError::InvalidParameter("absolute pressure"))?;
    let temperature = Temperature::from_kelvin(temperature_k)
        .map_err(|_| EosError::InvalidParameter("absolute temperature"))?;
    Gerg2008.evaluate(pressure, temperature, &composition)
}

/// Facteur Z calculé par le noyau. Renvoie `None` si l'état est invalide.
pub fn compressibility_gerg2008(
    composition: GasComposition,
    pressure_bar: f64,
    temperature_k: f64,
) -> Option<f64> {
    evaluate(composition, pressure_bar, temperature_k)
        .ok()
        .map(|state| state.values.compressibility)
}
