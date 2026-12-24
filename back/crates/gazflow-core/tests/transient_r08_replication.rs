//! R08. Solve all hydraulically independent copies in one implicit system.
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
const BASE: f64 = 3_000_000.;
fn diameter() -> f64 {
    std::f64::consts::FRAC_1_PI.sqrt()
}

#[derive(Clone, Copy)]
struct Profile {
    length: f64,
    temperature: f64,
    gas_constant: f64,
    drop_per_hour: f64,
    pressure_drop: f64,
    flow_gain_per_hour: f64,
    withdrawal_from_stock: f64,
    relative_tolerance: f64,
}

const ORIGINAL: Profile = Profile {
    length: 3000.,
    temperature: 300.,
    gas_constant: 500.,
    drop_per_hour: 18_000.,
    pressure_drop: 0.,
    flow_gain_per_hour: 0.,
    withdrawal_from_stock: 0.025,
    relative_tolerance: 1e-14,
};

const RAMP: Profile = Profile {
    length: 3600.,
    temperature: 256.,
    gas_constant: 512.,
    drop_per_hour: 16_384.,
    pressure_drop: 1.,
    flow_gain_per_hour: 0.25,
    withdrawal_from_stock: 1. / 32.,
    relative_tolerance: 1e-15,
};

impl Profile {
    fn point(self, initial: f64, hour: f64, u: f64) -> PipePointState {
        let pressure_pa_abs = initial - self.drop_per_hour * hour - self.pressure_drop * u;
        PipePointState {
            pressure_pa_abs,
            density_kg_m3: pressure_pa_abs / (self.temperature * self.gas_constant),
            mass_flow_kg_s: 5. + hour * self.flow_gain_per_hour
                - (1. - u) * self.withdrawal_from_stock,
        }
    }
}

fn fixture(profile: Profile, anchors: &[f64]) -> (Network, SimulationConditions, TransientState) {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut start = SimulationConditions::default();
    let mut state: TransientState = serde_json::from_value(json!({
        "pressure_pa_abs": {}, "element_inlet_flow_kg_s": {}, "pipes": {}
    }))
    .unwrap();
    for (i, &p) in anchors.iter().enumerate() {
        let (a, b, line) = (format!("a{i}"), format!("b{i}"), format!("line{i}"));
        nodes.push(json!({"id":a,"kind":"entry","elevation_m":0.0}));
        nodes.push(json!({"id":b,"kind":"exit","elevation_m":0.0}));
        edges.push(
            json!({"kind":"pipe","id":line,"from":a,"to":b,"length_m":profile.length,
            "diameter_m":diameter(),"roughness_m":0.0}),
        );
        // The public topology stays connected. Each closed tie cuts the active graph.
        if i > 0 {
            let tie = format!("tie{i}");
            edges.push(json!({"kind":"valve","id":tie,"from":format!("b{}",i-1),"to":a}));
            start.closed_elements.insert(tie.clone());
            state.element_inlet_flow_kg_s.insert(tie, 0.);
        }
        start
            .pressure_pa_abs
            .insert(a.clone(), Pressure::from_pascals(p).unwrap());
        start
            .mass_injection_kg_s
            .insert(b.clone(), MassFlow::from_kg_per_second(-5.).unwrap());
        let points = [0., 0.5, 1.].map(|u| profile.point(p, 0., u));
        state
            .pressure_pa_abs
            .extend([(a, p), (b, points[2].pressure_pa_abs)]);
        state
            .element_inlet_flow_kg_s
            .insert(line.clone(), points[0].mass_flow_kg_s);
        state.pipes.insert(line, points.into());
    }
    let network = serde_json::from_value(json!({"nodes":nodes, "edges":edges})).unwrap();
    (network, start, state)
}

