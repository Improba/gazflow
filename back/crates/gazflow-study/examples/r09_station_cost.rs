//! Additional R09 witness. Compare the native C07 enumeration with one
//! explicit hydraulic check of each permitted choice (including non-winners).
#[path = "../tests/support/ranked_case.rs"]
mod ranked_case;

use gazflow_core::{
    network::{DriveKind, Element, StationControl},
    nova::{
        enumerate::Switch,
        verify::{self, FuelAllowance, Reject},
    },
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, WarmStart},
};
use gazflow_study::{
    Study,
    nova::{
        NominatedStudy,
        ranked::{ChoicePlan, StationaryObjective, search_fixed_choices},
    },
};
use serde_json::{Value, json};
use std::error::Error;

const SOURCE: &[u8] =
    include_bytes!("../../../../docs/science/validation/nominations/c06/cas-r09.json");

fn gas_alternative(
    nominated: &mut NominatedStudy,
    plan: &mut ChoicePlan,
) -> Result<(), Box<dyn Error>> {
    let Element::CompressorStation {
        equipment: Some(group),
        ..
    } = &mut nominated.network.elements[0]
    else {
        return Err("station expected in R09".into());
    };
    let drive = group
        .drives
        .iter_mut()
        .find(|d| d.id == "moteur-economique")
        .ok_or("missing drive")?;
    drive.kind = DriveKind::GasDrivenMotor;
    drive.energy_rate_coefficients = Some(vec![0., 2., 0.]);
    let alternative = plan
        .groups
        .get_mut("machine")
        .and_then(|rows| rows.iter_mut().find(|row| row.decision.id == "economique"))
        .ok_or("missing alternative")?;
    let Some(Switch::Station {
        command: StationControl::InService(control),
        ..
    }) = alternative.decision.switches.get_mut("station")
    else {
        return Err("station command expected".into());
    };
    control.electric_efficiency.clear();
    control.fuel_lhv_j_kg = Some(50e6);
    Ok(())
}

fn inspect(
    study: &Study,
    nominated: &NominatedStudy,
    plan: &ChoicePlan,
) -> Result<Vec<Value>, Box<dyn Error>> {
    let mut points = Vec::new();
    let eos = study.engine()?;
    let config = study.config(eos.as_ref());
    let network = &nominated.network;
    let network_id = Fingerprint::from_bytes(&serde_json::to_vec(network)?);
    for alternative in &plan.groups["machine"] {
        if alternative.unavailable {
            continue;
        }
        let choice = &alternative.decision;
        let Switch::Station {
            command,
            bypass_direction: None,
        } = &choice.switches["station"]
        else {
            return Err("unexpected switch".into());
        };
        let mut controls = nominated.initial.clone();
        controls.stations.insert("station".into(), command.clone());
        let identity = serde_json::to_vec(&(
            &nominated.nomination,
            &controls,
            study.eos,
            study.temperature,
            &study.composition,
        ))?;
        let stamp = ModelStamp::new(
            study.model,
            study.solver,
            network_id.clone(),
            Fingerprint::from_bytes(&identity),
            EosEvaluation::Direct,
        )?;
        let seed = steady::solve(network, &controls, &config, None, stamp.clone())?;
        let state = verify::verify_with_fuel(
            network,
            &nominated.nomination,
            &controls,
            &WarmStart::from(seed.values()),
            &config,
            stamp,
            plan.tolerance,
            plan.fuel,
        );
        let point = match state {
            Ok(valid) => {
                let replay = valid.replay().values();
                json!({"status":"verified", "boundaries":valid.boundaries(),
                    "station":replay.compressor_stations["station"], "fuel":valid.fuel(),
                    "pressure_pa_abs":replay.pressure_pa_abs, "pipe_kg_s":replay.mass_flow_kg_s["bc"]})
            }
            Err(Reject::Operating {
                margins,
                modes,
                boundaries,
            }) => {
                let violations: Vec<_> = margins.into_iter().filter(|m| m.violated()).collect();
                json!({"status":"rejected_point", "boundaries":boundaries, "modes":modes, "violations":violations})
            }
            Err(other) => return Err(other.into()),
        };
        points.push(json!({"choice":choice.id, "point":point}));
    }
    Ok(points)
}

fn scenario(case: &str, tariff: Option<(f64, FuelAllowance)>) -> Result<Value, Box<dyn Error>> {
    let (study, mut nominated, mut plan) =
        ranked_case::load(if tariff.is_some() { "nominal" } else { case }, false);
    if let Some((fuel_per_kwh, allowance)) = tariff {
        gas_alternative(&mut nominated, &mut plan)?;
        plan.objective = StationaryObjective::Cost {
            electricity_per_kwh: 0.05,
            fuel_per_kwh,
        };
        plan.fuel = allowance;
    }
    let report = search_fixed_choices(&nominated, &study, &plan, None)?;
    let points = inspect(&study, &nominated, &plan)?;
    let best = report.best.as_ref().map(|winner| {
        json!({
            "choice":winner.choices["machine"], "cost":winner.objective_value,
            "boundaries":winner.point.boundaries(), "fuel":winner.point.fuel(),
            "station":winner.point.replay().values().compressor_stations["station"],
        })
    });
    Ok(json!({
        "case":case, "objective":report.objective, "allowance":plan.fuel, "tolerance":plan.tolerance,
        "problem_sha256":report.problem_sha256, "examined":report.enumeration_examined,
        "remaining":report.configurations_remaining, "empty":report.domain_empty,
        "attempts":report.attempts, "best":best, "points":points,
    }))
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut cases = Vec::new();
    for case in ranked_case::CASES {
        cases.push(scenario(case, None)?);
    }
    for (name, price, allowance) in [
        ("gaz-bas", 0.02, FuelAllowance::AnchorCoversFuel),
        ("gaz-haut", 0.03, FuelAllowance::AnchorCoversFuel),
        ("injection-fixe", 0.02, FuelAllowance::Fixed),
    ] {
        cases.push(scenario(name, Some((price, allowance)))?);
    }
    println!(
        "{}",
        serde_json::to_string(&json!({"schema":"gazflow-r09-cost/v1",
        "fixture_sha256": Fingerprint::from_bytes(SOURCE), "cases":cases}))?
    );
    Ok(())
}
