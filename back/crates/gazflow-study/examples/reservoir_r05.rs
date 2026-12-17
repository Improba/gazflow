//! Isolated R05 bench. No API route, defaults or new component in the production solver.

use std::error::Error;

use gazflow_core::{
    network::{Network, SimulationConditions},
    reservoir::{CapacityPoint, ConstraintEvent, Phase, Reservoir, ReservoirRun, ReservoirState},
    units::{MassFlow, Pressure, Temperature},
};
use gazflow_study::{PreparedSteady, StudyInput};
use serde::Serialize;
use serde_json::json;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

struct Bench {
    tank: Reservoir,
    network: Network,
    gas: StudyInput,
}

#[derive(Clone, Copy)]
enum Control {
    Pressure(f64),
    Demand { feed: f64, draw: f64 },
}

#[derive(Debug, Serialize)]
struct Port {
    upstream_pa_abs: f64,
    downstream_pa_abs: f64,
    flow_kg_s: f64,
    upstream_injection_kg_s: f64,
    downstream_injection_kg_s: f64,
}

#[derive(Debug, Serialize)]
struct Step {
    end_time_s: f64,
    duration_s: f64,
    start: ReservoirState,
    end: ReservoirState,
    // Quasi-steady midpoint, distinct from endpoint reservoir states.
    network: Port,
    injected_kg: f64,
    withdrawn_kg: f64,
    unserved_kg: f64,
    unaccepted_injection_kg: f64,
    residual_kg: f64,
    contact: Option<ConstraintEvent>,
}

impl Bench {
    fn new() -> Result<Self> {
        let envelope = [7200.0, 20_000.0]
            .into_iter()
            .map(|inventory_kg| CapacityPoint {
                inventory_kg,
                max_injection_kg_s: 10.0,
                max_withdrawal_kg_s: 10.0,
            })
            .collect();
        Ok(Self {
            tank: Reservoir::ideal(1000.0, Temperature::from_kelvin(300.0)?, 500.0, envelope)?,
            network: serde_json::from_value(json!({
                "nodes":[
                    {"id":"tank", "kind":"entry", "elevation_m":0.0},
                    {"id":"load", "kind":"exit", "elevation_m":0.0}
                ],
                "edges":[{"kind":"resistor", "id":"port", "from":"tank", "to":"load",
                    "resistance":{"model":"drag", "diameter_m":0.2, "zeta":192.0}}]
            }))?,
            gas: serde_json::from_value(json!({
                "model_options":{"eos":"ideal_gas"},
                "solver_options":{"relative_tolerance":1e-11},
                "closure":{"temperature_k":300.0,"mole_fractions":{"CH4":1.0},
                    "eos":{"model":"ideal_gas","cp_j_kg_k":1750.0,"specific_gas_constant_j_kg_k":500.0}}
            }))?,
        })
    }

    fn solve_port(&self, state: ReservoirState, control: Control) -> Result<Port> {
        let mut conditions = SimulationConditions::default();
        conditions
            .pressure_pa_abs
            .insert("tank".into(), state.pressure_pa_abs);
        match control {
            Control::Pressure(p) => {
                conditions
                    .pressure_pa_abs
                    .insert("load".into(), Pressure::from_pascals(p)?);
            }
            Control::Demand { draw, .. } => {
                conditions
                    .mass_injection_kg_s
                    .insert("load".into(), MassFlow::from_kg_per_second(-draw)?);
            }
        }
        let solution =
            PreparedSteady::prepare(self.gas.clone(), conditions)?.run(&self.network)??;
        let s = solution.values();
        let port = Port {
            upstream_pa_abs: s.pressure_pa_abs["tank"],
            downstream_pa_abs: s.pressure_pa_abs["load"],
            flow_kg_s: s.mass_flow_kg_s["port"],
            upstream_injection_kg_s: s.net_injection_kg_s["tank"],
            downstream_injection_kg_s: s.net_injection_kg_s["load"],
        };
        if !port.flow_kg_s.is_finite()
            || port.flow_kg_s < 0.0
            || (port.upstream_injection_kg_s - port.flow_kg_s).abs() > 1e-9
            || (port.downstream_injection_kg_s + port.flow_kg_s).abs() > 1e-9
        {
            return Err("bilan nodal ou sens du débit incompatible".into());
        }
        if port.flow_kg_s
            > self
                .tank
                .capacity_at(state.inventory_kg)?
                .max_withdrawal_kg_s
        {
            return Err("capacité de soutirage dépassée".into());
        }
        Ok(port)
    }

