//! S1. Prescribed flow integrals, isolated pipe stock and isolation pressure.
use gazflow_core::{
    elements::{active::ActiveMode, pipe::PipeFriction, regulator::RegulatorMode},
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, EventMonitoringStatus, InjectionCompositionKnot,
        TransientConfig, TransientSeries, TransientState, Transition, UnresolvedEventReason,
        adaptation::{RefinementPolicy, RefinementStudy, Stop},
        initial_state, simulate, step_tr_bdf2,
    },
    units::{ReferenceConditions, Temperature},
};
use serde_json::json;

const DT: f64 = 120.0;
const MASS_TOL_KG: f64 = 1e-7;

fn check(kg: f64, expected: f64) {
    assert!(
        (kg - expected).abs() <= MASS_TOL_KG,
        "{kg} kg, expected {expected} kg"
    );
}

fn pipe() -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":1000.0,
             "diameter_m":1.0,"roughness_m":0.0}
        ]
    }))
    .unwrap()
}

fn stamp(adaptive: bool, quality: bool, max_seconds: f64) -> ModelStamp {
    with_control(
        quality,
        StepControl {
            adaptive,
            max_seconds,
            ..Default::default()
        },
    )
}

fn with_control(quality: bool, step_control: StepControl) -> ModelStamp {
    model(quality, step_control, Integrator::TrBdf2)
}

fn model(quality: bool, step_control: StepControl, integrator: Integrator) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            pipe_storage: PipeStorage::Isothermal,
            quality,
            ..Default::default()
        },
        SolverOptions {
            integrator,
            step_control,
            ..Default::default()
        },
        Fingerprint::from_bytes(b"closed pipe"),
        Fingerprint::from_bytes(b"flow jumps"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn fixture(track: bool, test: impl FnOnce(&Network, &TransientConfig<'_>, &TransientState)) {
    let n = pipe();
    let methane = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Constant(1e-6));
    hydraulic.max_cell_length_m = Some(100.0);
    let rest = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6}, "mass_injection_kg_s":{"b":0.0}
    }))
    .unwrap();
    let steady = steady::solve(&n, &rest, &hydraulic, None, stamp(false, false, DT)).unwrap();
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    if track {
        quality.injection_composition.insert("a".into(), methane);
        hydraulic.quality = Some(&quality);
    }
    let mut config = TransientConfig::new(hydraulic);
    config.measure_exit_masses = true;
    let initial = initial_state(&n, &config, &steady).unwrap();
    test(&n, &config, &initial);
}

fn rates(a: f64, b: f64) -> SimulationConditions {
    serde_json::from_value(json!({"mass_injection_kg_s":{"a":a,"b":b}})).unwrap()
}

fn hold(time_s: f64, a: f64, b: f64) -> BoundaryKnot {
    BoundaryKnot {
        time_s,
        conditions: rates(a, b),
        transition: Transition::Hold,
    }
}

fn stock(
    n: &Network,
    initial: &TransientState,
    series: &TransientSeries,
    exact: impl Fn(f64) -> f64,
) {
    let before = initial.linepack_kg(n).unwrap();
    let mut last_kg = 0.0;
    for sample in &series.samples {
        let v = &sample.values;
        let kg = exact(sample.time_s);
        check(v.net_boundary_mass_kg, kg - last_kg);
        check(v.linepack_change_kg, kg - last_kg);
        check(v.state.linepack_kg(n).unwrap() - before, kg);
        check(
            v.state.cumulative_boundary_mass_kg - initial.cumulative_boundary_mass_kg,
            kg,
        );
        check(v.state.cumulative_balance_error_kg, 0.0);
        last_kg = kg;
    }
}

#[test]
fn raw_trapezoid_uses_the_old_flow_even_when_its_own_balance_closes() {
    fixture(false, |n, config, initial| {
        let right = rates(2.0, 0.0);
        // This primitive has no knot or initial right limit. Its starting rate is zero.
        let raw = step_tr_bdf2(
            n,
            &right,
            &right,
            config,
            initial,
            DT,
            stamp(false, false, DT),
        )
        .unwrap();
        check(raw.values().linepack_balance_error_kg, 0.0);
        check(
            240.0 - raw.values().linepack_change_kg,
            240.0 * std::f64::consts::SQRT_2 / 4.0,
        );
    });
}

