//! R08. One pressure anchor drives a chain of unequal paths and open ties.
use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::SteadyConfig,
    transient::{
        BoundaryKnot, BoundarySchedule, PipePointState, TransientConfig, TransientState,
        Transition, simulate_observed,
    },
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;

const HOUR: f64 = 3600.;
const LENGTH: f64 = 3600.;
const AREA: f64 = 0.25;
const RT: f64 = 131_072.;

fn pressure(h: f64, s: f64) -> f64 {
    3_145_728. - 2048. * h - s
}
fn flow(h: f64, s: f64) -> f64 {
    5. + h / 4. + s / 256.
}

struct Reach {
    from: usize,
    to: usize,
    start: f64,
    share: f64,
    circulation: f64,
}

impl Reach {
    fn point(&self, h: f64, u: f64) -> PipePointState {
        let s = self.start + u;
        let p = pressure(h, s);
        PipePointState {
            pressure_pa_abs: p,
            density_kg_m3: p / RT,
            mass_flow_kg_s: self.share * flow(h, s) + self.circulation,
        }
    }
}

fn chain(n: usize) -> (Vec<f64>, Vec<Reach>) {
    let mut stations = vec![0.];
    let mut reaches = Vec::new();
    for i in 0..n {
        let a = 4 * i;
        let s = (3 * i) as f64;
        stations.extend([s + 1., s + 1., s + 2., s + 3.]);
        // The two branches share a pressure drop. The initial circulation
        // cancels at each junction, but persists in the absence of friction.
        for (middle, share, circulation) in [(a + 1, 0.25, 0.5), (a + 2, 0.75, -0.5)] {
            for (from, to) in [(a, middle), (middle, a + 3)] {
                reaches.push(Reach {
                    from,
                    to,
                    start: stations[from],
                    share,
                    circulation,
                });
            }
        }
        reaches.push(Reach {
            from: a + 3,
            to: a + 4,
            start: s + 2.,
            share: 1.,
            circulation: 0.,
        });
    }
    (stations, reaches)
}

fn fixture(stations: &[f64], reaches: &[Reach]) -> (Network, TransientState) {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut state: TransientState = serde_json::from_value(json!({
        "pressure_pa_abs": {}, "element_inlet_flow_kg_s": {}, "pipes": {}
    }))
    .unwrap();
    for (i, &s) in stations.iter().enumerate() {
        let kind = if i == 0 {
            "entry"
        } else if i + 1 == stations.len() {
            "exit"
        } else {
            "interior"
        };
        let id = format!("n{i}");
        nodes.push(json!({"id":id,"kind":kind,"elevation_m":0.0}));
        state.pressure_pa_abs.insert(id, pressure(0., s));
    }
    for (i, r) in reaches.iter().enumerate() {
        let id = format!("p{i}");
        let diameter = (4. * AREA * r.share / std::f64::consts::PI).sqrt();
        edges.push(json!({"kind":"pipe","id":id,"from":format!("n{}",r.from),
            "to":format!("n{}",r.to),"length_m":LENGTH,"diameter_m":diameter,"roughness_m":0.0}));
        let points = [0., 0.5, 1.].map(|u| r.point(0., u));
        state
            .element_inlet_flow_kg_s
            .insert(id.clone(), points[0].mass_flow_kg_s);
        state.pipes.insert(id, points.into());
    }
    let network = serde_json::from_value(json!({"nodes":nodes,"edges":edges})).unwrap();
    (network, state)
}

fn boundary(n: usize, h: f64) -> BoundaryKnot {
    let mut conditions = SimulationConditions::default();
    conditions.pressure_pa_abs.insert(
        "n0".into(),
        Pressure::from_pascals(pressure(h, 0.)).unwrap(),
    );
    conditions.mass_injection_kg_s.insert(
        format!("n{}", 4 * n),
        MassFlow::from_kg_per_second(-flow(h, (3 * n) as f64)).unwrap(),
    );
    BoundaryKnot {
        time_s: h * HOUR,
        conditions,
        transition: if h == 0. {
            Transition::Hold
        } else {
            Transition::Linear
        },
    }
}

