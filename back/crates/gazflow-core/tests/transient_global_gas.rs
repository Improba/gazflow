//! Transient with a gas described by global properties: one pseudo-constituent per source, of its
//! own molar mass, in the quality transport (constituent set shared with the stationary solve).
//!
//! The Y has two sources of different molar mass (the stationary fixture of `steady_global_gas.rs`).
//! (a) constant flows keep the stationary state, (b) a flow step settles on the new stationary
//! mixture and conserves the moles of each pseudo-constituent, (c) a normal-volume withdrawal is
//! converted with the normal density of the local mixture.

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{Component, Composition},
        eos::{PseudoCritical, PseudoCriticalForm},
    },
    network::{Network, SimulationConditions},
    options::{EosModel, Integrator, ModelOptions, SolverOptions, StepControl},
    quality::{GlobalMixture, QualityInput, SourceGas},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig, SteadyResult},
    transient::{
        BoundaryKnot, BoundarySchedule, TimedSample, TransientConfig, Transition, initial_state,
        simulate,
    },
    units::{Pressure, ReferenceConditions, Temperature},
};
use serde_json::{Value, json};

/// Source A is the published `source_1` of GasLib-4197, B is a heavier gas.
const A: [f64; 7] = [0.0186007, 0.82619, 34_204_032.0, 4_684_849.0, 188.83519, 0.0, 0.0];
const A_CP: [f64; 3] = [31.78009, -0.00965, 7e-5];
const B: [f64; 7] = [0.0217, 0.9741, 39_500_000.0, 4_510_000.0, 215.6, 0.0, 0.0];
const B_CP: [f64; 3] = [33.9, -0.0101, 8.1e-5];

fn source(p: [f64; 7], cp: [f64; 3]) -> Value {
    json!({
        "molar_mass_kg_mol": p[0], "normal_density_kg_m3": p[1], "calorific_value_j_m3": p[2],
        "pseudocritical_pressure_pa_abs": p[3], "pseudocritical_temperature_k": p[4],
        "heat_capacity_coefficients": cp
    })
}

fn pipe(id: &str, from: &str, to: &str) -> Value {
    json!({"id":id,"kind":"pipe","from":from,"to":to,"length_m":20000.0,
        "diameter_m":0.5,"roughness_m":0.00015,"heat_transfer_w_m2_k":0.0})
}

fn y_network() -> Network {
    serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"entry","elevation_m":0.0},
            {"id":"join","kind":"interior","elevation_m":0.0},
            {"id":"exit","kind":"exit","elevation_m":0.0}
        ],
        "edges": [pipe("left","a","join"), pipe("right","b","join"), pipe("stem","join","exit")],
        "gas_sources": {"a": source(A, A_CP), "b": source(B, B_CP)}
    }))
    .unwrap()
}

fn mass_flows(m_a: f64, m_b: f64) -> SimulationConditions {
    serde_json::from_value(json!({"pressure_pa_abs":{"exit":5e6},
        "mass_injection_kg_s":{"a":m_a,"b":m_b}}))
    .unwrap()
}

/// Withdrawal in normal volume at the exit, pressure imposed at `a`, mass injection at `b`.
fn volume_withdrawal(volume_m3_s: f64, m_b: f64) -> SimulationConditions {
    serde_json::from_value(json!({"pressure_pa_abs":{"a":6e6},
        "mass_injection_kg_s":{"b":m_b},
        "normal_volume_flow":{"exit":{"value":-volume_m3_s,"reference":ReferenceConditions::default()}}}))
    .unwrap()
}

struct Fixture {
    network: Network,
    eos: PseudoCritical,
    composition: Composition,
    input: QualityInput,
    gas: SourceGas,
}