#[test]
fn initial_step_uses_the_right_rate_in_stock_and_transport_without_a_ramp() {
    for track in [false, true] {
        fixture(track, |n, config, initial| {
            let plan = BoundarySchedule::new(vec![hold(0.0, 2.0, 0.0)]).unwrap();
            for adaptive in [false, true] {
                let series =
                    simulate(n, &plan, config, initial, DT, stamp(adaptive, track, DT)).unwrap();
                assert_eq!(series.accepted_steps, 1);
                assert_eq!(series.restart_euler_steps, 1);
                let first = &series.samples[0];
                assert_eq!(first.time_s, DT);
                assert_eq!(first.integrator, Integrator::ImplicitEuler);
                stock(n, initial, &series, |t| 2.0 * t);
                check(first.values.net_boundary_mass_kg, 240.0);
                if track {
                    let parcel = &first.values.quality.as_ref().unwrap().balance;
                    check(parcel.injected_mass_kg, 240.0);
                    check(parcel.final_mass_kg - parcel.initial_mass_kg, 240.0);
                    assert!(
                        parcel
                            .component_residual_moles()
                            .iter()
                            .all(|r| r.abs() < 1e-7)
                    );
                }
            }
        });
    }
}

#[test]
fn initial_recipe_jump_changes_mass_at_fixed_normal_volume_on_every_replay() {
    let network = pipe();
    let methane = Composition::pure(Component::Methane);
    let mix = Composition::methane_hydrogen(0.05).unwrap();
    let reference = ReferenceConditions::default();
    let eos = IdealGas::new(2200.0).unwrap();
    let volume = 2.0;
    // Independent ideal-gas integral with the GERG molar masses in kg/mol.
    let moles_s = volume * reference.pressure_pa.pascals()
        / (8.314_462_618_153_24 * reference.temperature_k.kelvin());
    let rate = |h2: f64| moles_s * ((1.0 - h2) * 0.016_042_46 + h2 * 0.002_015_88);
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    quality.injection_composition.insert("b".into(), methane);
    let mut hydraulic = SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.max_cell_length_m = Some(500.0);
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.quality = Some(&quality);
    let mut config = TransientConfig::new(hydraulic);
    config.measure_exit_masses = true;
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        transition: Transition::Hold,
        conditions: serde_json::from_value(json!({
            "pressure_pa_abs":{"a":3e6},
            "normal_volume_flow":{"b":{"value":volume,"reference":reference}}
        }))
        .unwrap(),
    }])
    .unwrap()
    .with_injection_composition(vec![
        InjectionCompositionKnot {
            time_s: 0.0,
            injection_composition: [("b".into(), mix)].into(),
        },
        InjectionCompositionKnot {
            time_s: 8.0,
            injection_composition: Default::default(),
        },
    ])
    .unwrap();
    let model = stamp(false, true, 8.0);
    let campaign = RefinementStudy {
        network: &network,
        schedule: &schedule,
        config: &config,
        model: *model.model_options(),
        solver: *model.solver_options(),
        duration_s: 16.0,
    }
    .run(RefinementPolicy {
        pressure_pa: 1e6,
        flow_kg_s: 1e3,
        mole_fraction: 0.01,
        max_cells: 4,
        max_runs: 2,
        max_steps_per_run: 10,
    });
    assert!(matches!(campaign.stop, Stop::RunBudget), "{:?}", campaign.stop);
    assert_eq!(campaign.runs.len(), 2);
    for run in campaign.runs {
        assert!(!run.series.initial_equilibrium.is_equilibrium);
        assert_eq!(run.series.restart_euler_steps, 2);
        assert!((run.initial.pipes["p"][0].mass_flow_kg_s + rate(0.0)).abs() < 1e-10);
        let mut start = 0.0;
        for sample in run.series.samples {
            if start == 0.0 || start == 8.0 {
                assert_eq!(sample.integrator, Integrator::ImplicitEuler);
            }
            let h2 = if start < 8.0 { 0.05 } else { 0.0 };
            let elapsed = sample.time_s - start;
            let expected = rate(h2) * elapsed;
            check(-sample.values.exit_mass_kg.as_ref().unwrap()["b"], expected);
            let parcel = &sample.values.quality.as_ref().unwrap().balance;
            check(parcel.injected_mass_kg, expected);
            let injected = parcel.injected_moles[Component::Hydrogen as usize];
            assert!((injected - moles_s * h2 * elapsed).abs() < 1e-7);
            check(parcel.mass_residual_kg(), 0.0);
            assert!(parcel.component_residual_moles().iter().all(|r| r.abs() < 1e-7));
            start = sample.time_s;
        }
    }
}

