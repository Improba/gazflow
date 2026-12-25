//! Stockage à relaxation thermique des conduites en transitoire.
//!
//! Chaque côté de maille porte l'écart `θ = T_gaz − T_réf`, qui suit
//! `dθ/dt = (∂T/∂p)_s dp/dt − θ/τ`. Ces essais vérifient les deux limites (isentrope pour
//! `τ → ∞`, isotherme pour `τ → 0`), la fermeture brusque de référence, la relaxation d'un
//! volume fermé contre une intégration indépendante, la limite lente d'une journée
//! d'exploitation, la conservation de la masse, la reprise et la sensibilité à `τ`.

use std::f64::consts::FRAC_PI_4;

use gazflow_core::{
    elements::pipe::{IsothermalGas, PipeCell, PipeFriction},
    gas::{
        composition::{Component, Composition},
        eos::{Eos, Gerg2008, IdealGas},
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, FrictionLaw, Integrator, ModelOptions, PipeStorage, SolverOptions},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{SteadyConfig, solve},
    transient::{
        TransientConfig, TransientResult, TransientState, TransientStepper, initial_state,
    },
    units::{MassFlow, Pressure, Temperature},
};
use serde_json::json;

const TEMPERATURE: f64 = 288.15;

/// Evaluation recorded in the stamp: the bound table, or the EOS directly.
fn evaluation(config: &TransientConfig<'_>) -> EosEvaluation {
    config
        .hydraulic
        .table
        .map_or(EosEvaluation::Direct, |(table, _)| table.evaluation())
}

fn stamp(
    storage: PipeStorage,
    method: Integrator,
    continuity: f64,
    eos: EosModel,
    evaluation: EosEvaluation,
) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos,
            pipe_storage: storage,
            ..Default::default()
        },
        SolverOptions {
            integrator: method,
            continuity_tolerance: continuity,
            ..Default::default()
        },
        Fingerprint::from_bytes(b"thermal relaxation fixture"),
        Fingerprint::from_bytes(b"thermal relaxation conditions"),
        evaluation,
    )
    .unwrap()
}

/// One pipe `a → b`, entry `a`, exit `b`.
fn line(length_m: f64, diameter_m: f64) -> Network {
    serde_json::from_value(json!({
        "nodes":[{"id":"a","kind":"entry","elevation_m":0.0},
                 {"id":"b","kind":"exit","elevation_m":0.0}],
        "edges":[{"kind":"pipe","id":"line","from":"a","to":"b","length_m":length_m,
                  "diameter_m":diameter_m,"roughness_m":0.0}]
    }))
    .unwrap()
}

/// Pressure at `a` (if any) and mass injections at `a` and `b`.
fn conditions(
    pressure_a: Option<f64>,
    injection_a: Option<f64>,
    withdrawal_b: f64,
) -> SimulationConditions {
    let mut conditions: SimulationConditions =
        serde_json::from_value(json!({"pressure_pa_abs":{}, "mass_injection_kg_s":{}})).unwrap();
    if let Some(p) = pressure_a {
        conditions
            .pressure_pa_abs
            .insert("a".into(), Pressure::from_pascals(p).unwrap());
    }
    if let Some(q) = injection_a {
        conditions
            .mass_injection_kg_s
            .insert("a".into(), MassFlow::from_kg_per_second(q).unwrap());
    }
    conditions.mass_injection_kg_s.insert(
        "b".into(),
        MassFlow::from_kg_per_second(-withdrawal_b).unwrap(),
    );
    conditions
}

/// A series of steps: Euler first, TR-BDF2 after, conditions given at any instant.
#[derive(Clone, Copy)]
struct Run<'a> {
    network: &'a Network,
    config: &'a TransientConfig<'a>,
    storage: PipeStorage,
    eos: EosModel,
    continuity: f64,
}

impl Run<'_> {
    #[allow(clippy::too_many_arguments)]
    fn steps(
        &self,
        start: &TransientState,
        t0: f64,
        dt: f64,
        count: usize,
        at: impl Fn(f64) -> SimulationConditions,
        euler_first: bool,
        mut observe: impl FnMut(f64, &TransientResult, u32),
    ) -> TransientState {
        let mut stepper = TransientStepper::new(self.network, self.config);
        let gamma = 2.0 - 2.0_f64.sqrt();
        let mut previous = start.clone();
        for k in 0..count {
            let t = t0 + k as f64 * dt;
            let solution = if euler_first && k == 0 {
                stepper.euler(
                    &at(t + dt),
                    &previous,
                    dt,
                    stamp(
                        self.storage,
                        Integrator::ImplicitEuler,
                        self.continuity,
                        self.eos,
                        evaluation(self.config),
                    ),
                )
            } else {
                stepper.tr_bdf2(
                    &at(t + gamma * dt),
                    &at(t + dt),
                    &previous,
                    dt,
                    stamp(
                        self.storage,
                        Integrator::TrBdf2,
                        self.continuity,
                        self.eos,
                        evaluation(self.config),
                    ),
                )
            }
            .unwrap_or_else(|error| panic!("{:?} step {k}: {error}", self.storage));
            observe(t + dt, solution.values(), solution.report().iterations);
            previous = solution.values().state.clone();
        }
        previous
    }
}

