//! Triangle d’Osiadacz. Seule entrée, le fichier reference-input.json.
use std::{env, error::Error, fs};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::{Eos, PseudoCritical, PseudoCriticalForm},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, FrictionLaw, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, TransientState, Transition, initial_state,
        simulate,
    },
    units::{MassFlow, Pressure, ReferenceConditions, Temperature},
};
use serde_json::{Value, json};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const GRIDS: [(usize, u32); 5] = [(1, 180), (1, 90), (10, 180), (20, 180), (20, 90)];
const OUTPUT_S: u32 = 1800;

// Une maille par tronçon, y compris au raffinement, pour garder la fermeture
// quasi stationnaire. Les nœuds auxiliaires n'ont aucun soutirage.
fn mesh(source: &Value, n: usize) -> Result<Network> {
    let mut nodes = source["nodes"].as_array().ok_or("nodes")?.clone();
    let mut edges = Vec::new();
    for pipe in source["edges"].as_array().ok_or("edges")? {
        let id = pipe["id"].as_str().ok_or("id")?;
        let mut from = pipe["from"].clone();
        for i in 0..n {
            let to = if i + 1 == n {
                pipe["to"].clone()
            } else {
                let point = format!("{id}_node_{i}");
                nodes.push(json!({"id":point,"kind":"interior","elevation_m":0.0}));
                json!(point)
            };
            let mut segment = pipe.clone();
            segment["id"] = json!(format!("{id}_{i}"));
            segment["length_m"] = json!(pipe["length_m"].as_f64().ok_or("length_m")? / n as f64);
            segment["from"] = from;
            segment["to"] = to.clone();
            edges.push(segment);
            from = to;
        }
    }
    Ok(serde_json::from_value(
        json!({"nodes":nodes,"edges":edges}),
    )?)
}

fn schedule(bc: &Value, rho: f64) -> Result<BoundarySchedule> {
    let demand = &bc["standard_volume_withdrawal_m3_s"];
    assert_eq!(demand["interpolation"], "linear");
    let mut knots = Vec::new();
    for k in demand["knots"].as_array().ok_or("knots")? {
        let mut conditions = SimulationConditions {
            pressure_pa_abs: serde_json::from_value(bc["pressure_pa_abs"].clone())?,
            ..Default::default()
        };
        for (id, value) in k["by_node"].as_object().ok_or("by_node")? {
            let rate = MassFlow::from_kg_per_second(-rho * value.as_f64().ok_or("débit")?)?;
            conditions.mass_injection_kg_s.insert(id.clone(), rate);
        }
        knots.push(BoundaryKnot {
            time_s: k["time_s"].as_f64().ok_or("time_s")?,
            conditions,
            transition: if knots.is_empty() {
                Transition::Hold
            } else {
                Transition::Linear
            },
        });
    }
    Ok(BoundarySchedule::new(knots)?)
}

fn mean(ports: impl ExactSizeIterator<Item = (f64, f64)>) -> f64 {
    let n = ports.len();
    assert!(n > 0);
    ports.map(|(left, right)| 0.5 * (left + right)).sum::<f64>() / n as f64
}

fn sample(
    state: &TransientState,
    n: usize,
    time_s: u32,
    rho: f64,
    inlet_kg_s: f64,
    stock: f64,
) -> Value {
    let flows = [1, 2, 3].map(|pipe| {
        mean((0..n).map(|i| {
            let points = &state.pipes[&format!("pipe_{pipe}_{i}")];
            assert_eq!(points.len(), 2);
            (points[0].mass_flow_kg_s, points[1].mass_flow_kg_s)
        })) / rho
    });
    let inlet =
        state.pipes["pipe_1_0"][0].mass_flow_kg_s + state.pipes["pipe_2_0"][0].mass_flow_kg_s;
    assert!((inlet - inlet_kg_s).abs() < 1e-6);
    json!({
        "time_s":time_s, "pipe_1_sm3_s":flows[0], "pipe_2_sm3_s":flows[1],
        "pipe_3_sm3_s":flows[2], "entry_1_sm3_s":inlet/rho,
        "p2_bar_abs":state.pressure_pa_abs["2"]/1e5,
        "p3_bar_abs":state.pressure_pa_abs["3"]/1e5,
        "linepack_msm3":stock/rho/1e6, "linepack_kg":stock,
        "balance_kg":state.cumulative_balance_error_kg
    })
}

