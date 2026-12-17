//! Closed R10 witness. Keep the pressure-free cut separate from active station replays.
use gazflow_core::{
    elements::station::law::StationMode,
    network::{Element, Network, StationControl},
    nova::{
        contingency::{self, Outage},
        enumerate::{Alternative, Switch},
        reinforcement::{GraphCapacity, pipe_capacity},
        verify::{self, FuelAllowance, Reject, Tolerance},
    },
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, WarmStart},
};
use gazflow_study::{
    Study, StudyError,
    nova::{
        NominatedStudy, NominationInput,
        ranked::{ChoicePlan, DiscreteAlternative, StationaryObjective, search_fixed_choices},
    },
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const GRID: [f64; 9] = [6., 6.54, 6.55, 6.6, 7., 7.7, 7.96, 7.98, 8.];
const TOL: Tolerance = Tolerance { mass_kg_s: 1e-8, pressure_pa: 0.01, replay_relative: 1e-6 };
const COVER: FuelAllowance = FuelAllowance::AnchorCoversFuel;

fn study() -> Result<Study> {
    Ok(Study::new(serde_json::from_value(json!({
        "model_options":{"eos":"ideal_gas","friction":"nikuradse"},
        "solver_options":{},
        "closure":{"temperature_k":300,"mole_fractions":{"CH4":1.0},
            "eos":{"model":"ideal_gas","cp_j_kg_k":1750,"specific_gas_constant_j_kg_k":500}}
    }))?)?)
}

fn network(diameter: f64) -> Result<Network> {
    let ids = ["a", "b"];
    let compressors = ids.map(|id| json!({
        "id":id,"kind":"piston","drive_id":format!("motor-{id}"),
        "speed_bounds_per_s":{"min":1.0,"max":8.0},"operating_volume_m3":0.1,
        "max_torque_nm":1e6,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8
    }));
    let drives = ids.map(|id| json!({
        "id":format!("motor-{id}"),"kind":"gas_driven_motor",
        "max_power_coefficients":[1e4,0,0],"max_power_measurements":[],
        "energy_consumption_measurements":[],
        "energy_rate_coefficients":[if id=="a" {1000} else {2000},0,0]
    }));
    let configurations = ids.map(|id| json!({
        "id":id,"stages":[{"number":1,"parallel_units":[{"compressor_id":id,"nominal_speed_per_s":4.}]}]
    }));
    Ok(serde_json::from_value(json!({
        "nodes":[
            {"id":"entry","kind":"entry","elevation_m":0,"mass_flow_bounds_kg_s":{"max":8}},
            {"id":"head","kind":"interior","elevation_m":0},
            {"id":"load","kind":"exit","elevation_m":0,"pressure_bounds_pa_abs":{"min":3.3e6}}
        ],
        "edges":[
            {"id":"station","kind":"compressor_station","from":"entry","to":"head",
                "limits":{"internal_bypass_required":false},
                "equipment":{"compressors":compressors,"drives":drives,"configurations":configurations}},
            {"id":"pipe","kind":"pipe","from":"head","to":"load",
                "length_m":2500,"diameter_m":diameter,"roughness_m":0.0001}
        ]
    }))?)
}

fn prepare(net: &Network, rate: f64, outage: Option<&Outage>) -> Result<NominatedStudy> {
    let input: NominationInput = serde_json::from_value(json!({
        "verification_pressure_node":"entry","verification_initial_pressure_pa_abs":3e6,
        "verification_fixed_pressure_pa_abs":3e6,
        "boundaries":{"entry":{"mass_injection_kg_s":rate},"load":{"mass_injection_kg_s":-rate}}
    }))?;
    let mut point = input.prepare::<StudyError>(net, "r10_active", |_| unreachable!())?;
    if let Some(lost) = outage {
        let changed = contingency::prepare(net, &point.nomination, &point.initial, lost)?;
        point.network = changed.network;
        point.initial = changed.conditions;
        point.nomination = changed.nomination;
    }
    Ok(point)
}

// The single station has no mandatory minimum flow. Dropping nonnegative fuel
// consumption and the pressure law relaxes the only source-to-load path.
fn graph(net: &Network) -> Result<GraphCapacity> {
    let mut relaxed = net.clone();
    for edge in &mut relaxed.elements {
        if let Element::CompressorStation { link, .. } = edge {
            *edge = Element::ShortPipe { link: link.clone() };
        }
    }
    Ok(pipe_capacity(&relaxed, "entry", "load", &Default::default())?)
}

fn command(machine: &str) -> Result<StationControl> {
    let target = match machine {
        "a" => 3.5e6,
        "b" => 3.6e6,
        _ => return Err("unknown configuration".into()),
    };
    Ok(serde_json::from_value(json!({
        "command":"in_service","configuration_id":machine,"fuel_lhv_j_kg":50e6,
        "setpoint":{"quantity":"outlet_pressure_pa_abs","value":target}
    }))?)
}

fn plan(net: &Network, fuel: FuelAllowance) -> Result<ChoicePlan> {
    let mut choices = Vec::new();
    for edge in &net.elements {
        if let Element::CompressorStation { equipment: Some(eq), .. } = edge {
            for cfg in &eq.configurations {
                let id = &cfg.id;
                let switch = Switch::Station { command: command(id)?, bypass_direction: None };
                choices.push(DiscreteAlternative {
                    decision: Alternative {
                        id: id.clone(), switches: [("station".into(), switch)].into(),
                    },
                    unavailable: false,
                    fixed_cost_per_hour: if id == "a" { 12. } else { 15. },
                    ranking_weight: 0.,
                    ranking_maximum_flow_kg_s: None,
                });
            }
        }
    }
    Ok(ChoicePlan {
        groups: [("machine".into(), choices)].into(),
        objective: StationaryObjective::Cost { electricity_per_kwh: 0., fuel_per_kwh: 0.05 },
        tolerance: TOL, fuel, ranking_flow_kg_s: BTreeMap::new(),
        max_proposals: 2, max_replays: 2, max_discovery: 4,
    })
}

// C07 keeps a short diagnostic for rejected combinations. Replay each decision
// separately to expose the actual violation and reject any numerical failure.
fn audit(study: &Study, point: &NominatedStudy, machine: &str, fuel: FuelAllowance) -> Result<Value> {
    let net = &point.network;
    let mut controls = point.initial.clone();
    controls.stations.insert("station".into(), command(machine)?);
    let stamp = ModelStamp::new(
        study.model, study.solver,
        Fingerprint::from_bytes(&serde_json::to_vec(net)?),
        Fingerprint::from_bytes(&serde_json::to_vec(&(
            &point.nomination, &controls, study.temperature, study.composition, &study.eos, fuel,
        ))?),
        EosEvaluation::Direct,
    )?;
    let eos = study.engine()?;
    let config = study.config(eos.as_ref());
    let solution = steady::solve(net, &controls, &config, None, stamp.clone())?;
    let verified = verify::verify_with_fuel(
        net, &point.nomination, &controls, &WarmStart::from(solution.values()),
        &config, stamp, TOL, fuel,
    );
    let (values, violations) = match &verified {
        Ok(witness) => (witness.replay().values(), Vec::new()),
        Err(Reject::Operating { margins, modes, .. }) if modes.is_empty() => {
            let failed: Vec<_> = margins.iter().filter(|x| x.violated()).collect();
            if failed.is_empty() {
                return Err("rejection without a violated margin".into());
            }
            (solution.values(), failed)
        }
        Err(why) => return Err(why.to_string().into()),
    };
    let station = &values.compressor_stations["station"];
    if station.mode != StationMode::Compression || station.configuration_id.as_deref() != Some(machine)
        || station.recycle_kg_s.abs() > TOL.mass_kg_s || !station.violated_limits.is_empty()
        || station.machines.len() != 1 || station.machines[0].machine_id != machine
    {
        return Err("unrequested station mode or machine".into());
    }
    Ok(json!({
        "machine":machine, "accepted":verified.is_ok(), "violations":violations,
        "mode":station.mode, "fuel":station.fuel_kg_s, "gross":values.net_injection_kg_s["entry"],
        "useful":-values.net_injection_kg_s["load"], "pipe":values.mass_flow_kg_s["pipe"],
        "entry_pa":values.pressure_pa_abs["entry"], "head_pa":values.pressure_pa_abs["head"],
        "pressure_pa":values.pressure_pa_abs["load"], "speed_per_s":station.machines[0].speed_per_s
    }))
}

#[derive(Serialize)]
struct Trial {
    rate: f64,
    winner: Option<String>,
    eur_h: Option<f64>,
    attempts: Vec<Value>,
    problem_sha256: Fingerprint,
}

fn replay(study: &Study, point: &NominatedStudy, rate: f64, fuel: FuelAllowance) -> Result<Trial> {
    let choices = plan(&point.network, fuel)?;
    let report = search_fixed_choices(point, study, &choices, None)?;
    if report.configurations_remaining || report.attempts.len() != choices.groups["machine"].len() {
        return Err("incomplete enumeration".into());
    }
    let mut attempts = Vec::new();
    for attempt in &report.attempts {
        let machine = &attempt.choices["machine"];
        let evidence = audit(study, point, machine, fuel)?;
        if evidence["accepted"] != (attempt.status == "verified")
            || attempt.objective_value.is_some() != (attempt.status == "verified")
        {
            return Err("C07 and direct replay disagree".into());
        }
        attempts.push(json!({"audit":evidence,"status":attempt.status,"reason":attempt.reason,
            "eur_h":attempt.objective_value}));
    }
    Ok(Trial {
        rate, winner: report.best.as_ref().map(|best| best.choices["machine"].clone()),
        eur_h: report.best.map(|best| best.objective_value),
        attempts, problem_sha256: report.problem_sha256,
    })
}

#[derive(Serialize)]
struct Case {
    outage: Option<Outage>,
    graph: GraphCapacity,
    trials: Vec<Trial>,
}

fn evaluate(study: &Study, diameter: f64) -> Result<Vec<Case>> {
    let net = network(diameter)?;
    let mut cases = Vec::new();
    for outage in std::iter::once(None).chain(contingency::catalogue(&net).into_iter().map(Some)) {
        let template = prepare(&net, GRID[0], outage.as_ref())?;
        let graph = graph(&template.network)?;
        let upper = graph.upper_kg_s().ok_or("missing bound")?;
        let mut trials = Vec::new();
        for rate in GRID.into_iter().filter(|q| *q <= upper) {
            let point = prepare(&net, rate, outage.as_ref())?;
            trials.push(replay(study, &point, rate, COVER)?);
        }
        cases.push(Case { outage, graph, trials });
    }
    Ok(cases)
}

fn design(base: &[Case], future: &[Case], investment: f64) -> Result<Value> {
    let discounted_investment = investment / 1.1_f64.powi(5);
    let mut total = discounted_investment;
    let mut horizons = Vec::new();
    for (year, demand, cases) in [(0, 6., base), (5, 7., future)] {
        let nominal = cases.iter().find(|c| c.outage.is_none()).ok_or("missing nominal")?;
        let service = nominal.trials.iter().find(|t| t.rate == demand).ok_or("missing service")?;
        let operating = 100. * service.eur_h.ok_or("nominal service unverified")? / 1.1_f64.powi(year);
        total += operating;
        let mut availability = Vec::new();
        let mut worst = [0_f64; 2];
        for case in cases {
            let upper = case.graph.upper_kg_s().ok_or("missing cut")?;
            let witness = case.trials.iter().rfind(|t| t.winner.is_some()).map(|t| t.rate);
            let shortfall = [(demand - upper).max(0.), (demand - witness.unwrap_or(0.)).max(0.)];
            for i in 0..2 {
                worst[i] = worst[i].max(shortfall[i]);
            }
            availability.push(json!({"outage":case.outage, "verified":witness, "unserved":shortfall,
                "reserve_margin":witness.map(|q| q - 1.1*demand),
                "reserve_upper":upper - 1.1*demand}));
        }
        horizons.push(json!({"year":year, "demand":demand, "machine":service.winner,
            "discounted_operation":operating, "cases":availability, "worst":worst}));
    }
    Ok(json!({"horizons":horizons,"investment":discounted_investment,"present_cost":total}))
}

fn main() -> Result<()> {
    let study = study()?;
    let base = evaluate(&study, 0.20)?;
    let larger = evaluate(&study, 0.22)?;
    let strict = replay(&study, &prepare(&network(0.20)?, 6., None)?, 6., FuelAllowance::Fixed)?;
    println!("{}", serde_json::to_string(&json!({
        "base":base, "larger":larger, "strict":strict,
        "unchanged":design(&base, &base, 0.)?, "upgrade":design(&base, &larger, 4000.)?
    }))?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discharge_pressure_separates_replays_at_the_same_graph_bound() -> Result<()> {
        let study = study()?;
        let initial = network(0.20)?;
        let reinforced = network(0.22)?;
        let outage = Outage::Machine { station_id: "station".into(), id: "b".into() };
        for (net, rate, accepted) in [
            (&initial, 6.54, true), (&initial, 6.55, false), (&reinforced, 7.7, true),
        ] {
            let item = prepare(net, rate, Some(&outage))?;
            assert_eq!(graph(&item.network)?.upper_kg_s(), Some(8.));
            let trial = replay(&study, &item, rate, COVER)?;
            assert_eq!(trial.attempts.len(), 1);
            assert_eq!(trial.winner.as_deref(), accepted.then_some("a"));
            let evidence = &trial.attempts[0]["audit"];
            if !accepted {
                assert_eq!(evidence["violations"][0]["quantity"], "node_pressure");
                assert!(evidence["pressure_pa"].as_f64().unwrap() < 3.3e6);
            }
        }
        Ok(())
    }

    #[test]
    fn station_fuel_neither_disappears_nor_relaxes_the_physical_limit() -> Result<()> {
        let study = study()?;
        let net = network(0.22)?;
        for (rate, fuel, why) in [
            (6., FuelAllowance::Fixed, "nominated_injection"),
            (8., COVER, "node_injection"),
        ] {
            let trial = replay(&study, &prepare(&net, rate, None)?, rate, fuel)?;
            assert!(trial.winner.is_none());
            assert_eq!(trial.attempts.len(), 2);
            for attempt in trial.attempts {
                assert_eq!(attempt["audit"]["violations"][0]["quantity"], why);
            }
        }
        let cases = evaluate(&study, 0.22)?;
        assert_eq!(cases.len(), 6);
        assert_eq!(cases.iter().filter(|case| case.trials.is_empty()).count(), 3);
        let report = design(&evaluate(&study, 0.20)?, &cases, 4000.)?;
        assert!((report["present_cost"].as_f64().unwrap() - 12533.39749520).abs() < 0.01);
        assert_eq!(report["horizons"][1]["worst"], json!([7., 7.]));
        Ok(())
    }
}
