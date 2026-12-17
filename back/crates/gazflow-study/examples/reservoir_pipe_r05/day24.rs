//! Separate opt-in recovery test. The original seven witnesses stop as before.
use super::*;

const CONTACT: f64 = 5400.;
const HOLD: f64 = 10800.;
const END: f64 = 86400.;
const RECHARGE: f64 = 8.;

#[derive(Serialize)]
struct Day {
    cells: usize,
    step_s: f64,
    initial: Vec<PipePointState>,
    steps: Vec<Record>,
}

fn resume(plant: &Plant, old: &State, previous: &Record, dt: f64) -> Result<(State, Record)> {
    let event = previous.contact.as_ref().ok_or("missing contact")?;
    if old.time_s != CONTACT
        || previous.time_s != old.time_s
        || old.tank_kg != MINIMUM
        || previous.tank_kg != old.tank_kg
        || previous.linepack_kg != old.linepack_kg
        || event.constraints != [Constraint::MinimumInventory]
        || (event.time_s - old.time_s).abs() > 1e-9
        || !(event.earliest_s..=event.latest_s).contains(&old.time_s)
        || event.latest_s - event.earliest_s > 0.1 + 1e-10
        || serde_json::to_vec(&old.pipe.pipes["line"])? != serde_json::to_vec(&previous.profile)?
    {
        return Err("unmatched accepted minimum inventory state".into());
    }
    // Only the supply changes. Continue the complete accepted pipe history.
    plant.solve_step(old, dt, RECHARGE, DEMAND)
}

fn day(level: usize) -> Result<Day> {
    let cells = 4 * level;
    let dt = 300. / level as f64;
    let plant = Plant::new(cells)?;
    let mut current = plant.initial(Case::Depletion)?;
    let initial = current.pipe.pipes["line"].clone();
    let mut steps = Vec::with_capacity(288 * level);
    while current.time_s < END {
        let t = current.time_s;
        let result = if t == CONTACT {
            resume(&plant, &current, steps.last().ok_or("missing history")?, dt)
        } else {
            let feed = if t < CONTACT {
                2.
            } else if t < HOLD {
                RECHARGE
            } else {
                DEMAND
            };
            plant.advance(&current, dt, feed, DEMAND)
        };
        let (next, step) = result.map_err(|why| format!("cells={cells}, dt={dt}, t={t}: {why}"))?;
        if step.contact.is_some() != (step.time_s == CONTACT || t == CONTACT) {
            return Err(format!("unexpected contact at {} s", step.time_s).into());
        }
        let stock = 27000. - 3. * next.time_s.min(CONTACT)
            + 3. * (next.time_s - CONTACT).clamp(0., HOLD - CONTACT);
        if (next.tank_kg + next.linepack_kg - stock).abs() >= 1e-6 {
            return Err(format!("total stock at {} s", next.time_s).into());
        }
        steps.push(step);
        current = next;
    }
    Ok(Day {
        cells,
        step_s: dt,
        initial,
        steps,
    })
}

#[test]
fn resume_only_after_confirmed_contact() -> Result<()> {
    let plant = Plant::new(4)?;
    let mut old = plant.initial(Case::Depletion)?;
    for _ in 1..18 {
        old = plant.advance(&old, 300., 2., DEMAND)?.0;
    }
    let (state, mut step) = plant.advance(&old, 300., 2., DEMAND)?;
    let before = serde_json::to_vec(&state.pipe)?;
    assert!(plant.advance(&state, 300., 2., DEMAND).is_err());
    assert!(plant.solve_step(&state, 300., 2., DEMAND).is_err());
    assert!(resume(&plant, &old, &step, 300.).is_err());
    step.profile[0].mass_flow_kg_s = 5.;
    assert!(resume(&plant, &state, &step, 300.).is_err());
    step.profile = state.pipe.pipes["line"].clone();
    let (next, first) = resume(&plant, &state, &step, 300.)?;
    assert_eq!(first.contact.unwrap().time_s, CONTACT);
    assert!((first.tank_pa_abs - 1_170_145.530158).abs() <= 0.001);
    assert!((first.inlet_kg_s - 5.996765996494).abs() <= 1e-9);
    assert!(next.tank_kg > MINIMUM);
    step.contact = None;
    assert!(resume(&plant, &state, &step, 300.).is_err());
    assert_eq!(serde_json::to_vec(&state.pipe)?, before);
    Ok(())
}

#[test]
#[ignore = "R05 opt-in 24 h experiment, set GAZFLOW_R05_DAY_OUTPUT to a fresh path"]
fn export_24h() -> Result<()> {
    use std::{fs::File, io::Write};
    let path = std::env::var_os("GAZFLOW_R05_DAY_OUTPUT").ok_or("missing output path")?;
    let runs = [day(1)?, day(2)?, day(4)?];
    let bytes = serde_json::to_vec(&json!({
        "schema":"r05-pipe-day/v1", "demand_kg_s":DEMAND,
        "feed_until_s_kg_s":[[CONTACT,2.],[HOLD,RECHARGE],[END,DEMAND]], "runs":runs
    }))?;
    File::create_new(path)?.write_all(&bytes)?;
    eprintln!(
        "R05-DAY-SHA256 {}",
        Fingerprint::from_bytes(&bytes).as_str()
    );
    Ok(())
}
