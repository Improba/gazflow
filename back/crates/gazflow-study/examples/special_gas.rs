//! Evaluate one state supplied as JSON on standard input, with explicit E03 refusals.
use gazflow_core::{
    gas::composition::{Component, Composition},
    units::{Pressure, Temperature},
};
use gazflow_study::special_gas::evaluate;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    components: Vec<(Component, f64)>,
    pressure_pa_abs: Pressure,
    temperature_k: Temperature,
}

fn main() -> Result<(), String> {
    let request: Request =
        serde_json::from_reader(std::io::stdin().lock()).map_err(|e| e.to_string())?;
    let composition =
        Composition::from_components(request.components).map_err(|e| e.to_string())?;
    let result = evaluate(&composition, request.pressure_pa_abs, request.temperature_k)
        .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}
