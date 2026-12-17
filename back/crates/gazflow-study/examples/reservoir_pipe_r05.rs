//! Opt-in R05 witness. Couple the B07 reservoir and one transient pipe up to first contact.
use std::error::Error;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{composition::{Component, Composition}, eos::IdealGas},
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions},
    reservoir::{CapacityPoint, Constraint, ConstraintEvent, Phase, PhaseResult, Reservoir},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{PipePointState, TransientConfig, TransientResult, TransientState, step_euler},
    units::{MassFlow, Temperature},
};
use serde::Serialize;
use serde_json::json;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const LENGTH: f64 = 10_000.;
const AREA: f64 = 0.05;
const CHI: f64 = 150_000.;
const START: f64 = 18_000.;
const MINIMUM: f64 = 7_200.;
const DEMAND: f64 = 5.;
const PRESSURE: f64 = 2_700_000.;
const LIMIT: f64 = 10.;
const PORT_TOLERANCE: f64 = 1e-11;
const Z: f64 = 1.836_597_203_152_125_6;

#[derive(Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Case {
    Depletion,
    Balanced,
    Wave,
}

struct Plant {
    tank: Reservoir,
    network: Network,
    gas: IdealGas,
    mixture: Composition,
    temperature: Temperature,
    cells: usize,
}

struct State {
    time_s: f64,
    tank_kg: f64,
    linepack_kg: f64,
    pipe: TransientState,
}

struct Trial {
    phase: PhaseResult,
    contact: Option<ConstraintEvent>,
    pipe: TransientResult,
    mismatch: f64,
}

#[derive(Serialize)]
struct Record {
    time_s: f64,
    tank_kg: f64,
    tank_pa_abs: f64,
    linepack_kg: f64,
    injected_kg: f64,
    transferred_kg: f64,
    inlet_kg_s: f64,
    outlet_kg_s: f64,
    pipe_balance_kg: f64,
    total_balance_kg: f64,
    profile: Vec<PipePointState>,
    trials: usize,
    contact: Option<ConstraintEvent>,
}

#[derive(Serialize)]
struct Run {
    case: Case,
    cells: usize,
    step_s: f64,
    initial: Vec<PipePointState>,
    steps: Vec<Record>,
}

impl Plant {
    fn new(cells: usize) -> Result<Self> {
        let temperature = Temperature::from_kelvin(300.)?;
        let envelope = [MINIMUM, 20_000.].map(|inventory_kg| CapacityPoint {
            inventory_kg,
            max_injection_kg_s: LIMIT,
            max_withdrawal_kg_s: LIMIT,
        });
        let network = serde_json::from_value(json!({
            "nodes": [
                {"id":"tank", "kind":"entry", "elevation_m":0.0},
                {"id":"load", "kind":"exit", "elevation_m":0.0}
            ],
            "edges":[{"id":"line", "kind":"pipe", "from":"tank", "to":"load",
                "length_m":LENGTH, "diameter_m":(4.0*AREA/std::f64::consts::PI).sqrt(),
                "roughness_m":0.0}]
        }))?;
        Ok(Self {
            tank: Reservoir::ideal(1_000., temperature, 500., envelope.into())?,
            network,
            gas: IdealGas::with_specific_gas_constant(1750., 500.)?,
            mixture: Composition::pure(Component::Methane),
            temperature,
            cells,
        })
    }

    fn initial(&self, case: Case) -> Result<State> {
        // Prescribed physical history, not a steady hydraulic warm start.
        let profile: Vec<_> = (0..=self.cells).map(|i| {
            let u = i as f64 / self.cells as f64;
            let flow = match case {
                Case::Balanced => DEMAND,
                Case::Depletion => 4. + u,
                Case::Wave => 4. + u + AREA * 1500. / CHI.sqrt() * (Z * (1.-u)).sin(),
            };
            PipePointState {
                pressure_pa_abs: PRESSURE,
                density_kg_m3: PRESSURE / CHI,
                mass_flow_kg_s: flow,
            }
        }).collect();
        let pipe = serde_json::from_value(json!({
            "pressure_pa_abs":{"tank":PRESSURE, "load":PRESSURE},
            "pipes":{"line":profile},
            "element_inlet_flow_kg_s":{"line":profile[0].mass_flow_kg_s}
        }))?;
        Ok(State { time_s: 0., tank_kg: START, linepack_kg: LENGTH * AREA * PRESSURE / CHI, pipe })
    }

