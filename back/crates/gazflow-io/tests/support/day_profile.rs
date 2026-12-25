//! Journée de 24 h à pas imposé : profil de soutirage déclaré, intégration et vérifications.
//!
//! HYPOTHÈSE D'ÉTUDE (profil, pas une donnée publiée) : tous les soutirages des sorties
//! (débits massiques négatifs, ou débits en volume normal négatifs) sont multipliés par `1 + 0,1·sin(2πt/86 400)`, avec des nœuds de
//! profil toutes les heures et une interpolation linéaire entre eux. Les injections et les
//! pressions imposées sont inchangées : l'ancre de pression absorbe le bilan.

use std::time::Instant;

use gazflow_core::{
    gas::{
        composition::Composition,
        eos::Gerg2008,
        table::{GasTable, GridAxis, TableSpec, TemperatureGrid},
    },
    network::{Network, SimulationConditions},
    options::{Integrator, ModelOptions, SolverOptions, StepControl},
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, AssemblyMode, SteadyConfig},
    transient::{
        BoundaryKnot, BoundarySchedule, TransientConfig, Transition, initial_state, simulate_observed,
    },
    units::{MassFlow, NormalVolumeFlow, Temperature},
};

pub const DAY_SECONDS: f64 = 86_400.0;
pub const PROFILE_KNOT_SECONDS: f64 = 3_600.0;
pub const IMPOSED_STEP_SECONDS: f64 = 300.0;
pub const OUTPUT_EVERY_SECONDS: f64 = 3_600.0;
pub const AMPLITUDE: f64 = 0.1;
/// Tolérance du bilan de masse cumulé de `transient_network.rs` (kg).
pub const CUMULATIVE_BALANCE_TOLERANCE_KG: f64 = 1e-7;

/// Plafond relatif du bilan de masse cumulé, rapporté au stock : celui de
/// `gazflow-core/tests/transient_mass_carry.rs`, une demande de continuité (`4 × 1e-14`) sur le
/// stock entier, quel que soit le nombre de pas.
pub const CUMULATIVE_BALANCE_RELATIVE_CEILING: f64 = 4.0 * 1e-14;

/// Plafond du bilan de masse cumulé d'une journée.
#[derive(Clone, Copy, Debug)]
pub enum BalanceCeiling {
    /// En kg.
    Absolute(f64),
    /// Fraction du stock final des conduites.
    RelativeToStock(f64),
}

pub fn modulation(time_s: f64) -> f64 {
    1.0 + AMPLITUDE * (2.0 * std::f64::consts::PI * time_s / DAY_SECONDS).sin()
}

/// Conditions du profil à un instant : soutirages massiques des sorties modulés.
pub fn modulated(base: &SimulationConditions, time_s: f64) -> SimulationConditions {
    let mut conditions = base.clone();
    let factor = modulation(time_s);
    for flow in conditions.mass_injection_kg_s.values_mut() {
        if flow.kg_per_second() < 0.0 {
            *flow = MassFlow::from_kg_per_second(factor * flow.kg_per_second()).unwrap();
        }
    }
    // Withdrawals nominated in normal volume (GasLib-4197) follow the same profile.
    for flow in conditions.normal_volume_flow.values_mut() {
        if flow.cubic_metres_per_second() < 0.0 {
            *flow = NormalVolumeFlow::from_cubic_metres_per_second(
                factor * flow.cubic_metres_per_second(),
                flow.reference(),
            )
            .unwrap();
        }
    }
    conditions
}

pub fn day_schedule(base: &SimulationConditions) -> (BoundarySchedule, Vec<f64>) {
    let knots_count = (DAY_SECONDS / PROFILE_KNOT_SECONDS) as u32;
    let mut knots = vec![BoundaryKnot {
        time_s: 0.0,
        conditions: base.clone(),
        transition: Transition::Hold,
    }];
    let mut outputs = Vec::new();
    for k in 1..=knots_count {
        let time_s = f64::from(k) * PROFILE_KNOT_SECONDS;
        knots.push(BoundaryKnot {
            time_s,
            conditions: modulated(base, time_s),
            transition: Transition::Linear,
        });
        if (time_s % OUTPUT_EVERY_SECONDS).abs() < 1e-9 {
            outputs.push(time_s);
        }
    }
    (BoundarySchedule::new(knots).unwrap(), outputs)
}

