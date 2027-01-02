//! A modified Newton step can understate a small, resolvable pressure impulse.
use std::f64::consts::FRAC_PI_4;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ModelOptions, PipeStorage, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{NewtonPolicy, TransientConfig, TransientState, TransientStepper},
    units::Temperature,
};
use serde_json::json;

#[test]
fn one_box_pressure_impulse_with_reused_and_fresh_tangents() {
    const LENGTH: f64 = 25.0;
    const DIAMETER: f64 = 0.8;
    const P: f64 = 3e6;
    let (network, rest): (Network, TransientState) = serde_json::from_value(json!([{
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":LENGTH,
             "diameter_m":DIAMETER,"roughness_m":0.0}
        ]
    }, {
        "pressure_pa_abs":{"a":P,"b":P},
        "element_inlet_flow_kg_s":{"p":0.0},
        "pipes":{"p":[
            {"pressure_pa_abs":P,"density_kg_m3":20.0,"mass_flow_kg_s":0.0},
            {"pressure_pa_abs":P,"density_kg_m3":20.0,"mass_flow_kg_s":0.0}
        ]}
    }]))
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let gas = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let mut config = TransientConfig::new(hydraulic);
    let options = SolverOptions::default();
    let h1 = 0.04;
    let h2 = 0.06;
    for offset in [5e-6, -5e-6] {
        let (left, right) = (P + offset, P - offset);
        let boundary: SimulationConditions = serde_json::from_value(json!({
            "pressure_pa_abs":{"a":left,"b":right}
        }))
        .unwrap();
        let stamp = ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                pipe_storage: PipeStorage::Isothermal,
                ..Default::default()
            },
            options,
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&boundary).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();
        // The pressure sum stays constant. Both port flows must have the same
        // increment. Use the actual binary64 pressure difference in the box law.
        let rate = FRAC_PI_4 * DIAMETER.powi(2) * (left - right) / LENGTH;
        assert!(h1 * rate.abs() < options.relative_tolerance);
        assert!(h2 * rate.abs() > options.relative_tolerance);
        for policy in [
            NewtonPolicy::Auto,
            NewtonPolicy::Refine,
            NewtonPolicy::Verify,
        ] {
            config.newton_policy = policy;
            let mut session = TransientStepper::new(&network, &config);
            let first = session.euler(&boundary, &rest, h1, stamp.clone()).unwrap();
            let saved = &first.values().state;
            let warm = session.euler(&boundary, saved, h2, stamp.clone()).unwrap();
            let restart = TransientStepper::new(&network, &config)
                .euler(&boundary, saved, h2, stamp.clone())
                .unwrap();
            for (name, before, result, h) in [
                ("first", &rest, &first, h1),
                ("warm", saved, &warm, h2),
                ("restart", saved, &restart, h2),
            ] {
                let data = result.values();
                assert!(data.linepack_balance_error_kg.abs() <= 1e-12);
                let ports = &data.state.pipes["p"];
                assert_eq!(ports.len(), 2);
                for (i, port) in ports.iter().enumerate() {
                    let actual = port.mass_flow_kg_s - before.pipes["p"][i].mass_flow_kg_s;
                    let error = (actual - h * rate).abs();
                    println!(
                        "{policy:?} {name} port={i} dq={actual:e} exact={:e} error={error:e} step={:e} LU={}",
                        h * rate,
                        result.report().scaled_step,
                        data.numeric_factorizations,
                    );
                    // Verify must resolve the second impulse on either path.
                    // Only Refine is expected to resolve the smaller first one.
                    if policy == NewtonPolicy::Refine
                        || name == "restart"
                        || (policy == NewtonPolicy::Verify && name == "warm")
                    {
                        assert!(error <= 1e-15);
                    } else {
                        assert!(error <= h * rate.abs());
                        if error > options.relative_tolerance {
                            assert_eq!(data.numeric_factorizations, 0);
                        }
                    }
                }
            }
        }
    }
}