#[derive(Default, Debug, serde::Serialize)]
struct Errors {
    pressure_pa: f64,
    density_kg_m3: f64,
    flow_kg_s: f64,
    stock_kg: f64,
    vs_single_kg: f64,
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
            && self.vs_single_kg <= 1e-6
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

#[derive(Clone, Copy, PartialEq)]
enum Outputs {
    ObserveHourly,
    KeepHourly,
    FinalOnly,
}

fn run(profile: Profile, anchors: &[f64], hours: usize, outputs: Outputs) -> (Vec<f64>, Errors) {
    let (network, start, initial) = fixture(profile, anchors);
    network.validate().unwrap();
    network.validate_simulation(&start).unwrap();
    let duration = hours as f64 * HOUR;
    let mut end = start.clone();
    for p in end.pressure_pa_abs.values_mut() {
        *p = Pressure::from_pascals(p.pascals() - profile.drop_per_hour * hours as f64).unwrap();
    }
    for q in end.mass_injection_kg_s.values_mut() {
        *q = MassFlow::from_kg_per_second(-5. - profile.flow_gain_per_hour * hours as f64).unwrap();
    }
    let schedule = BoundarySchedule::new(vec![
        BoundaryKnot {
            time_s: 0.,
            conditions: start,
            transition: Transition::Hold,
        },
        BoundaryKnot {
            time_s: duration,
            conditions: end,
            transition: Transition::Linear,
        },
    ])
    .unwrap();
    let gas = IdealGas::with_specific_gas_constant(1750., profile.gas_constant).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(
        &gas,
        &mixture,
        Temperature::from_kelvin(profile.temperature).unwrap(),
    );
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(profile.length / 2.);
    let mut config = TransientConfig::new(hydraulic);
    let hourly = outputs == Outputs::KeepHourly;
    config.retain_outputs_only = !hourly;
    if outputs == Outputs::FinalOnly {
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
            relative_tolerance: profile.relative_tolerance,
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
    let n = anchors.len();
    let trace_balance = n == 2112 && hours == 24 && std::env::var_os("R08_BALANCE_TRACE").is_some();
    let mut previous_pipes = trace_balance.then(|| initial.pipes.clone());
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
            assert_eq!(
                s.detailed,
                outputs != Outputs::FinalOnly || s.time_s == duration
            );
            let v = &s.values;
            if let Some(previous) = &mut previous_pipes {
                assert!(v.hydraulics.compressor_stations.is_empty());
                assert_eq!(v.hydraulics.net_injection_kg_s.len(), 2 * n);
                let area = std::f64::consts::PI * diameter().powi(2) / 4.;
                eprintln!(
                    "R08_BALANCE {}",
                    json!({
                        "hour": stocks.len() + 1,
                        "seconds": HOUR,
                        "area_m2": area,
                        "cell_length_m": profile.length / 2.,
                        "relative_tolerance": profile.relative_tolerance,
                        "hourly": hourly,
                        "change_kg": v.linepack_change_kg,
                        "boundary_kg": v.net_boundary_mass_kg,
                        "balance_kg": v.linepack_balance_error_kg,
                        "max_cell_kg_s": v.cell_balance.max_error_kg_s,
                    })
                );
                for i in 0..n {
                    let line = format!("line{i}");
                    let density =
                        |points: &[PipePointState]| [0, 1, 2].map(|j| points[j].density_kg_m3);
                    let points = &v.state.pipes[&line];
                    let flow = [0, 1, 2].map(|j| points[j].mass_flow_kg_s);
                    eprintln!(
                        "R08_PIPE {}",
                        json!({
                            "copy": i,
                            "density_before": density(&previous[&line]),
                            "density_after": density(points),
                            "flow": flow,
                            "injection": [v.hydraulics.net_injection_kg_s[&format!("a{i}")],
                                          v.hydraulics.net_injection_kg_s[&format!("b{i}")]],
                        })
                    );
                }
                previous.clone_from(&v.state.pipes);
            }
            assert_eq!(
                v.hydraulics.pipe_cells.len(),
                if s.detailed { n } else { 0 }
            );
            assert_eq!(v.state.pipes.len(), n);
            assert_eq!(v.state.pressure_pa_abs.len(), 2 * n);
            assert_eq!(v.hydraulics.mass_flow_kg_s.len(), 2 * n - 1);
            for i in 1..n {
                assert_eq!(v.hydraulics.mass_flow_kg_s[&format!("tie{i}")], 0.);
            }
            let mut expected = 0.;
            for (i, &p) in anchors.iter().enumerate() {
                let h = s.time_s / HOUR;
                expected += 0.25 * profile.length * profile.point(p, h, 0.5).density_kg_m3;
                for (id, u) in [(format!("a{i}"), 0.), (format!("b{i}"), 1.)] {
                    record(
                        &mut errors.pressure_pa,
                        v.state.pressure_pa_abs[&id] - profile.point(p, h, u).pressure_pa_abs,
                    );
                }
                let line = format!("line{i}");
                let points = &v.state.pipes[&line];
                assert_eq!(points.len(), 3);
                if s.detailed {
                    assert_eq!(v.hydraulics.pipe_cells[&line].len(), 2);
                }
                for (point, u) in points.iter().zip([0., 0.5, 1.]) {
                    let reference = profile.point(p, h, u);
                    record(
                        &mut errors.pressure_pa,
                        point.pressure_pa_abs - reference.pressure_pa_abs,
                    );
                    record(
                        &mut errors.density_kg_m3,
                        point.density_kg_m3 - reference.density_kg_m3,
                    );
                    record(
                        &mut errors.flow_kg_s,
                        point.mass_flow_kg_s - reference.mass_flow_kg_s,
                    );
                }
            }
            record(&mut errors.stock_kg, v.linepack_kg - expected);
            record(
                &mut errors.boundary_kg,
                v.net_boundary_mass_kg + HOUR * profile.withdrawal_from_stock * n as f64,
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
    .unwrap();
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

fn original(anchors: &[f64], hours: usize) -> Vec<f64> {
    let (stocks, errors) = run(ORIGINAL, anchors, hours, Outputs::ObserveHourly);
    assert!(errors.passes(), "{errors:?}");
    stocks
}

#[test]
fn pressures_stay_local_while_inventory_scales_with_the_number_of_copies() {
    for hours in [2, 24] {
        let one = original(&[BASE], hours);
        for n in [2, 8] {
            let total = original(&vec![BASE; n], hours);
            for (mass, reference) in total.iter().zip(&one) {
                assert!((mass - n as f64 * reference).abs() <= 1e-6);
            }
        }
    }
}

#[test]
fn only_the_perturbed_copy_moves_and_a_missing_anchor_is_detected() {
    let pressures = [BASE, BASE + 20_000., BASE];
    let stocks = original(&pressures, 2);
    assert!((stocks[1] - (3. * 14_820. + 100.)).abs() <= 1e-6);
    let (mut network, mut conditions, _) = fixture(ORIGINAL, &pressures);
    conditions.pressure_pa_abs.remove("a1");
    // The stationary boundary contract requires a reference in each open component.
    let error = network.validate_simulation(&conditions).unwrap_err();
    assert_eq!(error.field, "pressure_pa_abs");
    assert_eq!(error.object, "a1");
    network.elements.retain(|e| e.link().id != "tie1");
    assert_eq!(network.validate().unwrap_err().field, "connectivity");
}

fn scaled(profile: Profile, n: usize, hours: usize, hourly: bool) -> (Vec<f64>, Errors, f64) {
    const P0: f64 = 3_145_728.;
    let outputs = if hourly {
        Outputs::KeepHourly
    } else {
        Outputs::FinalOnly
    };
    let (unit, reference) = run(profile, &[P0], hours, outputs);
    assert!(reference.passes(), "{reference:?}");
    let start = std::time::Instant::now();
    let (stocks, mut errors) = run(profile, &vec![P0; n], hours, outputs);
    let elapsed = start.elapsed().as_secs_f64();
    for (&mass, single) in stocks.iter().zip(unit) {
        record(&mut errors.vs_single_kg, mass - n as f64 * single);
    }
    (stocks, errors, elapsed)
}

#[test]
fn ramp_varies_both_density_and_flow() {
    for hourly in [false, true] {
        let (_, errors, _) = scaled(RAMP, 3, 2, hourly);
        assert!(errors.passes(), "{errors:?}");
    }
}

#[test]
fn balance_gate_rejects_a_large_residual_even_with_exact_stock() {
    let bad_step = Errors {
        step_kg: 1.01e-8,
        ..Default::default()
    };
    let bad_total = Errors {
        cumulative_kg: 1.01e-7,
        ..Default::default()
    };
    assert!(!bad_step.passes());
    assert!(!bad_total.passes());
}

#[test]
#[ignore = "R08 large scale, run in Linux Docker with --release --ignored --nocapture"]
fn ramp_at_scale() {
    let mut pass = true;
    for hours in [2, 24] {
        for n in [1, 16, 256, 2112] {
            for hourly in [false, true] {
                // A fresh test process isolates each Linux resident high-water mark.
                let key = format!("{hours}-{n}-{hourly}");
                if let Ok(case) = std::env::var("R08_CASE") {
                    if key != case {
                        continue;
                    }
                    let relative_tolerance = match std::env::var("R08_PRECISION").as_deref() {
                        Ok("initial") => ORIGINAL.relative_tolerance,
                        Ok("strict") => 5e-16,
                        Err(std::env::VarError::NotPresent) => RAMP.relative_tolerance,
                        _ => panic!("invalid R08_PRECISION"),
                    };
                    let profile = Profile {
                        relative_tolerance,
                        ..RAMP
                    };
                    let (stocks, errors, elapsed) = scaled(profile, n, hours, hourly);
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
                        "R08 {}",
                        json!({"relative_tolerance":relative_tolerance, "copies":n, "hours":hours,"hourly":hourly,
                        "final_kg":stocks.last().unwrap(),"max_abs":errors,"peak_kib":peak_kib,
                        "elapsed_s":elapsed,"pass":errors.passes()})
                    );
                    assert!(errors.passes(), "{errors:?}");
                    return;
                }
                let child = std::process::Command::new(std::env::current_exe().unwrap())
                    .args(["--ignored", "--exact", "ramp_at_scale", "--nocapture"])
                    .env("R08_CASE", &key)
                    .output()
                    .unwrap();
                let report = String::from_utf8(child.stderr).unwrap();
                eprint!("{report}");
                let unique = report
                    .lines()
                    .filter(|line| line.starts_with("R08 {"))
                    .count()
                    == 1;
                if !child.status.success() || !unique {
                    eprintln!("R08 failure for {key} ({})", child.status);
                    pass = false;
                }
            }
        }
    }
    assert!(std::env::var_os("R08_CASE").is_none(), "invalid R08_CASE");
    assert!(pass, "R08 campaign failed");
}
