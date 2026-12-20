//! Isolated, ideal-gas vessel. JSON schedule on stdin, state at each end on stdout.
use std::{error::Error, io};

use gazflow_core::blowdown::{Blowdown, IsothermalBlowdown, Segment};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Study {
    thermal: Thermal,
    volume_m3: f64,
    gas_constant_j_kg_k: f64,
    gamma: f64,
    pressure_pa_abs: f64,
    temperature_k: f64,
    max_step_s: f64,
    segments: Vec<Interval>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Interval {
    until_s: f64,
    area_start_m2: f64,
    area_end_m2: f64,
    back_pressure_pa_abs: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Thermal {
    Adiabatic,
    Isothermal,
}

enum Vessel {
    Insulated(Blowdown),
    ConstantTemperature(IsothermalBlowdown),
}

fn main() -> Result<(), Box<dyn Error>> {
    let study: Study = serde_json::from_reader(io::stdin().lock())?;
    if study.segments.is_empty() {
        return Err("at least one interval required".into());
    }
    if !study.max_step_s.is_finite() || study.max_step_s <= 0.0 {
        return Err("invalid max_step_s".into());
    }
    let (mut vessel, model) = match study.thermal {
        Thermal::Adiabatic => (
            Vessel::Insulated(Blowdown::new(
                study.volume_m3,
                study.gas_constant_j_kg_k,
                study.gamma,
                study.pressure_pa_abs,
                study.temperature_k,
            )?),
            "ideal-adiabatic-vessel/v1",
        ),
        Thermal::Isothermal => (
            Vessel::ConstantTemperature(IsothermalBlowdown::new(
                study.volume_m3,
                study.gas_constant_j_kg_k,
                study.gamma,
                study.pressure_pa_abs,
                study.temperature_k,
            )?),
            "ideal-isothermal-vessel/v1",
        ),
    };
    let mut start = 0.0;
    let mut states = Vec::with_capacity(study.segments.len());
    for interval in study.segments {
        let step = Segment {
            duration_s: interval.until_s - start,
            area_start_m2: interval.area_start_m2,
            area_end_m2: interval.area_end_m2,
            back_pressure_pa_abs: interval.back_pressure_pa_abs,
        };
        let (state, mass, energy, heat, sonic, equal) = match &mut vessel {
            Vessel::Insulated(tank) => {
                let r = tank.advance(step, study.max_step_s)?;
                (
                    r.state,
                    r.discharged_mass_kg,
                    r.discharged_energy_j,
                    0.,
                    r.sonic_end_s,
                    r.equalization_s,
                )
            }
            Vessel::ConstantTemperature(tank) => {
                let r = tank.advance(step)?;
                (
                    r.state,
                    r.discharged_mass_kg,
                    r.discharged_energy_j,
                    r.wall_heat_j,
                    r.sonic_end_s,
                    r.equalization_s,
                )
            }
        };
        states.push(json!({
            "time_s": interval.until_s,
            "pressure_pa_abs": state.pressure_pa_abs,
            "temperature_k": state.temperature_k,
            "mass_kg": state.mass_kg,
            "internal_energy_j": state.internal_energy_j,
            "discharged_mass_kg": mass,
            "discharged_energy_j": energy,
            "wall_heat_j": heat,
            "sonic_end_s": sonic.map(|t| start + t),
            "equalization_s": equal.map(|t| start + t),
        }));
        start = interval.until_s;
    }
    serde_json::to_writer(
        io::stdout().lock(),
        &json!({
            "model": model,
            "states": states,
        }),
    )?;
    Ok(())
}