fn run(input: &Value, hash: &Fingerprint, n: usize, dt: u32, fixed: bool) -> Result<Value> {
    let network = mesh(&input["network"], n)?;
    let gas = &input["gas"];
    let normal = &gas["normal_state"];
    let reference = ReferenceConditions {
        pressure_pa: Pressure::from_pascals(normal["pressure_pa_abs"].as_f64().ok_or("pₙ")?)?,
        temperature_k: Temperature::from_kelvin(normal["temperature_k"].as_f64().ok_or("Tₙ")?)?,
    };
    let molar_mass = 0.02896546 * gas["relative_density"].as_f64().ok_or("densité relative")?;
    let eos = PseudoCritical::new(
        Pressure::from_pascals(4.6e6)?,
        Temperature::from_kelvin(190.)?,
        molar_mass,
        2200.,
        PseudoCriticalForm::Papay,
    )?;
    let composition = Composition::pure(Component::Methane);
    let rho = eos
        .evaluate(reference.pressure_pa, reference.temperature_k, &composition)?
        .values
        .density_kg_m3;
    let schedule = schedule(&input["boundary_conditions"], rho)?;
    let start = schedule.sample(0.)?;
    let temperature = Temperature::from_kelvin(gas["temperature_k"].as_f64().ok_or("T")?)?;
    let mut hydraulic = SteadyConfig::new(&eos, &composition, temperature);
    hydraulic.constant_viscosity_pa_s = Some(gas["dynamic_viscosity_pa_s"].as_f64().ok_or("μ")?);
    hydraulic.friction = Some(if fixed {
        PipeFriction::Constant(0.012)
    } else {
        PipeFriction::Dynamic(FrictionLaw::ColebrookWhite)
    });
    let mut config = TransientConfig::new(hydraulic);
    config.quasi_steady_below_m = Some(100_000.);
    let net_hash = Fingerprint::from_bytes(&serde_json::to_vec(&network)?);
    let stamp = |data: Fingerprint, solver| {
        ModelStamp::new(
            ModelOptions {
                eos: EosModel::PseudoCriticalPapay,
                reference_conditions: reference,
                ..Default::default()
            },
            solver,
            net_hash.clone(),
            data,
            EosEvaluation::Direct,
        )
    };
    let initial_stamp = stamp(
        Fingerprint::from_bytes(&serde_json::to_vec(&start)?),
        SolverOptions::default(),
    )?;
    let solution = steady::solve(&network, &start, &config.hydraulic, None, initial_stamp)?;
    let initial = initial_state(&network, &config, &solution)?;
    let mut samples = vec![sample(
        &initial,
        n,
        0,
        rho,
        solution.values().net_injection_kg_s["1"],
        initial.linepack_kg(&network).ok_or("stock initial")?,
    )];
    let options = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: StepControl {
            adaptive: false,
            min_seconds: dt.into(),
            max_seconds: dt.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let model = stamp(
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule)?),
        options,
    )?;
    let duration = input["transient"]["duration_s"].as_f64().ok_or("durée")?;
    let series = simulate(&network, &schedule, &config, &initial, duration, model)?;
    let mut max_balance = 0.0_f64;
    for (index, step) in series.samples.iter().enumerate() {
        let t = (index as u32 + 1) * dt;
        assert_eq!(step.time_s, f64::from(t));
        let v = &step.values;
        max_balance = max_balance.max(v.state.cumulative_balance_error_kg.abs());
        if t % OUTPUT_S == 0 {
            samples.push(sample(
                &v.state,
                n,
                t,
                rho,
                v.hydraulics.net_injection_kg_s["1"],
                v.linepack_kg,
            ));
        }
    }
    assert_eq!(samples.len(), 49);
    assert_eq!(series.accepted_steps * dt as usize, 86400);
    Ok(json!({
        "friction":if fixed {"constant_0.012"} else {"colebrook"},
        "segments_per_pipe":n, "dt_s":dt, "input_sha256":hash, "rho_std_kg_m3":rho,
        "accepted_steps":series.accepted_steps, "rejected_steps":series.rejected_steps,
        "max_balance_kg":max_balance, "samples":samples
    }))
}

fn main() -> Result<()> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(1)
        .build_global()?;
    let input = fs::read(
        env::args_os()
            .nth(1)
            .ok_or("chemin de reference-input.json")?,
    )?;
    let hash = Fingerprint::from_bytes(&input);
    let data: Value = serde_json::from_slice(&input)?;
    assert_eq!(data["id"], "v4_osiadacz_triangle");
    for fixed in [false, true] {
        for (n, dt) in GRIDS {
            println!("{}", run(&data["input"], &hash, n, dt, fixed)?);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_trapezoids_include_endpoints() {
        // Profil non affine. Les seules extrémités donneraient 2 au lieu de 3.
        assert_eq!(mean([(-4., 4.), (4., 8.)].into_iter()), 3.);
        assert_eq!(mean([(4., 12.)].into_iter()), 8.);
    }

    #[test]
    fn subdivision_keeps_orientation_and_length() -> Result<()> {
        let network = mesh(
            &json!({
                "nodes":[{"id":"2","kind":"entry","elevation_m":0},
                         {"id":"3","kind":"exit","elevation_m":0}],
                "edges":[{"id":"pipe_3","from":"2","to":"3","length_m":100000,
                          "kind":"pipe","diameter_m":0.6,"roughness_m":0.000012}]
            }),
            10,
        )?;
        assert_eq!(network.nodes.len(), 11);
        assert_eq!(network.elements.len(), 10);
        assert_eq!(network.elements[0].link().from, "2");
        assert_eq!(network.elements[9].link().to, "3");
        for pair in network.elements.windows(2) {
            assert_eq!(pair[0].link().to, pair[1].link().from);
        }
        for segment in network.elements {
            let gazflow_core::network::Element::Pipe { length_m, .. } = segment else {
                panic!("conduite absente");
            };
            assert_eq!(length_m.metres(), 10_000.);
        }
        Ok(())
    }

    #[test]
    fn mass_withdrawal_is_negative_and_interpolated() -> Result<()> {
        let bc = json!({
            "pressure_pa_abs":{"1":5000000},
            "standard_volume_withdrawal_m3_s":{"interpolation":"linear","knots":[
                {"time_s":0,"by_node":{"2":20,"3":40}},
                {"time_s":14400,"by_node":{"2":30,"3":50}}]}
        });
        let c = schedule(&bc, 0.8)?.sample(7200.)?;
        assert_eq!(c.mass_injection_kg_s["2"].kg_per_second(), -20.);
        assert_eq!(c.mass_injection_kg_s["3"].kg_per_second(), -36.);
        Ok(())
    }
}
