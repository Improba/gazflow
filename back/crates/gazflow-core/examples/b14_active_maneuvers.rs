//! Small offline transient campaign. Independent checks and analysis live in the B14 docs.
use gazflow_core::{
    elements::friction::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, ErrorEstimator, Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, TransientState, Transition,
        initial_state, simulate_observed_with_diagnostics,
    },
    units::Temperature,
};
use serde::Serialize;
use serde_json::{Value, json};

const ACTIVE_LENGTH: f64 = 10_000.0;
const ACTIVE_SECONDS: f64 = 180.0;

#[derive(Clone, Copy)]
enum Case {
    Active,
    Acoustic,
    Regulator,
}

#[derive(Clone, Copy)]
struct Run {
    case: Case,
    label: &'static str,
    length_m: f64,
    cell_m: f64,
    max_step_s: f64,
    adaptive: bool,
    end_s: Option<f64>,
    integrator: Integrator,
}

impl Run {
    fn new(case: Case, label: &'static str, length_m: f64, cell_m: f64, max_step_s: f64) -> Self {
        Self {
            case,
            label,
            length_m,
            cell_m,
            max_step_s,
            adaptive: false,
            end_s: None,
            integrator: Integrator::TrBdf2,
        }
    }

    fn duration(self) -> f64 {
        self.end_s.unwrap_or(match self.case {
            Case::Active => ACTIVE_SECONDS,
            Case::Acoustic => 6.25,
            Case::Regulator => 14_400.0,
        })
    }

    fn network(self) -> Network {
        let node = |id, kind| json!({"id":id, "kind":kind, "elevation_m":0});
        let pipe = json!({"kind":"pipe","id":"line","from":"s","to":"r",
                         "length_m":self.length_m,"diameter_m":0.5,"roughness_m":0.0001});
        let regulator = json!({"kind":"regulator","id":"reg","from":"r","to":"d",
                              "limits":{"internal_bypass_required":false}});
        let station = json!({
            "kind":"compressor_station","id":"station","from":"u","to":"s",
            "limits":{"internal_bypass_required":false,"outlet_max_pressure_pa_abs":6.2e6},
            "equipment":{
                "compressors":[{"kind":"piston","id":"unit","drive_id":"motor",
                    "speed_bounds_per_s":{"min":0.1,"max":20.0},"operating_volume_m3":1.0,
                    "max_torque_nm":1e7,"max_compression_ratio":2.0,"adiabatic_efficiency":0.8}],
                "drives":[{"kind":"gas_driven_motor","id":"motor","max_power_coefficients":[2e4,0,0],
                    "energy_rate_coefficients":[100.0,2.5,0.0],
                    "max_power_measurements":[],"energy_consumption_measurements":[]}],
                "configurations":[{"id":"one","stages":[{"number":1,"parallel_units":[
                    {"compressor_id":"unit","nominal_speed_per_s":4.0}]}]}]
            }
        });
        let (nodes, edges) = match self.case {
            Case::Active => (
                vec![
                    node("u", "entry"),
                    node("s", "interior"),
                    node("r", "interior"),
                    node("d", "exit"),
                ],
                vec![station, pipe, regulator],
            ),
            Case::Regulator => (
                vec![node("s", "entry"), node("r", "interior"), node("d", "exit")],
                vec![pipe, regulator],
            ),
            Case::Acoustic => (vec![node("s", "entry"), node("r", "exit")], vec![pipe]),
        };
        serde_json::from_value(json!({"nodes":nodes,"edges":edges})).unwrap()
    }

    fn schedule(self) -> BoundarySchedule {
        let knot = |time_s, pressure, transition| BoundaryKnot {
            time_s,
            conditions: self.conditions(pressure),
            transition,
        };
        let hold = Transition::Hold;
        let linear = Transition::Linear;
        let knots = match self.case {
            Case::Active => vec![
                knot(0.0, 5.57e6, hold),
                knot(24.0, 5.57e6, hold),
                knot(104.0, 5.44e6, linear),
                knot(120.0, 5.56e6, hold),
            ],
            Case::Acoustic => vec![knot(0.0, 5.0e6, hold), knot(1.25, 5.01e6, hold)],
            Case::Regulator => vec![
                knot(0.0, 6.0e6, hold),
                knot(3_600.0, 5.2e6, linear),
                knot(7_200.0, 5.2e6, hold),
                knot(10_800.0, 6.0e6, linear),
                knot(14_400.0, 6.0e6, hold),
            ],
        };
        let schedule = BoundarySchedule::new(knots).unwrap();
        if matches!(self.case, Case::Active) {
            let event = serde_json::from_value(json!({
                "id":"low-regulator-inlet", "quantity":{"kind":"node_pressure","node_id":"r"},
                "direction":"below", "threshold":5.18e6, "rearm_threshold":5.5e6,
                "time_tolerance_s":0.4,"delay_s":13.0,
                "action":{"kind":"regulate","element_id":"reg","regulation":regulation(28.0)}
            }))
            .unwrap();
            schedule.with_conditional_events(vec![event]).unwrap()
        } else {
            schedule
        }
    }

