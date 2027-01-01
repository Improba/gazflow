//! Common linear, frictionless isothermal setup for the 80 and 82 experiments.
use std::collections::{BTreeMap, BTreeSet};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::Network,
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientState, Transition,
        adaptation::{RefinementPolicy, RefinementStudy, Replay, Stop},
    },
    units::Temperature,
};
use serde::Deserialize;
use serde_json::json;

pub type Pipes = BTreeMap<String, (f64, f64)>;
pub type Loads = Vec<Vec<f64>>;

#[derive(Deserialize)]
pub struct Case {
    pub pipes: Pipes,
    pub loads: Loads,
}

pub fn loop_case() -> Case {
    serde_json::from_str(include_str!(
        "../../../../../docs/science/validation/precision80/loop.json"
    ))
    .unwrap()
}

impl Case {
    pub fn network(&self) -> Network {
        let ids: BTreeSet<_> = self.pipes.keys().flat_map(|key| key.chars()).collect();
        let nodes: Vec<_> = ids
            .into_iter()
            .map(|id| {
                let kind = match id {
                    's' => "entry",
                    'a' | 'b' | 'c' => "exit",
                    _ => "interior",
                };
                json!({"id":id, "kind":kind, "elevation_m":0.})
            })
            .collect();
        let edges: Vec<_> = self
            .pipes
            .iter()
            .map(|(id, (length, diameter))| {
                json!({"id":id,"kind":"pipe","from":&id[..1],"to":&id[1..],
                   "length_m":length,"diameter_m":diameter,"roughness_m":0.})
            })
            .collect();
        serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap()
    }

    pub fn schedule(&self, transition: Transition) -> BoundarySchedule {
        BoundarySchedule::new(
            self.loads
                .iter()
                .map(|row| {
                    let injection: BTreeMap<_, _> = "abc".chars().zip(&row[1..]).collect();
                    BoundaryKnot {
                        time_s: row[0],
                        transition,
                        conditions: serde_json::from_value(json!({
                            "pressure_pa_abs":{"s":3e6},
                            "mass_injection_kg_s":injection
                        }))
                        .unwrap(),
                    }
                })
                .collect(),
        )
        .unwrap()
    }
}

pub fn replay(
    network: &Network,
    schedule: &BoundarySchedule,
    duration_s: f64,
    dx: f64,
    dt: f64,
    max_steps_per_run: usize,
) -> Result<Replay, Stop> {
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.max_cell_length_m = Some(dx);
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let study = RefinementStudy {
        network,
        schedule,
        config: &TransientConfig::new(hydraulic),
        model: ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        solver: SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                min_seconds: 0.001,
                max_seconds: dt,
                ..Default::default()
            },
            ..Default::default()
        },
        duration_s,
    };
    assert_eq!(study.solver.relative_tolerance, 1e-8);
    let mut campaign = study.run(RefinementPolicy {
        pressure_pa: 5.,
        flow_kg_s: 0.001,
        mole_fraction: 0.01,
        max_cells: 1024,
        max_runs: 1,
        max_steps_per_run,
    });
    campaign.runs.pop().ok_or(campaign.stop)
}

fn trace(network: &Network, state: &TransientState) -> BTreeMap<String, f64> {
    let mut row = state.pressure_pa_abs.clone();
    for (id, pipe) in &state.pipes {
        row.insert(format!("{id}.{}", &id[..1]), pipe[0].mass_flow_kg_s);
        row.insert(
            format!("{id}.{}", &id[1..]),
            pipe.last().unwrap().mass_flow_kg_s,
        );
    }
    row.insert("kg".into(), state.linepack_kg(network).unwrap());
    assert!(row.values().all(|v| v.is_finite()));
    row
}

/// Verify the requested grid and conservation before exporting samples.
pub fn checked_rows(
    case: &Case,
    network: &Network,
    r: &Replay,
    dx: f64,
    dt: f64,
) -> Vec<serde_json::Value> {
    let duration = case.loads.last().unwrap()[0];
    for (pipe, &(length, _)) in &case.pipes {
        assert_eq!(r.cells[pipe], (length / dx).ceil() as usize);
    }
    assert_eq!(r.series.accepted_steps, r.series.samples.len());
    assert_eq!(r.series.accepted_steps as f64 * dt, duration);
    assert!(r.series.step_reductions.is_empty());
    let mut rows = vec![json!([0., trace(network, &r.initial), 0., 0.])];
    for (i, s) in r.series.samples.iter().enumerate() {
        assert_eq!(s.time_s, (i + 1) as f64 * dt);
        assert_eq!(s.integrator, Integrator::TrBdf2);
        let v = &s.values;
        let row = trace(network, &v.state);
        assert!((row["kg"] - v.linepack_kg).abs() <= 1e-7);
        assert!(v.linepack_balance_error_kg.abs() <= 1e-7);
        assert!(v.state.cumulative_balance_error_kg.abs() <= 1e-7);
        rows.push(json!([
            s.time_s,
            row,
            v.linepack_balance_error_kg,
            v.state.cumulative_balance_error_kg
        ]));
    }
    rows
}
