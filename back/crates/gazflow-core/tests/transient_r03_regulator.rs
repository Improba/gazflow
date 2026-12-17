//! Generate the five R03 acoustic regulator traces. The separate Python reader is mandatory.
use std::f64::consts::PI;

use gazflow_core::{
    elements::{
        active::ActiveMode,
        pipe::PipeFriction,
        regulator::{FlowLimit, PressureBranch, RegulatorMode},
    },
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{PipePointState, TransientConfig, TransientState, TransientStepper},
    units::Temperature,
};
use serde_json::json;

const LENGTH: f64 = 1600.;
const CAP: f64 = 4_500_000.;
const FLOW: f64 = 50.;

fn mode(state: &TransientState) -> &'static str {
    match state.modes.as_ref().unwrap().elements["r"] {
        ActiveMode::Regulator(RegulatorMode::FlowAtLimit(FlowLimit::Setpoint)) => "flow",
        ActiveMode::Regulator(RegulatorMode::Pressure(PressureBranch::Regulating)) => "pressure",
        other => panic!("unexpected active equation {other:?}"),
    }
}

fn trace(cells: usize, steps: usize) {
    let dt = 3. / steps as f64;
    let p0 = CAP - 1000. * (PI * (85. / 64.) / 4.).sin().powi(2);
    let network: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"interior","elevation_m":0.0},
                 {"id":"c","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"regulator","id":"r","from":"a","to":"b"},
                 {"kind":"pipe","id":"p","from":"b","to":"c","length_m":LENGTH,
                  "diameter_m":0.8,"roughness_m":0.0}]
    }))
    .unwrap();
    let conditions: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":6_000_000.0,"c":p0},
        "regulation":{"r":{"command":"in_service","pressure_setpoint_pa_abs":CAP,
                           "flow_setpoint_kg_s":FLOW}}
    }))
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(320.).unwrap());
    hydraulic.max_cell_length_m = Some(LENGTH / cells as f64);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let config = TransientConfig::new(hydraulic);
    let points: Vec<_> = (0..=cells)
        .map(|i| {
            let p = p0 + 1000. * (PI * i as f64 / cells as f64).sin().powi(2);
            PipePointState {
                pressure_pa_abs: p,
                density_kg_m3: p / 160_000.,
                mass_flow_kg_s: FLOW,
            }
        })
        .collect();
    // Supplied history, not a steady departure. No control changes are prescribed.
    let mut state: TransientState = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":6_000_000.0,"b":p0,"c":p0},
        "element_inlet_flow_kg_s":{"r":FLOW,"p":FLOW},"pipes":{"p":points}
    }))
    .unwrap();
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
                min_seconds: dt / 2.,
                max_seconds: dt,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&(&conditions, &state)).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let mut stepper = TransientStepper::new(&network, &config);
    let mut samples = Vec::with_capacity(steps);
    for i in 1..=steps {
        let next = stepper
            .tr_bdf2(&conditions, &conditions, &state, dt, stamp.clone())
            .unwrap_or_else(|e| panic!("R03 cells={cells} dt={dt} step={i}: {e:?}"));
        let v = next.values();
        let s = &v.state;
        let pipe = &s.pipes["p"];
        assert_eq!(pipe.len(), cells + 1);
        samples.push(json!({
            "t":i as f64 * dt, "mode":mode(s), "changed":v.active_mode_changed,
            "p_pa":s.pressure_pa_abs["b"], "in_kg_s":s.element_inlet_flow_kg_s["r"],
            "out_kg_s":pipe[cells].mass_flow_kg_s, "mass_kg":v.linepack_kg,
            "step_kg":v.linepack_balance_error_kg, "cumulative_kg":s.cumulative_balance_error_kg
        }));
        state = s.clone();
    }
    let row = json!({"cells":cells,"dt_s":dt,"p0_pa":p0,"samples":samples});
    println!("R03-REG {row}");
}

#[test]
#[ignore = "R03 diagnostic, requires regulator_switch.py on the complete log"]
fn acoustic_regulator_traces() {
    for (cells, steps) in [(64, 24), (128, 24), (128, 48), (256, 48), (256, 96)] {
        trace(cells, steps);
    }
}