    fn transfer(
        &self,
        start: ReservoirState,
        duration_s: f64,
        injection_kg_s: f64,
        withdrawal_kg_s: f64,
    ) -> Result<ReservoirRun> {
        Ok(self.tank.simulate(
            start.inventory_kg,
            &[Phase {
                duration_s,
                injection_kg_s,
                withdrawal_kg_s,
            }],
            0.1,
        )?)
    }

    fn advance(&self, start: ReservoirState, time: f64, dt: f64, control: Control) -> Result<Step> {
        if !dt.is_finite() || dt <= 0.0 || !(time + dt).is_finite() || time + dt <= time {
            return Err("pas invalide".into());
        }
        if self.tank.state(start.inventory_kg)? != start {
            return Err("pression du réservoir incompatible avec le stock".into());
        }
        let (run, network) = match control {
            Control::Pressure(p) => {
                if p > start.pressure_pa_abs.pascals() {
                    return Err("retour de gaz hors domaine".into());
                }
                // Explicit midpoint. Discard the predictor's mass transfer.
                let first = self.solve_port(start, control)?;
                let trial = |duration, flow| -> Result<_> {
                    let run = self.transfer(start, duration, 0.0, flow)?;
                    let phase = &run.phases[0];
                    if phase.state.pressure_pa_abs.pascals() < p {
                        return Err("pas franchissant l’équilibre de pression".into());
                    }
                    if phase.unserved_withdrawal_kg > 1e-9 {
                        return Err("soutirage incompatible avec le stock".into());
                    }
                    Ok(run)
                };
                let mid = trial(dt / 2.0, first.flow_kg_s)?;
                let port = self.solve_port(mid.phases[0].state, control)?;
                (trial(dt, port.flow_kg_s)?, port)
            }
            Control::Demand { feed, draw } => {
                if ![feed, draw].into_iter().all(|q| (0.0..=10.0).contains(&q)) {
                    return Err("débit demandé hors enveloppe".into());
                }
                let run = self.transfer(start, dt, feed, draw)?;
                let phase = &run.phases[0];
                // Do not average across saturation. This envelope has constant port limits.
                if phase.state.inventory_kg != start.inventory_kg
                    && (phase.unserved_withdrawal_kg > 1e-9 || phase.unaccepted_injection_kg > 1e-9)
                {
                    return Err("subdiviser le pas au premier contact".into());
                }
                let mid = self
                    .tank
                    .state((start.inventory_kg + phase.state.inventory_kg) / 2.0)?;
                let port = self.solve_port(
                    mid,
                    Control::Demand {
                        feed,
                        draw: phase.withdrawn_kg / dt,
                    },
                )?;
                (run, port)
            }
        };
        let phase = &run.phases[0];
        let residual_kg = phase.state.inventory_kg
            - start.inventory_kg
            - phase.injected_kg
            - network.downstream_injection_kg_s * dt;
        if !residual_kg.is_finite() || residual_kg.abs() > 1e-6 {
            return Err("bilan de masse couplé incompatible".into());
        }
        let contact = run.first_constraint.map(|mut contact| {
            contact.time_s += time;
            contact.earliest_s += time;
            contact.latest_s += time;
            contact
        });
        Ok(Step {
            start,
            end: phase.state,
            end_time_s: time + dt,
            duration_s: dt,
            network,
            injected_kg: phase.injected_kg,
            withdrawn_kg: phase.withdrawn_kg,
            unserved_kg: phase.unserved_withdrawal_kg,
            unaccepted_injection_kg: phase.unaccepted_injection_kg,
            residual_kg,
            contact,
        })
    }

