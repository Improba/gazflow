//! Small pressure step in the two branched air rigs of Yoshioka and Morikawa.
//! Isothermal surrogate at prescribed wave speed. See E06/ondes45/moteur.

use std::{error::Error, f64::consts::PI};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{TransientConfig, TransientStepper, initial_state},
    units::Temperature,
};
use serde_json::json;

const L: f64 = 0.15;
const D: f64 = 0.005;
const C: f64 = 343.0;
const T: f64 = 293.15;
const AMBIENT: f64 = 101_325.0;
const STEP: f64 = 980.665;

fn run(m: usize, n: usize, viscous: bool) -> Result<(), Box<dyn Error>> {
    let pipe = |id: &str, from: &str, to: &str, length: f64| {
        json!({"kind":"pipe","id":id,"from":from,"to":to,"length_m":length,
               "diameter_m":D,"roughness_m":0.0})
    };
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"p1","kind":"entry","elevation_m":0.0},
            {"id":"j","kind":"interior","elevation_m":0.0},
            {"id":"p2","kind":"exit","elevation_m":0.0},
            {"id":"p3","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            pipe("trunk", "p1", "j", L),
            pipe("b2", "j", "p2", m as f64 * L),
            pipe("b3", "j", "p3", L)
        ]
    }))?;
    let boundary = |pressure: f64| {
        serde_json::from_value::<SimulationConditions>(json!({
            "pressure_pa_abs":{"p1":pressure},
            "mass_injection_kg_s":{"p2":0.0,"p3":0.0}
        }))
    };
    let initial = boundary(AMBIENT + STEP)?;
    let imposed = boundary(AMBIENT)?;
    let r = C * C / T;
    let eos = IdealGas::with_specific_gas_constant(3.5 * r, r)?;
    let gas =
        Composition::from_components([(Component::Nitrogen, 0.79), (Component::Oxygen, 0.21)])?;
    let mut hydraulic = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(T)?);
    if viscous {
        // Match the reference kinematic viscosity at the surrogate's ambient density.
        hydraulic.constant_viscosity_pa_s = Some(15e-6 * AMBIENT / C.powi(2));
    } else {
        hydraulic.friction = Some(PipeFriction::Frictionless);
    }
    hydraulic.max_cell_length_m = Some(L / n as f64);
    let config = TransientConfig::new(hydraulic);
    let dt = 2.0 * L / (C * n as f64);
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                min_seconds: dt,
                max_seconds: dt,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network)?),
        Fingerprint::from_bytes(&serde_json::to_vec(&[&initial, &imposed])?),
        EosEvaluation::Direct,
    )?;
    let steady = solve(&network, &initial, &config.hydraulic, None, stamp.clone())?;
    let mut state = initial_state(&network, &config, &steady)?;
    for (id, count) in [("trunk", n), ("b2", m * n), ("b3", n)] {
        assert_eq!(state.pipes[id].len(), count + 1);
    }
    let area = PI * D * D / 4.0;
    let stock = state.linepack_kg(&network).ok_or("Missing initial stock")?;
    let mut stepper = TransientStepper::new(&network, &config);
    for i in 0..=28 * n {
        if i > 0 {
            let accepted = stepper
                .tr_bdf2(&imposed, &imposed, &state, dt, stamp.clone())
                .map_err(|e| format!("step {i}: {e}"))?;
            state = accepted.values().state.clone();
        }
        let mach = state
            .pipes
            .values()
            .flatten()
            .map(|p| p.mass_flow_kg_s.abs() / (p.density_kg_m3 * area * C))
            .fold(0.0_f64, f64::max);
        let residual = state.cumulative_balance_error_kg / stock;
        let p2 = state.pressure_pa_abs["p2"];
        let p3 = state.pressure_pa_abs["p3"];
        println!("{m},{n},{i},{p2},{p3},{mach},{residual}");
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let viscous = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => false,
        [arg] if arg == "--visqueux" => true,
        _ => return Err("Usage: ondes45 [--visqueux]".into()),
    };
    println!("m,n,step,p2_pa_abs,p3_pa_abs,max_mach,balance_over_stock");
    let mut failed = false;
    for m in [1, 2] {
        for n in [8, 16, 32] {
            if let Err(e) = run(m, n, viscous) {
                eprintln!("m={m}, N={n}: {e}");
                failed = true;
            }
        }
    }
    if failed {
        return Err("Incomplete runs".into());
    }
    Ok(())
}
