//! S4. Tests through production transport, hydraulic stages, adaptive stepping and restart.
use std::{collections::BTreeMap, f64::consts::PI};

use gazflow_core::{
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions, StepControl},
    quality::{
        QualityInput,
        batches::{Batch, BatchColumn},
        transport::{
            PipeThermalCell, PipeThermalForcing, ThermalPhase, TransportFlows, TransportState,
        },
    },
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    thermal::{
        ThermalInput,
        multilayer::{Annulus, Gas, Input},
        radial::{DynamicThermalInput, RadialPipeInput},
    },
    transient::{
        adaptation::{RefinementStudy, Stop, ThermalDeparture, ThermalGrowth},
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, TransientResult, TransientState,
        Transition, initial_state, simulate, step_euler,
    },
    units::{Pressure, Temperature},
};
use serde_json::json;
use sha2::{Digest, Sha256};

const P: f64 = 3e6;
const CP: f64 = 2200.0;
const R: f64 = 500.0;

fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn material() -> Input {
    let layer = |radius, k, capacity, cells| Annulus {
        outer_radius_m: radius,
        conductivity_w_m_k: k,
        volumetric_capacity_j_m3_k: capacity,
        cells,
    };
    Input {
        inner_radius_m: 0.3,
        gas_film_w_m2_k: 8.0,
        wall: layer(0.312, 45.0, 3.6e6, 2),
        wall_coating_contact_m2_k_w: 0.001,
        coating: layer(0.316, 0.4, 1.5e6, 2),
        coating_soil_contact_m2_k_w: 0.003,
        soil: layer(1.5, 1.6, 2.1e6, 16),
    }
}

fn network() -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0},
                 {"id":"b","kind":"exit","elevation_m":0}],
        "edges":[{"kind":"pipe","id":"p","from":"a","to":"b","length_m":100.0,
                  "diameter_m":0.6,"roughness_m":0.00005}]
    })).unwrap()
}

fn boundaries(p: f64, outflow: f64) -> SimulationConditions {
    serde_json::from_value(json!({
        "pressure_pa_abs":{"a":p},"mass_injection_kg_s":{"b":-outflow}
    })).unwrap()
}

fn heat(pipe: Input) -> ThermalInput {
    let mut heat: ThermalInput = serde_json::from_value(json!({
        "ground_temperature_k":286.0,"injection_temperature_k":{"a":280.0,"b":310.0},
        "dynamic":{}, "max_iterations":80,"damping":0.8,
        "temperature_tolerance_k":1e-8,"pressure_tolerance_pa":1e-4
    })).unwrap();
    heat.dynamic.as_mut().unwrap().multilayer.insert("p".into(), pipe);
    heat
}

fn stamp(thermal: bool, quality: bool, integrator: Integrator) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            thermal,
            quality,
            ..Default::default()
        },
        SolverOptions {
            integrator,
            step_control: StepControl { max_seconds: 4.0, ..Default::default() },
            ..Default::default()
        },
        Fingerprint::from_bytes(b"pipe-100m"),
        Fingerprint::from_bytes(b"multilayer-fixture"),
        EosEvaluation::Direct,
    ).unwrap()
}

fn check_ledgers(result: &TransientResult) -> [f64; 3] {
    let thermal = result.thermal.as_ref().unwrap();
    let balance = &thermal.balance;
    let layers = balance.multilayer.as_ref().unwrap();
    assert_eq!(balance.ground_to_gas_j, 0.0);
    assert!(balance.radial.is_none());
    assert!(balance.enthalpy_residual_j().abs() < 1e-4);
    assert!(thermal.internal_energy_residual_j.abs() < 1e-4);
    assert!(thermal.coupled_internal_energy_residual_j.unwrap().abs() < 1e-3);
    for error in layers.layer_residuals_j() {
        assert!(error.abs() < 1e-3, "layer residual {error} J");
    }
    let history = &result.state.quality.as_ref().unwrap().transport;
    assert_eq!(&thermal.multilayer_cells, history.multilayer_cells());
    if let Some(q) = &result.quality {
        assert!(q.balance.mass_residual_kg().abs() < 1e-8);
        for residual in q.balance.component_residual_moles() {
            assert!(residual.abs() < 1e-6);
        }
    }
    layers.final_j
}

