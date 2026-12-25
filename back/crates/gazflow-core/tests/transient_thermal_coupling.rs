//! Thermal parcels exercised through the production hydraulic and scheduled entry points.

use std::{collections::BTreeMap, f64::consts::PI};

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{
        CompositionCoupling, EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions,
        StepControl,
    },
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    thermal::ThermalInput,
    transient::{
        BoundaryKnot, BoundarySchedule, InjectionTemperatureKnot, TransientConfig, TransientState,
        TransientThermalResult, Transition, initial_state, simulate, step_euler, step_tr_bdf2,
    },
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;

const LENGTH_M: f64 = 100.0;
const DIAMETER_M: f64 = 0.6;
const HEAT_CAPACITY: f64 = 2200.0;
const GAS_TEMPERATURE: f64 = 300.0;
const INITIAL_PRESSURE: f64 = 3_000_000.0;

fn temperature(kelvin: f64) -> Temperature {
    Temperature::from_kelvin(kelvin).unwrap()
}

fn fixture(kg_s: f64) -> (Network, SimulationConditions) {
    let n = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":LENGTH_M,
             "diameter_m":DIAMETER_M,"roughness_m":0.0}
        ]
    }))
    .unwrap();
    let c = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":INITIAL_PRESSURE},
        "mass_injection_kg_s":{"b":-kg_s}
    }))
    .unwrap();
    (n, c)
}

