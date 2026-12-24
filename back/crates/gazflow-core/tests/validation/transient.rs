//! Replays the public 24-hour Cha09 oracle with the production box equations.

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Element, Network, SimulationConditions},
    options::{EosModel, ModelOptions, PipeStorage, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{TransientConfig, TransientStepper, initial_state},
    units::Temperature,
};
use serde_json::{Value, json};

use super::Case;

pub fn evaluate(case: &Case) -> Result<Value, String> {
    let input = &case.input;
    let network: Network = serde_json::from_value(input["network"].clone()).unwrap();
    let mut conditions: SimulationConditions =
        serde_json::from_value(input["boundary_conditions"].clone()).unwrap();
    let gas = &input["gas"];
    let specific = gas["specific_gas_constant_j_kg_k"].as_f64().unwrap();
    let eos = IdealGas::with_specific_gas_constant(3.5 * specific, specific).unwrap();
    let composition = Composition::pure(Component::Methane);
    let temperature = Temperature::from_kelvin(gas["temperature_k"].as_f64().unwrap()).unwrap();
    let mut config = SteadyConfig::new(&eos, &composition, temperature);
    let Element::Pipe {
        diameter_m,
        roughness_m,
        ..
    } = network.elements[0]
    else {
        panic!("Cha09 pipe");
    };
    let lambda = (2.0 * (3.71 * diameter_m.metres() / roughness_m.metres()).log10()).powi(-2);
    config.friction = Some(PipeFriction::Constant(lambda));
    // morgen 1.2 refines to the nominal 20 m/s × 20 s / 0.5 mesh length.
    config.max_cell_length_m = Some(800.0);
    let config = TransientConfig::new(config);
    let network_hash = Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap());
    let stamp = |conditions: &SimulationConditions| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                // The morgen reference is isothermal: the storage law is pinned.
                pipe_storage: PipeStorage::Isothermal,
                ..Default::default()
            },
            SolverOptions::default(),
            network_hash.clone(),
            Fingerprint::from_bytes(&serde_json::to_vec(conditions).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    };
    let stationary = solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&conditions),
    )
    .unwrap();
    let mut state = initial_state(&network, &config, &stationary).unwrap();
    let mut readings = vec![sample(
        0,
        state.pressure_pa_abs["b"],
        stationary.values().net_injection_kg_s["a"],
    )];
    let time = &input["transient"];
    let dt = time["dt_s"].as_u64().unwrap();
    let spacing = time["output_interval_s"].as_u64().unwrap();
    let duration = time["duration_s"].as_u64().unwrap();
    let mut changes = time["steps"].as_array().unwrap().iter().peekable();
    let mut stepper = TransientStepper::new(&network, &config);
    let mut factorizations = 0;
    for k in 1..=duration / dt {
        let t = k * dt;
        if let Some(event) = changes.peek()
            && event["time_s"].as_u64().unwrap() < t
        {
            conditions.mass_injection_kg_s =
                serde_json::from_value(event["mass_injection_kg_s"].clone()).unwrap();
            changes.next();
            stepper.reset_factors();
        }
        let solution = stepper
            .euler(&conditions, &state, dt as f64, stamp(&conditions))
            .map_err(|error| format!("Cha09 à {t} s: {error}"))?;
        let next = solution.values();
        factorizations += next.numeric_factorizations;
        if t % spacing == 0 {
            readings.push(sample(
                t,
                next.state.pressure_pa_abs["b"],
                next.hydraulics.net_injection_kg_s["a"],
            ));
        }
        state = next.state.clone();
    }
    eprintln!(
        "Cha09: {factorizations} factorisations pour {} pas, défaut cumulé signé {:.6e} kg",
        duration / dt,
        state.cumulative_balance_error_kg,
    );
    Ok(json!({"steps":readings}))
}

fn sample(time: u64, pressure_b: f64, flow_a: f64) -> Value {
    json!({"time_s":time,"nodes":{"a":{"mass_injection_kg_s":flow_a},"b":{"pressure_pa_abs":pressure_b}}})
}