#[test]
fn reverse_hydrogen_pressure_work_and_exact_restart() {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let forward = boundaries(P, 0.1);
    let reverse = boundaries(P - 4000.0, -0.1);
    let base = steady::solve(&n, &forward, &config.hydraulic, None,
                             stamp(false, false, Integrator::ImplicitEuler)).unwrap();
    let thermal = heat(material());
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    let hydrogen = Composition::methane_hydrogen(0.5).unwrap();
    quality.injection_composition = [("a".into(), mixture), ("b".into(), hydrogen)].into();
    config.hydraulic.thermal = Some(&thermal);
    config.hydraulic.quality = Some(&quality);
    let initial = initial_state(&n, &config, &base).unwrap();
    let model = || stamp(true, true, Integrator::ImplicitEuler);
    let first = step_euler(&n, &forward, &config, &initial, 2.0, model()).unwrap();
    let previous = check_ledgers(first.values());
    let saved = serde_json::to_value(&first.values().state).unwrap();
    let restored: TransientState = serde_json::from_value(saved.clone()).unwrap();
    let direct = step_euler(&n, &reverse, &config, &first.values().state, 10.0, model()).unwrap();
    let replay = step_euler(&n, &reverse, &config, &restored, 10.0, model()).unwrap();
    assert_eq!(
        serde_json::to_value(direct.values()).unwrap(),
        serde_json::to_value(replay.values()).unwrap()
    );
    check_ledgers(replay.values());
    let result = replay.values();
    let balance = &result.thermal.as_ref().unwrap().balance;
    assert_eq!(balance.multilayer.as_ref().unwrap().initial_j, previous);
    assert!(balance.pressure_work_j < 0.0);
    assert!(result.state.pipes["p"].last().unwrap().mass_flow_kg_s < 0.0);
    let column = &result.state.quality.as_ref().unwrap().transport.columns()["p"];
    assert_eq!(column.parcels().last().unwrap().composition, hydrogen);

    for damage in 0..3 {
        let mut bad = saved.clone();
        let data = &mut bad["quality"]["transport"];
        match damage {
            0 => { data.as_object_mut().unwrap().remove("multilayer_cells"); },
            1 => data["multilayer_cells"]["p"][0]["temperatures_k"] = json!([300.0]),
            _ => data["multilayer_cells"]["p"] = json!([]),
        }
        let damaged = serde_json::from_value(bad).unwrap();
        let error = step_euler(&n, &reverse, &config, &damaged, 10.0, model()).unwrap_err();
        assert!(error.to_string().contains("multilayer"), "{error}");
    }
    let mut modified = material();
    modified.wall_coating_contact_m2_k_w *= 2.0;
    let mut remeshed = material();
    remeshed.soil.cells -= 1;
    remeshed.coating.cells += 1;
    let mut disabled = thermal.clone();
    disabled.dynamic = None;
    disabled.default_heat_transfer_w_m2_k = Some(5.0);
    for changed in [heat(modified), heat(remeshed), disabled] {
        let mut cfg = config.clone();
        cfg.hydraulic.thermal = Some(&changed);
        assert!(step_euler(&n, &reverse, &cfg, &restored, 10.0, model()).is_err());
    }
}

#[test]
fn adaptive_step_keeps_one_continuous_history() {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let conditions = boundaries(P, 0.0);
    let base = steady::solve(&n, &conditions, &config.hydraulic, None,
                             stamp(false, false, Integrator::ImplicitEuler)).unwrap();
    let mut thermal = heat(material());
    thermal.injection_temperature_k.insert("a".into(), t(310.0));
    config.hydraulic.thermal = Some(&thermal);
    let initial = initial_state(&n, &config, &base).unwrap();
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0, transition: Transition::Hold, conditions: SimulationConditions::default(),
    }]).unwrap();
    let series = simulate(&n, &schedule, &config, &initial, 20.0,
                          stamp(true, false, Integrator::TrBdf2)).unwrap();
    let mut previous = None;
    let mut adaptive = false;
    for sample in series.samples {
        let layers = sample.values.thermal.as_ref().unwrap().balance.multilayer.as_ref().unwrap();
        if let Some(stock) = previous {
            assert_eq!(layers.initial_j, stock);
        }
        assert!(layers.gas_to_wall_j > 0.0 && layers.soil_to_far_j > 0.0);
        adaptive |= sample.normalized_error.is_some();
        previous = Some(check_ledgers(&sample.values));
    }
    assert!(adaptive);
}

