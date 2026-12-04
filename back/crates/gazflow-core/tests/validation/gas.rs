//! Evaluate a neutral gas case directly from its inputs, without reading the oracle values.
use super::Case;
use gazflow_core::gas::composition::{Component, Composition};
use gazflow_core::gas::eos::{Eos, Gerg2008};
use gazflow_core::gas::transport::ViscosityModel;
use gazflow_core::units::{Pressure, Temperature};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct GasInput {
    gas: Gas,
    points: Vec<Point>,
}
#[derive(Deserialize)]
struct Gas {
    mole_fractions: Option<BTreeMap<Component, f64>>,
}
#[derive(Deserialize)]
struct Point {
    id: String,
    pressure_pa_abs: f64,
    temperature_k: f64,
    mole_fractions: Option<BTreeMap<Component, f64>>,
}

pub(super) fn evaluate(case: &Case) -> Result<Value, String> {
    let inputs: GasInput = serde_json::from_value(case.input.clone()).map_err(|e| e.to_string())?;
    let transport = case
        .comparisons
        .iter()
        .any(|c| c.path.ends_with("/dynamic_viscosity_pa_s"));
    let mut points = BTreeMap::new();
    for p in inputs.points {
        let eval = || -> Result<Value, Box<dyn std::error::Error>> {
            let fractions = p
                .mole_fractions
                .as_ref()
                .or(inputs.gas.mole_fractions.as_ref())
                .ok_or("composition required")?;
            let composition =
                Composition::from_components(fractions.iter().map(|(k, x)| (*k, *x)))?;
            let temperature = Temperature::from_kelvin(p.temperature_k)?;
            let s = Gerg2008.evaluate(
                Pressure::from_pascals(p.pressure_pa_abs)?,
                temperature,
                &composition,
            )?;
            let mut values = serde_json::to_value(s.values)?;
            values["drho_dp_kg_m3_pa"] = json!(s.density_gradient.pressure);
            values["drho_dt_kg_m3_k"] = json!(s.density_gradient.temperature);
            if transport {
                values["dynamic_viscosity_pa_s"] =
                    json!(ViscosityModel::from_composition(&composition).evaluate(
                        temperature,
                        s.values.density_kg_m3,
                        &composition
                    )?);
            }
            Ok(values)
        };
        let row = eval().map_err(|e| format!("{}: {e}", p.id))?;
        if points.insert(p.id.clone(), row).is_some() {
            return Err(format!("duplicate point {}", p.id));
        }
    }
    Ok(json!({"points":points}))
}