fn steady_state(
    network: &Network,
    config: &TransientConfig<'_>,
    conditions: &SimulationConditions,
    eos: EosModel,
) -> TransientState {
    let steady = solve(
        network,
        conditions,
        &config.hydraulic,
        None,
        stamp(
            PipeStorage::Isothermal,
            Integrator::ImplicitEuler,
            1e-9,
            eos,
            evaluation(config),
        ),
    )
    .unwrap();
    initial_state(network, config, &steady).unwrap()
}

// ---------------------------------------------------------------------------------------
// B1. Limits.

#[test]
fn infinite_exchange_time_follows_the_ideal_gas_isentrope_at_second_order() {
    let methane = Composition::pure(Component::Methane);
    let (cp, r) = (2_200.0, 500.0);
    let eos = IdealGas::with_specific_gas_constant(cp, r).unwrap();
    let network = line(200.0, 0.5);
    let mut hydraulic = SteadyConfig::new(
        &eos,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    hydraulic.friction = Some(PipeFriction::Frictionless);
    hydraulic.max_cell_length_m = Some(50.0);
    let mut config = TransientConfig::new(hydraulic);
    config.exchange_time_factor = f64::INFINITY;
    let (p0, p1) = (50e5, 60e5);
    let start = steady_state(
        &network,
        &config,
        &conditions(Some(p0), None, 0.0),
        EosModel::IdealGas,
    );
    let duration = 100.0;
    let mut errors = Vec::new();
    for count in [5usize, 10, 20] {
        let run = Run {
            network: &network,
            config: &config,
            storage: PipeStorage::ThermalRelaxation,
            eos: EosModel::IdealGas,
            continuity: SolverOptions::default().continuity_tolerance,
        };
        let ramp = |t: f64| conditions(Some(p0 + (p1 - p0) * (t / duration).min(1.0)), None, 0.0);
        let end = run.steps(
            &start,
            0.0,
            duration / count as f64,
            count,
            ramp,
            false,
            |_, _, _| {},
        );
        let mut worst: f64 = 0.0;
        let offsets = &end.pipe_cell_temperature_offset_k["line"];
        for (cell, pair) in end.pipes["line"].windows(2).enumerate() {
            for (side, point) in pair.iter().enumerate() {
                let p = point.pressure_pa_abs;
                let exact = TEMPERATURE * (p / p0).powf(r / cp) - TEMPERATURE;
                let theta = offsets[cell][side];
                worst = worst.max((theta - exact).abs());
                // The stored density is the ideal gas at the relaxed temperature.
                let rho = point.density_kg_m3;
                assert!((rho * r * (TEMPERATURE + theta) / p - 1.0).abs() < 1e-12);
            }
        }
        eprintln!(
            "τ = ∞, {count} pas de 50 à 60 bar : θ = {:.6} K, écart à l'isentrope {worst:.3e} K",
            offsets[0][0]
        );
        errors.push(worst);
    }
    // Each step integrates dT/dp = κ(p, T) by a second-order Taylor step: global order two.
    for pair in errors.windows(2) {
        let order = (pair[0] / pair[1]).log2();
        eprintln!("ordre observé {order:.3}");
        assert!((1.8..2.2).contains(&order), "{errors:?}");
    }
    assert!(errors[2] < 2e-4, "{errors:?}");
}

/// GERG closure of a frictionless 2 km DN500 line at 70 bar, 20 kg/s, 40 cells, Courant 2.
const LENGTH: f64 = 2_000.0;
const DIAMETER: f64 = 0.5;
const PRESSURE: f64 = 70e5;
const FLOW: f64 = 20.0;
const CELLS: f64 = 40.0;
const STEPS_PER_TRANSIT: f64 = 20.0;

struct Closure {
    jump: f64,
    round_trip: f64,
    balance: f64,
    wall: Vec<f64>,
    states: Vec<TransientState>,
}

fn sound_speeds() -> (f64, f64) {
    let methane = Composition::pure(Component::Methane);
    let state = Gerg2008
        .evaluate(
            Pressure::from_pascals(PRESSURE).unwrap(),
            Temperature::from_kelvin(TEMPERATURE).unwrap(),
            &methane,
        )
        .unwrap();
    (
        state.density_gradient.pressure.recip().sqrt(),
        state.values.speed_of_sound_m_s,
    )
}

fn close(storage: PipeStorage, factor: f64, friction: bool, continuity: f64) -> Closure {
    close_with(storage, factor, friction, continuity, None)
}

/// Same closure with, optionally, a bound isothermal table and the exact storage correction.
fn close_with(
    storage: PipeStorage,
    factor: f64,
    friction: bool,
    continuity: f64,
    tabulated: Option<(&GasTable, bool)>,
) -> Closure {
    let methane = Composition::pure(Component::Methane);
    let network = line(LENGTH, DIAMETER);
    let mut hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    if !friction {
        hydraulic.friction = Some(PipeFriction::Frictionless);
    }
    hydraulic.max_cell_length_m = Some(LENGTH / CELLS);
    if let Some((table, _)) = tabulated {
        hydraulic.table = Some((table, &[1.0]));
    }
    let mut config = TransientConfig::new(hydraulic);
    config.exchange_time_factor = factor;
    config.exact_relaxed_storage = tabulated.is_some_and(|(_, exact)| exact);
    let flowing = conditions(Some(PRESSURE), None, FLOW);
    let closed = conditions(Some(PRESSURE), None, 0.0);
    let start = steady_state(&network, &config, &flowing, EosModel::Gerg2008);
    let (c_t, _) = sound_speeds();
    // Same time grid for every storage: Courant 2 at c_T, 2,5 at c_s, above the floors.
    let dt = LENGTH / c_t / STEPS_PER_TRANSIT;
    let run = Run {
        network: &network,
        config: &config,
        storage,
        eos: EosModel::Gerg2008,
        continuity,
    };
    let reference = start.pressure_pa_abs["b"];
    let (mut jump, mut round_trip) = (0.0, None);
    let (mut prior, mut balance) = (0.0, 0.0_f64);
    let mut wall = Vec::new();
    let mut states = Vec::new();
    let mut k = 0usize;
    let count = (2.5 * STEPS_PER_TRANSIT) as usize;
    run.steps(
        &start,
        0.0,
        dt,
        count,
        |_| closed.clone(),
        true,
        |_, result, _| {
            k += 1;
            let value = result.state.pressure_pa_abs["b"] - reference;
            // Half a transit at the adiabatic speed, before any return at either speed.
            if k == (0.4 * STEPS_PER_TRANSIT) as usize {
                jump = value;
            }
            if round_trip.is_none() && k > STEPS_PER_TRANSIT as usize && prior > 0.0 && value <= 0.0
            {
                round_trip = Some((k as f64 - 1.0 + prior / (prior - value)) * dt);
            }
            prior = value;
            balance =
                balance.max(result.state.cumulative_balance_error_kg.abs() / result.linepack_kg);
            wall.push(value);
            states.push(result.state.clone());
        },
    );
    Closure {
        jump,
        round_trip: round_trip.unwrap_or(f64::NAN),
        balance,
        wall,
        states,
    }
}

#[test]
fn infinite_exchange_time_reproduces_the_gerg_isentropic_closure() {
    let continuity = SolverOptions::default().continuity_tolerance;
    let isentropic = close(PipeStorage::Isentropic, 1.0, false, continuity);
    let relaxed = close(
        PipeStorage::ThermalRelaxation,
        f64::INFINITY,
        false,
        continuity,
    );
    let mut worst: f64 = 0.0;
    for (a, b) in isentropic.states.iter().zip(&relaxed.states) {
        for (x, y) in a.pipes["line"].iter().zip(&b.pipes["line"]) {
            worst = worst
                .max((x.density_kg_m3 / y.density_kg_m3 - 1.0).abs())
                .max((x.pressure_pa_abs / y.pressure_pa_abs - 1.0).abs());
        }
    }
    eprintln!(
        "τ = ∞ contre isentrope d'origine fixe : écart relatif max {worst:.3e}, sauts {:.1} et {:.1} Pa",
        relaxed.jump, isentropic.jump
    );
    assert!(worst < 1e-7, "{worst}");
}

#[test]
fn zero_exchange_time_gives_the_isothermal_densities() {
    let continuity = SolverOptions::default().continuity_tolerance;
    let iso = close(PipeStorage::Isothermal, 1.0, false, continuity);
    for factor in [0.0, 1e-12] {
        let relaxed = close(PipeStorage::ThermalRelaxation, factor, false, continuity);
        let mut worst: f64 = 0.0;
        for (a, b) in iso.states.iter().zip(&relaxed.states) {
            for (x, y) in a.pipes["line"].iter().zip(&b.pipes["line"]) {
                worst = worst
                    .max((x.density_kg_m3 / y.density_kg_m3 - 1.0).abs())
                    .max((x.pressure_pa_abs / y.pressure_pa_abs - 1.0).abs());
            }
        }
        let theta = relaxed
            .states
            .iter()
            .flat_map(|s| {
                s.pipe_cell_temperature_offset_k["line"]
                    .iter()
                    .flatten()
                    .copied()
            })
            .fold(0.0_f64, |m, x| m.max(x.abs()));
        eprintln!(
            "τ × {factor:e} : écart relatif max à l'isotherme {worst:.3e}, |θ| max {theta:.3e} K"
        );
        if factor == 0.0 {
            // τ = 0 leaves θ = 0 exactly: same densities, same Jacobian, same trajectory.
            assert_eq!(worst, 0.0);
            assert_eq!(theta, 0.0);
        } else {
            assert!(worst < 1e-8, "{worst}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// B2. Reference closure with the physical exchange times.

#[test]
fn physical_relaxation_keeps_the_adiabatic_surge_of_a_fast_closure() {
    let (c_t, c_s) = sound_speeds();
    let area = FRAC_PI_4 * DIAMETER.powi(2);
    let dx = LENGTH / CELLS;
    let continuity = SolverOptions::default().continuity_tolerance;
    let exact = c_s * FLOW / area;
    let mut table = Vec::new();
    for (name, storage, factor, friction) in [
        ("isotherme", PipeStorage::Isothermal, 1.0, false),
        ("isentrope", PipeStorage::Isentropic, 1.0, false),
        ("relaxation", PipeStorage::ThermalRelaxation, 1.0, false),
        ("isotherme, Colebrook", PipeStorage::Isothermal, 1.0, true),
        ("isentrope, Colebrook", PipeStorage::Isentropic, 1.0, true),
        (
            "relaxation τ/3, Colebrook",
            PipeStorage::ThermalRelaxation,
            1.0 / 3.0,
            true,
        ),
        (
            "relaxation, Colebrook",
            PipeStorage::ThermalRelaxation,
            1.0,
            true,
        ),
        (
            "relaxation 3τ, Colebrook",
            PipeStorage::ThermalRelaxation,
            3.0,
            true,
        ),
    ] {
        let run = close(storage, factor, friction, continuity);
        let theta = run
            .states
            .last()
            .unwrap()
            .pipe_cell_temperature_offset_k
            .get("line")
            .map(|v| v[v.len() - 1][1]);
        eprintln!(
            "{name:28} saut {:9.1} Pa ({:+.3} % de ρc_sΔv = {exact:.1} Pa), retour {:.3} s \
             (2L/c_s = {:.3} s, 2L/c_T = {:.3} s), paroi à {:.2} s : {:9.1} Pa, θ paroi {theta:?}",
            run.jump,
            100.0 * (run.jump / exact - 1.0),
            run.round_trip,
            2.0 * LENGTH / c_s,
            2.0 * LENGTH / c_t,
            2.5 * LENGTH / c_t,
            run.wall.last().unwrap(),
        );
        table.push(run);
    }
    let relaxed = &table[2];
    // Frictionless: no forced convection, τ is minutes to hours against 12 s of run.
    assert!(
        (relaxed.jump / exact - 1.0).abs() < 0.01,
        "{}",
        relaxed.jump
    );
    assert!((relaxed.round_trip - 2.0 * LENGTH / c_s).abs() < 2.0 * dx / c_s);
    // The free convection (τ ≈ 450 s at θ ≈ 0,5 K) already takes 0,15 % off the adiabatic jump.
    assert!(table[0].jump < relaxed.jump && relaxed.jump < table[1].jump);
    assert!((relaxed.jump / table[1].jump - 1.0).abs() < 5e-3);
    // With friction, the forced convection (τ ≈ 45 s) and τ/3, 3τ stay between both limits.
    for run in &table[5..8] {
        assert!(table[3].jump < run.jump && run.jump < table[4].jump);
    }
}

// ---------------------------------------------------------------------------------------
// B3. Closed volume compressed fast, then at rest.

const REST_STEP: f64 = 10.0;

#[test]
fn closed_volume_relaxes_from_the_adiabatic_to_the_isothermal_pressure() {
    let methane = Composition::pure(Component::Methane);
    let t_ref = Temperature::from_kelvin(TEMPERATURE).unwrap();
    let (length, diameter) = (200.0, 0.5);
    let network = line(length, diameter);
    let mut hydraulic = SteadyConfig::new(&Gerg2008, &methane, t_ref);
    hydraulic.max_cell_length_m = Some(50.0);
    let config = TransientConfig::new(hydraulic);
    let p0 = 50e5;
    let start = steady_state(
        &network,
        &config,
        &conditions(Some(p0), None, 0.0),
        EosModel::Gerg2008,
    );
    let run = Run {
        network: &network,
        config: &config,
        storage: PipeStorage::ThermalRelaxation,
        eos: EosModel::Gerg2008,
        continuity: SolverOptions::default().continuity_tolerance,
    };
    // 20 s of injection at 10 kg/s through `a`, both ends otherwise closed.
    let (injection, filling) = (10.0, 20.0);
    let compressed = run.steps(
        &start,
        0.0,
        1.0,
        filling as usize,
        |t| conditions(None, Some(if t <= filling { injection } else { 0.0 }), 0.0),
        true,
        |_, _, _| {},
    );
    let volume = FRAC_PI_4 * diameter * diameter * length;
    let mean = |state: &TransientState, f: &dyn Fn(usize, usize) -> f64| {
        let cells = state.pipes["line"].len() - 1;
        (0..cells).map(|c| 0.5 * (f(c, 0) + f(c, 1))).sum::<f64>() / cells as f64
    };
    let density =
        |state: &TransientState| mean(state, &|c, s| state.pipes["line"][c + s].density_kg_m3);
    let pressure =
        |state: &TransientState| mean(state, &|c, s| state.pipes["line"][c + s].pressure_pa_abs);
    let offset = |state: &TransientState| {
        mean(state, &|c, s| {
            state.pipe_cell_temperature_offset_k["line"][c][s]
        })
    };
    let rho = density(&compressed);
    let mass = rho * volume;
    let theta0 = offset(&compressed);

    // Independent integration of the closed volume: ρ fixed, dθ/dt = κ dp/dt − θ/τ with
    // p = p(ρ, T_réf + θ), hence dθ/dt = −θ/(τ (1 + κ ρ_T/ρ_p)), by RK4 in time.
    let gas = IsothermalGas::new(&Gerg2008, &methane, t_ref);
    let cell = PipeCell {
        length_m: length,
        diameter_m: diameter,
        roughness_m: 0.0,
        elevation_change_m: 0.0,
        efficiency: 1.0,
        friction: PipeFriction::Dynamic(FrictionLaw::ColebrookWhite),
    };
    let state_at = |p: f64, theta: f64| {
        Gerg2008
            .evaluate(
                Pressure::from_pascals(p).unwrap(),
                Temperature::from_kelvin(TEMPERATURE + theta).unwrap(),
                &methane,
            )
            .unwrap()
    };
    let pressure_of = |theta: f64, guess: f64| {
        let mut p = guess;
        for _ in 0..50 {
            let s = state_at(p, theta);
            let step = (s.values.density_kg_m3 - rho) / s.density_gradient.pressure;
            p -= step;
            if step.abs() < 1e-9 * p {
                break;
            }
        }
        p
    };
    let rate = |theta: f64, p: f64| {
        let s = state_at(p, theta);
        let t = TEMPERATURE + theta;
        let kappa = -t * s.density_gradient.temperature
            / (s.values.density_kg_m3.powi(2) * s.values.cp_j_kg_k);
        let tau = gas
            .exchange_rates(&cell, &s, theta, 0.0)
            .unwrap()
            .inverse_time()
            .recip();
        -theta
            / (tau * (1.0 + kappa * s.density_gradient.temperature / s.density_gradient.pressure))
    };
    let p_iso = pressure_of(0.0, pressure(&compressed));
    let p_adiabatic = pressure(&compressed);

    let checks = [300.0, 1800.0, 7200.0, 21600.0];
    let mut simulated = Vec::new();
    let mut observed_mass: f64 = 0.0;
    let mut observe = |t: f64, result: &TransientResult, _| {
        observed_mass = observed_mass.max((density(&result.state) * volume / mass - 1.0).abs());
        if checks.iter().any(|c| (t - filling - c).abs() < 1e-6) {
            simulated.push((t - filling, pressure(&result.state), offset(&result.state)));
        }
    };
    // Short steps while the free convection acts, then long ones near equilibrium.
    let rest = |_| conditions(None, Some(0.0), 0.0);
    let settled = run.steps(
        &compressed,
        filling,
        REST_STEP,
        (checks[1] / REST_STEP) as usize,
        rest,
        true,
        &mut observe,
    );
    run.steps(
        &settled,
        filling + checks[1],
        120.0,
        ((checks[3] - checks[1]) / 120.0) as usize,
        rest,
        false,
        &mut observe,
    );
    // RK4 of the reference, 1 s steps, then 10 s after 30 min.
    let (mut theta, mut p, mut time) = (theta0, p_adiabatic, 0.0);
    let mut reference = Vec::new();
    for check in checks {
        while time < check - 1e-9 {
            let h = (if time < 1800.0 { 1.0_f64 } else { 10.0 }).min(check - time);
            let f = |x: f64, guess: f64| rate(x, pressure_of(x, guess));
            let k1 = f(theta, p);
            let k2 = f(theta + 0.5 * h * k1, p);
            let k3 = f(theta + 0.5 * h * k2, p);
            let k4 = f(theta + h * k3, p);
            theta += h / 6.0 * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
            p = pressure_of(theta, p);
            time += h;
        }
        reference.push((check, p, theta));
    }
    eprintln!(
        "volume fermé : ρ = {rho:.4} kg/m³, θ₀ = {theta0:.4} K, p adiabatique {:.1} Pa, \
         p isotherme {:.1} Pa (écart {:.1} Pa), masse conservée à {observed_mass:.2e}",
        p_adiabatic,
        p_iso,
        p_adiabatic - p_iso
    );
    for ((t, p_sim, theta_sim), (_, p_ref, theta_ref)) in simulated.iter().zip(&reference) {
        let share = (p_sim - p_iso) / (p_adiabatic - p_iso);
        eprintln!(
            "  t = {t:6.0} s : p − p_iso = {:8.1} Pa (référence {:8.1} Pa, {:.1} % de l'écart \
             initial), θ = {theta_sim:.4} K (référence {theta_ref:.4} K)",
            p_sim - p_iso,
            p_ref - p_iso,
            100.0 * share
        );
        // Within 1 % of the initial adiabatic excess: τ(θ) frozen over each 10 s step
        // gives a first-order lag (0,4 % at 300 s, 1,2 % with 30 s steps).
        assert!(
            ((p_sim - p_ref) / (p_adiabatic - p_iso)).abs() < 0.01,
            "{t}: {p_sim} vs {p_ref}"
        );
    }
    assert!(theta0 > 1.0, "{theta0}");
    let (_, last, _) = simulated.last().unwrap();
    assert!((last - p_iso) / (p_adiabatic - p_iso) < 0.25);
    assert!(observed_mass < 1e-9, "{observed_mass}");
}

// ---------------------------------------------------------------------------------------
// B4. Slow limit: hours-long demand ramp on a long line.

#[test]
fn slow_operation_stays_close_to_the_isothermal_storage() {
    let methane = Composition::pure(Component::Methane);
    let network = line(40_000.0, 0.6);
    let mut hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    hydraulic.max_cell_length_m = Some(2_000.0);
    let config = TransientConfig::new(hydraulic);
    let p_in = 70e5;
    let demand = |t: f64| {
        let ramp = (t / 10_800.0).min(1.0);
        conditions(Some(p_in), None, 30.0 + 30.0 * ramp)
    };
    let start = steady_state(&network, &config, &demand(0.0), EosModel::Gerg2008);
    let mut series = Vec::new();
    for storage in [PipeStorage::Isothermal, PipeStorage::ThermalRelaxation] {
        let run = Run {
            network: &network,
            config: &config,
            storage,
            eos: EosModel::Gerg2008,
            continuity: SolverOptions::default().continuity_tolerance,
        };
        let mut values = Vec::new();
        run.steps(&start, 0.0, 300.0, 72, demand, true, |t, result, _| {
            let theta = result
                .state
                .pipe_cell_temperature_offset_k
                .get("line")
                .map_or(0.0, |v| {
                    v.iter().flatten().fold(0.0_f64, |m, x| m.max(x.abs()))
                });
            values.push((
                t,
                result.state.pressure_pa_abs["b"],
                result.linepack_kg,
                theta,
            ));
        });
        series.push(values);
    }
    let (mut dp, mut dm, mut theta, mut drop): (f64, f64, f64, f64) = (0.0, 0.0, 0.0, 0.0);
    let initial_stock = series[0][0].2;
    for (iso, relaxed) in series[0].iter().zip(&series[1]) {
        dp = dp.max((relaxed.1 - iso.1).abs());
        dm = dm.max((relaxed.2 - iso.2).abs());
        theta = theta.max(relaxed.3);
        drop = drop.max(p_in - iso.1);
    }
    let withdrawn = initial_stock - series[0].last().unwrap().2;
    eprintln!(
        "rampe 30 → 60 kg/s en 3 h, 40 km DN600 : écart de pression aval max {dp:.1} Pa \
         (chute isotherme {drop:.0} Pa, soit {:.3} %), écart de stock max {dm:.1} kg \
         ({:.3} % du déstockage {withdrawn:.0} kg), |θ| max {theta:.4} K",
        100.0 * dp / drop,
        100.0 * dm / withdrawn
    );
    assert!(dp < 0.005 * drop, "{dp} vs {drop}");
    assert!(dm < 0.01 * withdrawn, "{dm} vs {withdrawn}");
}

// ---------------------------------------------------------------------------------------
// B5. Mass at roundoff and restart.

#[test]
fn relaxation_conserves_mass_at_roundoff_and_restarts_identically() {
    let run = close(PipeStorage::ThermalRelaxation, 1.0, true, 1e-14);
    eprintln!("défaut cumulé de bilan / stock : {:.3e}", run.balance);
    assert!(run.balance < 1e-13, "{}", run.balance);

    // Restart from a serialized state equals the continuous run, step for step.
    let methane = Composition::pure(Component::Methane);
    let network = line(LENGTH, DIAMETER);
    let mut hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    hydraulic.max_cell_length_m = Some(LENGTH / CELLS);
    let config = TransientConfig::new(hydraulic);
    let closed = conditions(Some(PRESSURE), None, 0.0);
    let start = steady_state(
        &network,
        &config,
        &conditions(Some(PRESSURE), None, FLOW),
        EosModel::Gerg2008,
    );
    let relax = Run {
        network: &network,
        config: &config,
        storage: PipeStorage::ThermalRelaxation,
        eos: EosModel::Gerg2008,
        continuity: SolverOptions::default().continuity_tolerance,
    };
    let dt = 0.25;
    let mut continuous = Vec::new();
    relax.steps(
        &start,
        0.0,
        dt,
        40,
        |_| closed.clone(),
        true,
        |_, r, _| continuous.push(serde_json::to_string(&r.state).unwrap()),
    );
    let half = relax.steps(&start, 0.0, dt, 20, |_| closed.clone(), true, |_, _, _| {});
    let restored: TransientState =
        serde_json::from_str(&serde_json::to_string(&half).unwrap()).unwrap();
    assert_eq!(serde_json::to_string(&restored).unwrap(), continuous[19]);
    // A fresh stepper from the state in memory and from its serialized copy: same bits.
    let mut in_memory = Vec::new();
    relax.steps(
        &half,
        20.0 * dt,
        dt,
        20,
        |_| closed.clone(),
        false,
        |_, r, _| in_memory.push(r.state.clone()),
    );
    let mut resumed = Vec::new();
    relax.steps(
        &restored,
        20.0 * dt,
        dt,
        20,
        |_| closed.clone(),
        false,
        |_, r, _| resumed.push(r.state.clone()),
    );
    let text = |states: &[TransientState]| -> Vec<String> {
        states
            .iter()
            .map(|s| serde_json::to_string(s).unwrap())
            .collect()
    };
    assert_eq!(text(&resumed), text(&in_memory));
    // Against the continuous run, the only difference is the reuse of sparse factors by
    // the continuous stepper, at the level of the Newton tolerance.
    let mut worst: f64 = 0.0;
    for (a, b) in resumed.iter().zip(&continuous[20..]) {
        let b: TransientState = serde_json::from_str(b).unwrap();
        for (x, y) in a.pipes["line"].iter().zip(&b.pipes["line"]) {
            worst = worst.max((x.pressure_pa_abs / y.pressure_pa_abs - 1.0).abs());
        }
        for (x, y) in a.pipe_cell_temperature_offset_k["line"]
            .iter()
            .flatten()
            .zip(b.pipe_cell_temperature_offset_k["line"].iter().flatten())
        {
            worst = worst.max((x - y).abs() / 1e3);
        }
    }
    eprintln!("reprise contre calcul continu : écart relatif max {worst:.3e}");
    assert!(worst < 1e-10, "{worst}");

    // A relaxed state cannot continue under another law, nor with wrong offsets.
    let iso = Run {
        storage: PipeStorage::Isothermal,
        ..relax
    };
    let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        iso.steps(
            &restored,
            0.0,
            dt,
            1,
            |_| closed.clone(),
            true,
            |_, _, _| {},
        )
    }));
    assert!(error.is_err());
    let mut broken = restored.clone();
    broken
        .pipe_cell_temperature_offset_k
        .get_mut("line")
        .unwrap()
        .pop();
    let error = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        relax.steps(&broken, 0.0, dt, 1, |_| closed.clone(), true, |_, _, _| {})
    }));
    assert!(error.is_err());
}