    fn run(&self, control: Control, duration: f64, count: usize) -> Result<Vec<Step>> {
        if !(1..=1024).contains(&count) {
            return Err("nombre de pas hors limites du banc".into());
        }
        let dt = duration / count as f64;
        let mut state = self.tank.state(18_000.0)?;
        let mut time = 0.0;
        let mut steps = Vec::with_capacity(count);
        for _ in 0..count {
            let step = self.advance(state, time, dt, control)?;
            state = step.end;
            time = step.end_time_s;
            steps.push(step);
        }
        Ok(steps)
    }

    fn pressure_run(&self, count: usize) -> Result<Vec<Step>> {
        self.run(Control::Pressure(2_400_000.0), 240.0, count)
    }

    fn fixed_run(&self) -> Result<Vec<Step>> {
        self.run(
            Control::Demand {
                feed: 2.0,
                draw: 5.0,
            },
            4000.0,
            10,
        )
    }
}

fn main() -> Result<()> {
    let bench = Bench::new()?;
    let report = json!({
        "pressure_control": {
            "60s": bench.pressure_run(4)?,
            "30s": bench.pressure_run(8)?,
            "15s": bench.pressure_run(16)?,
        },
        "fixed_demand": bench.fixed_run()?,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gazflow_core::reservoir::Constraint;
    use std::f64::consts::PI;

    fn close(got: f64, expected: f64, tolerance: f64) {
        assert!((got - expected).abs() <= tolerance, "{got} vs {expected}");
    }

    fn check_balance(steps: &[Step]) {
        let mut total = 0.0;
        for step in steps {
            let flow = step.network.flow_kg_s;
            close(step.network.upstream_injection_kg_s, flow, 1e-9);
            close(step.network.downstream_injection_kg_s, -flow, 1e-9);
            close(step.withdrawn_kg, flow * step.duration_s, 1e-6);
            close(step.residual_kg, 0.0, 1e-6);
            total += step.injected_kg + step.network.downstream_injection_kg_s * step.duration_s;
        }
        let change = steps.last().unwrap().end.inventory_kg - steps[0].start.inventory_kg;
        close(change, total, 1e-6);
    }

    // Independent, unsmoothed drag law. These constants do not come from the network solver.
    fn exact_mass(seconds: f64) -> f64 {
        let area = PI * 0.2_f64.powi(2) / 4.0;
        let k = area * (2.0_f64 * 500.0 * 300.0 / 192.0).sqrt() / 1000.0;
        let y0 = (18_000.0_f64 / 16_000.0).sqrt().acosh();
        16_000.0 * (y0 - k * seconds / 2.0).cosh().powi(2)
    }

    #[test]
    fn downstream_pressure_drives_withdrawal_and_refinement_reduces_the_error() {
        let bench = Bench::new().unwrap();
        let mut previous = f64::INFINITY;
        for count in [4, 8, 16] {
            let steps = bench.pressure_run(count).unwrap();
            assert_eq!(steps.len(), count);
            check_balance(&steps);
            let mut last_flow = f64::INFINITY;
            for step in &steps {
                let port = &step.network;
                assert!(port.flow_kg_s > 0.0 && port.flow_kg_s < last_flow);
                last_flow = port.flow_kg_s;
                let area = PI * 0.2_f64.powi(2) / 4.0;
                let rho = port.upstream_pa_abs / 150_000.0;
                let loss = 192.0 * port.flow_kg_s.powi(2) / (2.0 * rho * area.powi(2));
                close(port.downstream_pa_abs, 2_400_000.0, 0.001);
                close(port.upstream_pa_abs - port.downstream_pa_abs, loss, 0.1);
                if count == 16 {
                    let exact = exact_mass(step.end_time_s);
                    close(step.end.inventory_kg, exact, 1.0);
                    close(step.end.pressure_pa_abs.pascals(), exact * 150.0, 150.0);
                }
            }
            let last = steps.last().unwrap();
            close(last.end_time_s, 240.0, 1e-12);
            let error = (last.end.inventory_kg - exact_mass(240.0)).abs();
            assert!(3.0 * error < previous, "previous={previous} error={error}");
            previous = error;
        }
    }

    #[test]
    fn fixed_demand_stops_at_minimum_and_only_admitted_mass_reaches_the_network() {
        let steps = Bench::new().unwrap().fixed_run().unwrap();
        assert_eq!(steps.len(), 10);
        check_balance(&steps);
        let contact = steps.iter().find_map(|s| s.contact.as_ref()).unwrap();
        assert_eq!(contact.constraints, [Constraint::MinimumInventory]);
        assert!(contact.earliest_s <= 3600.0 && contact.latest_s >= 3600.0);
        assert!(contact.latest_s - contact.earliest_s <= 0.1 + 1e-10);
        close(contact.time_s, 3600.0, 1e-9);
        let mut totals = [0.0; 3];
        for step in &steps {
            totals[0] += step.injected_kg;
            totals[1] += step.withdrawn_kg;
            totals[2] += step.unserved_kg;
            let expected = if step.end_time_s <= 3600.0 { 5.0 } else { 2.0 };
            close(step.network.flow_kg_s, expected, 1e-9);
            close(
                step.end.inventory_kg,
                (18_000.0 - 3.0 * step.end_time_s).max(7200.0),
                1e-6,
            );
        }
        for (total, expected) in totals.into_iter().zip([8000.0, 18800.0, 1200.0]) {
            close(total, expected, 1e-6);
        }
        close(steps[9].end.pressure_pa_abs.pascals(), 1_080_000.0, 0.001);
    }

    #[test]
    fn balance_cut_recovery_and_zero_withdrawal() {
        let bench = Bench::new().unwrap();
        let mut state = bench.tank.state(18_000.0).unwrap();
        let mut steps = Vec::new();
        for (time, feed, draw, mass) in [
            (0.0, 0.0, 0.0, 18_000.0),
            (100.0, 5.0, 5.0, 18_000.0),
            (200.0, 0.0, 5.0, 17_500.0),
            (300.0, 5.0, 5.0, 17_500.0),
        ] {
            let step = bench
                .advance(state, time, 100.0, Control::Demand { feed, draw })
                .unwrap();
            close(step.end.inventory_kg, mass, 1e-6);
            assert!(step.contact.is_none());
            state = step.end;
            steps.push(step);
        }
        close(steps[0].network.upstream_pa_abs, 2_700_000.0, 0.001);
        close(steps[0].network.downstream_pa_abs, 2_700_000.0, 0.001);
        check_balance(&steps);
        let rest = bench
            .advance(
                state,
                400.0,
                60.0,
                Control::Pressure(state.pressure_pa_abs.pascals()),
            )
            .unwrap();
        close(rest.network.flow_kg_s, 0.0, 1e-9);
        assert_eq!(rest.end, state);
    }

    #[test]
    fn unsupported_steps_are_rejected_before_publication() {
        let bench = Bench::new().unwrap();
        let start = bench.tank.state(18_000.0).unwrap();
        assert!(bench.tank.state(7199.0).is_err());
        assert!(bench.tank.state(20_001.0).is_err());
        for (dt, control, cause) in [
            (0.0, Control::Pressure(2.4e6), "pas"),
            (f64::NAN, Control::Pressure(2.4e6), "pas"),
            (
                10.0,
                Control::Demand {
                    feed: 0.0,
                    draw: -1.0,
                },
                "débit",
            ),
            (10.0, Control::Pressure(2.8e6), "retour"),
            (10.0, Control::Pressure(1.8e6), "capacité"),
            (600.0, Control::Pressure(2.4e6), "équilibre"),
            (
                4000.0,
                Control::Demand {
                    feed: 2.0,
                    draw: 5.0,
                },
                "subdiviser",
            ),
        ] {
            let failure = bench.advance(start, 0.0, dt, control).unwrap_err();
            assert!(failure.to_string().contains(cause), "{failure}");
        }
    }
}