fn stamp(
    n: &Network,
    c: &SimulationConditions,
    thermal: bool,
    integrator: Integrator,
    step_control: StepControl,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            thermal,
            ..Default::default()
        },
        SolverOptions {
            step_control,
            integrator,
            ..Default::default()
        },
        Fingerprint::from_bytes(&serde_json::to_vec(n).unwrap()),
        Fingerprint::from_bytes(&serde_json::to_vec(c).unwrap()),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn with_coupling(model: &ModelStamp, coupling: CompositionCoupling) -> ModelStamp {
    ModelStamp::new(
        *model.model_options(),
        SolverOptions { composition_coupling: coupling, ..*model.solver_options() },
        Fingerprint::from_bytes(b"network"),
        Fingerprint::from_bytes(b"conditions"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

/// Same stamp with another pipe storage law.
fn with_storage(model: &ModelStamp, storage: PipeStorage) -> ModelStamp {
    ModelStamp::new(
        ModelOptions { pipe_storage: storage, ..*model.model_options() },
        *model.solver_options(),
        Fingerprint::from_bytes(b"network"),
        Fingerprint::from_bytes(b"conditions"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn config<'a>(eos: &'a IdealGas, composition: &'a Composition) -> TransientConfig<'a> {
    let mut hydraulic = SteadyConfig::new(eos, composition, temperature(GAS_TEMPERATURE));
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    TransientConfig::new(hydraulic)
}

fn exchange(u: f64) -> ThermalInput {
    ThermalInput {
        dynamic: None,
        ground_temperature_k: Some(temperature(280.0)),
        pipe_ground_temperature_k: BTreeMap::new(),
        default_heat_transfer_w_m2_k: Some(u),
        pipe_heat_transfer_w_m2_k: BTreeMap::new(),
        injection_temperature_k: BTreeMap::new(),
        max_iterations: 80,
        damping: 0.8,
        temperature_tolerance_k: 1e-8,
        pressure_tolerance_pa: 1e-4,
    }
}

fn assert_energy(thermal: &TransientThermalResult) {
    let bound =
        1e-10 * thermal.balance.energy_scale_j() + thermal.balance.continuity_defect_bound_j;
    assert!(
        thermal.balance.enthalpy_residual_j().abs() <= bound,
        "{thermal:?}"
    );
    assert!(
        thermal.internal_energy_residual_j.abs() <= bound,
        "{thermal:?}"
    );
    assert!(
        (thermal.balance.pressure_work_j - thermal.pressure_integral_change_j).abs() <= bound,
        "{thermal:?}"
    );
}

/// With the lagged coupling and the isothermal storage, the pressure ignores the cooling of the
/// current step. The first step therefore cools at constant pressure, with `cp`, although the
/// pipe is closed. The relaxed storage, which carries the exchange of the step, is checked by
/// `closed_pipe_converges_to_the_exact_cooling_at_constant_volume`.
#[test]
fn stagnant_pipe_relaxes_exponentially_and_restarts_with_thermal_density() {
    let (network, conditions) = fixture(0.0);
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let options = StepControl::default();
    let stationary = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            options,
        ),
    )
    .unwrap();
    let heat = exchange(10.0);
    config.hydraulic.thermal = Some(&heat);
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let mut sealed = conditions;
    sealed.pressure_pa_abs.clear();
    let model = with_storage(
        &with_coupling(
            &stamp(&network, &sealed, true, Integrator::ImplicitEuler, options),
            CompositionCoupling::Lagged,
        ),
        PipeStorage::Isothermal,
    );
    let step =
        |previous| step_euler(&network, &sealed, &config, previous, 60.0, model.clone()).unwrap();
    let first = step(&initial);
    let first = first.values();
    let first_thermal = first.thermal.as_ref().unwrap();
    let thermal_mass =
        PI * DIAMETER_M.powi(2) / 4.0 * LENGTH_M * INITIAL_PRESSURE / (500.0 * GAS_TEMPERATURE);
    let exponent = -PI * DIAMETER_M * 10.0 * LENGTH_M * 60.0 / (thermal_mass * HEAT_CAPACITY);
    let expected = 280.0 + (GAS_TEMPERATURE - 280.0) * exponent.exp();
    assert!((first_thermal.cell_temperature_k["p"][0].kelvin() - expected).abs() < 1e-6);
    assert!((first.linepack_kg - thermal_mass).abs() < 1e-9);
    assert!(first.quality.is_none());
    assert_energy(first_thermal);

    let restored: TransientState =
        serde_json::from_slice(&serde_json::to_vec(&first.state).unwrap()).unwrap();
    let final_hydraulic = step(&restored);
    let final_hydraulic = final_hydraulic.values();
    let expected_pressure = INITIAL_PRESSURE * expected / GAS_TEMPERATURE;
    assert!((final_hydraulic.state.pressure_pa_abs["a"] - expected_pressure).abs() < 1e-4);
    assert!((final_hydraulic.linepack_kg - thermal_mass).abs() < 1e-9);
    assert_energy(final_hydraulic.thermal.as_ref().unwrap());
}

/// A closed pipe cools at constant volume: `T - Tg` decays with `U S / (m cv)`.
///
/// With the isothermal storage, the lagged coupling keeps a step of delay (order one) and the
/// prediction reaches order two. The relaxed storage, the default, follows the exchange of the
/// thermal model in the stage itself: both couplings coincide here, without flow, at order two.
#[test]
fn closed_pipe_converges_to_the_exact_cooling_at_constant_volume() {
    let (network, conditions) = fixture(0.0);
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let steady = StepControl::default();
    let model = stamp(&network, &conditions, false, Integrator::ImplicitEuler, steady);
    let stationary = steady::solve(&network, &conditions, &config.hydraulic, None, model).unwrap();
    let heat = exchange(10.0);
    config.hydraulic.thermal = Some(&heat);
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let mut sealed = conditions;
    sealed.pressure_pa_abs.clear();
    let mass =
        PI * DIAMETER_M.powi(2) / 4.0 * LENGTH_M * INITIAL_PRESSURE / (500.0 * GAS_TEMPERATURE);
    let rate = PI * DIAMETER_M * LENGTH_M * 10.0 / (mass * (HEAT_CAPACITY - 500.0));
    let duration_s = 960.0;
    let exact = 280.0 + (GAS_TEMPERATURE - 280.0) * (-rate * duration_s).exp();
    let errors = |coupling, storage| {
        [120.0, 60.0, 30.0, 15.0].map(|seconds| {
            let control = StepControl { adaptive: false, max_seconds: seconds, ..steady };
            let model = with_storage(
                &with_coupling(
                    &stamp(&network, &sealed, true, Integrator::TrBdf2, control),
                    coupling,
                ),
                storage,
            );
            let schedule = BoundarySchedule::new(vec![BoundaryKnot {
                time_s: 0.0,
                transition: Transition::Hold,
                conditions: sealed.clone(),
            }])
            .unwrap();
            let series =
                simulate(&network, &schedule, &config, &initial, duration_s, model).unwrap();
            let last = &series.samples.last().unwrap().values;
            let thermal = last.thermal.as_ref().unwrap();
            assert_energy(thermal);
            // The perfect gas law links the final pressure to the final temperature.
            let kelvin = last.state.pressure_pa_abs["a"] * GAS_TEMPERATURE / INITIAL_PRESSURE;
            (kelvin - exact).abs()
        })
    };
    let orders = |e: [f64; 4]| [0, 1, 2].map(|i| (e[i] / e[i + 1]).log2());
    let lagged = errors(CompositionCoupling::Lagged, PipeStorage::Isothermal);
    let predicted = errors(CompositionCoupling::Predicted, PipeStorage::Isothermal);
    println!("exact {exact} K, isothermal storage: lagged {lagged:?} K, predicted {predicted:?} K");
    println!("orders: lagged {:?}, predicted {:?}", orders(lagged), orders(predicted));
    assert!(orders(lagged).iter().all(|order| (0.8..1.2).contains(order)));
    assert!(orders(predicted).iter().all(|order| *order > 1.7));
    let relaxed_lagged = errors(CompositionCoupling::Lagged, PipeStorage::ThermalRelaxation);
    let relaxed = errors(CompositionCoupling::Predicted, PipeStorage::ThermalRelaxation);
    println!("relaxed storage: lagged {relaxed_lagged:?} K, predicted {relaxed:?} K");
    println!("orders: lagged {:?}, predicted {:?}", orders(relaxed_lagged), orders(relaxed));
    assert!(orders(relaxed_lagged).iter().all(|order| *order > 1.7));
    assert!(orders(relaxed).iter().all(|order| *order > 1.7));
    // Not worse than the prediction with the isothermal storage, at every step.
    assert!(relaxed.iter().zip(predicted).all(|(new, old)| *new <= old));
}

#[test]
fn pressure_work_uses_the_geometric_volume_in_tr_bdf2() {
    let (network, conditions) = fixture(0.0);
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let options = StepControl::default();
    let stationary = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            options,
        ),
    )
    .unwrap();
    let mut heat = exchange(0.0);
    heat.injection_temperature_k = [
        ("a".into(), temperature(300.0)),
        ("b".into(), temperature(300.0)),
    ]
    .into();
    config.hydraulic.thermal = Some(&heat);
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let pressurized = |delta| {
        let pressure = Pressure::from_pascals(INITIAL_PRESSURE + delta).unwrap();
        SimulationConditions {
            pressure_pa_abs: [("a".into(), pressure), ("b".into(), pressure)].into(),
            ..Default::default()
        }
    };
    let middle = pressurized(7_500.0);
    let end = pressurized(15_000.0);
    let step = step_tr_bdf2(
        &network,
        &middle,
        &end,
        &config,
        &initial,
        60.0,
        stamp(&network, &end, true, Integrator::TrBdf2, options),
    )
    .unwrap();
    let values = step.values();
    let thermal = values.thermal.as_ref().unwrap();
    let expected_work = PI * DIAMETER_M.powi(2) / 4.0 * LENGTH_M * 15_000.0;
    assert!((thermal.pressure_integral_change_j - expected_work).abs() < 1e-6);
    assert!((thermal.balance.pressure_work_j - expected_work).abs() < 1e-6);
    assert!(thermal.balance.injected_j > 0.0);
    assert_eq!(thermal.balance.ground_to_gas_j, 0.0);
    assert_energy(thermal);
}

#[test]
fn temperature_schedule_restarts_in_euler_and_keeps_each_accepted_ledger() {
    let (mut network, conditions) = fixture(1.0);
    network.gas_sources.insert(
        "a".into(),
        gazflow_core::network::GasSource {
            temperature_k: Some(temperature(310.0)),
            ..Default::default()
        },
    );
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let options = StepControl {
        adaptive: true,
        min_seconds: 1.0,
        max_seconds: 20.0,
        relative_tolerance: 1.0,
        ..Default::default()
    };
    let stationary = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            options,
        ),
    )
    .unwrap();
    let mut heat = exchange(0.0);
    heat.injection_temperature_k
        .insert("a".into(), temperature(300.0));
    config.hydraulic.thermal = Some(&heat);
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let schedule = BoundarySchedule::new(vec![BoundaryKnot {
        time_s: 0.0,
        transition: Transition::Hold,
        conditions: conditions.clone(),
    }])
    .unwrap()
    .with_injection_temperature(vec![
        InjectionTemperatureKnot {
            time_s: 20.0,
            injection_temperature_k: [("a".into(), temperature(330.0))].into(),
        },
        InjectionTemperatureKnot {
            time_s: 40.0,
            injection_temperature_k: BTreeMap::new(),
        },
    ])
    .unwrap();
    let schedule: BoundarySchedule =
        serde_json::from_slice(&serde_json::to_vec(&schedule).unwrap()).unwrap();
    let model = stamp(&network, &conditions, true, Integrator::TrBdf2, options);
    let series = simulate(&network, &schedule, &config, &initial, 60.0, model).unwrap();
    let mut prior = 0.0;
    let mut last_inventory = None::<f64>;
    let mut saw_adaptive = false;
    for sample in series.samples {
        let temperature = if (20.0..40.0).contains(&prior) {
            330.0
        } else {
            GAS_TEMPERATURE
        };
        let thermal = sample.values.thermal.as_ref().unwrap();
        assert!((thermal.node_temperature_k["a"].kelvin() - temperature).abs() < 1e-8);
        if prior == 20.0 || prior == 40.0 {
            assert_eq!(sample.integrator, Integrator::ImplicitEuler);
        } else {
            saw_adaptive |= sample.normalized_error.is_some();
        }
        if let Some(last) = last_inventory {
            assert!((thermal.balance.initial_enthalpy_with_elevation_j - last).abs() < 1e-6);
        }
        last_inventory = Some(thermal.balance.final_enthalpy_with_elevation_j);
        assert_energy(thermal);
        prior = sample.time_s;
    }
    assert!(saw_adaptive);
}