#[test]
fn a_declared_jump_and_a_restart_at_the_knot_integrate_each_side_once() {
    fixture(false, |n, config, initial| {
        let run = |start, knots, duration| {
            simulate(
                n,
                &BoundarySchedule::new(knots).unwrap(),
                config,
                start,
                duration,
                stamp(false, false, DT),
            )
            .unwrap()
        };
        let full = run(
            initial,
            vec![
                hold(0.0, 0.0, 0.0),
                hold(DT, 2.0, 0.0),
                hold(2.0 * DT, -2.0, 0.0),
            ],
            3.0 * DT,
        );
        assert_eq!(full.samples[0].integrator, Integrator::TrBdf2);
        assert_eq!(full.restart_euler_steps, 2);
        stock(n, initial, &full, |t| {
            2.0 * (t - DT).clamp(0.0, DT) - 2.0 * (t - 2.0 * DT).max(0.0)
        });
        let at_knot = full.samples.iter().find(|s| s.time_s == 2.0 * DT).unwrap();
        assert_eq!(at_knot.values.hydraulics.net_injection_kg_s["a"], 2.0);
        let saved = serde_json::to_vec(&at_knot.values.state).unwrap();
        let restart: TransientState = serde_json::from_slice(&saved).unwrap();
        let reversed = run(&restart, vec![hold(0.0, -2.0, 0.0)], DT);
        assert_eq!(reversed.restart_euler_steps, 1);
        stock(n, &restart, &reversed, |t| -2.0 * t);
        check(
            reversed
                .samples
                .last()
                .unwrap()
                .values
                .state
                .cumulative_boundary_mass_kg,
            0.0,
        );
        let same = run(&restart, vec![hold(0.0, 2.0, 0.0)], DT);
        assert!(!same.initial_equilibrium.is_equilibrium);
        assert_eq!(same.restart_euler_steps, 0);
        stock(n, &restart, &same, |t| 2.0 * t);
    });
}

#[test]
fn matching_net_flow_cannot_hide_opposite_boundary_jumps() {
    fixture(false, |n, config, initial| {
        for q in [2.0, -2.0] {
            let plan = BoundarySchedule::new(vec![hold(0.0, q, -q)]).unwrap();
            let series = simulate(n, &plan, config, initial, DT, stamp(false, false, DT)).unwrap();
            stock(n, initial, &series, |_| 0.0);
            let first = &series.samples[0];
            assert_eq!(first.integrator, Integrator::ImplicitEuler);
            check(first.values.exit_mass_kg.as_ref().unwrap()["b"], q * DT);
        }
    });
}

#[test]
fn linear_ramp_keeps_its_initial_trace_then_jumps_at_its_end() {
    fixture(false, |n, config, initial| {
        let mut end = hold(DT, -1.0, 0.0);
        end.transition = Transition::Linear;
        let plan = BoundarySchedule::with_left_limits(
            vec![hold(0.0, 0.0, 0.0), end],
            vec![rates(0.0, 0.0), rates(2.0, 0.0)],
        )
        .unwrap();
        let series =
            simulate(n, &plan, config, initial, 2.0 * DT, stamp(false, false, DT)).unwrap();
        assert_eq!(series.samples[0].integrator, Integrator::TrBdf2);
        assert_eq!(series.samples[1].integrator, Integrator::ImplicitEuler);
        assert_eq!(series.restart_euler_steps, 1);
        stock(n, initial, &series, |t| {
            t.min(DT).powi(2) / DT - (t - DT).max(0.0)
        });
    });
}