#[test]
fn adaptive_flow_startup_respects_the_floor_or_earns_every_step() {
    // At 0.1 kg/s, switching on heat transfer from an isothermal hydraulic
    // departure is abrupt. Never substitute an unchecked step for the refusal.
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let conditions = boundaries(P, 0.1);
    let mut thermal = heat(material());
    thermal.injection_temperature_k.insert("a".into(), t(310.0));
    for cell_length in [100.0, 10.0] {
        let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
        config.hydraulic.max_cell_length_m = Some(cell_length);
        let base = steady::solve(&n, &conditions, &config.hydraulic, None,
                                 stamp(false, false, Integrator::ImplicitEuler)).unwrap();
        config.hydraulic.thermal = Some(&thermal);
        let initial = initial_state(&n, &config, &base).unwrap();
        let schedule = BoundarySchedule::new(vec![BoundaryKnot {
            time_s: 0.0, transition: Transition::Hold, conditions: conditions.clone(),
        }]).unwrap();
        match simulate(&n, &schedule, &config, &initial, 20.0, stamp(true, false, Integrator::TrBdf2)) {
            Ok(series) => {
                assert_eq!(series.samples.last().unwrap().time_s, 20.0);
                for sample in series.samples {
                    assert!(sample.normalized_error.is_some_and(|err| err <= 1.0));
                    check_ledgers(&sample.values);
                }
            }
            Err(error) => {
                let message = error.to_string();
                eprintln!("startup {cell_length} m: {message}");
                // Moving CFL floors are rechecked, exposing the actual accuracy limit.
                assert!(message.contains("exceeds 1 at the smallest admissible step"), "{error}");
            }
        }
    }
}