#[test]
fn stationary_thermal_profile_initializes_all_cell_sides_and_parcels() {
    let (network, conditions) = fixture(1.0);
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let mut input = exchange(2.0);
    input
        .injection_temperature_k
        .insert("a".into(), temperature(300.0));
    config.hydraulic.thermal = Some(&input);
    config.hydraulic.max_cell_length_m = Some(25.0);
    let stationary = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            true,
            Integrator::ImplicitEuler,
            StepControl::default(),
        ),
    )
    .unwrap();
    let thermal = stationary.values().thermal.as_ref().unwrap();
    let temperatures = &thermal.cell_temperature_k["p"];
    assert_eq!(temperatures.len(), 4);
    assert!(temperatures[0].kelvin() > temperatures[3].kelvin());
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let parcel_history = &initial.quality.as_ref().unwrap().transport;
    assert_eq!(parcel_history.columns()["p"].parcels().count(), 4);
    assert_eq!(
        parcel_history.node_temperatures().unwrap(),
        &thermal.node_temperature_k
    );
    for ((ports, [rho_left, rho_right]), t) in initial.pipes["p"]
        .windows(2)
        .zip(&initial.pipe_cell_density_kg_m3["p"])
        .zip(temperatures)
    {
        assert!((rho_left - ports[0].pressure_pa_abs / (500.0 * t.kelvin())).abs() < 1e-12);
        assert!((rho_right - ports[1].pressure_pa_abs / (500.0 * t.kelvin())).abs() < 1e-12);
    }
}

