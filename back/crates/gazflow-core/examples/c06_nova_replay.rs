//! Exhaustive or targeted hydraulic replay of the synthetic C06 R09 fixture.
use gazflow_core::{
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Bounds, Network, SimulationConditions, StationControl},
    nova::{
        enumerate::{Alternative, Switch, enumerate_choices},
        verify::{self, NominatedBoundary, Nomination, Reject, Tolerance},
    },
    options::{EosModel, ModelOptions, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig, WarmStart},
    units::{MassFlow, Pressure, Temperature},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
};

#[derive(Deserialize)]
struct Choice {
    fixed_cost: u32,
}

#[derive(Deserialize)]
struct Scenario {
    unavailable: BTreeSet<String>,
    min_exit_pressure_pa_abs: f64,
    #[serde(default)]
    machine_max_power_w: BTreeMap<String, f64>,
}

#[derive(Deserialize)]
struct Study {
    schema_version: String,
    anchor_id: String,
    exit_id: String,
    station_id: String,
    source_pressure_pa_abs: f64,
    station_outlet_target_pa_abs: f64,
    demand_kg_s: f64,
    choices: BTreeMap<String, Choice>,
    cases: BTreeMap<String, Scenario>,
    network: Value,
}

fn alternatives(
    study: &Study,
    scenario: &Scenario,
    selected: &str,
) -> BTreeMap<String, Vec<Alternative>> {
    let choices: Vec<_> = study.choices.keys()
        .filter(|id| (selected == "all" || id.as_str() == selected) && !scenario.unavailable.contains(*id))
        .map(|id| {
            let command: StationControl = serde_json::from_value(json!({
                "command":"in_service", "configuration_id":id,
                "setpoint":{"quantity":"outlet_pressure_pa_abs","value":study.station_outlet_target_pa_abs},
                "electric_efficiency":{format!("moteur-{id}"):1.0},
            })).expect("valid synthetic station command");
            Alternative { id: id.clone(), switches: [(study.station_id.clone(), Switch::Station { command, bypass_direction: None })].into() }
        }).collect();
    BTreeMap::from([("machine".into(), choices)])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Candidate {
    schema_version: String,
    case_sha256: String,
    scenario: String,
    choices: MachineChoice,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MachineChoice {
    machine: String,
}

fn select(raw: &str, name: &str, contents: &[u8]) -> Result<String, Box<dyn Error>> {
    let candidate: Candidate = serde_json::from_str(raw)?;
    if candidate.schema_version != "gazflow-c06-candidate/v1"
        || candidate.case_sha256 != Fingerprint::from_bytes(contents).as_str()
        || candidate.scenario != name
        || candidate.choices.machine == "all"
    {
        return Err("invalid or stale candidate".into());
    }
    Ok(candidate.choices.machine)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [path, name, selected, budget] = args.as_slice() else {
        return Err("usage: c06_nova_replay FIXTURE SCENARIO all|CANDIDATE_JSON BUDGET".into());
    };
    let budget: usize = budget.parse()?;
    let raw = fs::read(path)?;
    let study: Study = serde_json::from_slice(&raw)?;
    let choice;
    let selected = if selected == "all" {
        "all"
    } else {
        choice = select(selected, name, &raw)?;
        &choice
    };
    if study.schema_version != "gazflow-c06-r09/v1" || !(1..=2).contains(&budget) {
        return Err("schema or budget invalid".into());
    }
    let scenario = study.cases.get(name).ok_or("unknown scenario")?;
    if selected != "all"
        && (!study.choices.contains_key(selected) || scenario.unavailable.contains(selected))
    {
        return Err("unknown or unavailable candidate".into());
    }
    let mut network = study.network.clone();
    for (id, max_power_w) in &scenario.machine_max_power_w {
        let drive = network["edges"][0]["equipment"]["drives"]
            .as_array_mut()
            .ok_or("missing drives")?
            .iter_mut()
            .find(|drive| drive["id"] == format!("moteur-{id}"))
            .ok_or("unknown drive")?;
        drive["max_power_coefficients"][0] = json!(max_power_w / 1000.0);
    }
    let groups = alternatives(&study, scenario, selected);
    let network: Network = serde_json::from_value(network)?;
    let base: SimulationConditions = serde_json::from_value(json!({
        "pressure_pa_abs":{&study.anchor_id:study.source_pressure_pa_abs},
        "mass_injection_kg_s":{&study.exit_id:-study.demand_kg_s},
    }))?;
    let bound = |injection, minimum| -> Result<NominatedBoundary, Box<dyn Error>> {
        let flow = Some(MassFlow::from_kg_per_second(injection)?);
        Ok(NominatedBoundary {
            injection_kg_s: Bounds {
                min: flow,
                max: flow,
            },
            pressure_pa_abs: Bounds {
                min: minimum,
                max: None,
            },
        })
    };
    let nomination = Nomination {
        anchor_id: study.anchor_id.clone(),
        boundaries: [
            (study.anchor_id.clone(), bound(study.demand_kg_s, None)?),
            (
                study.exit_id.clone(),
                bound(
                    -study.demand_kg_s,
                    Some(Pressure::from_pascals(scenario.min_exit_pressure_pa_abs)?),
                )?,
            ),
        ]
        .into(),
    };
    let eos = IdealGas::new(2200.)?;
    let composition = Composition::pure(Component::Methane);
    let config = SteadyConfig::new(&eos, &composition, Temperature::from_kelvin(288.)?);
    let network_sha = Fingerprint::from_bytes(&serde_json::to_vec(&network)?);
    let mut trials = Vec::new();
    let (examined, remaining) = if groups["machine"].is_empty() {
        (0, false)
    } else {
        let enumeration = enumerate_choices::<()>(
            &network,
            &base,
            &groups,
            budget,
            |choice, controls| {
                let id = &choice["machine"];
                let stamp = ModelStamp::new(
                    ModelOptions {
                        eos: EosModel::IdealGas,
                        ..Default::default()
                    },
                    SolverOptions::default(),
                    network_sha.clone(),
                    Fingerprint::from_bytes(
                        &serde_json::to_vec(controls).expect("serializable fixture"),
                    ),
                    EosEvaluation::Direct,
                )
                .expect("valid fixture model stamp");
                let replay = match steady::solve(&network, controls, &config, None, stamp.clone()) {
                    Ok(seed) => match verify::verify(
                        &network,
                        &nomination,
                        controls,
                        &WarmStart::from(seed.values()),
                        &config,
                        stamp,
                        Tolerance {
                            mass_kg_s: 1e-8,
                            pressure_pa: 0.01,
                            replay_relative: 1e-6,
                        },
                    ) {
                        Ok(point) => json!({
                            "verdict":"verified", "cost":study.choices[id].fixed_cost,
                            "outlet_pressure_pa_abs":point.boundaries()[&study.exit_id].pressure_pa_abs,
                            "outlet_injection_kg_s":point.boundaries()[&study.exit_id].delivered_injection_kg_s,
                        }),
                        Err(Reject::Operating { margins, modes, .. }) => json!({
                            "verdict":"rejected_point", "modes":modes, "violations":margins.into_iter().filter(|m| m.violated())
                               .map(|m| json!({"object":m.object,"quantity":m.quantity,"margin_si":m.value_si})).collect::<Vec<_>>(),
                        }),
                        Err(error) => json!({"verdict":"unresolved", "detail":error.to_string()}),
                    },
                    Err(error) => json!({"verdict":"unresolved", "detail":error.to_string()}),
                };
                trials.push(json!({"choice":id, "replay":replay}));
                // Enumerate all permitted combinations even after a successful replay.
                None
            },
        )?;
        (enumeration.examined, enumeration.remaining)
    };
    println!(
        "{}",
        json!({"examined":examined,"remaining":remaining,"trials":trials})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_proposal_is_bound_to_the_input_and_cannot_override_replay_data() {
        let data = b"fixture";
        let mut candidate = json!({
            "schema_version": "gazflow-c06-candidate/v1",
            "case_sha256": Fingerprint::from_bytes(data),
            "scenario":"nominal","choices":{"machine":"economique"}
        });
        let input = candidate.to_string();
        assert_eq!(select(&input, "nominal", data).unwrap(), "economique");
        assert!(select(&input, "other", data).is_err());
        assert!(select(&input, "nominal", b"edited").is_err());
        candidate["choices"]["machine"] = json!("all");
        assert!(select(&candidate.to_string(), "nominal", data).is_err());
        candidate["choices"]["machine"] = json!("economique");
        candidate["cost"] = json!(0);
        assert!(select(&candidate.to_string(), "nominal", data).is_err());
    }
}