fn startup(departure: ThermalDeparture, duration_s: f64, growth: Option<ThermalGrowth>) {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut thermal = heat(material());
    thermal.injection_temperature_k.insert("a".into(), t(310.0));
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0, transition: Transition::Hold, conditions: boundaries(P, 0.1),
    }]).unwrap();
    let model = stamp(true, false, Integrator::TrBdf2);
    let mut solver = *model.solver_options();
    let abrupt = departure == ThermalDeparture::Isothermal;
    let minimum = if abrupt { 0.002 } else { 0.01 };
    solver.step_control.min_seconds = minimum;
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    config.hydraulic.thermal = Some(&thermal);
    config.initial_step_s = Some(minimum);
    const BUDGET: usize = 512;
    let study = |config| RefinementStudy {
        network: &n, schedule: &schedule, config, model: *model.model_options(), solver, duration_s,
    };
    // Both failed axial grids yield the same new problem, solved only once.
    config.hydraulic.max_cell_length_m = Some(100.0);
    let mut finer = config.clone();
    finer.hydraulic.max_cell_length_m = Some(10.0);
    let grid = study(&config).thermal_start_grid(BUDGET).unwrap();
    assert_eq!(grid, study(&finer).thermal_start_grid(BUDGET).unwrap());
    assert!(matches!(study(&config).thermal_start(departure, grid["p"] - 1, 2000), Err(Stop::CellBudget)));
    let fixed = BTreeMap::from([("p".to_owned(), BUDGET)]);
    let mut fixed_config = config.clone();
    fixed_config.hydraulic.max_cell_length_m = Some(100.0 / BUDGET as f64);
    assert_eq!(study(&fixed_config).thermal_start_grid(BUDGET).unwrap(), fixed);
    let mut reduced = config.clone();
    reduced.quasi_steady_below_m = Some(100.0);
    assert_eq!(study(&reduced).thermal_start_grid(BUDGET).unwrap()["p"], 1);
    let radial = material().build().unwrap();
    // Linear acoustic response before the pressure wave reaches the outlet:
    // uniform cooling at constant volume, fixed-pressure inlet, fixed outlet flow.
    let area = PI * 0.3_f64.powi(2);
    let c = (R * 310.0 * CP / (CP - R)).sqrt();
    let dp_dt = -R * 24.0 / ((CP - R) * area * radial.resistance_m_k_w());
    let mut maxima = [0.0_f64; 5];
    let mut previous = None;
    let mut last_time = 0.0;
    let mut count = 0;
    let mut trajectory = Sha256::new();
    let mut verify = |initial: &TransientState, sample: &TimedSample| {
        count += 1;
        if count == 1 {
            assert_eq!(sample.time_s, minimum);
        }
        let v = &sample.values;
        let dt = sample.time_s - last_time;
        assert!(dt >= minimum - 8.0 * f64::EPSILON * duration_s);
        last_time = sample.time_s;
        let err = sample.normalized_error.unwrap();
        assert!((0.0..=1.0).contains(&err));
        let heat = v.thermal.as_ref().unwrap();
        if let Some(stock) = previous {
            assert_eq!(heat.balance.multilayer.as_ref().unwrap().initial_j, stock);
        }
        previous = Some(check_ledgers(v));
        let mass = v.linepack_balance_error_kg.abs();
        let mismatch = v.state.quality.as_ref().unwrap().pipe_linepack_error_kg["p"].abs();
        let energy = heat.coupled_internal_energy_residual_j.unwrap().abs();
        // Compare every accepted endpoint across binaries without retaining profiles.
        for value in [sample.time_s, err, v.linepack_kg, mass, mismatch, energy] {
            trajectory.update(value.to_le_bytes());
        }
        for point in &v.state.pipes["p"] {
            trajectory.update(point.pressure_pa_abs.to_le_bytes());
            trajectory.update(point.mass_flow_kg_s.to_le_bytes());
        }
        for t in heat.cell_temperature_k["p"]
            .iter()
            .chain(heat.multilayer_cells["p"].iter().flat_map(|cell| cell.temperatures_k()))
        {
            trajectory.update(t.kelvin().to_le_bytes());
        }
        assert!(mass < 1e-7 && mismatch < 1e-7 && v.state.cumulative_balance_error_kg.abs() < 1e-7);
        let dp = v.state.pressure_pa_abs["b"] - initial.pressure_pa_abs["b"];
        let dq = v.state.pipes["p"][0].mass_flow_kg_s - 0.1;
        if abrupt && sample.time_s <= 0.02 {
            let free = dp_dt * sample.time_s;
            assert!((dp / free - 1.0).abs() < 0.05, "{dp} Pa, expected {free} Pa");
            assert!((dq / (-area * free / c) - 1.0).abs() < 0.05, "{dq} kg/s");
        }
        for (m, value) in maxima.iter_mut().zip([err, mass, energy, dp.abs(), dq.abs()]) {
            *m = m.max(value);
        }
    };
    let replay = if let Some(policy) = growth {
        study(&config).thermal_start_observed(departure, BUDGET, 2000, policy, &mut verify).unwrap()
    } else {
        let replay = study(&config).thermal_start(departure, BUDGET, 2000).unwrap();
        for sample in &replay.series.samples {
            verify(&replay.initial, sample);
        }
        replay
    };
    assert_eq!(replay.thermal_departure, Some(departure));
    assert_eq!(replay.thermal_growth, growth);
    assert_eq!(replay.cells, grid);
    assert!(replay.initial_floor_s < minimum && replay.peak_floor_s < minimum);
    let series = replay.series;
    assert_eq!(*series.model_stamp.solver_options(), solver);
    assert_eq!(series.accepted_steps, count);
    assert_eq!(series.samples.last().unwrap().time_s, duration_s);
    assert_eq!(series.samples.len(), if growth.is_some() { 1 } else { count });
    assert_eq!(series.restart_euler_steps, 0);
    let transport = &replay.initial.quality.as_ref().unwrap().transport;
    let layers = &transport.multilayer_cells()["p"];
    assert_eq!(layers.len(), grid["p"]);
    let gas: Vec<_> = transport.columns()["p"].parcels().map(|b| b.temperature().unwrap()).collect();
    assert_eq!(gas.len(), grid["p"]);
    for (wall, &temperature) in layers.iter().zip(&gas) {
        assert_eq!(*wall, radial.steady(temperature, t(286.0)).unwrap());
    }
    if abrupt {
        assert!(gas.iter().all(|&x| x == t(310.0)));
    } else {
        assert!(gas.windows(2).all(|p| p[0].kelvin() > p[1].kelvin()));
        let outlet = transport.node_temperatures().unwrap()["b"].kelvin();
        let exact = 286.0 + 24.0 * (-100.0 / (0.1 * CP * radial.resistance_m_k_w())).exp();
        assert!((outlet - exact).abs() < 0.01, "{outlet} K, expected {exact} K");
    }
    let last = &series.samples.last().unwrap().values;
    let heat = last.thermal.as_ref().unwrap();
    let endpoint = [
        last.state.pressure_pa_abs["b"],
        last.state.pipes["p"][0].mass_flow_kg_s,
        last.linepack_kg,
        heat.cell_temperature_k["p"].last().unwrap().kelvin(),
        heat.multilayer_cells["p"][0].temperatures_k()[0].kelvin(),
    ];
    eprintln!("endpoint [Pa, kg/s, kg, K gas outlet cell, K first wall] {endpoint:?}");
    eprintln!("trajectory sha256 {:x}", trajectory.finalize());
    eprintln!(
        "startup {departure:?} {duration_s}s, {} cells, {} accepted, {} rejected, {} stages, floor {}s, maxima [err, kg, J, Pa, kg/s] {maxima:?}",
        grid["p"], series.accepted_steps, series.rejected_steps, series.implicit_stages, replay.peak_floor_s
    );
    if abrupt && duration_s == 20.0 {
        // Pre-optimization replay on f8748cbd. These are comparison budgets,
        // not absolute errors against a known solution.
        let reference = [
            2_999_988.372_144_289, 0.123_717_814_735_386_04, 547.547_690_328_949_1,
            309.827_432_436_912_8, 303.030_045_300_572_5,
        ];
        let bounds = [0.24, 3e-4, 1e-4, 1e-3, 1e-5];
        for ((value, target), limit) in endpoint.into_iter().zip(reference).zip(bounds) {
            assert!((value - target).abs() < limit, "{value} vs {target}, limit {limit}");
        }
        if growth == Some(ThermalGrowth::Damped) {
            assert!(series.implicit_stages < 9792 && series.rejected_steps < 311);
        }
    }
}