#[derive(Default, Debug, serde::Serialize)]
struct Errors {
    pressure_pa: f64,
    density_kg_m3: f64,
    flow_kg_s: f64,
    stock_kg: f64,
    boundary_kg: f64,
    step_kg: f64,
    cumulative_kg: f64,
    cell_kg_s: f64,
}

impl Errors {
    fn passes(&self) -> bool {
        self.pressure_pa <= 0.001
            && self.density_kg_m3 <= 1e-8
            && self.flow_kg_s <= 1e-9
            && self.stock_kg <= 1e-6
            && self.boundary_kg <= 1e-6
            && self.step_kg <= 1e-8
            && self.cumulative_kg <= 1e-7
            && self.cell_kg_s <= 1e-10
    }
}

fn record(max: &mut f64, error: f64) {
    assert!(error.is_finite());
    *max = max.max(error.abs());
}

fn run(n: usize, hours: usize, hourly: bool) -> (Vec<f64>, Errors) {
    let (stations, reaches) = chain(n);
    let extent = (3 * n) as f64;
    let (network, initial) = fixture(&stations, &reaches);
    network.validate().unwrap();
    let start = boundary(n, 0.);
    network.validate_simulation(&start.conditions).unwrap();
    let schedule = BoundarySchedule::new(vec![start, boundary(n, hours as f64)]).unwrap();
    let duration = hours as f64 * HOUR;
    let gas = IdealGas::with_specific_gas_constant(1750., 512.).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(&gas, &mixture, Temperature::from_kelvin(256.).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(LENGTH / 2.);
    let mut config = TransientConfig::new(hydraulic);
    config.retain_outputs_only = !hourly;
    if !hourly {
        config.output_times_s = Some(vec![duration]);
    }
    let stamp = ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            convective_term: false,
            // Analytic isothermal reference: the storage law is pinned.
            pipe_storage: PipeStorage::Isothermal,
            ..Default::default()
        },
        SolverOptions {
            integrator: Integrator::ImplicitEuler,
            relative_tolerance: 1e-14,
            continuity_tolerance: 1e-12,
            step_control: StepControl {
                adaptive: false,
                max_seconds: HOUR,
                ..Default::default()
            },
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(&network).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(&schedule).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap();
    let mut errors = Errors::default();
    let mut stocks = Vec::new();
    let series = simulate_observed(
        &network,
        &schedule,
        &config,
        &initial,
        duration,
        stamp,
        |s| {
            assert_eq!(s.time_s, (stocks.len() + 1) as f64 * HOUR);
            assert_eq!(s.integrator, Integrator::ImplicitEuler);
            assert_eq!(s.detailed, hourly || s.time_s == duration);
            let v = &s.values;
            let h = s.time_s / HOUR;
            assert_eq!(v.state.pressure_pa_abs.len(), 4 * n + 1);
            assert_eq!(v.hydraulics.net_injection_kg_s.len(), 4 * n + 1);
            assert_eq!(v.state.pipes.len(), 5 * n);
            assert_eq!(
                v.hydraulics.pipe_cells.len(),
                if s.detailed { 5 * n } else { 0 }
            );
            for (i, &position) in stations.iter().enumerate() {
                let id = format!("n{i}");
                let q = if i == 0 {
                    flow(h, 0.)
                } else if i == 4 * n {
                    -flow(h, extent)
                } else {
                    0.
                };
                record(
                    &mut errors.pressure_pa,
                    v.state.pressure_pa_abs[&id] - pressure(h, position),
                );
                record(
                    &mut errors.flow_kg_s,
                    v.hydraulics.net_injection_kg_s[&id] - q,
                );
            }
            for (i, r) in reaches.iter().enumerate() {
                let id = format!("p{i}");
                let points = &v.state.pipes[&id];
                assert_eq!(points.len(), 3);
                if s.detailed {
                    assert_eq!(v.hydraulics.pipe_cells[&id].len(), 2);
                }
                for (p, u) in points.iter().zip([0., 0.5, 1.]) {
                    let exact = r.point(h, u);
                    record(
                        &mut errors.pressure_pa,
                        p.pressure_pa_abs - exact.pressure_pa_abs,
                    );
                    record(
                        &mut errors.density_kg_m3,
                        p.density_kg_m3 - exact.density_kg_m3,
                    );
                    record(
                        &mut errors.flow_kg_s,
                        p.mass_flow_kg_s - exact.mass_flow_kg_s,
                    );
                }
            }
            let stock = extent * AREA * LENGTH * pressure(h, extent / 2.) / RT;
            record(&mut errors.stock_kg, v.linepack_kg - stock);
            record(
                &mut errors.boundary_kg,
                v.net_boundary_mass_kg + HOUR * extent / 256.,
            );
            record(&mut errors.step_kg, v.linepack_balance_error_kg);
            record(
                &mut errors.cumulative_kg,
                v.state.cumulative_balance_error_kg,
            );
            record(&mut errors.cell_kg_s, v.cell_balance.max_error_kg_s);
            stocks.push(v.linepack_kg);
        },
    )
    .unwrap_or_else(|e| panic!("after {} h: {errors:?} {e}", stocks.len()));
    assert!(!series.initial_equilibrium.is_equilibrium);
    assert_eq!(stocks.len(), hours);
    assert_eq!(series.accepted_steps, hours);
    assert_eq!(series.implicit_stages as usize, hours);
    assert_eq!(series.rejected_steps, 0);
    assert!(series.step_reductions.is_empty());
    assert_eq!(series.samples.len(), if hourly { hours } else { 1 });
    for (i, sample) in series.samples.iter().enumerate() {
        let hour = if hourly { i + 1 } else { hours };
        assert_eq!(sample.time_s, hour as f64 * HOUR);
        assert!(sample.detailed);
        assert_eq!(sample.values.linepack_kg, stocks[hour - 1]);
    }
    (stocks, errors)
}

#[test]
fn open_ties_carry_accelerating_flow() {
    for hourly in [false, true] {
        let (_, errors) = run(4, 2, hourly);
        assert!(errors.passes(), "{errors:?}");
    }
}

#[test]
#[ignore = "R08 extended campaign, Linux Docker with --release --ignored --nocapture"]
fn connected_day() {
    let mut pass = true;
    let hours = 24;
    for n in [16, 256, 1049] {
        for hourly in [false, true] {
            // A fresh test process isolates each Linux resident high-water mark.
            let key = format!("{hours}-{n}-{hourly}");
            if let Ok(case) = std::env::var("R08_CONNECTED_CASE") {
                if key != case {
                    continue;
                }
                let start = std::time::Instant::now();
                let (stocks, errors) = run(n, hours, hourly);
                let elapsed = start.elapsed().as_secs_f64();
                let status = std::fs::read_to_string("/proc/self/status").unwrap();
                let peak_kib: u64 = status
                    .lines()
                    .find_map(|s| s.strip_prefix("VmHWM:"))
                    .unwrap()
                    .trim()
                    .strip_suffix(" kB")
                    .unwrap()
                    .parse()
                    .unwrap();
                assert!(peak_kib > 0 && elapsed > 0.);
                eprintln!(
                    "R08_CONNECTED {}",
                    json!({"loops":n, "hours":hours,"hourly":hourly,
                        "final_kg":stocks.last().unwrap(),"max_abs":errors,"peak_kib":peak_kib,
                        "elapsed_s":elapsed,"pass":errors.passes()})
                );
                assert!(errors.passes(), "{errors:?}");
                return;
            }
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "connected_day", "--nocapture"])
                .env("R08_CONNECTED_CASE", &key)
                .output()
                .unwrap();
            let report = String::from_utf8(child.stderr).unwrap();
            eprint!("{report}");
            let unique = report
                .lines()
                .filter(|line| line.starts_with("R08_CONNECTED {"))
                .count()
                == 1;
            if !child.status.success() || !unique {
                eprintln!("R08 failure for {key} ({})", child.status);
                pass = false;
            }
        }
    }
    assert!(
        std::env::var_os("R08_CONNECTED_CASE").is_none(),
        "invalid R08_CONNECTED_CASE"
    );
    assert!(pass, "R08 campaign failed");
}