    fn trial(&self, old: &State, dt: f64, feed: f64, draw: f64, transfer: f64) -> Result<Trial> {
        let request = Phase { duration_s: dt, injection_kg_s: feed, withdrawal_kg_s: transfer };
        let mut run = self.tank.simulate(old.tank_kg, &[request], 0.1)?;
        let phase = run.phases.pop().ok_or("missing B07 phase")?;
        let mut conditions = SimulationConditions::default();
        conditions.pressure_pa_abs.insert("tank".into(), phase.state.pressure_pa_abs);
        conditions.mass_injection_kg_s.insert("load".into(), MassFlow::from_kg_per_second(-draw)?);
        let mut hydraulic = SteadyConfig::new(&self.gas, &self.mixture, self.temperature);
        hydraulic.friction = Some(PipeFriction::Frictionless);
        hydraulic.max_cell_length_m = Some(LENGTH / self.cells as f64);
        let config = TransientConfig::new(hydraulic);
        let stamp = ModelStamp::new(
            ModelOptions { eos: EosModel::IdealGas, convective_term: false, ..Default::default() },
            SolverOptions {
                integrator: Integrator::ImplicitEuler,
                // At a 5 kg/s flow scale, the Newton step must resolve changes
                // well below the 1e-11 kg/s coupling tolerance, even before contact.
                relative_tolerance: 1e-13,
                ..Default::default()
            },
            Fingerprint::from_bytes(&serde_json::to_vec(&self.network)?),
            Fingerprint::from_bytes(&serde_json::to_vec(&(&conditions, request, old.time_s))?),
            EosEvaluation::Direct,
        )?;
        let solution = step_euler(&self.network, &conditions, &config, &old.pipe, dt, stamp)?;
        let pipe = solution.values().clone();
        let mismatch = pipe.hydraulics.net_injection_kg_s["tank"] - phase.withdrawn_kg / dt;
        if !mismatch.is_finite() {
            return Err("nonfinite port mismatch".into());
        }
        Ok(Trial { phase, contact: run.first_constraint, pipe, mismatch })
    }

    /// Intersect the actual B07 transfer with the accepted implicit inlet flux.
    /// Each trial starts from the same state. Neither solver sees rejected history.
    fn advance(&self, old: &State, dt: f64, feed: f64, draw: f64) -> Result<(State, Record)> {
        if old.tank_kg <= MINIMUM {
            return Err("minimum stock reached".into());
        }
        self.solve_step(old, dt, feed, draw)
    }