pub struct DayReport {
    pub name: String,
    pub accepted_steps: usize,
    pub detailed_samples: usize,
    pub rejected_steps: u32,
    pub step_reductions: usize,
    pub implicit_stages: u32,
    pub cells: usize,
    pub initializer_s: f64,
    pub integration_s: f64,
    pub cumulative_balance_error_kg: f64,
    pub max_step_balance_error_kg: f64,
    pub min_pressure_bar: f64,
    pub max_pressure_bar: f64,
    /// Parcelles du transport de qualité à la fin et au plus haut (pas de qualité : `None`).
    pub final_parcels: Option<usize>,
    pub peak_parcels: usize,
    /// Stock final des conduites (kg).
    pub stock_kg: f64,
}

impl std::fmt::Display for DayReport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "DAY-REPORT {}: pas acceptes={} (detailles={}), rejets={}, reductions de pas={}, \
             etages implicites={}, cellules={}, init stationnaire={:.1} s, integration={:.1} s, \
             bilan cumule={:e} kg, bilan de pas max={:e} kg, pression {:.2}..{:.2} bar, \
             parcelles finales={:?} (pic {})",
            self.name,
            self.accepted_steps,
            self.detailed_samples,
            self.rejected_steps,
            self.step_reductions,
            self.implicit_stages,
            self.cells,
            self.initializer_s,
            self.integration_s,
            self.cumulative_balance_error_kg,
            self.max_step_balance_error_kg,
            self.min_pressure_bar,
            self.max_pressure_bar,
            self.final_parcels,
            self.peak_parcels
        )
    }
}

/// Stationnaire initial, journée à pas imposé, puis vérifications. Les compteurs sont publiés
/// dans le rapport, le temps de calcul n'est jamais asserté.
pub fn run_day(
    name: &str,
    network: &Network,
    base: &SimulationConditions,
    hydraulic: SteadyConfig<'_>,
    model: ModelOptions,
) -> DayReport {
    run_observed_day(name, network, base, hydraulic, model, None, |_| {})
}

/// Same scenario, with an explicit optional material policy and all accepted endpoints.
pub fn run_observed_day(
    name: &str,
    network: &Network,
    base: &SimulationConditions,
    hydraulic: SteadyConfig<'_>,
    model: ModelOptions,
    policy: Option<gazflow_core::quality::transport::ParcelReduction>,
    inspect: impl FnMut(&gazflow_core::transient::TimedSample),
) -> DayReport {
    run_observed_day_at(name, network, (base, &[]), hydraulic, model, policy, inspect)
}

/// Keep the hydraulic ramp knots exactly as defined, including their evaluation order.
/// A retention time alone cannot impose a step end. Empty recipe maps create dated
/// stops without changing the base recipes or triggering a discontinuity restart.
pub fn quality_output_grid(
    base: &SimulationConditions,
    extra: &[f64],
) -> (BoundarySchedule, Vec<f64>) {
    let (schedule, mut outputs) = day_schedule(base);
    if extra.is_empty() {
        return (schedule, outputs);
    }
    let marks = extra
        .iter()
        .map(|&time_s| {
            assert!(time_s > 0.0 && time_s < DAY_SECONDS && !outputs.contains(&time_s));
            outputs.push(time_s);
            gazflow_core::transient::InjectionCompositionKnot {
                time_s,
                injection_composition: Default::default(),
            }
        })
        .collect();
    outputs.sort_by(f64::total_cmp);
    (schedule.with_injection_composition(marks).unwrap(), outputs)
}

/// As run_observed_day, with mandatory accepted endpoints for a quality study.
pub fn run_observed_day_at(
    name: &str,
    network: &Network,
    (base, extra): (&SimulationConditions, &[f64]),
    hydraulic: SteadyConfig<'_>,
    model: ModelOptions,
    policy: Option<gazflow_core::quality::transport::ParcelReduction>,
    inspect: impl FnMut(&gazflow_core::transient::TimedSample),
) -> DayReport {
    run_observed_day_under(
        name,
        network,
        (base, extra),
        hydraulic,
        model,
        policy,
        inspect,
        BalanceCeiling::Absolute(CUMULATIVE_BALANCE_TOLERANCE_KG),
    )
}