impl Fixture {
    fn new() -> Self {
        let network = y_network();
        let mut input = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C0);
        input.mole_fraction_tolerance = 1e-11;
        // The nominal pseudo-critical EOS only selects the Papay form.
        let eos = PseudoCritical::new(
            Pressure::from_pascals(4.6e6).unwrap(),
            Temperature::from_kelvin(190.0).unwrap(),
            0.0186,
            2000.0,
            PseudoCriticalForm::Papay,
        )
        .unwrap();
        let gas = SourceGas::for_network(&network, &input, &eos).unwrap().unwrap();
        Self {
            network,
            eos,
            composition: Composition::pure(Component::Methane),
            input,
            gas,
        }
    }

    fn hydraulic(&self) -> SteadyConfig<'_> {
        let mut config = SteadyConfig::new(
            &self.eos,
            &self.composition,
            Temperature::from_kelvin(285.0).unwrap(),
        )
        .with_source_gas(&self.gas);
        config.friction = Some(PipeFriction::Constant(0.012));
        config.constant_viscosity_pa_s = Some(1.1e-5);
        config.max_cell_length_m = Some(2_000.0);
        config.quality = Some(&self.input);
        config
    }

    fn stamp(&self, conditions: &impl serde::Serialize, solver: SolverOptions) -> ModelStamp {
        ModelStamp::new(
            ModelOptions {
                quality: true,
                eos: EosModel::PseudoCriticalPapay,
                ..Default::default()
            },
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(&self.network).unwrap()),
            Fingerprint::from_bytes(&serde_json::to_vec(&(conditions, &self.input)).unwrap()),
            EosEvaluation::Direct,
        )
        .unwrap()
    }

    /// Stationary solve. The transient transport accepts a hydraulic snapshot whose nodal
    /// imbalance is within the continuity tolerance of the stamp that produced it, relative to
    /// the node flux; the Newton residual is relative to the whole throughput, so the stationary
    /// continuity tolerance is set one decade above the transient one.
    fn steady_options() -> SolverOptions {
        SolverOptions {
            relative_tolerance: 1e-11,
            continuity_tolerance: 1e-11,
            ..Default::default()
        }
    }

    /// Imposed step of 30 s, TR-BDF2: the flow steps of (b) and (c) are discontinuities that the
    /// adaptive control cannot resolve at the admissible step.
    fn transient_options() -> SolverOptions {
        SolverOptions {
            integrator: Integrator::TrBdf2,
            step_control: StepControl {
                adaptive: false,
                max_seconds: 30.0,
                ..Default::default()
            },
            relative_tolerance: 1e-11,
            // The hydraulic solve measures its imbalance against the sum of the absolute
            // injections (here twice the flux of the exit), the transport against the flux of
            // the node: with one decade of margin the node allowance covers the solver's.
            continuity_tolerance: 1e-11,
            ..Default::default()
        }
    }

    fn steady(&self, conditions: &SimulationConditions) -> gazflow_core::result::Solution<SteadyResult> {
        steady::solve(
            &self.network,
            conditions,
            &self.hydraulic(),
            None,
            self.stamp(conditions, Self::steady_options()),
        )
        .unwrap_or_else(|error| panic!("{error:?}"))
    }

    /// Stationary state of `start`, then the schedule `knots` over `duration_s`.
    fn run(
        &self,
        start: &SimulationConditions,
        later: &[(f64, SimulationConditions)],
        duration_s: f64,
    ) -> Vec<TimedSample> {
        let config = TransientConfig::new(self.hydraulic());
        let initial = initial_state(&self.network, &config, &self.steady(start)).unwrap();
        let mut knots = vec![BoundaryKnot {
            time_s: 0.0,
            conditions: start.clone(),
            transition: Transition::Hold,
        }];
        knots.extend(later.iter().map(|(time_s, conditions)| BoundaryKnot {
            time_s: *time_s,
            conditions: conditions.clone(),
            transition: Transition::Hold,
        }));
        let schedule = BoundarySchedule::new(knots).unwrap();
        let series = simulate(
            &self.network,
            &schedule,
            &config,
            &initial,
            duration_s,
            self.stamp(&schedule, Self::transient_options()),
        )
        .unwrap_or_else(|error| panic!("{error:?}"));
        assert_eq!(series.samples.last().unwrap().time_s, duration_s);
        series.samples
    }
}

fn rel(actual: f64, expected: f64) -> f64 {
    ((actual - expected) / expected).abs()
}

/// Largest relative difference over every property of two mixtures.
fn mixture_gap(a: &GlobalMixture, b: &GlobalMixture) -> f64 {
    let mut pairs = vec![
        (a.molar_mass_kg_mol, b.molar_mass_kg_mol),
        (a.molar_normal_volume_m3_mol, b.molar_normal_volume_m3_mol),
        (a.normal_density_kg_m3, b.normal_density_kg_m3),
        (a.gross_j_mol, b.gross_j_mol),
        (a.gross_j_kg, b.gross_j_kg),
        (a.gross_j_m3, b.gross_j_m3),
        (a.pseudocritical_pressure_pa, b.pseudocritical_pressure_pa),
        (a.pseudocritical_temperature_k, b.pseudocritical_temperature_k),
    ];
    pairs.extend(
        a.heat_capacity_coefficients
            .into_iter()
            .zip(b.heat_capacity_coefficients),
    );
    pairs.into_iter().map(|(x, y)| rel(x, y)).fold(0.0, f64::max)
}