#[test]
fn streamed_start_observes_intermediate_steps_and_honours_the_budget() {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut thermal = heat(material());
    thermal.injection_temperature_k.insert("a".into(), t(310.0));
    let schedule = BoundarySchedule::new([0.0, 0.02].map(|time_s| BoundaryKnot {
        time_s, transition: Transition::Hold, conditions: boundaries(P, 0.1),
    }).into()).unwrap();
    let model = stamp(true, false, Integrator::TrBdf2);
    let mut solver = *model.solver_options();
    solver.step_control.min_seconds = 0.002;
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    config.hydraulic.thermal = Some(&thermal);
    config.initial_step_s = Some(solver.step_control.min_seconds);
    let study = RefinementStudy {
        network: &n, schedule: &schedule, config: &config, model: *model.model_options(), solver,
        duration_s: 0.06,
    };
    let start = ThermalDeparture::Isothermal;
    let reference = study.thermal_start(start, 512, 100).unwrap();
    let mut index = 0;
    let streamed = study.thermal_start_observed(start, 512, 100, ThermalGrowth::Standard, |_, sample| {
        assert_eq!(
            serde_json::to_vec(sample).unwrap(),
            serde_json::to_vec(&reference.series.samples[index]).unwrap()
        );
        index += 1;
    }).unwrap();
    assert_eq!(streamed.series.model_stamp, reference.series.model_stamp);
    assert_eq!(streamed.series.accepted_steps, index);
    assert_eq!(index, reference.series.accepted_steps);
    assert_eq!(streamed.peak_floor_s, reference.peak_floor_s);
    assert_eq!(serde_json::to_value(streamed.indicators).unwrap(),
               serde_json::to_value(reference.indicators).unwrap());
    assert_eq!(streamed.series.samples.len(), 2);
    assert_eq!(streamed.series.samples[0].time_s, 0.02);
    assert_eq!(streamed.series.samples[1].time_s, study.duration_s);
    let mut seen = 0;
    let stop = study.thermal_start_observed(start, 512, 1, ThermalGrowth::Damped, |_, _| seen += 1);
    assert!(matches!(stop, Err(Stop::StepBudget { time_s }) if time_s == 0.002));
    assert_eq!(seen, 1);
}

#[test]
fn coupled_start_and_first_acoustic_response_are_checked() {
    startup(ThermalDeparture::Coupled, 20.0, None);
    startup(ThermalDeparture::Isothermal, 0.02, None);
    startup(ThermalDeparture::Isothermal, 0.02, Some(ThermalGrowth::Damped));
}

#[test]
#[ignore = "20 s on the fine acoustic mesh, run explicitly for thermal validation"]
fn abrupt_start_to_twenty_seconds() {
    startup(ThermalDeparture::Isothermal, 20.0, None);
}

#[test]
#[ignore = "20 s with standard proposals and calendar-only retention"]
fn streamed_start_to_twenty_seconds() {
    startup(ThermalDeparture::Isothermal, 20.0, Some(ThermalGrowth::Standard));
}

#[test]
#[ignore = "20 s on the fine mesh with damped proposals and calendar-only retention"]
fn damped_start_to_twenty_seconds() {
    startup(ThermalDeparture::Isothermal, 20.0, Some(ThermalGrowth::Damped));
}

#[test]
fn first_proposal_respects_stamped_limits() {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let conditions = boundaries(P, 0.0);
    let model = stamp(false, false, Integrator::TrBdf2);
    let base = steady::solve(&n, &conditions, &config.hydraulic, None, model.clone()).unwrap();
    let initial = initial_state(&n, &config, &base).unwrap();
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0, transition: Transition::Hold, conditions,
    }]).unwrap();
    for dt in [0.09, 4.01, f64::NAN] {
        config.initial_step_s = Some(dt);
        let err = simulate(&n, &schedule, &config, &initial, 20.0, model.clone()).unwrap_err();
        assert!(err.to_string().contains("initial step outside study limits"), "{err}");
    }
}

fn legacy() -> RadialPipeInput {
    serde_json::from_value(json!({
        "wall_thickness_m":0.012, "wall_conductivity_w_m_k":45.0,
        "wall_volumetric_capacity_j_m3_k":3.6e6, "soil_outer_radius_m":0.9,
        "soil_conductivity_w_m_k":1.6, "soil_volumetric_capacity_j_m3_k":2.1e6,
        "gas_film_w_m2_k":8.0
    })).unwrap()
}