    // The day experiment can also enter here on a verified inward restart.
    fn solve_step(&self, old: &State, dt: f64, feed: f64, draw: f64) -> Result<(State, Record)> {
        if !dt.is_finite() || dt <= 0. || !draw.is_finite() || draw < 0.
            || !(0.0..=LIMIT).contains(&feed)
            || old.tank_kg < MINIMUM
            || (self.tank.state(old.tank_kg)?.pressure_pa_abs.pascals()
                - old.pipe.pressure_pa_abs["tank"]).abs() > 0.001
        {
            return Err("invalid control, initial pressure mismatch or minimum stock".into());
        }
        let mut lo = 0_f64;
        // Round the admissible endpoint outwards for the B07 contact test. The
        // flow equation and the balance use only the mass actually accepted.
        let mut hi = ((old.tank_kg - MINIMUM) / dt + feed).next_up().min(LIMIT);
        let upper = self.trial(old, dt, feed, draw, hi)?;
        let mut f_hi = upper.mismatch;
        if f_hi.abs() <= PORT_TOLERANCE {
            return self.accept(old, dt, draw, upper, 1);
        }
        let lower = self.trial(old, dt, feed, draw, lo)?;
        let mut f_lo = lower.mismatch;
        if f_lo.abs() <= PORT_TOLERANCE {
            return self.accept(old, dt, draw, lower, 2);
        }
        if f_lo < 0. || f_hi > 0. {
            return Err(format!(
                "no admissible transfer over the whole interval: inventory={} kg, linepack={} kg, upper={hi:.17} kg/s, f(lo)={f_lo:.16e}, f(hi)={f_hi:.16e} kg/s, cumulative pipe defect={:.16e} kg, contact={:?}",
                old.tank_kg, old.linepack_kg, old.pipe.cumulative_balance_error_kg, upper.contact,
            ).into());
        }
        // A small signed mismatch at every interior root can move the final
        // constraint out of the bracket. Refine while a representable secant
        // improves the residual, without changing the boundary acceptance test.
        let mut best: Option<Trial> = None;
        let mut evaluations = 2;
        for trials in 3..=16 {
            let q = if f_lo < -f_hi {
                lo + (hi - lo) * (f_lo / (f_lo - f_hi))
            } else {
                hi + (hi - lo) * (f_hi / (f_lo - f_hi))
            };
            if !(lo < q && q < hi) {
                break;
            }
            let candidate = self.trial(old, dt, feed, draw, q)?;
            evaluations = trials;
            let mismatch = candidate.mismatch;
            if best.as_ref().is_some_and(|prior| prior.mismatch.abs() <= mismatch.abs()) {
                break;
            }
            if mismatch.abs() <= PORT_TOLERANCE {
                if mismatch == 0. {
                    return self.accept(old, dt, draw, candidate, trials);
                }
                best = Some(candidate);
            }
            if mismatch > 0. {
                lo = q;
                f_lo = mismatch;
            } else {
                hi = q;
                f_hi = mismatch;
            }
        }
        let resolved = best.ok_or("unconverged pressure-flow coupling")?;
        self.accept(old, dt, draw, resolved, evaluations)
    }

    fn accept(
        &self, old: &State, dt: f64, draw: f64, trial: Trial, trials: usize,
    ) -> Result<(State, Record)> {
        let Trial { phase, mut contact, pipe, mismatch } = trial;
        let time_s = old.time_s + dt;
        if old.tank_kg == MINIMUM {
            // B07 reports contact at the start of this phase. Require actual release
            // and rule out reaching the opposite limit even with no withdrawal.
            if !contact.as_ref().is_some_and(|event| {
                event.time_s == 0. && event.earliest_s == 0. && event.latest_s == 0.
            }) || phase.state.inventory_kg <= MINIMUM
                || old.tank_kg + phase.injected_kg >= self.tank.inventory_bounds().1
            {
                return Err("unresolved release from minimum stock".into());
            }
        }
        if let Some(event) = contact.as_mut() {
            if event.constraints != [Constraint::MinimumInventory]
                || (old.tank_kg > MINIMUM && (event.time_s - dt).abs() > 1e-9)
            {
                return Err("interior contact or unsupported saturation".into());
            }
            event.time_s += old.time_s;
            event.earliest_s += old.time_s;
            event.latest_s += old.time_s;
        }
        let profile = &pipe.state.pipes["line"];
        let inlet = pipe.hydraulics.net_injection_kg_s["tank"];
        let outlet = -pipe.hydraulics.net_injection_kg_s["load"];
        let tank_kg = phase.state.inventory_kg;
        let tank_pa_abs = phase.state.pressure_pa_abs.pascals();
        let tank_error = tank_kg - old.tank_kg - phase.injected_kg + phase.withdrawn_kg;
        let total = tank_kg - old.tank_kg + pipe.linepack_kg - old.linepack_kg
            - phase.injected_kg + dt * outlet;
        if !(0.0..=LIMIT).contains(&inlet)
            || phase.unserved_withdrawal_kg > 1e-9 || phase.unaccepted_injection_kg > 1e-9
            || mismatch.abs() > PORT_TOLERANCE || (outlet - draw).abs() > 1e-9
            || profile.len() != self.cells + 1
            || (profile[0].pressure_pa_abs - tank_pa_abs).abs() > 0.001
            || (profile[0].mass_flow_kg_s - inlet).abs() > 1e-9
            || (profile[self.cells].mass_flow_kg_s - outlet).abs() > 1e-9
            || pipe.linepack_balance_error_kg.abs() > 1e-8
            || pipe.state.cumulative_balance_error_kg.abs() > 1e-7
            || tank_error.abs() >= 1e-6 || total.abs() >= 1e-6
        {
            return Err("coupled port, service or inventory check failed".into());
        }
        let record = Record {
            time_s, tank_kg, tank_pa_abs, linepack_kg: pipe.linepack_kg,
            injected_kg: phase.injected_kg, transferred_kg: phase.withdrawn_kg,
            inlet_kg_s: inlet, outlet_kg_s: outlet,
            pipe_balance_kg: pipe.linepack_balance_error_kg, total_balance_kg: total,
            profile: profile.clone(), trials, contact,
        };
        let next = State { time_s, tank_kg, linepack_kg: pipe.linepack_kg, pipe: pipe.state };
        Ok((next, record))
    }
}

