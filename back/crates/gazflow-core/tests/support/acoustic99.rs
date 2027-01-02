//! Expose the characteristic fields on the same spatial and temporal probes as 78.
use super::{Audit, Case, Change, REST, Run, transform};
use gazflow_core::transient::characteristic_network::Grid;
use serde_json::json;
use std::collections::BTreeMap;

pub(super) fn solve(case: &Case, change: Change) -> Result<Run, String> {
    let trial = transform(case, change);
    let grid = Grid {
        rest_pa: REST,
        speed_m_s: 400.,
        tick_s: change.length() / 16.,
        max_cells: 1024,
        max_steps: 160,
    };
    let mut run = Run {
        audit: Audit::default(),
        factorizations: 0,
        pressures: vec![],
        flows: vec![],
        masses: vec![],
        rows: vec![],
    };
    let mut signs = vec![[false; 2]; trial.pipes.len()];
    let mut previous = 0.;
    let mut tick = 0;
    grid.solve(&trial.network, &trial.schedule, |s| {
        let compare = tick % 2 == 0;
        tick += 1;
        let mut balance = BTreeMap::<&str, f64>::new();
        let mut pressures = BTreeMap::new();
        let mut endpoints = BTreeMap::new();
        run.audit.step_kg = run.audit.step_kg.max((s.balance_error_kg - previous).abs());
        run.audit.cumulative_kg = run.audit.cumulative_kg.max(s.balance_error_kg.abs());
        previous = s.balance_error_kg;
        for (i, edge) in trial.network.elements.iter().enumerate() {
            let link = edge.link();
            let mut ports = [0.; 2];
            for (end, node) in [&link.from, &link.to].iter().enumerate() {
                let v = s.point(i, end * s.cells(i).unwrap()).unwrap()[1];
                ports[end] = v.flow_kg_s;
                *balance.entry(node).or_default() +=
                    if end == 0 { v.flow_kg_s } else { -v.flow_kg_s };
                pressures.insert(*node, v.pressure_pa);
            }
            endpoints.insert(&link.id, ports);
        }
        let drive = trial.schedule.sample(s.time_s).unwrap();
        for id in &trial.nodes[1..] {
            let expected = drive
                .mass_injection_kg_s
                .get(id)
                .map_or(0., |q| q.kg_per_second());
            run.audit.node_kg_s = run
                .audit
                .node_kg_s
                .max((balance[id.as_str()] - expected).abs());
        }
        if !compare {
            return;
        }
        run.masses.push(s.linepack_kg);
        run.pressures
            .extend(trial.nodes.iter().map(|n| pressures[n]));
        for (i, id) in trial.pipes.iter().enumerate() {
            let pipe = trial
                .network
                .elements
                .iter()
                .position(|e| &e.link().id == id)
                .unwrap();
            let n = s.cells(pipe).unwrap();
            for j in 0..=n {
                let (offset, sign) = if change.reversed(i) {
                    (n - j, -1.)
                } else {
                    (j, 1.)
                };
                let v = s.point(pipe, offset).unwrap()[1];
                let flow = sign * v.flow_kg_s;
                run.pressures.push(v.pressure_pa);
                run.flows.push(flow);
                if j == 0 {
                    signs[i][0] |= flow < -1e-8;
                    signs[i][1] |= flow > 1e-8;
                }
            }
        }
        if change == Change::Baseline {
            run.rows
                .push(json!([s.time_s, pressures, endpoints, s.linepack_kg]));
        }
    })?;
    if tick != 161
        || !run
            .flows
            .iter()
            .chain(&run.pressures)
            .all(|x| x.is_finite())
    {
        return Err("invalid characteristic series".into());
    }
    run.audit.reversal = signs[trial.pipes.len() - 2..].contains(&[true, true]);
    Ok(run)
}