/// As run_observed_day_at, with the given ceiling on the cumulative mass balance.
#[allow(clippy::too_many_arguments)]
pub fn run_observed_day_under(
    name: &str,
    network: &Network,
    (base, extra): (&SimulationConditions, &[f64]),
    mut hydraulic: SteadyConfig<'_>,
    model: ModelOptions,
    policy: Option<gazflow_core::quality::transport::ParcelReduction>,
    mut inspect: impl FnMut(&gazflow_core::transient::TimedSample),
    ceiling: BalanceCeiling,
) -> DayReport {
    hydraulic.assembly = AssemblyMode::Parallel;
    hydraulic.max_cell_length_m = Some(2_000.0);
    let stamp = |conditions: &dyn erased::Fingerprintable, solver: SolverOptions| {
        ModelStamp::new(
            model,
            solver,
            Fingerprint::from_bytes(&serde_json::to_vec(network).unwrap()),
            conditions.fingerprint(),
            hydraulic
                .table
                .map_or(EosEvaluation::Direct, |(table, _)| table.evaluation()),
        )
        .unwrap()
    };
    let mut config = TransientConfig::new(hydraulic.clone());
    let started = Instant::now();
    let steady = steady::solve(
        network,
        base,
        &config.hydraulic,
        None,
        stamp(base, SolverOptions::default()),
    )
    .unwrap_or_else(|error| panic!("{name}: stationary initializer failed: {error:?}"));
    let mut initial = initial_state(network, &config, &steady)
        .unwrap_or_else(|error| panic!("{name}: initial state failed: {error:?}"));
    if let Some(policy) = policy {
        initial.quality.as_mut().expect("material transport required")
            .transport.enable_parcel_reduction(policy).expect("valid parcel policy");
    }
    let initializer_s = started.elapsed().as_secs_f64();

    assert!(extra.is_empty() || config.hydraulic.quality.is_some());
    let (schedule, outputs) = quality_output_grid(base, extra);
    config.output_times_s = Some(outputs.clone());
    // Seules les sorties demandées et la fin sont gardées : la mémoire ne croît pas avec les pas.
    config.retain_outputs_only = true;
    let solver = SolverOptions {
        integrator: Integrator::TrBdf2,
        step_control: StepControl {
            adaptive: false,
            max_seconds: IMPOSED_STEP_SECONDS,
            ..Default::default()
        },
        ..Default::default()
    };
    let started = Instant::now();
    let mut max_step = 0.0_f64;
    let mut peak_parcels = 0_usize;
    let series = simulate_observed(
        network,
        &schedule,
        &config,
        &initial,
        DAY_SECONDS,
        stamp(&schedule, solver),
        |sample| {
            inspect(sample);
            max_step = max_step.max(sample.values.linepack_balance_error_kg.abs());
            if let Some(quality) = &sample.values.state.quality {
                let count = quality.transport.columns().values().map(|c| c.parcels().count()).sum();
                peak_parcels = peak_parcels.max(count);
            }
        },
    )
    .unwrap_or_else(|error| panic!("{name}: 24-hour transient stopped: {error:?}"));
    let integration_s = started.elapsed().as_secs_f64();

    let last = series.samples.last().expect("samples");
    assert_eq!(last.time_s, DAY_SECONDS, "{name}: stopped before 24 hours");
    let detailed: Vec<_> = series.samples.iter().filter(|s| s.detailed).collect();
    for hour in &outputs {
        assert!(
            detailed.iter().any(|s| (s.time_s - hour).abs() < 1e-6),
            "{name}: no detailed result at {hour} s"
        );
    }
    for endpoint in extra {
        assert!(
            detailed.iter().any(|s| s.time_s == *endpoint),
            "{name}: missing accepted endpoint {endpoint} s"
        );
    }
    let cells = last.values.state.pipes.values().map(|p| p.len() - 1).sum();
    let mut min_pressure = f64::INFINITY;
    let mut max_pressure = 0.0_f64;
    for sample in &detailed {
        assert_eq!(
            sample.values.hydraulics.pressure_pa_abs.len(),
            network.nodes.len(),
            "{name}: node coverage lost"
        );
        for p in sample.values.hydraulics.pressure_pa_abs.values() {
            min_pressure = min_pressure.min(*p);
            max_pressure = max_pressure.max(*p);
        }
    }
    let final_parcels = last.values.state.quality.as_ref().map(|quality| {
        quality.transport.columns().values().map(|c| c.parcels().count()).sum()
    });
    let report = DayReport {
        name: name.into(),
        accepted_steps: series.accepted_steps,
        detailed_samples: detailed.len(),
        rejected_steps: series.rejected_steps,
        step_reductions: series.step_reductions.len(),
        implicit_stages: series.implicit_stages,
        cells,
        initializer_s,
        integration_s,
        cumulative_balance_error_kg: last.values.state.cumulative_balance_error_kg,
        max_step_balance_error_kg: max_step,
        min_pressure_bar: min_pressure / 1e5,
        max_pressure_bar: max_pressure / 1e5,
        final_parcels,
        peak_parcels,
        stock_kg: last.values.linepack_kg,
    };
    eprintln!("{report}");
    let ceiling_kg = match ceiling {
        BalanceCeiling::Absolute(kg) => kg,
        BalanceCeiling::RelativeToStock(fraction) => fraction * report.stock_kg,
    };
    assert!(
        report.cumulative_balance_error_kg.abs() <= ceiling_kg,
        "{name}: cumulative mass balance {:e} kg > {ceiling_kg:e} kg ({ceiling:?})",
        report.cumulative_balance_error_kg
    );
    report
}