// ---------------------------------------------------------------------------------------
// B6. Sensitivity to τ on an intermediate manoeuvre (about one minute).

#[test]
fn one_minute_closure_sensitivity_to_the_exchange_time() {
    let methane = Composition::pure(Component::Methane);
    let network = line(10_000.0, 0.5);
    let mut hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    hydraulic.max_cell_length_m = Some(400.0);
    let base = TransientConfig::new(hydraulic);
    let closing = |t: f64| conditions(Some(PRESSURE), None, FLOW * (1.0 - t / 60.0).max(0.0));
    let start = steady_state(&network, &base, &closing(0.0), EosModel::Gerg2008);
    let checks = [60.0, 120.0, 300.0, 600.0];
    let mut rows = Vec::new();
    for (name, storage, factor) in [
        ("isotherme", PipeStorage::Isothermal, 1.0),
        ("relaxation τ/3", PipeStorage::ThermalRelaxation, 1.0 / 3.0),
        ("relaxation τ", PipeStorage::ThermalRelaxation, 1.0),
        ("relaxation 3τ", PipeStorage::ThermalRelaxation, 3.0),
        ("isentrope", PipeStorage::Isentropic, 1.0),
    ] {
        let mut config = TransientConfig::new(base.hydraulic.clone());
        config.exchange_time_factor = factor;
        let run = Run {
            network: &network,
            config: &config,
            storage,
            eos: EosModel::Gerg2008,
            continuity: SolverOptions::default().continuity_tolerance,
        };
        let mut values = Vec::new();
        let (mut peak, mut iterations) = (0.0_f64, 0u32);
        run.steps(&start, 0.0, 3.0, 200, closing, true, |t, result, n| {
            let wall = result.state.pressure_pa_abs["b"] - start.pressure_pa_abs["b"];
            peak = peak.max(wall);
            iterations += n;
            if checks.iter().any(|c| (t - c).abs() < 1e-6) {
                values.push(wall);
            }
        });
        eprintln!(
            "{name:16} paroi aval − p₀ à 60/120/300/600 s : {:?} Pa, maximum {peak:.0} Pa, \
             {iterations} itérations de Newton",
            values.iter().map(|v| v.round()).collect::<Vec<_>>()
        );
        rows.push((values, peak));
    }
    // After the closure, the relaxed wall pressure lies between the isothermal and the
    // isentropic ones and moves monotonically with τ. At 60 s the five runs differ by
    // less than 1 %, in the phase of the last reflection.
    for (check, time) in checks.iter().enumerate().skip(1) {
        let value = |i: usize| rows[i].0[check];
        let increasing = value(4) > value(0);
        let ordered = |a: f64, b: f64| if increasing { a <= b } else { a >= b };
        for i in 0..4 {
            assert!(ordered(value(i), value(i + 1)), "{time} s: {rows:?}");
        }
    }
}

