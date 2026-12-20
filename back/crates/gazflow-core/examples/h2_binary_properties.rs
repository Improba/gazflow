//! Evaluate direct GERG gas properties or an ideal isenthalpic limit for the C01 corpus.

use std::{
    error::Error,
    io::{self, BufRead},
};

use gazflow_core::{
    gas::{
        composition::Composition,
        eos::{Eos, Gerg2008, IdealGas},
    },
    units::{Pressure, Temperature},
};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
struct Point {
    id: String,
    pressure_pa_abs: f64,
    temperature_k: f64,
    x_h2: f64,
}

fn ideal_throttle() -> Result<(), Box<dyn Error>> {
    // At fixed composition with constant cp, an isenthalpic pressure drop preserves T.
    let composition = Composition::methane_hydrogen(0.10)?;
    let ideal = IdealGas::new(2200.0)?;
    let temperature = Temperature::from_kelvin(300.0)?;
    let inlet = ideal.evaluate(Pressure::from_pascals(10e6)?, temperature, &composition)?;
    let outlet = ideal.evaluate(Pressure::from_pascals(1e6)?, temperature, &composition)?;
    assert_eq!(inlet.values.enthalpy_j_kg, outlet.values.enthalpy_j_kg);
    assert_eq!(inlet.values.joule_thomson_k_pa, 0.0);
    assert_eq!(outlet.values.joule_thomson_k_pa, 0.0);
    assert!((outlet.values.density_kg_m3 / inlet.values.density_kg_m3 - 0.1).abs() <= 1e-14);
    println!(
        "{}",
        json!({
            "model": "ideal_constant_cp",
            "x_h2": 0.10,
            "inlet_pa_abs": 10e6,
            "outlet_pa_abs": 1e6,
            "temperature_k": 300.0,
            "enthalpy_difference_j_kg": outlet.values.enthalpy_j_kg - inlet.values.enthalpy_j_kg,
            "joule_thomson_k_pa": outlet.values.joule_thomson_k_pa,
            "density_ratio": outlet.values.density_kg_m3 / inlet.values.density_kg_m3
        })
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().nth(1).as_deref() == Some("--ideal-throttle") {
        return ideal_throttle();
    }

    let throttle = std::env::args().nth(1).as_deref() == Some("--joule-thomson");
    for line in io::stdin().lock().lines() {
        let point: Point = serde_json::from_str(&line?)?;
        let state = Gerg2008.evaluate(
            Pressure::from_pascals(point.pressure_pa_abs)?,
            Temperature::from_kelvin(point.temperature_k)?,
            &Composition::methane_hydrogen(point.x_h2)?,
        )?;
        if throttle {
            println!(
                "{}",
                json!({
                    "id": point.id,
                    "joule_thomson_k_mpa": 1e6 * state.values.joule_thomson_k_pa
                })
            );
            continue;
        }
        println!(
            "{}",
            json!({
                "id": point.id,
                "density_kg_m3": state.values.density_kg_m3,
                "speed_of_sound_m_s": state.values.speed_of_sound_m_s
            })
        );
    }
    Ok(())
}