#[test]
fn no_study_json_extension_and_incompatible_pipe_inputs_refused() {
    let old = DynamicThermalInput::default();
    assert_eq!(serde_json::to_value(&old).unwrap(), json!({"pipes":{}, "conditioners":{}}));
    let unsupported = json!({"multilayer":{"p":material()}});
    assert!(serde_json::from_value::<DynamicThermalInput>(unsupported).is_err());

    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let conditions = boundaries(P, 0.1);
    let base = steady::solve(&n, &conditions, &config.hydraulic, None,
                             stamp(false, false, Integrator::ImplicitEuler)).unwrap();
    let mut missing = heat(material());
    missing.ground_temperature_k = None;
    let mut both = heat(material());
    both.dynamic.as_mut().unwrap().pipes.insert("p".into(), legacy());
    let wrong = heat(Input { inner_radius_m: 0.29, ..material() });
    for invalid in [wrong, both, missing] {
        let mut cfg = config.clone();
        cfg.hydraulic.thermal = Some(&invalid);
        assert!(initial_state(&n, &cfg, &base).is_err());
    }
    let valid = heat(material());
    config.hydraulic.thermal = Some(&valid);
    let coupled = steady::solve(&n, &conditions, &config.hydraulic, None,
                                stamp(true, false, Integrator::ImplicitEuler)).unwrap();
    let heat = coupled.values().thermal.as_ref().unwrap();
    assert!(heat.energy.ground_to_gas_w > 0.0);
    assert!(heat.pipe_outlet_temperature_k["p"].kelvin() > 280.0);
}

#[test]
fn shared_parcels_reproduce_symmetric_and_antisymmetric_modes() {
    // Two 50 m wall cells. The 50 kg middle parcel contacts both walls, alongside
    // either 25 kg end parcel. The thermal capacity per unit of contact length is constant.
    let eos = IdealGas::new(CP).unwrap();
    let mix = Composition::pure(Component::Methane);
    let p = Pressure::from_pascals(P).unwrap();
    let input = material();
    let model = input.build().unwrap();
    let thermal = heat(input);
    let dynamic = thermal.dynamic.as_ref().unwrap();
    let flows = TransportFlows {
        element_ports_kg_s: [("p".into(), [0.0; 2])].into(),
        ..Default::default()
    };
    let phase = ThermalPhase {
        eos: &eos,
        node_pressure_pa_abs: [("a".into(), p), ("b".into(), p)].into(),
        injection_temperature_k: BTreeMap::new(),
        station_discharge_temperature_k: BTreeMap::new(),
        merge_temperature_tolerance_k: 0.0,
        pipes: [("p".into(), PipeThermalForcing {
            length_m: 100.0,
            diameter_m: 0.6,
            transfer_w_m2_k: 200.0,
            ground: t(300.0),
            cells: (0..2).map(|_| PipeThermalCell {
                mass_kg: 50.0, pressure_pa_abs: p, pressure_rate_pa_s: 0.0,
            }).collect(),
        })].into(),
    };
    let uniform = model.steady(t(300.0), t(300.0)).unwrap();
    let seconds = 600.0;
    for (inlet, middle) in [(300.0, 300.0), (310.0, 290.0), (290.0, 310.0), (310.0, 310.0)] {
        let gas = [(25.0, inlet), (50.0, middle), (25.0, inlet)];
        let column = BatchColumn::from_batches(gas.map(|(mass, k)| {
            Batch::thermal(mass, mix, &eos, p, t(k), 0.0).unwrap()
        })).unwrap();
        let mut state = TransportState::new_thermal(
            &network(),
            [("p".into(), column)].into(),
            [("a".into(), mix), ("b".into(), mix)].into(),
            [("a".into(), t(300.0)), ("b".into(), t(300.0))].into(),
        ).unwrap();
        let profiles = [("p".into(), vec![uniform.clone(); 2])].into();
        state.initialize_multilayer(dynamic, profiles).unwrap();
        let (_, balance) = state.advance_thermal_dynamic(
            &flows, &BTreeMap::new(), seconds, &phase, dynamic,
        ).unwrap();
        assert_eq!(balance.ground_to_gas_j, 0.0);
        let ledger = balance.multilayer.unwrap();
        assert!(ledger.residual_j().abs() < 1e-3);
        let mut solid = uniform.clone();
        let expected = if inlet == middle {
            let mut k = t(inlet);
            for _ in 0..2 {
                let step = model.step(&solid, Gas::Finite {
                    initial_k: k, capacity_j_m_k: CP,
                }, t(300.0), 0.5 * seconds).unwrap();
                solid = step.state;
                k = step.gas_k;
            }
            assert!((ledger.gas_to_wall_j - 100.0 * CP * (inlet - k.kelvin())).abs() < 1e-6);
            [k.kelvin(); 3]
        } else {
            // Equal and opposite transfer at every wall leaves all solids at rest.
            let r = 1.0 / (2.0 * PI * 0.3 * 8.0) + (0.312_f64 / 0.3).ln() / (8.0 * PI * 45.0);
            let factor = (1.0 + 0.5 * seconds / (r * CP)).powi(-2);
            assert!(ledger.gas_to_wall_j.abs() < 1e-7);
            gas.map(|(_, k)| 300.0 + (k - 300.0) * factor)
        };
        let observed: Vec<_> = state.columns()["p"].parcels().collect();
        assert_eq!(observed.len(), 3);
        for (parcel, k) in observed.iter().zip(expected) {
            assert!((parcel.temperature().unwrap().kelvin() - k).abs() < 1e-10);
        }
        for profile in &state.multilayer_cells()["p"] {
            for (a, b) in profile.temperatures_k().iter().zip(solid.temperatures_k()) {
                assert!((a.kelvin() - b.kelvin()).abs() < 1e-11);
            }
        }
    }
}