#[test]
fn reversal_requires_a_temperature_at_the_new_injector() {
    let (mut network, conditions) = fixture(1.0);
    network.gas_sources.insert(
        "a".into(),
        gazflow_core::network::GasSource {
            temperature_k: Some(temperature(305.0)),
            ..Default::default()
        },
    );
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let options = StepControl::default();
    let stationary = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(
            &network,
            &conditions,
            false,
            Integrator::ImplicitEuler,
            options,
        ),
    )
    .unwrap();
    let input = exchange(0.0);
    config.hydraulic.thermal = Some(&input);
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let forward = step_euler(
        &network,
        &conditions,
        &config,
        &initial,
        60.0,
        stamp(
            &network,
            &conditions,
            true,
            Integrator::ImplicitEuler,
            options,
        ),
    )
    .unwrap();
    assert!(
        (forward
            .values()
            .thermal
            .as_ref()
            .unwrap()
            .node_temperature_k["a"]
            .kelvin()
            - 305.0)
            .abs()
            < 1e-9
    );
    let mut reversed = conditions;
    reversed
        .mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(1.0).unwrap());
    let model = stamp(
        &network,
        &reversed,
        true,
        Integrator::ImplicitEuler,
        options,
    );
    let error =
        step_euler(&network, &reversed, &config, &initial, 60.0, model.clone()).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("b: positive injection requires a gas temperature")
    );

    let mut input = input.clone();
    input
        .injection_temperature_k
        .insert("b".into(), temperature(315.0));
    config.hydraulic.thermal = Some(&input);
    let supplied = step_euler(&network, &reversed, &config, &initial, 60.0, model).unwrap();
    assert!(
        (supplied
            .values()
            .thermal
            .as_ref()
            .unwrap()
            .node_temperature_k["b"]
            .kelvin()
            - 315.0)
            .abs()
            < 1e-9
    );
}

