//! Test-only comparison. Never publish a trapezoidal stage as a TR-BDF2 solution.
use super::*;
use crate::{
    elements::pipe::PipeFriction,
    options::PipeStorage,
    steady,
    transient::{BoundaryKnot, BoundarySchedule, Transition},
};
use serde_json::Value;

const ORIGINAL: &str =
    include_str!("../../../../../../../docs/science/validation/generated78/inputs.jsonl");
const TRANSFER: &str =
    include_str!("../../../../../../../docs/science/validation/waves100/transfer.jsonl");

fn record(t: f64, net: &Network, state: &TransientState) -> Value {
    let ports: BTreeMap<_, _> = state
        .pipes
        .iter()
        .map(|(id, points)| {
            (
                id,
                [
                    points[0].mass_flow_kg_s,
                    points.last().unwrap().mass_flow_kg_s,
                ],
            )
        })
        .collect();
    json!([
        t,
        state.pressure_pa_abs,
        ports,
        state.linepack_kg(net).unwrap()
    ])
}

fn replay(input: &str, paired: bool, hz: usize, cap_m: f64, output_hz: usize) -> Value {
    let case: Value = serde_json::from_str(input).unwrap();
    let net: Network = serde_json::from_value(case["network"].clone()).unwrap();
    let schedule = BoundarySchedule::new(
        case["conditions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let mut data = row.clone();
                let time_s = data
                    .as_object_mut()
                    .unwrap()
                    .remove("time_s")
                    .unwrap()
                    .as_f64()
                    .unwrap();
                BoundaryKnot {
                    time_s,
                    transition: Transition::Linear,
                    conditions: serde_json::from_value(data).unwrap(),
                }
            })
            .collect(),
    )
    .unwrap();
    let eos = IdealGas::with_specific_gas_constant(1750., 500.).unwrap();
    let mix = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mix, Temperature::from_kelvin(320.).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(cap_m);
    let config = TransientConfig::new(hydraulic);
    let dt = 1. / hz as f64;
    let mut solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        relative_tolerance: 1e-8,
        ..Default::default()
    };
    solver.step_control.adaptive = false;
    solver.step_control.max_seconds = dt;
    solver.step_control.min_seconds = 0.001;
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        solver,
        Fingerprint::from_bytes(&serde_json::to_vec(&net).unwrap()),
        Fingerprint::from_bytes(input.as_bytes()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let stationary = steady::solve(
        &net,
        &schedule.sample(0.).unwrap(),
        &config.hydraulic,
        None,
        stamp.clone(),
    )
    .unwrap();
    let mut state = initial_state(&net, &config, &stationary).unwrap();
    for edge in case["network"]["edges"].as_array().unwrap() {
        let n = (edge["length_m"].as_f64().unwrap() / cap_m).ceil() as usize;
        assert_eq!(state.pipes[edge["id"].as_str().unwrap()].len(), n + 1);
    }
    let mut stepper = TransientStepper::new(&net, &config);
    let mut rows = vec![record(0., &net, &state)];
    let mut factors = 0;
    let mut step_kg = 0_f64;
    let mut cumulative_kg = 0_f64;
    for i in 1..=10 * hz {
        let t = i as f64 * dt;
        let end = schedule.sample(t).unwrap();
        let defect = if paired {
            let mid = schedule.sample(t - dt + TR_BDF2_GAMMA * dt).unwrap();
            let solution = stepper
                .tr_bdf2(&mid, &end, &state, dt, stamp.clone())
                .unwrap();
            let result = solution.values();
            factors += result.numeric_factorizations;
            state = result.state.clone();
            result.linepack_balance_error_kg
        } else {
            // The stage sees the implicit half-step. Use both endpoint
            // flows for the mass integral over the full physical step.
            let stage = stepper
                .solve_stage(
                    &end,
                    &state,
                    0.5 * dt,
                    StageScheme::Trapezoidal,
                    &stamp,
                    None,
                    None,
                    true,
                    &state,
                )
                .unwrap();
            let start: f64 = state
                .pipes
                .values()
                .map(|p| p[0].mass_flow_kg_s - p.last().unwrap().mass_flow_kg_s)
                .sum();
            let net_mass = 0.5 * dt * (start + stage.boundary_flow);
            let error = stage.change - net_mass;
            factors += stage.numeric_factorizations;
            let mut next = stage.state;
            next.cumulative_boundary_mass_kg = state.cumulative_boundary_mass_kg + net_mass;
            next.cumulative_balance_error_kg = state.cumulative_balance_error_kg + error;
            state = next;
            error
        };
        assert!(defect.abs() <= 1e-7 && state.cumulative_balance_error_kg.abs() <= 1e-7);
        step_kg = step_kg.max(defect.abs());
        cumulative_kg = cumulative_kg.max(state.cumulative_balance_error_kg.abs());
        if i % (hz / output_hz) == 0 {
            rows.push(record(t, &net, &state));
        }
    }
    json!({"id":case["id"],"method":if paired{"tr_bdf2"}else{"tr"},"hz":hz,
        "rows":rows,"factors":factors,"step_kg":step_kg,"cumulative_kg":cumulative_kg})
}