// Independent RK4 on the four physical capacities per metre. The sealed ideal gas
// stores m*cv*T. Its initial pressure determines its mass, and p/T is constant.
fn sealed_reference() -> Vec<[f64; 4]> {
    let mass = P * PI * 0.3_f64.powi(2) / (R * 310.0);
    let half = |a: f64, b: f64, k: f64| (b / a).ln() / (4.0 * PI * k);
    let wall = half(0.3, 0.312, 45.0);
    let coating = half(0.312, 0.316, 0.4);
    let soil = half(0.316, 1.5, 1.6);
    let resistance = [
        1.0 / (2.0 * PI * 0.3 * 8.0) + wall,
        wall + 0.001 / (2.0 * PI * 0.312) + coating,
        coating + 0.003 / (2.0 * PI * 0.316) + soil,
        soil,
    ];
    let capacity = [
        mass * (CP - R),
        PI * (0.312_f64.powi(2) - 0.3_f64.powi(2)) * 3.6e6,
        PI * (0.316_f64.powi(2) - 0.312_f64.powi(2)) * 1.5e6,
        PI * (1.5_f64.powi(2) - 0.316_f64.powi(2)) * 2.1e6,
    ];
    let rate = |k: [f64; 4]| -> [f64; 4] {
        let mut incoming = 0.0;
        std::array::from_fn(|i| {
            let outgoing = (k[i] - k.get(i + 1).copied().unwrap_or(286.0)) / resistance[i];
            let change = (incoming - outgoing) / capacity[i];
            incoming = outgoing;
            change
        })
    };
    let initial_flux = (310.0 - 286.0) / resistance.iter().sum::<f64>();
    let mut k = std::array::from_fn(|i| 310.0 - initial_flux * resistance[..i].iter().sum::<f64>());
    let mut samples = vec![k];
    let dt = 0.25;
    for j in 1..=14400 {
        let a = rate(k);
        let b = rate(std::array::from_fn(|i| k[i] + dt * a[i] / 2.0));
        let c = rate(std::array::from_fn(|i| k[i] + dt * b[i] / 2.0));
        let d = rate(std::array::from_fn(|i| k[i] + dt * c[i]));
        for i in 0..4 {
            k[i] += dt * (a[i] + 2.0 * (b[i] + c[i]) + d[i]) / 6.0;
        }
        if j % 4 == 0 {
            samples.push(k);
        }
    }
    samples
}