/// Closed at `a`, the pipe delivers 2 kg/s at `b` from 30 bar, with the default relaxed storage
/// or the explicit isothermal one, an exchange `u` towards the ground at `ground_k`. Returns
/// every accepted result of `steps` TR-BDF2 steps of `dt`.
fn blowdown(
    storage: PipeStorage,
    u: f64,
    ground_k: f64,
    dt: f64,
    steps: usize,
) -> Vec<gazflow_core::transient::TransientResult> {
    let (network, conditions) = fixture(0.0);
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let options = StepControl::default();
    let stationary = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&network, &conditions, false, Integrator::ImplicitEuler, options),
    )
    .unwrap();
    let mut heat = exchange(u);
    heat.ground_temperature_k = Some(temperature(ground_k));
    config.hydraulic.thermal = Some(&heat);
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let mut open = conditions;
    open.pressure_pa_abs.clear();
    open.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-2.0).unwrap());
    let model = with_storage(
        &stamp(&network, &open, true, Integrator::TrBdf2, options),
        storage,
    );
    let mut state = initial;
    let mut results = Vec::with_capacity(steps);
    for _ in 0..steps {
        let step = step_tr_bdf2(&network, &open, &open, &config, &state, dt, model.clone())
            .unwrap();
        let values = step.values().clone();
        assert_energy(values.thermal.as_ref().unwrap());
        state = values.state.clone();
        results.push(values);
    }
    results
}

/// Largest relative gap, over the cell sides of an accepted state, between the stored density of
/// the hydraulic stage and the density of the transported parcels at the same pressure, the
/// start of the next step: `ρ_stored / ρ(pⁿ, T_lots) − 1` for the perfect gas.
fn storage_jump(result: &gazflow_core::transient::TransientResult) -> f64 {
    let points = &result.state.pipes["p"];
    let lots = &result.thermal.as_ref().unwrap().cell_temperature_k["p"];
    result.state.pipe_cell_density_kg_m3["p"]
        .iter()
        .enumerate()
        .flat_map(|(cell, pair)| {
            (0..2).map(move |side| {
                let pressure = points[cell + side].pressure_pa_abs;
                (pair[side] * 500.0 * lots[cell].kelvin() / pressure - 1.0).abs()
            })
        })
        .fold(0.0, f64::max)
}