fn run(case: Case, dt: f64, cells: usize, count: usize) -> Result<Run> {
    let plant = Plant::new(cells)?;
    let mut current = plant.initial(case)?;
    let initial = current.pipe.pipes["line"].clone();
    let mut steps = Vec::with_capacity(count);
    let feed = if case == Case::Balanced { DEMAND } else { 2. };
    for _ in 0..count {
        let (next, record) = plant.advance(&current, dt, feed, DEMAND)
            .map_err(|why| format!("dt={dt} s, t={} s, cells={cells}: {why}", current.time_s))?;
        steps.push(record);
        current = next;
    }
    Ok(Run { case, cells, step_s: dt, initial, steps })
}

fn main() -> Result<()> {
    let mut runs = Vec::new();
    for level in [1, 2, 4] {
        runs.push(run(Case::Depletion, 300. / level as f64, 4*level, 18*level)?);
        runs.push(run(Case::Wave, 1. / level as f64, 16*level, 16*level)?);
    }
    runs.push(run(Case::Balanced, 300., 4, 18)?);
    println!("{}", serde_json::to_string(&runs)?);
    Ok(())
}

#[cfg(test)]
#[path = "reservoir_pipe_r05/day24.rs"]
mod day24;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_bracket_survives_every_mesh_and_rejects_late_contact() -> Result<()> {
        let mut errors = Vec::new();
        for level in [1, 2, 4] {
            let cells = 4 * level;
            let dt = 300. / level as f64;
            let plant = Plant::new(cells)?;
            let mut state = plant.initial(Case::Depletion)?;
            let mut max_mismatch = 0_f64;
            let mut port_defect = 0_f64;
            for _ in 1..18 * level {
                let (next, step) = plant.advance(&state, dt, 2., DEMAND)?;
                assert!(step.contact.is_none());
                let mismatch = step.inlet_kg_s - step.transferred_kg / dt;
                max_mismatch = max_mismatch.max(mismatch.abs());
                port_defect += dt * mismatch;
                state = next;
            }
            let hi = ((state.tank_kg - MINIMUM) / dt + 2.).next_up().min(LIMIT);
            let bound = plant.trial(&state, dt, 2., DEMAND, hi)?;
            eprintln!(
                "cells={cells}, t={} s, tank={:.17} kg, linepack={:.17} kg, prior max mismatch={max_mismatch:.16e} kg/s, sum={port_defect:.16e} kg, pipe defect={:.16e} kg, hi={hi:.17} kg/s, f(hi)={:.16e} kg/s",
                state.time_s, state.tank_kg, state.linepack_kg,
                state.pipe.cumulative_balance_error_kg, bound.mismatch,
            );
            let (early, partial) = plant.advance(&state, dt - 0.001, 2., DEMAND)?;
            assert!(partial.contact.is_none() && early.tank_kg > MINIMUM);
            assert!(plant.advance(&state, dt + 0.001, 2., DEMAND).is_err());
            // This overrun is much smaller than the global mass tolerance.
            // The port equation and the inventory bound still apply separately.
            assert!(plant.advance(&state, dt + 1e-8, 2., DEMAND).is_err());
            match plant.advance(&state, dt, 2., DEMAND) {
                Ok((next, record)) => {
                    assert!(bound.mismatch.abs() <= PORT_TOLERANCE);
                    assert_eq!(record.trials, 1);
                    assert!((record.inlet_kg_s - record.transferred_kg / dt).abs() <= PORT_TOLERANCE);
                    if next.tank_kg != MINIMUM || record.contact.is_none() {
                        errors.push(format!("cells={cells}, final mass={}, missing contact", next.tank_kg));
                    }
                }
                Err(why) => errors.push(format!("cells={cells}: {why}")),
            }
        }
        assert!(errors.is_empty(), "{errors:?}");
        Ok(())
    }

    #[test]
    fn both_storage_terms_set_the_first_contact() -> Result<()> {
        let plant = Plant::new(4)?;
        let mut state = plant.initial(Case::Depletion)?;
        let mut delivered = 0.;
        let mut transferred = 0.;
        for i in 1..=18 {
            let (next, step) = plant.advance(&state, 300., 2., DEMAND)?;
            assert_eq!(step.contact.is_some(), i == 18);
            delivered += 300. * step.outlet_kg_s;
            transferred += step.transferred_kg;
            if i == 12 {
                assert!((next.tank_kg - 10800.).abs() < 1e-6);
                assert!((next.linepack_kg - 5400.).abs() < 1e-6);
                let wrong = MINIMUM + next.linepack_kg - 27000. - 7200. + delivered;
                assert!((wrong + 3600.).abs() < 1e-6);
            }
            state = next;
        }
        assert_eq!(state.tank_kg, MINIMUM);
        assert!((state.linepack_kg - 3600.).abs() < 1e-6);
        assert!((delivered - 27000.).abs() < 1e-6);
        assert!((transferred - 21600.).abs() < 1e-6);
        assert!(plant.advance(&state, 300., 2., DEMAND).is_err());
        Ok(())
    }

    #[test]
    fn refusals_leave_the_previous_pipe_state_intact() -> Result<()> {
        let plant = Plant::new(4)?;
        let mut state = plant.initial(Case::Depletion)?;
        for _ in 0..17 {
            state = plant.advance(&state, 300., 2., DEMAND)?.0;
        }
        let before = serde_json::to_vec(&state.pipe)?;
        assert!(plant.advance(&state, 400., 2., DEMAND).is_err());
        assert!(plant.advance(&state, 300., 2., -1.).is_err());
        assert!(plant.advance(&state, 0., 2., DEMAND).is_err());
        assert!(plant.advance(&state, 300., 11., DEMAND).is_err());
        assert_eq!(serde_json::to_vec(&state.pipe)?, before);
        assert_eq!(plant.advance(&state, 300., 2., DEMAND)?.0.tank_kg, MINIMUM);
        Ok(())
    }

    #[test]
    fn balanced_hold_and_wave_are_different() -> Result<()> {
        let balanced = run(Case::Balanced, 300., 4, 18)?;
        for row in balanced.steps {
            assert!((row.tank_kg - START).abs() < 1e-6);
            assert!((row.linepack_kg - 9000.).abs() < 1e-6);
            assert!(row.contact.is_none());
        }
        let mut last = f64::INFINITY;
        for level in [1, 2, 4] {
            let wave = run(Case::Wave, 1. / level as f64, 16*level, 16*level)?;
            let end = wave.steps.last().unwrap();
            let error = (end.profile[16*level].pressure_pa_abs - 2696561.756169).abs();
            assert!(error <= 0.60 * last);
            last = error;
        }
        assert!(last < 18.75);
        Ok(())
    }
}