#[test]
fn a_delayed_isolation_keeps_the_stock_and_mean_pressure_even_when_the_crossing_is_unresolved() {
    // The imposed 500 Pa/s ramp crosses 3 037 500 Pa at exactly 75 s.
    // The ramp continues after closure. The isolated volume may support
    // pressure waves but its spatial mean is fixed by the ideal gas law.
    let n: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"source","kind":"entry","elevation_m":0.0},
            {"id":"a","kind":"interior","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"valve","id":"gate","from":"source","to":"a"},
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":1000.0,
             "diameter_m":1.0,"roughness_m":0.0}
        ]
    }))
    .unwrap();
    let pressure = |time_s| BoundaryKnot {
        time_s,
        conditions: serde_json::from_value(json!({
            "pressure_pa_abs":{"source":3e6 + 500.0 * time_s}, "mass_injection_kg_s":{"b":0.0}
        }))
        .unwrap(),
        transition: Transition::Linear,
    };
    let plan = BoundarySchedule::new(vec![pressure(0.0), pressure(240.0)])
        .unwrap()
        .with_conditional_events(vec![serde_json::from_value(json!({
            "id":"isolate", "quantity":{"kind":"node_pressure","node_id":"source"},
            "direction":"above", "threshold":3_037_500.0, "time_tolerance_s":4.0, "delay_s":60.0,
            "action":{"kind":"close","element_id":"gate"}
        })).unwrap()])
        .unwrap();
    let methane = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(100.0);
    let config = TransientConfig::new(hydraulic);
    for (minimum, resolved) in [(2.0, true), (60.0, false)] {
        let model = with_control(
            false,
            StepControl {
                adaptive: false,
                min_seconds: minimum,
                max_seconds: 60.0,
                ..Default::default()
            },
        );
        let steady = steady::solve(
            &n,
            &plan.sample(0.0).unwrap(),
            &config.hydraulic,
            None,
            model.clone(),
        )
        .unwrap();
        let initial = initial_state(&n, &config, &steady).unwrap();
        let series = simulate(&n, &plan, &config, &initial, 240.0, model).unwrap();
        assert_eq!(series.events.len(), 1);
        let event = &series.events[0];
        assert!(event.bracket_start_s <= 75.0 && 75.0 < event.trigger_time_s);
        assert_eq!(event.tolerance_met, resolved);
        assert_eq!(event.action_time_s, event.trigger_time_s + 60.0);
        let monitoring = series.conditional_monitoring.unwrap();
        if resolved {
            assert!(event.trigger_time_s - event.bracket_start_s <= 4.0);
            assert_eq!(monitoring.status, EventMonitoringStatus::Sampled);
            assert!(monitoring.unresolved_intervals.is_empty());
        } else {
            assert_eq!(monitoring.status, EventMonitoringStatus::Unresolved);
            assert_eq!(monitoring.unresolved_intervals.len(), 1);
            let interval = &monitoring.unresolved_intervals[0];
            assert_eq!(interval.reason, UnresolvedEventReason::TimeTolerance);
            assert_eq!((interval.start_time_s, interval.end_time_s), (60.0, 120.0));
        }
        let i = series
            .samples
            .iter()
            .position(|s| s.time_s == event.action_time_s)
            .unwrap();
        let left = &series.samples[i].values;
        assert!(left.hydraulics.mass_flow_kg_s["gate"].abs() > 0.01);
        assert_eq!(series.samples[i + 1].integrator, Integrator::ImplicitEuler);
        let mean_pa = 150_000.0 * left.linepack_kg / (std::f64::consts::FRAC_PI_4 * 1000.0);
        for sample in &series.samples[i + 1..] {
            let v = &sample.values;
            assert_eq!(v.hydraulics.mass_flow_kg_s["gate"], 0.0);
            check(v.linepack_kg, left.linepack_kg);
            check(v.net_boundary_mass_kg, 0.0);
            let points = &v.state.pipes["p"];
            let measured_pa = points
                .windows(2)
                .map(|w| (w[0].pressure_pa_abs + w[1].pressure_pa_abs) / 2.0)
                .sum::<f64>()
                / (points.len() - 1) as f64;
            assert!((measured_pa - mean_pa).abs() < 1e-4);
        }
        assert_eq!(series.samples.last().unwrap().time_s, 240.0);
    }
}

#[test]
fn a_regulator_can_trap_the_error_in_its_sampled_isolation_pressure() {
    check_isolation_pressure(false);
    check_isolation_pressure(true);
}

