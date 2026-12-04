//! Neutral hydraulic inputs feed the production stationary entry point; no fixture outputs enter it.
use super::Case;
use gazflow_core::elements::friction::PipeFriction;
use gazflow_core::gas::composition::Composition;
use gazflow_core::gas::eos::IdealGas;
use gazflow_core::network::{Network, SimulationConditions};
use gazflow_core::options::{EosModel, FrictionLaw, ModelOptions, SolverOptions};
use gazflow_core::result::{EosEvaluation, Fingerprint, ModelStamp};
use gazflow_core::steady::{SteadyConfig, solve};
use gazflow_core::units::Temperature;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Gas {
    temperature_k: f64,
    specific_gas_constant_j_kg_k: f64,
    dynamic_viscosity_pa_s: Option<f64>,
    cp_over_cv: Option<f64>,
}
#[derive(Deserialize)]
struct Closure {
    friction_law: String,
    darcy_factor: Option<f64>,
    convective_momentum: bool,
    gravity_m_s2: Option<f64>,
}
#[derive(Deserialize)]
struct Input {
    network: Network,
    boundary_conditions: SimulationConditions,
    gas: Gas,
    closure: Closure,
}

pub(super) fn evaluate(case: &Case) -> Result<(Value, u32), String> {
    let input: Input = serde_json::from_value(case.input.clone()).map_err(|e| e.to_string())?;
    if input.closure.convective_momentum || input.closure.gravity_m_s2.is_some_and(|g| g != 9.80665)
    {
        return Err("unsupported validation-case momentum or gravity".into());
    }
    let law = match input.closure.friction_law.as_str() {
        "darcy_constant" => {
            PipeFriction::Constant(input.closure.darcy_factor.ok_or("missing Darcy factor")?)
        }
        "laminar_64_re" => PipeFriction::Dynamic(FrictionLaw::ColebrookWhite),
        "pandapipes_0_12_nikuradse_gas" => PipeFriction::PandapipesNikuradse,
        unsupported => {
            return Err(format!(
                "unsupported hydraulic benchmark friction: {unsupported}"
            ));
        }
    };
    let r = input.gas.specific_gas_constant_j_kg_k;
    // Caloric ratio affects sound speed only in these isothermal, nonconvective cases.
    let gamma = input.gas.cp_over_cv.unwrap_or(1.4);
    let eos = IdealGas::with_specific_gas_constant(gamma * r / (gamma - 1.0), r)
        .map_err(|e| e.to_string())?;
    let t = Temperature::from_kelvin(input.gas.temperature_k).map_err(|e| e.to_string())?;
    // The test gas explicitly supplies R and viscosity. No chemical recipe is inferred.
    let composition = Composition::methane_hydrogen(0.0).map_err(|e| e.to_string())?;
    let mut config = SteadyConfig::new(&eos, &composition, t);
    config.friction = Some(law);
    config.constant_viscosity_pa_s = Some(match (input.gas.dynamic_viscosity_pa_s, law) {
        (Some(mu), _) => mu,
        // Classification quantities are not compared when a fixed Darcy factor is prescribed.
        (None, PipeFriction::Constant(_)) => 1e-5,
        _ => return Err("viscosity required for Reynolds-dependent closure".into()),
    });
    let fingerprint = |name: &str| {
        Fingerprint::from_bytes(
            &serde_json::to_vec(&case.input[name]).expect("JSON encoding of Value"),
        )
    };
    let options = ModelOptions {
        eos: EosModel::IdealGas,
        ..Default::default()
    };
    let stamp = ModelStamp::new(
        options,
        SolverOptions::default(),
        fingerprint("network"),
        fingerprint("boundary_conditions"),
        EosEvaluation::Direct,
    )
    .map_err(|e| e.to_string())?;
    let answer = solve(
        &input.network,
        &input.boundary_conditions,
        &config,
        None,
        stamp,
    )
    .map_err(|e| e.to_string())?;
    let values = answer.values();
    let mut nodes = serde_json::Map::new();
    for (id, p) in &values.pressure_pa_abs {
        nodes.insert(id.clone(), json!({"pressure_pa_abs":p}));
    }
    let mut edges = serde_json::Map::new();
    for (id, q) in &values.mass_flow_kg_s {
        edges.insert(id.clone(), json!({"mass_flow_kg_s":q}));
    }
    Ok((
        json!({"nodes":nodes,"edges":edges}),
        answer.report().iterations,
    ))
}