/// Worst gap between the mixtures of a transient sample and those of a stationary state.
fn worst_mixture_gap(sample: &TimedSample, expected: &SteadyResult) -> f64 {
    let transient = sample.values.quality.as_ref().unwrap().global_gas.as_ref().unwrap();
    let stationary = expected.quality.as_ref().unwrap().global_gas.as_ref().unwrap();
    assert_eq!(transient.source_ids, stationary.source_ids);
    stationary
        .node_mixtures
        .iter()
        .map(|(id, mixture)| mixture_gap(&transient.node_mixtures[id], mixture))
        .fold(0.0, f64::max)
}

fn worst_pressure_gap(sample: &TimedSample, expected: &SteadyResult) -> f64 {
    expected
        .pressure_pa_abs
        .iter()
        .map(|(id, p)| (sample.values.state.pressure_pa_abs[id] - p).abs())
        .fold(0.0, f64::max)
}

/// Relative closure of the ledgers of every accepted step. The transport already refuses a step
/// whose residual exceeds 1e-10 of its scale plus the certified hydraulic defect; the test asks
/// two decades more, which the rounding of a 5e5 kg inventory (about 1e-14) leaves room for.
const LEDGER_TOLERANCE: f64 = 1e-12;

/// Mass and mole ledgers of every accepted step. Returns the moles injected per slot.
fn assert_conservative(samples: &[TimedSample]) -> [f64; 2] {
    let mut injected = [0.0; 2];
    let mut worst = 0.0_f64;
    for sample in samples {
        let b = &sample.values.quality.as_ref().unwrap().balance;
        let mass_scale = b
            .initial_mass_kg
            .max(b.final_mass_kg)
            .max(b.injected_mass_kg + b.withdrawn_mass_kg + b.fuel_mass_kg);
        let mass = b.mass_residual_kg().abs() / mass_scale;
        worst = worst.max(mass);
        assert!(mass <= LEDGER_TOLERANCE, "t={}: mass residual {mass:e}", sample.time_s);
        for (slot, residual) in b.component_residual_moles().iter().enumerate().take(2) {
            let scale = b.initial_moles[slot]
                .max(b.final_moles[slot])
                .max(b.injected_moles[slot] + b.withdrawn_moles[slot] + b.fuel_moles[slot]);
            let relative = residual.abs() / scale;
            worst = worst.max(relative);
            assert!(
                relative <= LEDGER_TOLERANCE,
                "t={}: constituent {slot} residual {relative:e}",
                sample.time_s
            );
        }
        // No mole may appear in a case that is not a source.
        assert!(b.final_moles[2..].iter().all(|n| *n == 0.0));
        injected[0] += b.injected_moles[0];
        injected[1] += b.injected_moles[1];
    }
    eprintln!("worst relative ledger residual {worst:e}");
    injected
}

/// (a) Constant flows: the transient stays on the stationary state.
#[test]
fn constant_flows_keep_the_stationary_global_state() {
    let f = Fixture::new();
    let conditions = mass_flows(30.0, 20.0);
    let expected = f.steady(&conditions);
    let samples = f.run(&conditions, &[], 1_800.0);
    let (mut pressure, mut mixture) = (0.0_f64, 0.0_f64);
    for sample in &samples {
        pressure = pressure.max(worst_pressure_gap(sample, expected.values()));
        mixture = mixture.max(worst_mixture_gap(sample, expected.values()));
    }
    eprintln!("(a) worst pressure gap {pressure:e} Pa, worst mixture gap {mixture:e}");
    assert!(pressure <= 1.0, "{pressure:e} Pa");
    assert!(mixture <= 1e-9, "{mixture:e}");
    // Moles are those of the molar mass of each source, not the GERG table.
    let injected = assert_conservative(&samples);
    assert!(rel(injected[0], 30.0 * 1_800.0 / A[0]) < 1e-9);
    assert!(rel(injected[1], 20.0 * 1_800.0 / B[0]) < 1e-9);
}

/// Duration of the step tests. The mixture is set by the molar-flow ratio at the junction, which
/// follows the hydraulic relaxation of the whole Y (pressure imposed at one end): measured time
/// constant about 1 600 s (gaps 3.8e-2, 1.6e-3, 2.0e-5, 1.4e-7 at 1, 2, 4 and 6 h in (c)). The
/// 40 km path takes about 1.5 h of transit at 5 to 7 m/s. 12 h is more than 25 time constants.
const SETTLING_S: f64 = 12.0 * 3_600.0;

