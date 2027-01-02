//! Test-only restart policies and the frozen pressure-front campaign.

use super::*;
use crate::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    options::{EosModel, ModelOptions, PipeStorage, SolverOptions},
    result::{EosEvaluation, Fingerprint},
    steady::{SteadyConfig, solve},
    transient::{BoundaryKnot, Transition, initial_state},
    units::Temperature,
};
use serde_json::json;

#[derive(Clone, Copy)]
pub(super) struct Experiment {
    screen: front::Screen,
    split: bool,
}

impl Experiment {
    pub(super) fn continuation(
        self,
        state: &TransientState,
        reference: &TransientState,
        growth: f64,
    ) -> Option<f64> {
        let risk = self
            .screen
            .assess(&state.pipes["line"], &reference.pipes["line"])
            .expect("admissible nominal step")
            .at_risk();
        risk.then_some(if self.split {
            growth.min(self.screen.step_s / 2.)
        } else {
            growth
        })
    }
}

fn campaign_case(grid: &str, n: usize, cell_m: f64, step_s: f64) {
    let reversed = grid == "reserved";
    let length = n as f64 * if reversed { 50. } else { 62.5 };
    let (source, wall, jump_time, jump_pa, end) = if reversed {
        ("b", "a", 1., -8000., 5.)
    } else {
        ("a", "b", 1.25, 10000., 6.25)
    };
    let screen = front::Screen {
        diameter_m: 0.5,
        cell_m,
        step_s,
        speed_m_s: 150_000_f64.sqrt(),
    };
    let network: Network = serde_json::from_value(json!({
        "nodes": [{"id":"a","kind":"entry","elevation_m":0.0},
                  {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"line","from":"a","to":"b","length_m":length,
                  "diameter_m":screen.diameter_m,"roughness_m":0.0001}]
    }))
    .unwrap();
    let knot = |time_s, pressure: f64| BoundaryKnot {
        time_s,
        conditions: serde_json::from_value(json!({
            "pressure_pa_abs":{(source):pressure},
            "mass_injection_kg_s":{(wall):0.0}
        }))
        .unwrap(),
        transition: Transition::Hold,
    };
    let schedule =
        BoundarySchedule::new(vec![knot(0., 5e6), knot(jump_time, 5e6 + jump_pa)]).unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let methane = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(cell_m);
    let config = TransientConfig::new(hydraulic);
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                max_step_ratio: 2.,
                min_seconds: 0.1,
                max_seconds: step_s,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let steady = solve(
        &network,
        &schedule.sample(0.).unwrap(),
        &config.hydraulic,
        None,
        stamp.clone(),
    )
    .unwrap();
    let initial = initial_state(&network, &config, &steady).unwrap();
    let cells = initial.pipes["line"].len() - 1;
    let offset = ((if reversed { 400. } else { 500. }) / cell_m) as usize;
    let probe = if reversed { cells - offset } else { offset };
    for policy in ["production", "full", "split"] {
        let experiment = (policy != "production").then_some(Experiment {
            screen,
            split: policy == "split",
        });
        let mut rows = vec![];
        let series = integrate_inner(
            &network,
            &schedule,
            &config,
            &initial,
            end,
            stamp.clone(),
            ThermalGrowth::Standard,
            false,
            |_, sample, _| {
                let v = &sample.values;
                let point = v.state.pipes["line"][probe];
                rows.push(json!({
                    "t":sample.time_s, "method":sample.integrator,
                    "p":point.pressure_pa_abs, "q":point.mass_flow_kg_s,
                    "source":v.state.pressure_pa_abs[source],
                    "floor":v.inverse_cfl.as_ref().map(|f| f.seconds),
                    "balance":v.linepack_balance_error_kg, "cumulative":v.state.cumulative_balance_error_kg
                }));
                true
            },
            &mut TransientDiagnostics::default(),
            experiment,
            #[cfg(feature = "c12-prefix")]
            None,
        );
        let summary = match series {
            Ok(Some(s)) => json!({
                "accepted":s.accepted_steps,"rejected":s.rejected_steps,
                "reductions":s.step_reductions.len(),"restart":s.restart_euler_steps,
                "stages":s.implicit_stages,
            }),
            Ok(None) => unreachable!("the observer always continues"),
            Err(e) => json!({"error": e.to_string()}),
        };
        println!(
            "FRONT90 {}",
            json!({
                "grid":grid, "n":n, "cells":cells, "step":step_s, "length":length,
                "policy":policy,"summary":summary,"rows":rows
            })
        );
    }
}

#[test]
#[ignore = "offline campaign, see docs/science/validation/front90"]
fn front90_campaign() {
    for n in 19..=25 {
        campaign_case("A", n, 62.5, 0.3125);
        campaign_case("B", n, 31.25, 0.3125);
        campaign_case("C", n, 31.25, 0.15625);
        campaign_case("D", n, 62.5, 0.15625);
    }
    for n in [18, 20, 21, 24, 40, 60, 120] {
        campaign_case("reserved", n, 50., 0.25);
    }
}