// ---------------------------------------------------------------------------------------
// B7. Expansion of the storage correction against its exact form, with a bound table.

fn methane_table() -> GasTable {
    GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 241).unwrap(),
            temperature: TemperatureGrid::Isothermal(
                Temperature::from_kelvin(TEMPERATURE).unwrap(),
            ),
            sources: vec![Composition::pure(Component::Methane)],
            simplex_degree: 0,
        },
    )
    .unwrap()
}

/// Largest relative gap of pressures and densities, and absolute gap of θ, between runs.
fn gap(a: &[TransientState], b: &[TransientState]) -> (f64, f64, f64) {
    assert_eq!(a.len(), b.len());
    let (mut pressure, mut density, mut theta) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (x, y) in a.iter().zip(b) {
        for (p, q) in x.pipes["line"].iter().zip(&y.pipes["line"]) {
            pressure = pressure.max((p.pressure_pa_abs / q.pressure_pa_abs - 1.0).abs());
            density = density.max((p.density_kg_m3 / q.density_kg_m3 - 1.0).abs());
        }
        for (s, t) in x.pipe_cell_temperature_offset_k["line"]
            .iter()
            .flatten()
            .zip(y.pipe_cell_temperature_offset_k["line"].iter().flatten())
        {
            theta = theta.max((s - t).abs());
        }
    }
    (pressure, density, theta)
}