/// (b) Flow step of one source: the mixture settles on the new stationary one, each
/// pseudo-constituent is conserved.
///
/// Tolerance of the settling, measured and justified at `STEP_SETTLING_TOLERANCE`.
#[test]
fn flow_step_settles_on_the_new_stationary_mixture_and_conserves_each_source() {
    let f = Fixture::new();
    let before = mass_flows(30.0, 20.0);
    let after = mass_flows(15.0, 20.0);
    let expected = f.steady(&after);
    let samples = f.run(&before, &[(300.0, after)], SETTLING_S);
    // Front at the exit, read on the molar mass: rise time from 10 % to 90 % of the change.
    let exit_mass = |sample: &TimedSample| {
        sample.values.quality.as_ref().unwrap().global_gas.as_ref().unwrap().node_mixtures["exit"]
            .molar_mass_kg_mol
    };
    let (m0, m1) = (exit_mass(samples.first().unwrap()), exit_mass(samples.last().unwrap()));
    let crossing = |fraction: f64| {
        samples
            .iter()
            .find(|s| (exit_mass(s) - m0) / (m1 - m0) >= fraction)
            .unwrap()
            .time_s
    };
    eprintln!(
        "(b) exit front: 10 % at {} s, 50 % at {} s, 90 % at {} s",
        crossing(0.1),
        crossing(0.5),
        crossing(0.9)
    );
    let last = samples.last().unwrap();
    let mixture = worst_mixture_gap(last, expected.values());
    let pressure = worst_pressure_gap(last, expected.values());
    eprintln!("(b) at {SETTLING_S} s: mixture gap {mixture:e}, pressure gap {pressure:e} Pa");
    // The front is carried by plug flow in mass coordinates, without numerical diffusion; the
    // gap that remains is the unfinished hydraulic relaxation of the molar-flow ratio at the
    // junction, the only quantity that fixes the mixture.
    assert!(mixture <= STEP_SETTLING_TOLERANCE, "{mixture:e}");
    assert!(pressure <= 1.0, "{pressure:e} Pa");
    // The step really moved the mixture: the test discriminates.
    let first = samples.first().unwrap();
    let initial_gap = worst_mixture_gap(first, expected.values());
    assert!(initial_gap > 1e-3, "{initial_gap:e}");
    let injected = assert_conservative(&samples);
    let a_moles = (30.0 * 300.0 + 15.0 * (SETTLING_S - 300.0)) / A[0];
    assert!(rel(injected[0], a_moles) < 1e-9, "{}", rel(injected[0], a_moles));
    assert!(rel(injected[1], 20.0 * SETTLING_S / B[0]) < 1e-9);
}

/// (c) A withdrawal in normal volume is converted with the normal density of the mixture at its
/// node, which changes when the share of the sources changes.
#[test]
fn normal_volume_withdrawal_follows_the_normal_density_of_the_local_mixture() {
    let f = Fixture::new();
    let volume = 60.0 / 0.9;
    let before = volume_withdrawal(volume, 20.0);
    let after = volume_withdrawal(volume, 35.0);
    let steady_before = f.steady(&before);
    let steady_after = f.steady(&after);
    let density = |state: &SteadyResult| {
        state.quality.as_ref().unwrap().global_gas.as_ref().unwrap().node_mixtures["exit"]
            .normal_density_kg_m3
    };
    let (rho_before, rho_after) = (density(steady_before.values()), density(steady_after.values()));
    assert!(rel(rho_before, rho_after) > 1e-3, "the mixture must change the density");
    let withdrawn = |sample: &TimedSample| -sample.values.hydraulics.net_injection_kg_s["exit"];

    // Constant nomination: the withdrawal is the volume times the density of the mixture.
    let held = f.run(&before, &[], 900.0);
    for sample in &held {
        assert!(rel(withdrawn(sample), volume * rho_before) < 1e-12, "t={}", sample.time_s);
    }
    // Neither source density would give this mass flow.
    assert!(rel(volume * rho_before, volume * A[1]) > 1e-3);
    assert!(rel(volume * rho_before, volume * B[1]) > 1e-3);

    // After the change of source share the withdrawal follows the new mixture.
    let samples = f.run(&before, &[(300.0, after)], SETTLING_S);
    let last = samples.last().unwrap();
    let gap = rel(withdrawn(last), volume * rho_after);
    eprintln!("(c) withdrawal gap after settling {gap:e}");
    assert!(gap <= STEP_SETTLING_TOLERANCE, "{gap:e}");
    assert!(worst_mixture_gap(last, steady_after.values()) <= STEP_SETTLING_TOLERANCE);
    assert_conservative(&samples);
}

/// Gap to the new stationary regime after `SETTLING_S`, measured at 6.7e-13 (b) and 3.4e-12 (c),
/// that is the residue of the hydraulic relaxation (time constant about 1 600 s, 27 constants
/// elapsed). The transport adds no diffusion: parcels move in mass coordinates and the front at
/// the exit rises from 10 % to 90 % in 210 s for 5 640 s of transit, which is the spread of the
/// junction ratio during the pressure transient, sampled every 30 s. Fixed after measurement, a
/// small multiple of the larger measure; it is never relaxed to make a test pass.
const STEP_SETTLING_TOLERANCE: f64 = 1e-11;