    fn conditions(self, pressure: f64) -> SimulationConditions {
        let conditions = match self.case {
            Case::Active => json!({
                "pressure_pa_abs":{"u":4.0e6,"d":3.0e6},
                "regulation":{"reg":regulation(50.0)},
                "stations":{"station":{"command":"in_service","configuration_id":"one",
                    "setpoint":{"quantity":"outlet_pressure_pa_abs","value":pressure},
                    "fuel_lhv_j_kg":50e6}}
            }),
            Case::Regulator => json!({"pressure_pa_abs":{"s":pressure,"d":3.0e6},
                                     "regulation":{"reg":regulation(50.0)}}),
            Case::Acoustic => json!({"pressure_pa_abs":{"s":pressure},
                                     "mass_injection_kg_s":{"r":0.0}}),
        };
        serde_json::from_value(conditions).unwrap()
    }
}

fn regulation(flow: f64) -> Value {
    json!({"command":"in_service","flow_setpoint_kg_s":flow,"min_inlet_pressure_pa_abs":5.0e6})
}

#[derive(Serialize)]
struct Observation {
    t: f64,
    integrator: Integrator,
    p_in: f64,
    p_out: f64,
    q_in: f64,
    q_out: f64,
    probe_p: f64,
    probe_q: f64,
    stock: f64,
    pressure_integral: f64,
    mass_boundary_total: f64,
    mass_step_balance: f64,
    stage_floor_s: Option<f64>,
    regulator_mode: Option<Value>,
    station: Option<Station>,
}

#[derive(Serialize)]
struct Station {
    p_suction: f64,
    q_input: f64,
    q_delivered: f64,
    shaft_w: Option<f64>,
    fuel: f64,
}

fn point_data(state: &TransientState, length: f64) -> (f64, f64, f64) {
    let points = &state.pipes["line"];
    let dx = length / (points.len() - 1) as f64;
    let probe = &points[(500.0 / dx).round() as usize];
    let integral = points
        .windows(2)
        .map(|p| (p[0].pressure_pa_abs + p[1].pressure_pa_abs) * dx / 2.0)
        .sum();
    (probe.pressure_pa_abs, probe.mass_flow_kg_s, integral)
}

fn observation(sample: &TimedSample, length: f64) -> Observation {
    let values = &sample.values;
    let state = &values.state;
    let points = &state.pipes["line"];
    let (probe_p, probe_q, pressure_integral) = point_data(state, length);
    let station = values
        .hydraulics
        .compressor_stations
        .get("station")
        .map(|detail| Station {
            p_suction: state.pressure_pa_abs["u"],
            q_input: detail.m_in_kg_s,
            q_delivered: detail.m_out_kg_s,
            shaft_w: detail.drives.first().map(|drive| drive.shaft_power_w),
            fuel: detail.fuel_kg_s,
        });
    let regulator_mode = state
        .modes
        .as_ref()
        .and_then(|modes| modes.elements.get("reg"))
        .map(|mode| serde_json::to_value(mode).unwrap());
    Observation {
        t: sample.time_s,
        integrator: sample.integrator,
        p_in: state.pressure_pa_abs["s"],
        p_out: state.pressure_pa_abs["r"],
        q_in: points[0].mass_flow_kg_s,
        q_out: points.last().unwrap().mass_flow_kg_s,
        probe_p,
        probe_q,
        stock: values.linepack_kg,
        pressure_integral,
        mass_boundary_total: state.cumulative_boundary_mass_kg,
        mass_step_balance: values.linepack_balance_error_kg,
        regulator_mode,
        station,
        stage_floor_s: values.inverse_cfl.as_ref().map(|floor| floor.seconds),
    }
}

