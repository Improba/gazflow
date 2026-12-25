//! Stockage isentropique des conduites en transitoire rapide (relecture T1).
//!
//! Fermeture brusque à l'aval d'une conduite sans frottement de méthane GERG à 70 bar.
//! Le premier saut de pression à la paroi vaut `c Δṁ / A = ρ c Δv` et l'onde revient
//! à la paroi après `2L/c`, avec `c = c_T = (∂ρ/∂p)_T^(-1/2)` en stockage isotherme et
//! `c = c_s`, la célérité adiabatique de GERG, en stockage isentropique.

use std::f64::consts::FRAC_PI_4;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, PipeStorage, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    thermal::ThermalInput,
    transient::{TransientConfig, TransientState, TransientStepper, initial_state, step_euler},
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;

const LENGTH: f64 = 2_000.0;
const DIAMETER: f64 = 0.5;
const PRESSURE: f64 = 70e5;
const TEMPERATURE: f64 = 288.15;
const FLOW: f64 = 20.0;
const CELLS: f64 = 40.0;
/// Pas par traversée `L/c` : Courant `c Δt/Δx = 2`, au-dessus du plancher `1/(2d) ≈ 1,71` de TR-BDF2.
const STEPS_PER_TRANSIT: f64 = 20.0;

fn fixture() -> (Network, SimulationConditions, SimulationConditions) {
    let (network, closed): (Network, SimulationConditions) = serde_json::from_value(json!([{
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"line","from":"a","to":"b","length_m":LENGTH,
                  "diameter_m":DIAMETER,"roughness_m":0.0}]
    },{
        "pressure_pa_abs":{"a":PRESSURE},"mass_injection_kg_s":{"b":0.0}
    }]))
    .unwrap();
    let mut flowing = closed.clone();
    flowing
        .mass_injection_kg_s
        .insert("b".into(), MassFlow::from_kg_per_second(-FLOW).unwrap());
    (network, flowing, closed)
}

fn stamp(storage: Option<PipeStorage>, method: Integrator, continuity: f64) -> ModelStamp {
    thermal_stamp(storage, method, continuity, false)
}