mod erased {
    use gazflow_core::result::Fingerprint;
    use serde::Serialize;

    pub trait Fingerprintable {
        fn fingerprint(&self) -> Fingerprint;
    }
    impl<T: Serialize> Fingerprintable for T {
        fn fingerprint(&self) -> Fingerprint {
            Fingerprint::from_bytes(&serde_json::to_vec(self).unwrap())
        }
    }
}

/// Méthane pur, GERG-2008 tabulé en isotherme, comme le banc D14.
pub fn run_methane_day(
    name: &str,
    network: &Network,
    base: &SimulationConditions,
    composition: &Composition,
    temperature: Temperature,
) -> DayReport {
    let fractions = [1.0];
    let table = GasTable::build(
        &Gerg2008,
        &TableSpec {
            pressure: GridAxis::new(1e5, 25e6, 121).unwrap(),
            temperature: TemperatureGrid::Isothermal(temperature),
            sources: vec![*composition],
            simplex_degree: 0,
        },
    )
    .unwrap();
    let mut hydraulic = SteadyConfig::new(&Gerg2008, composition, temperature);
    hydraulic.table = Some((&table, &fractions));
    // Sur un grand réseau, le plafond absolu de 1e-7 kg (10 ε d'un stock de 4,7e7 kg sur
    // GasLib-582) est plus serré que ce que l'arrondi garantit sur une journée de 288 pas de
    // 300 s (330 pas acceptés mesurés), dont les défauts s'ajoutent comme
    // une marche aléatoire de l'ordre de √N ε. Bilans cumulés mesurés sur la
    // journée de GasLib-582 : 1,51e-7 kg avec la relaxation thermique par défaut, 2,16e-7 kg
    // avec sa forme exacte, 3,0e-8 kg en isotherme, 6,9e-9 kg en adiabatique ; le plus grand
    // défaut d'un pas vaut 5,5 ε du stock. Le plafond relatif de `transient_mass_carry.rs`,
    // 4e-14 du stock (1,9e-6 kg ici), borne ces quatre mesures.
    run_observed_day_under(
        name,
        network,
        (base, &[]),
        hydraulic,
        ModelOptions::default(),
        None,
        |_| {},
        BalanceCeiling::RelativeToStock(CUMULATIVE_BALANCE_RELATIVE_CEILING),
    )
}
