//! Load the frozen networks and export the specified observations in SI units.
use crate::acoustics::replay;
use gazflow_core::{
    network::Network,
    options::Integrator,
    transient::{BoundaryKnot, BoundarySchedule, TransientState, Transition},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(super) const INPUTS: &str =
    include_str!("../../../../../docs/science/validation/holdout97/inputs.jsonl");

#[derive(Deserialize)]
pub(super) struct Trial {
    id: String,
    cuts: [usize; 6],
    pub(super) network: Network,
    pub(super) x: BTreeMap<String, usize>,
    pub(super) knots: Vec<[f64; 2]>,
}

impl Trial {
    pub(super) fn schedule(&self) -> BoundarySchedule {
        let knots = self.knots.iter().map(|&[time_s, withdrawal]| BoundaryKnot {
            time_s,
            transition: Transition::Linear,
            conditions: serde_json::from_value(json!({
                "pressure_pa_abs": {"s": 3e6},
                "mass_injection_kg_s": {"t": -withdrawal}
            }))
            .unwrap(),
        });
        BoundarySchedule::new(knots.collect()).unwrap()
    }

    fn probes(&self, state: &TransientState, hz: usize) -> BTreeMap<String, f64> {
        let mut values = BTreeMap::new();
        for (node, pressure) in &state.pressure_pa_abs {
            values.insert(format!("p.{node}"), *pressure);
        }
        for element in &self.network.elements {
            let pipe = element.link();
            let line = &state.pipes[&pipe.id];
            for (end, point) in [(&pipe.from, &line[0]), (&pipe.to, line.last().unwrap())] {
                values.insert(format!("q.{}.{end}", pipe.id), point.mass_flow_kg_s);
            }
            if self.network.elements.len() == 1 {
                // A section at distance x is exactly x or 2x cells from the supply.
                for (i, &x) in self.cuts.iter().enumerate().take(5).skip(1) {
                    let point = line[x * (hz / 16)];
                    values.insert(format!("p.x{i}"), point.pressure_pa_abs);
                    values.insert(format!("q.x{i}"), point.mass_flow_kg_s);
                }
            }
        }
        values
    }

    pub(super) fn record(&self, hz: usize) -> Value {
        let mut record = json!({"id": self.id, "hz": hz});
        let dt = 1. / hz as f64;
        let steps = 8 * hz;
        let run = match replay(&self.network, &self.schedule(), 8., 200. * dt, dt, steps) {
            Ok(run) => run,
            Err(error) => {
                record["error"] = json!(error.to_string());
                return record;
            }
        };
        let series = &run.series;
        if series.accepted_steps != steps
            || series.samples.len() != steps
            || !series.step_reductions.is_empty()
            || series
                .samples
                .iter()
                .any(|s| s.integrator != Integrator::TrBdf2)
        {
            record["error"] = json!("step count, reduction or integrator mismatch");
            return record;
        }
        record["cells"] = json!(run.cells);
        let mut rows = vec![json!([
            0.,
            self.probes(&run.initial, hz),
            run.initial.linepack_kg(&self.network).unwrap(),
            0.,
            run.initial.cumulative_balance_error_kg
        ])];
        for s in &series.samples {
            let v = &s.values;
            rows.push(json!([
                s.time_s,
                self.probes(&v.state, hz),
                v.linepack_kg,
                v.linepack_balance_error_kg,
                v.state.cumulative_balance_error_kg
            ]));
        }
        record["rows"] = Value::Array(rows);
        record
    }
}
