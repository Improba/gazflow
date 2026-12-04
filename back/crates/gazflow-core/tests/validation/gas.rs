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
    mole_fractions: Option<BTreeMap<String, f64>>,
}
#[derive(Deserialize)]
struct Point {
    id: String,
    pressure_pa_abs: f64,
    outlet_pressure_pa_abs: Option<f64>,
    temperature_k: f64,
    mole_fractions: Option<BTreeMap<String, f64>>,
}

// The neutral CoolProp fixtures use chemical formulae. GERG fixtures name components.
fn component(name: &str) -> Result<Component, serde_json::Error> {
    match name {
        "CH4" => Ok(Component::Methane),
        "H2" => Ok(Component::Hydrogen),
        "N2" => Ok(Component::Nitrogen),
        "CO2" => Ok(Component::CarbonDioxide),
        "C2H6" => Ok(Component::Ethane),
        _ => serde_json::from_value(Value::String(name.to_owned())),
    }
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
            let parts = fractions
                .iter()
                .map(|(name, x)| Ok((component(name)?, *x)))
                .collect::<Result<Vec<_>, serde_json::Error>>()?;
            let composition = Composition::from_components(parts)?;
            let temperature = Temperature::from_kelvin(p.temperature_k)?;
            let s = Gerg2008.evaluate(
                Pressure::from_pascals(p.pressure_pa_abs)?,
                temperature,
                &composition,
            )?;
            let mut values = serde_json::to_value(s.values)?;
            values["drho_dp_kg_m3_pa"] = json!(s.density_gradient.pressure);
            values["drho_dt_kg_m3_k"] = json!(s.density_gradient.temperature);
            if let Some(outlet) = p.outlet_pressure_pa_abs {
                let t_out = gazflow_core::thermal::enthalpy::temperature_at_enthalpy(
                    &Gerg2008,
                    &composition,
                    Pressure::from_pascals(outlet)?,
                    s.values.enthalpy_j_kg,
                    temperature,
                )?;
                values["isenthalpic_outlet_temperature_k"] = json!(t_out.kelvin());
                values["isenthalpic_temperature_change_k"] =
                    json!(t_out.kelvin() - temperature.kelvin());
            }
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