fn execute(run: Run, error_estimator: ErrorEstimator) -> Value {
    let network = run.network();
    let schedule = run.schedule();
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&eos, &mixture, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(if matches!(run.case, Case::Acoustic) {
        PipeFriction::Frictionless
    } else {
        PipeFriction::Constant(0.02)
    });
    hydraulic.max_cell_length_m = Some(run.cell_m);
    let config = TransientConfig::new(hydraulic);
    let options = SolverOptions {
        integrator: run.integrator,
        step_control: StepControl {
            error_estimator,
            adaptive: run.adaptive,
            max_seconds: run.max_step_s,
            min_seconds: if matches!(run.case, Case::Regulator)
                && !run.adaptive
                && run.end_s.is_none()
            {
                1.0
            } else {
                0.1
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            ..Default::default()
        },
        options,
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let stationary = solve(
        &network,
        &schedule.sample(0.0).unwrap(),
        &config.hydraulic,
        None,
        stamp.clone(),
    )
    .unwrap();
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let (_, _, pressure_integral) = point_data(&initial, run.length_m);
    let mut rows = Vec::new();
    let outcome = simulate_observed_with_diagnostics(
        &network,
        &schedule,
        &config,
        &initial,
        run.duration(),
        stamp,
        |sample| {
            rows.push(observation(sample, run.length_m));
        },
    );
    let summary = match outcome {
        Ok(series) => json!({"status":"complete","accepted":series.accepted_steps,
            "rejected":series.rejected_steps,"restart_euler":series.restart_euler_steps,
            "reductions":series.step_reductions,"events":series.events,
            "monitoring":series.conditional_monitoring}),
        Err(failure) => json!({"status":"interrupted","error":failure.error.to_string(),
            "diagnostics":failure.diagnostics}),
    };
    json!({"name":run.label,"length_m":run.length_m,"cell_m":run.cell_m,
        "max_step_s":run.max_step_s,"adaptive":run.adaptive,"initial_pressure_integral":pressure_integral,
        "summary":summary,"observations":rows})
}

fn main() {
    let filter = std::env::args().nth(1);
    let a = |label, dx, dt| Run::new(Case::Active, label, ACTIVE_LENGTH, dx, dt);
    let c = |label, dx| Run {
        adaptive: true,
        ..Run::new(Case::Regulator, label, ACTIVE_LENGTH, dx, 60.0)
    };
    let wave = |label, length| Run::new(Case::Acoustic, label, length, 62.5, 0.3125);
    if filter.as_deref() == Some("b13-estimators") {
        for run in [
            Run {
                adaptive: true,
                ..a("active_dx125_dt4", 125.0, 4.0)
            },
            c("c1_adaptive_dx500", 500.0),
            c("c1_adaptive_dx200", 200.0),
        ] {
            for estimator in [ErrorEstimator::StepDoubling, ErrorEstimator::Embedded] {
                let mut row = execute(run, estimator);
                row["estimator"] = json!(estimator);
                println!("{row}");
            }
        }
        return;
    }
    let standard = [
        a("active_dx500_dt4", 500.0, 4.0),
        a("active_dx400_dt4", 400.0, 4.0),
        a("active_dx250_dt4", 250.0, 4.0),
        a("active_dx125_dt4", 125.0, 4.0),
        a("active_dx125_dt2", 125.0, 2.0),
        a("active_dx125_dt1", 125.0, 1.0),
        a("active_dx62_dt05", 62.5, 0.5),
        wave("acoustic_20_cells", 1250.0),
        wave("acoustic_24_cells", 1500.0),
        c("c1_adaptive_dx500", 500.0),
        c("c1_adaptive_dx250", 250.0),
        Run::new(
            Case::Regulator,
            "c1_imposed_dx500",
            ACTIVE_LENGTH,
            500.0,
            60.0,
        ),
    ];
    let end_s = 0.645498;
    let c1_local = |label, dx, parts, integrator| Run {
        end_s: Some(end_s),
        integrator,
        ..Run::new(Case::Regulator, label, ACTIVE_LENGTH, dx, end_s / parts)
    };
    let runs = match filter.as_deref() {
        Some("c1-domain") => vec![
            c("c1_domain_dx500", 500.0),
            c("c1_domain_dx400", 400.0),
            c("c1_domain_dx250", 250.0),
            c("c1_domain_dx200", 200.0),
            c("c1_domain_dx125", 125.0),
        ],
        Some("c1-local") => vec![
            c1_local(
                "c1_local_euler_dx500",
                500.0,
                1.0,
                Integrator::ImplicitEuler,
            ),
            c1_local("c1_local_tr_dx62", 62.5, 2.0, Integrator::TrBdf2),
            c1_local("c1_local_tr_dx31", 31.25, 4.0, Integrator::TrBdf2),
        ],
        Some("front-domain") => vec![
            wave("acoustic_19_cells", 1187.5),
            wave("acoustic_20_cells", 1250.0),
            wave("acoustic_21_cells", 1312.5),
            wave("acoustic_22_cells", 1375.0),
            wave("acoustic_23_cells", 1437.5),
            wave("acoustic_24_cells", 1500.0),
            wave("acoustic_25_cells", 1562.5),
        ],
        _ => standard
            .into_iter()
            .filter(|run| {
                filter
                    .as_deref()
                    .is_none_or(|prefix| run.label.starts_with(prefix))
            })
            .collect(),
    };
    for run in runs {
        eprintln!("{}…", run.label);
        println!("{}", execute(run, ErrorEstimator::default()));
    }
}