#[test]
fn expanded_storage_correction_stays_with_the_exact_form() {
    let table = methane_table();
    let continuity = SolverOptions::default().continuity_tolerance;
    // Sudden closure with friction: a 0,6 % jump per step at the front.
    let [expanded, exact] = [false, true].map(|exact| {
        close_with(
            PipeStorage::ThermalRelaxation,
            1.0,
            true,
            continuity,
            Some((&table, exact)),
        )
    });
    let (pressure, density, theta) = gap(&expanded.states, &exact.states);
    eprintln!(
        "fermeture, table liée : saut {:.1} Pa (forme exacte {:.1} Pa) ; écarts relatifs max \
         p {pressure:.2e}, ρ {density:.2e}, |Δθ| {theta:.2e} K",
        expanded.jump, exact.jump
    );
    assert!(pressure < 2e-8 && density < 2e-8 && theta < 5e-6);

    // Filling of a closed 200 m DN500 volume at 10 kg/s for 20 s from 50 bar: the pressure
    // rises by 0,2 % per step of 0,25 s (inside the expansion domain) and by 0,8 % per step
    // of 1 s (Newton leaves it and the exact form takes over), then 5 min at rest.
    let methane = Composition::pure(Component::Methane);
    let network = line(200.0, 0.5);
    let mut hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    hydraulic.max_cell_length_m = Some(50.0);
    hydraulic.table = Some((&table, &[1.0]));
    let base = TransientConfig::new(hydraulic);
    let start = steady_state(
        &network,
        &base,
        &conditions(Some(50e5), None, 0.0),
        EosModel::Gerg2008,
    );
    let filling = 20.0;
    let at = |t: f64| conditions(None, Some(if t <= filling { 10.0 } else { 0.0 }), 0.0);
    for dt in [0.25, 1.0] {
        let [expanded, exact] = [false, true].map(|exact| {
            let mut config = TransientConfig::new(base.hydraulic.clone());
            config.exact_relaxed_storage = exact;
            let run = Run {
                network: &network,
                config: &config,
                storage: PipeStorage::ThermalRelaxation,
                eos: EosModel::Gerg2008,
                continuity,
            };
            let mut states = Vec::new();
            let full = run.steps(
                &start,
                0.0,
                dt,
                (filling / dt) as usize,
                at,
                true,
                |_, r, _| states.push(r.state.clone()),
            );
            run.steps(&full, filling, 10.0, 30, at, true, |_, r, _| {
                states.push(r.state.clone())
            });
            states
        });
        let (pressure, density, theta) = gap(&expanded, &exact);
        let full = &exact[(filling / dt) as usize - 1];
        let rise = full.pipes["line"][0].pressure_pa_abs / 50e5 - 1.0;
        let warm = full.pipe_cell_temperature_offset_k["line"][0][0];
        eprintln!(
            "remplissage, pas de {dt} s : hausse {:.1} %, θ {warm:.2} K ; écarts relatifs max \
             p {pressure:.2e}, ρ {density:.2e}, |Δθ| {theta:.2e} K",
            100.0 * rise
        );
        assert!(rise > 0.05 && warm > 5.0);
        assert!(pressure < 2e-8 && density < 2e-8 && theta < 5e-6);
    }
}