fn thermal_stamp(
    storage: Option<PipeStorage>,
    method: Integrator,
    continuity: f64,
    thermal: bool,
) -> ModelStamp {
    let mut model = ModelOptions {
        eos: EosModel::Gerg2008,
        thermal,
        ..Default::default()
    };
    if let Some(storage) = storage {
        model.pipe_storage = storage;
    }
    ModelStamp::new(
        model,
        SolverOptions {
            integrator: method,
            continuity_tolerance: continuity,
            ..Default::default()
        },
        Fingerprint::from_bytes(b"isentropic closure fixture"),
        Fingerprint::from_bytes(b"isentropic closure conditions"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

/// Célérités isotherme et adiabatique de GERG à l'état de départ.
fn sound_speeds(methane: &Composition) -> (f64, f64) {
    let state = Gerg2008
        .evaluate(
            Pressure::from_pascals(PRESSURE).unwrap(),
            Temperature::from_kelvin(TEMPERATURE).unwrap(),
            methane,
        )
        .unwrap();
    (
        state.density_gradient.pressure.recip().sqrt(),
        state.values.speed_of_sound_m_s,
    )
}

struct Closure {
    /// Saut de pression à la paroi à mi-traversée, en Pa.
    jump: f64,
    /// Premier passage du débit amont par zéro : arrivée de l'onde, `L/c`.
    arrival: f64,
    /// Retour de l'onde à la paroi : passage de `p_b − p₀` par zéro, `2L/c`.
    round_trip: f64,
    /// Plus grand défaut cumulé de bilan rapporté au stock.
    balance: f64,
    states: Vec<TransientState>,
}

fn close(storage: Option<PipeStorage>, sound: f64, continuity: f64) -> Closure {
    close_with(storage, sound, continuity, false)
}

/// Échange nul avec le sol, gaz entrant à la température initiale.
fn insulated() -> ThermalInput {
    let kelvin = Temperature::from_kelvin(TEMPERATURE).unwrap();
    ThermalInput {
        dynamic: None,
        ground_temperature_k: Some(kelvin),
        pipe_ground_temperature_k: Default::default(),
        default_heat_transfer_w_m2_k: Some(0.0),
        pipe_heat_transfer_w_m2_k: Default::default(),
        injection_temperature_k: [("a".into(), kelvin), ("b".into(), kelvin)].into(),
        max_iterations: 80,
        damping: 0.8,
        temperature_tolerance_k: 1e-8,
        pressure_tolerance_pa: 1e-4,
    }
}

fn close_with(
    storage: Option<PipeStorage>,
    sound: f64,
    continuity: f64,
    thermal: bool,
) -> Closure {
    let (network, flowing, closed) = fixture();
    let heat = insulated();
    let methane = Composition::pure(Component::Methane);
    let mut hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(LENGTH / CELLS);
    let mut config = TransientConfig::new(hydraulic);
    let steady = solve(
        &network,
        &flowing,
        &config.hydraulic,
        None,
        stamp(storage, Integrator::ImplicitEuler, continuity),
    )
    .unwrap();
    if thermal {
        config.hydraulic.thermal = Some(&heat);
    }
    let euler = thermal_stamp(storage, Integrator::ImplicitEuler, continuity, thermal);
    let mut previous = initial_state(&network, &config, &steady).unwrap();
    let transit = LENGTH / sound;
    let dt = transit / STEPS_PER_TRANSIT;
    let mut stepper = TransientStepper::new(&network, &config);
    let (mut jump, mut arrival, mut round_trip) = (0.0, None, None);
    let mut prior_wall = 0.0;
    let mut balance: f64 = 0.0;
    let mut states = Vec::new();
    for k in 1..=(2.5 * STEPS_PER_TRANSIT) as usize {
        let advance = if k == 1 {
            stepper.euler(&closed, &previous, dt, euler.clone())
        } else {
            stepper.tr_bdf2(
                &closed,
                &closed,
                &previous,
                dt,
                thermal_stamp(storage, Integrator::TrBdf2, continuity, thermal),
            )
        }
        .unwrap();
        let result = advance.values();
        let next = &result.state;
        let wall = next.pressure_pa_abs["b"] - PRESSURE;
        if k == (STEPS_PER_TRANSIT / 2.0) as usize {
            jump = wall;
        }
        let a = previous.pipes["line"][0].mass_flow_kg_s;
        let b = next.pipes["line"][0].mass_flow_kg_s;
        if arrival.is_none() && a > 0.0 && b <= 0.0 {
            arrival = Some((k as f64 - 1.0 + a / (a - b)) * dt);
        }
        if round_trip.is_none() && k > STEPS_PER_TRANSIT as usize && prior_wall > 0.0 && wall <= 0.0
        {
            round_trip = Some((k as f64 - 1.0 + prior_wall / (prior_wall - wall)) * dt);
        }
        prior_wall = wall;
        balance = balance.max(next.cumulative_balance_error_kg.abs() / result.linepack_kg);
        previous = next.clone();
        states.push(previous.clone());
    }
    Closure {
        jump,
        arrival: arrival.unwrap(),
        round_trip: round_trip.unwrap(),
        balance,
        states,
    }
}

#[test]
fn closure_surge_and_round_trip_follow_the_selected_storage_sound_speed() {
    let methane = Composition::pure(Component::Methane);
    let (c_t, c_s) = sound_speeds(&methane);
    let area = FRAC_PI_4 * DIAMETER.powi(2);
    let dx = LENGTH / CELLS;
    let mut jumps = Vec::new();
    for (storage, sound) in [
        (PipeStorage::Isothermal, c_t),
        (PipeStorage::Isentropic, c_s),
    ] {
        let run = close(
            Some(storage),
            sound,
            SolverOptions::default().continuity_tolerance,
        );
        let exact = sound * FLOW / area;
        eprintln!(
            "{storage:?}: c = {sound:.3} m/s, jump {:.2} Pa vs ρcΔv = {exact:.2} Pa ({:+.3} %), \
             arrival {:.4} s vs L/c = {:.4} s, round trip {:.4} s vs 2L/c = {:.4} s",
            run.jump,
            100.0 * (run.jump / exact - 1.0),
            run.arrival,
            LENGTH / sound,
            run.round_trip,
            2.0 * LENGTH / sound,
        );
        // Linear Joukowsky level; the jump is 0,5 % of the pressure, so the
        // nonlinear change of c across the front stays far below the tolerance.
        assert!((run.jump / exact - 1.0).abs() < 0.01, "{storage:?}");
        // Front resolution: one cell crossing for the one-way arrival, two for the round trip.
        assert!(
            (run.arrival - LENGTH / sound).abs() < dx / sound,
            "{storage:?}"
        );
        assert!(
            (run.round_trip - 2.0 * LENGTH / sound).abs() < 2.0 * dx / sound,
            "{storage:?}"
        );
        jumps.push(run.jump);
    }
    // The adiabatic surge exceeds the isothermal one by c_s/c_T (27 % at 70 bar).
    let ratio = jumps[1] / jumps[0];
    assert!((ratio / (c_s / c_t) - 1.0).abs() < 0.01, "{ratio}");
    assert!(c_s / c_t > 1.2);
}

/// Thermique couplée sans échange (`U = 0`) : l'étage suit l'isentrope, comme le transport
/// des lots, et le saut de fermeture vaut `ρ c_s Δv`.
#[test]
fn coupled_thermal_relaxation_without_exchange_gives_the_adiabatic_surge() {
    let methane = Composition::pure(Component::Methane);
    let (_, c_s) = sound_speeds(&methane);
    let area = FRAC_PI_4 * DIAMETER.powi(2);
    let dx = LENGTH / CELLS;
    let continuity = SolverOptions::default().continuity_tolerance;
    let coupled = close_with(None, c_s, continuity, true);
    let isentropic = close(Some(PipeStorage::Isentropic), c_s, continuity);
    let exact = c_s * FLOW / area;
    eprintln!(
        "coupled thermal, U = 0: jump {:.2} Pa vs ρc_sΔv = {exact:.2} Pa ({:+.3} %), \
         isentropic storage {:.2} Pa, arrival {:.4} s vs L/c_s = {:.4} s, \
         round trip {:.4} s vs 2L/c_s = {:.4} s",
        coupled.jump,
        100.0 * (coupled.jump / exact - 1.0),
        isentropic.jump,
        coupled.arrival,
        LENGTH / c_s,
        coupled.round_trip,
        2.0 * LENGTH / c_s,
    );
    assert!((coupled.jump / exact - 1.0).abs() < 0.01);
    assert!((coupled.jump / isentropic.jump - 1.0).abs() < 1e-3);
    assert!((coupled.arrival - LENGTH / c_s).abs() < dx / c_s);
    assert!((coupled.round_trip - 2.0 * LENGTH / c_s).abs() < 2.0 * dx / c_s);
}

#[test]
fn isentropic_storage_conserves_mass_at_roundoff() {
    let methane = Composition::pure(Component::Methane);
    let (_, c_s) = sound_speeds(&methane);
    // A continuity request at roundoff carries each cell defect to the next step.
    let run = close(Some(PipeStorage::Isentropic), c_s, 1e-14);
    eprintln!(
        "largest cumulative balance defect / stock: {:.3e}",
        run.balance
    );
    assert!(run.balance < 1e-13, "{}", run.balance);
    // Every state keeps the origins fixed at the first step: the initial pressures.
    let origins = &run.states[0].pipe_isentropic_reference_pa_abs["line"];
    assert_eq!(origins.len(), CELLS as usize + 1);
    assert!(origins.iter().all(|&p| (p / PRESSURE - 1.0).abs() < 1e-3));
    assert!(
        run.states
            .iter()
            .all(|state| &state.pipe_isentropic_reference_pa_abs["line"] == origins)
    );
}

#[test]
fn the_default_is_the_relaxation_and_the_stamp_always_names_the_law() {
    let methane = Composition::pure(Component::Methane);
    let (c_t, _) = sound_speeds(&methane);
    let continuity = SolverOptions::default().continuity_tolerance;
    // A study without the field takes the thermal relaxation, bit for bit.
    let absent = close(None, c_t, continuity);
    let relaxed = close(Some(PipeStorage::ThermalRelaxation), c_t, continuity);
    assert_eq!(
        serde_json::to_string(&absent.states).unwrap(),
        serde_json::to_string(&relaxed.states).unwrap()
    );
    assert!(
        absent.states[1..]
            .iter()
            .all(|state| state.pipe_cell_temperature_offset_k.contains_key("line"))
    );
    // The isothermal storage stays available on request, without offsets.
    let isothermal = close(Some(PipeStorage::Isothermal), c_t, continuity);
    assert!(isothermal.states.iter().all(|state| {
        state.pipe_cell_temperature_offset_k.is_empty()
            && state.pipe_isentropic_reference_pa_abs.is_empty()
    }));
    assert!(isothermal.jump < 0.85 * absent.jump);
    // The stamp always writes the law, the isothermal one included.
    for (storage, name) in [
        (None, "thermal_relaxation"),
        (Some(PipeStorage::Isothermal), "isothermal"),
        (Some(PipeStorage::Isentropic), "isentropic"),
    ] {
        let stamped = stamp(storage, Integrator::TrBdf2, continuity);
        let mut value = serde_json::to_value(&stamped).unwrap();
        assert_eq!(value["model_options"]["pipe_storage"], name);
        // A stamp without the field predates it: its transient was computed isothermally.
        value["model_options"]
            .as_object_mut()
            .unwrap()
            .remove("pipe_storage");
        let archived: ModelStamp = serde_json::from_value(value).unwrap();
        assert_eq!(archived.model_options().pipe_storage, PipeStorage::Isothermal);
    }
    // Ordinary options: a study input without the field takes the default law, and an explicit
    // law survives a round trip.
    let input: ModelOptions =
        serde_json::from_value(json!({"eos": "gerg2008", "friction": "colebrook_white"})).unwrap();
    assert_eq!(input.pipe_storage, PipeStorage::ThermalRelaxation);
    for law in [PipeStorage::Isothermal, PipeStorage::Isentropic, PipeStorage::ThermalRelaxation] {
        let options = ModelOptions {
            pipe_storage: law,
            ..Default::default()
        };
        let reread: ModelOptions =
            serde_json::from_str(&serde_json::to_string(&options).unwrap()).unwrap();
        assert_eq!(reread.pipe_storage, law);
    }
}

#[test]
fn isentropic_storage_refuses_thermal_coupling_and_isothermal_restarts() {
    let (network, flowing, closed) = fixture();
    let methane = Composition::pure(Component::Methane);
    let hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    let config = TransientConfig::new(hydraulic);
    let isothermal = stamp(
        Some(PipeStorage::Isothermal),
        Integrator::ImplicitEuler,
        1e-12,
    );
    let steady = solve(
        &network,
        &flowing,
        &config.hydraulic,
        None,
        isothermal.clone(),
    )
    .unwrap();
    let previous = initial_state(&network, &config, &steady).unwrap();

    let mut thermal = ModelOptions {
        eos: EosModel::Gerg2008,
        thermal: true,
        pipe_storage: PipeStorage::Isentropic,
        ..Default::default()
    };
    let coupled = ModelStamp::new(
        thermal,
        SolverOptions::default(),
        Fingerprint::from_bytes(b"n"),
        Fingerprint::from_bytes(b"c"),
        EosEvaluation::Direct,
    )
    .unwrap();
    let error = step_euler(&network, &closed, &config, &previous, 10.0, coupled)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("isentropic pipe storage excludes"),
        "{error}"
    );

    // A state that carries isentropic origins cannot continue as isothermal.
    thermal.thermal = false;
    let adiabatic = step_euler(
        &network,
        &closed,
        &config,
        &previous,
        10.0,
        stamp(
            Some(PipeStorage::Isentropic),
            Integrator::ImplicitEuler,
            1e-12,
        ),
    )
    .unwrap();
    let carried = adiabatic.values().state.clone();
    assert!(!carried.pipe_isentropic_reference_pa_abs.is_empty());
    let error = step_euler(&network, &closed, &config, &carried, 10.0, isothermal)
        .unwrap_err()
        .to_string();
    assert!(error.contains("pipe_storage is isothermal"), "{error}");
}