#[test]
#[ignore = "emit trajectories for waves100/compare.py"]
fn matched_wave_stages() {
    for input in ORIGINAL.lines().chain(TRANSFER.lines()) {
        for (paired, hz) in [(true, 8), (false, 16), (false, 8)] {
            println!("W100 {}", replay(input, paired, hz, 24.5, 8));
        }
    }
}

#[test]
#[ignore = "emit trajectories and grid refusals for waves105/audit.py"]
fn refine_implicit_waves() {
    use crate::transient::dispersion::{Grid, Refusal, Screen};

    const RESERVED: &str =
        include_str!("../../../../../../../docs/science/validation/waves105/reserved.jsonl");
    let cap_m = 0.99 * TR_BDF2_GAMMA * 400. / 8.;
    for input in ORIGINAL
        .lines()
        .chain(TRANSFER.lines())
        .chain(RESERVED.lines())
    {
        let case: Value = serde_json::from_str(input).unwrap();
        let column = |data: &Value, key: &str| {
            data.as_array()
                .unwrap()
                .iter()
                .map(|r| r[key].as_f64().unwrap())
                .collect::<Vec<_>>()
        };
        let screen = Screen {
            speed_m_s: 400.,
            lengths_m: &column(&case["network"]["edges"], "length_m"),
            dates_s: &column(&case["conditions"], "time_s"),
            frequencies_hz: &[0.25, 0.5, 1., 2.],
            min_step_s: 0.001,
            max_cells: 1024,
            max_steps: 320,
        };
        // At each doubling, screen the unchanged coarse mesh without trying
        // a solver step that violates the strict floor.
        for (arm, hz, divisor) in [
            ("A", 8, 1.),
            ("B", 8, 2.),
            ("C", 16, 2.),
            ("D", 16, 4.),
            ("E", 32, 4.),
            ("A16", 16, 1.),
            ("C32", 32, 2.),
        ] {
            let grid = Grid {
                step_s: 1. / hz as f64,
                max_cell_length_m: cap_m / divisor,
            };
            let mut row = json!({"id":case["id"], "arm":arm, "grid":grid});
            let trial = screen.assess(grid);
            if matches!(arm, "A16" | "C32") {
                assert!(matches!(trial, Err(Refusal::InverseCourant { .. })));
                row["refusal"] = json!(trial.unwrap_err());
            } else {
                row["assessment"] = json!(trial.unwrap());
                row["trace"] = replay(input, true, hz, grid.max_cell_length_m, hz);
            }
            println!("W105 {row}");
        }
    }
}

#[test]
#[ignore = "emit trajectories and grid plans for waves110/audit.py"]
fn budget_implicit_waves() {
    use crate::transient::dispersion::{Grid, Screen};

    const RESERVED: &str =
        include_str!("../../../../../../../docs/science/validation/waves110/reserved.jsonl");
    let cap_m = 0.99 * TR_BDF2_GAMMA * 400. / 8.;
    for input in ORIGINAL
        .lines()
        .chain(TRANSFER.lines())
        .chain(RESERVED.lines())
    {
        let case: Value = serde_json::from_str(input).unwrap();
        let column = |data: &Value, key: &str| {
            data.as_array()
                .unwrap()
                .iter()
                .map(|r| r[key].as_f64().unwrap())
                .collect::<Vec<_>>()
        };
        let screen = Screen {
            speed_m_s: 400.,
            lengths_m: &column(&case["network"]["edges"], "length_m"),
            dates_s: &column(&case["conditions"], "time_s"),
            frequencies_hz: &[0.25, 0.5, 1., 2.],
            min_step_s: 0.001,
            max_cells: 1024,
            max_steps: 320,
        };
        let baseline = |hz: f64, divisor: f64| {
            screen
                .assess(Grid {
                    step_s: 1. / hz,
                    max_cell_length_m: cap_m / divisor,
                })
                .unwrap()
        };
        let c = baseline(16., 2.);
        let d = baseline(16., 4.);
        let e = baseline(32., 4.);
        let steps = [1. / 8., 1. / 16., 1. / 32., 1. / 64.];
        let trials = steps.map(|dt| screen.assess_step(dt));
        let p = screen.plan(&steps, d.cell_steps()).unwrap();
        let q = screen.plan(&steps, e.cell_steps()).unwrap();
        for (arm, plan) in [("C", c), ("D", d), ("E", e), ("P", p), ("Q", q)] {
            let hz = plan.grid.step_s.recip() as usize;
            let trace = replay(input, true, hz, plan.grid.max_cell_length_m, hz);
            let row = json!({"id":case["id"], "arm":arm, "grid":plan.grid,
                "assessment":plan, "trace":trace, "trials":trials});
            println!("W110 {row}");
        }
    }
}