#[test]
fn sealed_pipe_converges_to_independent_constant_volume_reference() {
    let n = network();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let base = steady::solve(&n, &boundaries(P, 0.0), &config.hydraulic, None,
                             stamp(false, false, Integrator::ImplicitEuler)).unwrap();
    let mut linear = material();
    linear.wall.cells = 1;
    linear.coating.cells = 1;
    linear.soil.cells = 1;
    let thermal = heat(linear);
    config.hydraulic.thermal = Some(&thermal);
    let initial = initial_state(&n, &config, &base).unwrap();
    let reference = sealed_reference();
    let model = stamp(true, false, Integrator::ImplicitEuler);
    let sealed = SimulationConditions::default();
    let errors = [120, 60, 30].map(|dt| {
        let mut state = initial.clone();
        let mut maxima = [0.0_f64; 6];
        for s in (dt..=3600).step_by(dt) {
            let step = step_euler(&n, &sealed, &config, &state, dt as f64, model.clone()).unwrap();
            let result = step.values();
            check_ledgers(result);
            let expected = reference[s];
            let heat = result.thermal.as_ref().unwrap();
            let gas = heat.cell_temperature_k["p"][0].kelvin();
            let profile = heat.multilayer_cells["p"][0].temperatures_k();
            let pressure_error = result.state.pressure_pa_abs["a"] - P * expected[0] / 310.0;
            maxima[0] = maxima[0].max(pressure_error.abs());
            maxima[1] = maxima[1].max((gas - expected[0]).abs());
            for i in 0..3 {
                maxima[i + 2] = maxima[i + 2].max((profile[i].kelvin() - expected[i + 1]).abs());
            }
            maxima[5] = maxima[5].max(heat.coupled_internal_energy_residual_j.unwrap().abs());
            let mass = P * PI * 0.3_f64.powi(2) * 100.0 / (R * 310.0);
            assert!((result.linepack_kg - mass).abs() < 1e-7);
            state = result.state.clone();
        }
        eprintln!("sealed dt={dt} s, maxima [Pa, K gas/wall/coating/soil, J] {maxima:?}");
        maxima
    });
    for i in 0..5 {
        assert!(
            errors[2][i] < 0.8 * errors[1][i] && errors[1][i] < 0.8 * errors[0][i],
            "{errors:?}"
        );
    }
    assert!(errors[2][0] < 2000.0 && errors[2][1] < 0.2);
}

#[test]
fn three_pipe_laws_share_one_energy_budget_with_isothermal_storage() {
    let n: Network = serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0},
                 {"id":"c","kind":"interior","elevation_m":0},
                 {"id":"d","kind":"interior","elevation_m":0},
                 {"id":"b","kind":"exit","elevation_m":0}],
        "edges":([("p","a","c"),("q","c","d"),("r","d","b")]).map(|(id,from,to)| json!({
            "kind":"pipe","id":id,"from":from,"to":to,"length_m":100.0,
            "diameter_m":0.6,"roughness_m":0.00005
        }))
    })).unwrap();
    let eos = IdealGas::with_specific_gas_constant(CP, R).unwrap();
    let mixture = Composition::pure(Component::Methane);
    let mut config = TransientConfig::new(SteadyConfig::new(&eos, &mixture, t(310.0)));
    let conditions = boundaries(P, 1.0);
    let base = steady::solve(&n, &conditions, &config.hydraulic, None,
                             stamp(false, false, Integrator::ImplicitEuler)).unwrap();
    let mut thermal = heat(material());
    thermal.default_heat_transfer_w_m2_k = Some(5.0);
    thermal.dynamic.as_mut().unwrap().pipes.insert("q".into(), legacy());
    config.hydraulic.thermal = Some(&thermal);
    let initial = initial_state(&n, &config, &base).unwrap();
    let stamp = stamp(true, false, Integrator::ImplicitEuler);
    let model = ModelStamp::new(
        ModelOptions { pipe_storage: PipeStorage::Isothermal, ..*stamp.model_options() },
        *stamp.solver_options(),
        Fingerprint::from_bytes(b"three-pipes"),
        Fingerprint::from_bytes(b"three-models"),
        EosEvaluation::Direct,
    ).unwrap();
    let result = step_euler(&n, &conditions, &config, &initial, 2.0, model).unwrap();
    let thermal = result.values().thermal.as_ref().unwrap();
    assert_eq!(thermal.multilayer_cells.len(), 1);
    assert_eq!(thermal.radial_temperature_k.len(), 1);
    let balance = &thermal.balance;
    let legacy = balance.radial.as_ref().unwrap();
    let layers = balance.multilayer.as_ref().unwrap();
    assert!(balance.ground_to_gas_j < 0.0);
    assert!(legacy.wall_to_gas_j < 0.0);
    assert!(layers.gas_to_wall_j > 0.0);
    let external = balance.injected_j - balance.withdrawn_j + balance.ground_to_gas_j
        + legacy.far_field_to_soil_j - layers.soil_to_far_j;
    let gas = balance.final_enthalpy_with_elevation_j - balance.initial_enthalpy_with_elevation_j
        - thermal.pressure_integral_change_j;
    let solids = (legacy.final_wall_j - legacy.initial_wall_j)
        + (legacy.final_soil_j - legacy.initial_soil_j)
        + layers.final_j.iter().zip(layers.initial_j).map(|(f, i)| f - i).sum::<f64>();
    let defect = gas + solids - external;
    assert!(defect.abs() < 1e-3);
    assert!((thermal.coupled_internal_energy_residual_j.unwrap() - defect).abs() < 1e-6);
}
