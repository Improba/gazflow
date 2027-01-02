//! Passive Euler stopping controls fixed in docs/science/validation/transfer98.md.
use std::f64::consts::PI;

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
    transient::{NewtonPolicy, PipePointState, TransientConfig, TransientState, TransientStepper},
    units::{Pressure, Temperature},
};
use serde_json::json;

const R: f64 = 512.0;
const T: f64 = 256.0;
const FLOW_BUDGET: f64 = 1e-15;

// From, to, length, diameter, initial circulation, analytical acceleration share.
type Pipe = (&'static str, &'static str, f64, f64, f64, f64);

struct Graph {
    name: &'static str,
    base: f64,
    spacing: f64,
    h1: f64,
    nodes: &'static [(&'static str, &'static str, f64)],
    pipes: &'static [Pipe],
}

impl Graph {
    fn fixture(&self, sign: f64) -> (Network, SimulationConditions, TransientState) {
        let mut nodes = Vec::new();
        let mut edges = Vec::new();
        let mut boundary = SimulationConditions::default();
        let mut initial: TransientState = serde_json::from_value(json!({
            "pressure_pa_abs": {}, "element_inlet_flow_kg_s": {}, "pipes": {}
        }))
        .unwrap();
        for &(id, kind, k) in self.nodes {
            nodes.push(json!({"id":id, "kind":kind, "elevation_m":0.0}));
            let p = self.base + sign * self.spacing * k;
            initial.pressure_pa_abs.insert(id.into(), p);
            if kind != "interior" {
                boundary
                    .pressure_pa_abs
                    .insert(id.into(), Pressure::from_pascals(p).unwrap());
            }
        }
        for &(from, to, length, diameter, flow, _) in self.pipes {
            let id = format!("{from}{to}");
            edges.push(json!({
                "kind":"pipe", "id":id, "from":from, "to":to, "length_m":length,
                "diameter_m":diameter, "roughness_m":0.0
            }));
            let ports = [from, to].map(|node| {
                let pressure = initial.pressure_pa_abs[node];
                PipePointState {
                    pressure_pa_abs: pressure,
                    density_kg_m3: pressure / (R * T),
                    mass_flow_kg_s: flow,
                }
            });
            initial.element_inlet_flow_kg_s.insert(id.clone(), flow);
            initial.pipes.insert(id, ports.into());
        }
        let network = serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap();
        (network, boundary, initial)
    }

    fn check_nodes(&self, initial: &TransientState, state: &TransientState) {
        for &(node, kind, _) in self.nodes {
            assert!((state.pressure_pa_abs[node] - initial.pressure_pa_abs[node]).abs() <= 1e-9);
            if kind == "interior" {
                let mut net = 0.0;
                for &(from, to, ..) in self.pipes {
                    let ports = &state.pipes[&format!("{from}{to}")];
                    if from == node {
                        net -= ports[0].mass_flow_kg_s;
                    }
                    if to == node {
                        net += ports[1].mass_flow_kg_s;
                    }
                }
                assert!(net.abs() <= 1e-12, "{node} imbalance={net:e}");
            }
        }
    }