fn check_isolation_pressure(upstream: bool) {
    // At zero flow, downstream b follows the running maximum of min(inlet, setpoint).
    // Upstream b follows the running minimum of max(outlet, setpoint).
    // Both ramps continue through 75 s, with no scheduled knot there.
    // The parallel pipe gives the system storage independent of b.
    const CROSSING_PA: f64 = 3_037_500.0;
    let (from, to, target, sign) = if upstream {
        ("b", "a", "inlet_pressure_setpoint_pa_abs", -1.0)
    } else {
        ("a", "b", "pressure_setpoint_pa_abs", 1.0)
    };
    let pressure = |t: f64| CROSSING_PA + sign * 500.0 * (t - 75.0);
    let n: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0},
            {"id":"d","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"id":"r","kind":"regulator","from":from,"to":to,
             "limits":{"internal_bypass_required":true}},
            {"id":"p","kind":"pipe","from":"a","to":"d","length_m":1000.0,
             "diameter_m":1.0,"roughness_m":0.0}
        ]
    }))
    .unwrap();
    let command = |time_s| BoundaryKnot {
        time_s,
        conditions: serde_json::from_value(json!({
            "pressure_pa_abs":{"a":pressure(time_s)},
            "mass_injection_kg_s":{"b":0.0,"d":0.0},
            "regulation":{"r":{"command":"in_service",(target):2.0 * CROSSING_PA - pressure(time_s)}}
        }))
        .unwrap(),
        transition: Transition::Linear,
    };
    let plan = BoundarySchedule::new(vec![command(0.0), command(240.0)]).unwrap();
    let methane = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(1750.0, 500.0).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &methane, Temperature::from_kelvin(300.0).unwrap());
    hydraulic.friction = Some(PipeFriction::Frictionless);
    let config = TransientConfig::new(hydraulic);
    let p0 = pressure(0.0);
    let rest = json!({"pressure_pa_abs":p0,"mass_flow_kg_s":0.0,"density_kg_m3":p0/150_000.0});
    let initial: TransientState = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":p0,"b":p0,"d":p0},
        "element_inlet_flow_kg_s":{"p":0.0,"r":0.0},
        "pipes":{"p":[rest, rest]}
    }))
    .unwrap();
    for integrator in [Integrator::ImplicitEuler, Integrator::TrBdf2] {
        for dt in [60.0, 30.0, 15.0] {
            let control = StepControl {
                adaptive: false,
                min_seconds: dt,
                max_seconds: dt,
                ..Default::default()
            };
            let series = simulate(
                &n,
                &plan,
                &config,
                &initial,
                240.0,
                model(false, control, integrator),
            )
            .unwrap();
            let mut nearest = 75.0_f64;
            for sample in &series.samples {
                let t = sample.time_s;
                let h = &sample.values.hydraulics;
                if sample.integrator == Integrator::TrBdf2 {
                    let stage_time = t - (std::f64::consts::SQRT_2 - 1.0) * dt;
                    nearest = nearest.min((75.0 - stage_time).abs());
                }
                nearest = nearest.min((75.0 - t).abs());
                let expected = CROSSING_PA - sign * 500.0 * nearest;
                let p = h.pressure_pa_abs["b"];
                assert!(
                    (p - expected).abs() <= 1.0,
                    "{target} {integrator:?} dt={dt} t={t} p={p} expected={expected}"
                );
                assert!(h.mass_flow_kg_s["r"].abs() < 1e-8);
                if t > 120.0 {
                    assert_eq!(
                        h.element_modes["r"],
                        ActiveMode::Regulator(RegulatorMode::AutomaticClosed)
                    );
                }
            }
            let end = series.samples.last().unwrap();
            assert_eq!(end.time_s, 240.0);
            let error = CROSSING_PA - end.values.hydraulics.pressure_pa_abs["b"];
            eprintln!(
                "{target} {integrator:?} dt={dt} s, trapped error={error} Pa, rejected={}",
                series.rejected_steps
            );
            assert!(error.abs() <= 7501.0);
            if dt == 60.0 {
                assert!((error - sign * 7500.0).abs() <= 1.0);
            } else if dt == 15.0 {
                assert!(error.abs() <= 1.0);
            }
        }
    }
}