/// The stage and the parcel transport describe the same exchange: the gap left at the start of
/// the next step shrinks with the step, while the isothermal storage keeps a gap of the order of
/// the work and the exchange of a whole step. The ledger closes at every step (`blowdown`).
#[test]
fn relaxed_storage_and_parcels_agree_at_the_start_of_each_step() {
    let jumps = |storage, dt: f64| {
        let steps = (60.0 / dt) as usize;
        let results = blowdown(storage, 10.0, GAS_TEMPERATURE, dt, steps);
        let cooled = GAS_TEMPERATURE
            - results.last().unwrap().thermal.as_ref().unwrap().cell_temperature_k["p"][0]
                .kelvin();
        (results.iter().map(storage_jump).fold(0.0, f64::max), cooled)
    };
    let relaxed = [12.0, 6.0, 3.0].map(|dt| jumps(PipeStorage::ThermalRelaxation, dt));
    let isothermal = [12.0, 6.0, 3.0].map(|dt| jumps(PipeStorage::Isothermal, dt));
    println!("blowdown 60 s, U = 10 W/m²K, dt = 12, 6, 3 s: largest density gap and cooling (K)");
    println!("relaxed {relaxed:?}");
    println!("isothermal {isothermal:?}");
    for i in 0..2 {
        assert!(relaxed[i + 1].0 < 0.6 * relaxed[i].0, "{relaxed:?}");
    }
    assert!(relaxed.iter().zip(&isothermal).all(|(new, old)| new.0 < 0.1 * old.0));
}

/// A strong exchange brings the relaxed storage to the isothermal storage at the ground
/// temperature; without exchange it stays on the isentrope, far from it.
#[test]
fn relaxed_storage_tends_to_the_isothermal_one_at_strong_exchange() {
    let last_pressure = |storage, u| {
        blowdown(storage, u, GAS_TEMPERATURE, 6.0, 10)
            .last()
            .unwrap()
            .state
            .pressure_pa_abs["b"]
    };
    let isothermal = last_pressure(PipeStorage::Isothermal, 1e5);
    let strong = last_pressure(PipeStorage::ThermalRelaxation, 1e5);
    let adiabatic = last_pressure(PipeStorage::ThermalRelaxation, 0.0);
    println!(
        "U = 1e5 W/m²K: relaxed {strong} Pa, isothermal {isothermal} Pa; U = 0: relaxed {adiabatic} Pa"
    );
    assert!((strong - isothermal).abs() < 1e-3 * (adiabatic - isothermal).abs());
}

/// A restart from a serialized relaxed state replays the following TR-BDF2 steps bit for bit,
/// and every accepted state carries zero offsets: its parcels hold the work and the exchange.
#[test]
fn relaxed_storage_restarts_bit_for_bit() {
    let (network, conditions) = fixture(0.0);
    let mix = Composition::pure(Component::Methane);
    let eos = IdealGas::with_specific_gas_constant(HEAT_CAPACITY, 500.0).unwrap();
    let mut config = config(&eos, &mix);
    let options = StepControl::default();
    let stationary = steady::solve(
        &network,
        &conditions,
        &config.hydraulic,
        None,
        stamp(&network, &conditions, false, Integrator::ImplicitEuler, options),
    )
    .unwrap();
    let heat = exchange(10.0);
    config.hydraulic.thermal = Some(&heat);
    let initial = initial_state(&network, &config, &stationary).unwrap();
    let mut open = conditions;
    open.pressure_pa_abs.clear();
    open.mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-2.0).unwrap());
    let model = stamp(&network, &open, true, Integrator::TrBdf2, options);
    let step = |state: &TransientState| {
        step_tr_bdf2(&network, &open, &open, &config, state, 6.0, model.clone())
            .unwrap()
            .values()
            .clone()
    };
    let mut state = initial;
    for _ in 0..3 {
        state = step(&state).state;
        let offsets = &state.pipe_cell_temperature_offset_k["p"];
        assert!(offsets.iter().flatten().all(|offset| *offset == 0.0));
    }
    let restored: TransientState =
        serde_json::from_slice(&serde_json::to_vec(&state).unwrap()).unwrap();
    let (mut direct, mut resumed) = (state, restored);
    for _ in 0..3 {
        let (a, b) = (step(&direct), step(&resumed));
        assert_eq!(serde_json::to_value(&a).unwrap(), serde_json::to_value(&b).unwrap());
        (direct, resumed) = (a.state, b.state);
    }
}