/// Wall time of the reference sudden closure (2 km, 40 cells, 50 steps) and of the filling of
/// a closed volume (200 m, 4 cells, 80 steps of 0,25 s then 30 of 10 s), table bound, in the
/// three storage forms. Run with `--release --ignored --nocapture`; nothing is asserted.
#[test]
#[ignore = "mesure de temps, à lancer en --release"]
fn storage_forms_cost_on_closure_and_filling() {
    use std::time::Instant;
    let continuity = SolverOptions::default().continuity_tolerance;
    let forms = [
        ("isotherme", PipeStorage::Isothermal, false),
        ("relaxation exacte", PipeStorage::ThermalRelaxation, true),
        ("relaxation rapide", PipeStorage::ThermalRelaxation, false),
    ];
    let table = methane_table();
    let methane = Composition::pure(Component::Methane);
    let network = line(200.0, 0.5);
    let mut hydraulic = SteadyConfig::new(
        &Gerg2008,
        &methane,
        Temperature::from_kelvin(TEMPERATURE).unwrap(),
    );
    hydraulic.max_cell_length_m = Some(50.0);
    hydraulic.table = Some((&table, &[1.0]));
    let start = steady_state(
        &network,
        &TransientConfig::new(hydraulic.clone()),
        &conditions(Some(50e5), None, 0.0),
        EosModel::Gerg2008,
    );
    let filling = 20.0;
    // The thermal lines are built on first use: one warm-up of each case first, then the
    // mean of ten repetitions.
    const REPEATS: u32 = 10;
    for round in 0..2 {
        for (name, storage, exact) in forms {
            let repeats = if round == 0 { 1 } else { REPEATS };
            let started = Instant::now();
            let mut closure = close_with(storage, 1.0, true, continuity, Some((&table, exact)));
            for _ in 1..repeats {
                closure = close_with(storage, 1.0, true, continuity, Some((&table, exact)));
            }
            let closing = started.elapsed().as_secs_f64() / f64::from(repeats);
            let mut config = TransientConfig::new(hydraulic.clone());
            config.exact_relaxed_storage = exact;
            let run = Run {
                network: &network,
                config: &config,
                storage,
                eos: EosModel::Gerg2008,
                continuity,
            };
            if round > 0 {
                eprintln!("TEMPS {name} : fermeture {closing:.4} s (saut {:.1} Pa)", closure.jump);
            }
            // 10 kg/s reach θ ≈ 11 K, past the thermal lines; 4 kg/s stay within them.
            for rate in [10.0, 4.0] {
                let at = |t: f64| conditions(None, Some(if t <= filling { rate } else { 0.0 }), 0.0);
                let started = Instant::now();
                let (mut full, mut rest) = (start.clone(), start.clone());
                for _ in 0..repeats {
                    full = run.steps(&start, 0.0, 0.25, 80, at, true, |_, _, _| {});
                    rest = run.steps(&full, filling, 10.0, 30, at, true, |_, _, _| {});
                }
                let filled = started.elapsed().as_secs_f64() / f64::from(repeats);
                let warm = full
                    .pipe_cell_temperature_offset_k
                    .get("line")
                    .map_or(0.0, |cells| cells[0][0]);
                if round > 0 {
                    eprintln!(
                        "TEMPS {name} : remplissage {rate} kg/s {filled:.4} s (θ {warm:.2} K, \
                         p finale {:.0} Pa)",
                        rest.pipes["line"][0].pressure_pa_abs
                    );
                }
            }
        }
    }
}