    fn compare(&self, sign: f64, policy: NewtonPolicy) {
        let (network, boundary, initial) = self.fixture(sign);
        let eos = IdealGas::with_specific_gas_constant(1792.0, R).unwrap();
        let gas = Composition::pure(Component::Methane);
        let mut hydraulic = SteadyConfig::new(&eos, &gas, Temperature::from_kelvin(T).unwrap());
        hydraulic.friction = Some(PipeFriction::Frictionless);
        let mut config = TransientConfig::new(hydraulic);
        config.newton_policy = policy;
        let options = SolverOptions::default();
        let stamp = ModelStamp::new(
            ModelOptions {
                eos: EosModel::IdealGas,
                pipe_storage: PipeStorage::Isothermal,
                convective_term: false,
                ..Default::default()
            },
            options,
            Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&boundary).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap();

        // Balanced shares leave pressures and cell masses unchanged. The largest
        // flow increment is the trunk increment, with a 1 kg/s reference scale.
        let rate = sign * self.spacing * PI / 100.0;
        let h2 = 1.5 * self.h1;
        assert!(self.h1 * rate.abs() < options.relative_tolerance);
        assert!(h2 * rate.abs() > options.relative_tolerance);

        let mut session = TransientStepper::new(&network, &config);
        let first = session
            .euler(&boundary, &initial, self.h1, stamp.clone())
            .unwrap();
        let saved = &first.values().state;
        let warm = session.euler(&boundary, saved, h2, stamp.clone()).unwrap();
        let restart = TransientStepper::new(&network, &config)
            .euler(&boundary, saved, h2, stamp)
            .unwrap();
        for (stage, before, result, h) in [
            ("first", &initial, &first, self.h1),
            ("warm", saved, &warm, h2),
            ("restart", saved, &restart, h2),
        ] {
            let data = result.values();
            let step = result.report().scaled_step;
            assert!(step <= 1e-8);
            assert!(data.linepack_balance_error_kg.abs() <= 1e-12);
            assert!(stage == "warm" || data.numeric_factorizations > 0);
            self.check_nodes(&initial, &data.state);
            let strict = stage == "restart" || (stage == "warm" && policy == NewtonPolicy::Verify);
            let mut max_error = 0.0_f64;
            for &(from, to, _, _, _, share) in self.pipes {
                let id = format!("{from}{to}");
                let expected = h * rate * share;
                let bound = if strict {
                    FLOW_BUDGET
                } else {
                    expected.abs() + FLOW_BUDGET
                };
                let ports = &data.state.pipes[&id];
                assert_eq!(ports.len(), 2);
                for (i, port) in ports.iter().enumerate() {
                    let actual = port.mass_flow_kg_s - before.pipes[&id][i].mass_flow_kg_s;
                    let error = (actual - expected).abs();
                    assert!(
                        error <= bound,
                        "{} {sign} {policy:?} {stage} {id}[{i}] dq={actual:e} expected={expected:e}",
                        self.name
                    );
                    max_error = max_error.max(error);
                    if stage == "warm" && policy == NewtonPolicy::Verify {
                        let fresh = restart.values().state.pipes[&id][i].mass_flow_kg_s;
                        assert!((port.mass_flow_kg_s - fresh).abs() <= 2.0 * FLOW_BUDGET);
                    }
                }
            }
            println!(
                "{} {sign} {policy:?} {stage} max_error={max_error:e} step={step:e} LU={}",
                self.name, data.numeric_factorizations
            );
        }
    }

    fn run(&self) {
        for sign in [1.0, -1.0] {
            for policy in [NewtonPolicy::Auto, NewtonPolicy::Verify] {
                self.compare(sign, policy);
            }
        }
    }
}

#[test]
fn unequal_fork() {
    Graph {
        name: "fork",
        base: 2_f64.powi(21),
        spacing: 2_f64.powi(-18),
        h1: 1.0 / 16.0,
        nodes: &[
            ("a", "entry", 1.0),
            ("j", "interior", 0.0),
            ("b", "exit", -1.0),
            ("c", "exit", -1.0),
        ],
        pipes: &[
            ("a", "j", 25.0, 1.0, 0.0, 1.0),
            ("j", "b", 25.0, 0.5, 0.0, 0.25),
            ("j", "c", 18.75, 0.75, 0.0, 0.75),
        ],
    }
    .run();
}

#[test]
fn bypass_with_circulation() {
    Graph {
        name: "bypass",
        base: 2_f64.powi(22),
        spacing: 2_f64.powi(-19),
        h1: 1.0 / 8.0,
        nodes: &[
            ("a", "entry", 2.0),
            ("x", "interior", 1.0),
            ("z", "interior", 0.0),
            ("y", "interior", -1.0),
            ("b", "exit", -2.0),
        ],
        pipes: &[
            ("a", "x", 25.0, 1.0, 0.0, 1.0),
            ("x", "y", 25.0, 0.5, -0.125, 0.5),
            ("x", "z", 12.5, 0.5, 0.125, 0.5),
            ("z", "y", 12.5, 0.5, 0.125, 0.5),
            ("y", "b", 25.0, 1.0, 0.0, 1.0),
        ],
    }
    .run();
}
