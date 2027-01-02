//! Independent control volume and adversarial equal-density reversal (coupling94).

use std::f64::consts::PI;

use gazflow_core::{
    elements::pipe::PipeFriction,
    gas::{
        calorific::{CombustionTemperature, MeteringTemperature},
        composition::{COMPONENT_COUNT, Component, Composition},
        eos::IdealGas,
    },
    network::{Network, SimulationConditions},
    options::{CompositionCoupling, EosModel, Integrator, ModelOptions, SolverOptions},
    quality::QualityInput,
    result::{EosEvaluation, Fingerprint, ModelStamp},
    steady::{self, SteadyConfig},
    thermal::ThermalInput,
    transient::{
        CouplingReplay, StageCouplingAudit, TransientConfig, TransientResult, TransientState,
        TransientStepper, initial_state, integrator::TR_BDF2_GAMMA,
    },
    units::Temperature,
};
use serde_json::json;

const DT: f64 = 10.0;
const INPUT_KG: f64 = 4.0 * DT;
const VOLUME: f64 = PI * 0.6 * 0.6 * 100.0 / 4.0;
const CP: f64 = 5000.0;
const T0: f64 = 300.0;
const R: f64 = 8.314_462_618_153_24;
const M0: f64 = 16.04246e-3;
const MH2: f64 = 2.01588e-3;

fn mass(x: f64) -> f64 {
    x * MH2 + (1.0 - x) * M0
}

fn stamp(tracked: bool, integrator: Integrator, coupling: CompositionCoupling) -> ModelStamp {
    ModelStamp::new(
        ModelOptions {
            eos: EosModel::IdealGas,
            thermal: tracked,
            quality: tracked,
            ..Default::default()
        },
        SolverOptions {
            integrator,
            composition_coupling: coupling,
            relative_tolerance: 1e-11,
            ..Default::default()
        },
        Fingerprint::from_bytes(b"one cell"),
        Fingerprint::from_bytes(b"reversal"),
        EosEvaluation::Direct,
    )
    .unwrap()
}

fn experiment(
    hydrogen: f64,
    tin: f64,
    run: impl FnOnce(&Network, &TransientConfig<'_>, &TransientState, &SimulationConditions),
) {
    experiment_on_grid(hydrogen, tin, 1, run)
}

fn experiment_on_grid(
    hydrogen: f64,
    tin: f64,
    cells: usize,
    run: impl FnOnce(&Network, &TransientConfig<'_>, &TransientState, &SimulationConditions),
) {
    let network: Network = serde_json::from_value(json!({
        "nodes": [
            {"id":"a","kind":"entry","elevation_m":0.0},
            {"id":"b","kind":"exit","elevation_m":0.0}
        ],
        "edges": [
            {"kind":"pipe","id":"p","from":"a","to":"b","length_m":100.0,
             "diameter_m":0.6,"roughness_m":0.0}
        ]
    }))
    .unwrap();
    let forward = serde_json::from_value(json!({
        "pressure_pa_abs":{"a":3e6}, "mass_injection_kg_s":{"b":-4.0}
    }))
    .unwrap();
    let reverse = serde_json::from_value(json!({
        "mass_injection_kg_s":{"a":0.0,"b":4.0}
    }))
    .unwrap();
    with_study(
        &network,
        &forward,
        hydrogen,
        tin,
        (cells > 1).then_some(100. / cells as f64),
        |net, cfg, initial| {
            assert_eq!(initial.pipes["p"].len(), cells + 1);
            run(net, cfg, initial, &reverse)
        },
    );
}

fn with_study(
    network: &Network,
    forward: &SimulationConditions,
    hydrogen: f64,
    tin: f64,
    cap: Option<f64>,
    run: impl FnOnce(&Network, &TransientConfig<'_>, &TransientState),
) {
    let methane = Composition::pure(Component::Methane);
    let inlet = Composition::from_components([
        (Component::Methane, 1.0 - hydrogen),
        (Component::Hydrogen, hydrogen),
    ])
    .unwrap();
    let kelvin = |t| Temperature::from_kelvin(t).unwrap();
    let eos = IdealGas::new(CP).unwrap();
    let mut hydraulic = SteadyConfig::new(&eos, &methane, kelvin(T0));
    hydraulic.friction = Some(PipeFriction::Constant(0.02));
    hydraulic.max_cell_length_m = cap;
    let steady = steady::solve(
        network,
        forward,
        &hydraulic,
        None,
        stamp(
            false,
            Integrator::ImplicitEuler,
            CompositionCoupling::Predicted,
        ),
    )
    .unwrap();
    let mut quality = QualityInput::new(CombustionTemperature::C25, MeteringTemperature::C15);
    let mut temperatures = std::collections::BTreeMap::new();
    for node in &network.nodes {
        let (gas, t) = match node.kind {
            gazflow_core::network::NodeKind::Entry => (methane, T0),
            gazflow_core::network::NodeKind::Exit => (inlet, tin),
            _ => continue,
        };
        quality.injection_composition.insert(node.id.clone(), gas);
        temperatures.insert(node.id.clone(), kelvin(t));
    }
    let thermal = ThermalInput {
        dynamic: None,
        ground_temperature_k: Some(kelvin(T0)),
        pipe_ground_temperature_k: Default::default(),
        default_heat_transfer_w_m2_k: Some(0.0),
        pipe_heat_transfer_w_m2_k: Default::default(),
        injection_temperature_k: temperatures,
        max_iterations: 80,
        damping: 0.8,
        temperature_tolerance_k: 1e-8,
        pressure_tolerance_pa: 1e-4,
    };
    hydraulic.thermal = Some(&thermal);
    hydraulic.quality = Some(&quality);
    let config = TransientConfig::new(hydraulic);
    let initial = initial_state(network, &config, &steady).unwrap();
    run(network, &config, &initial);
}

fn mean_pressure(state: &TransientState) -> f64 {
    if state.pipes["p"].len() == 2 {
        // Preserve the original independent nodal measurement for 94 and 101.
        return (state.pressure_pa_abs["a"] + state.pressure_pa_abs["b"]) / 2.0;
    }
    let points = &state.pipes["p"];
    points
        .windows(2)
        .map(|p| 0.5 * (p[0].pressure_pa_abs + p[1].pressure_pa_abs))
        .sum::<f64>()
        / (points.len() - 1) as f64
}

// Sum the parcels directly. Use prescribed boundary increments, without reading
// the simulated fluxes, component inventory helpers, work or residuals.
fn inventory(state: &TransientState) -> (f64, [f64; COMPONENT_COUNT], f64) {
    inventory_in(state, VOLUME * mean_pressure(state))
}

fn inventory_in(state: &TransientState, pv: f64) -> (f64, [f64; COMPONENT_COUNT], f64) {
    let mut total = 0.0;
    let mut n = [0.0; COMPONENT_COUNT];
    let mut u = -pv;
    for parcel in state
        .quality
        .as_ref()
        .unwrap()
        .transport
        .columns()
        .values()
        .flat_map(|column| column.parcels())
    {
        let x = parcel.composition.fractions();
        let mol = parcel.mass_kg / mass(x[Component::Hydrogen as usize]);
        for (sum, fraction) in n.iter_mut().zip(x) {
            *sum += mol * fraction;
        }
        total += parcel.mass_kg;
        u += parcel.mass_kg * CP * parcel.temperature().unwrap().kelvin();
    }
    (total, n, u)
}

fn check_balance(
    start: &TransientState,
    solved: &TransientResult,
    x: f64,
    tin: f64,
    injected: f64,
) -> f64 {
    check_volume_balance(start, solved, x, tin, injected, &inventory)
}

fn check_volume_balance(
    start: &TransientState,
    solved: &TransientResult,
    x: f64,
    tin: f64,
    injected: f64,
    inventory: &impl Fn(&TransientState) -> (f64, [f64; COMPONENT_COUNT], f64),
) -> f64 {
    let (m0, n0, u0) = inventory(start);
    let (m, n, u) = inventory(&solved.state);
    assert!((m - m0 - injected).abs() <= 1e-10 * m);
    assert!((m - solved.linepack_kg).abs() <= 1e-10 * m);
    for component in Component::ALL {
        let i = component as usize;
        let fraction = match component {
            Component::Methane => 1.0 - x,
            Component::Hydrogen => x,
            _ => 0.0,
        };
        let delta = injected * fraction / mass(x);
        assert!(
            (n[i] - n0[i] - delta).abs() <= 1e-10 * n[i],
            "{component:?}"
        );
    }
    let discrepancy = u - u0 - injected * CP * tin;
    assert!(discrepancy.abs() <= 1e-10 * u.abs(), "{discrepancy} J");
    let thermal = solved.thermal.as_ref().unwrap();
    let limit =
        1e-10 * thermal.balance.energy_scale_j() + thermal.balance.continuity_defect_bound_j;
    assert!(thermal.internal_energy_residual_j.abs() <= limit);
    assert!(thermal.balance.enthalpy_residual_j().abs() <= limit);
    assert!((thermal.balance.pressure_work_j - thermal.pressure_integral_change_j).abs() <= limit);
    discrepancy
}

fn check_prediction(initial: &TransientState, audit: &StageCouplingAudit, x: f64, tin: f64) {
    let m = VOLUME * mean_pressure(initial) * M0 / (R * T0);
    let moles = m / M0 + INPUT_KG / mass(x);
    let fraction = x * INPUT_KG / mass(x) / moles;
    let t = (m * T0 + INPUT_KG * tin) / (m + INPUT_KG);
    let mixed = (m + INPUT_KG) / moles;
    let rho_error = (M0 * t / (mixed * T0) - 1.0).abs();

    println!("x={x}, Tin={tin}, {audit:?}");
    assert_eq!(audit.span_seconds, DT);
    let contrast = tin * M0 / (T0 * mass(x)) - 1.0;
    let initial_indicator = 2.0 * INPUT_KG / m * contrast;
    assert!(initial_indicator < 0.02);
    let corrected = initial_indicator > 1e-5;
    assert_eq!(audit.corrections, usize::from(corrected));
    assert!(audit.stopping_indicator <= 1e-5);
    let d = audit.residual.as_ref().unwrap();
    assert_eq!(d.reversed_ports, usize::from(!corrected));
    for component in Component::ALL {
        let expected = match component {
            Component::Methane | Component::Hydrogen => fraction,
            _ => 0.0,
        };
        assert!((d.mole_fraction[component as usize] - expected).abs() <= 1e-10);
    }
    assert!((d.temperature_k - (T0 - t).abs()).abs() <= 1e-7);
    assert!((d.enthalpy_j_kg - CP * (T0 - t).abs()).abs() <= 1e-3);
    assert!((d.relative_density - rho_error).abs() <= 1e-10);
    if x > 0.0 {
        assert!(d.mole_fraction[Component::Hydrogen as usize] > 1e-3);
        assert!(d.temperature_k > 0.1);
        assert!(d.relative_density > 1e-5);
    }
}

#[test]
fn equal_inlet_density_can_hide_a_front_while_the_accepted_balances_close() {
    let compensated = T0 * mass(0.1) / M0;
    for (x, tin) in [
        (0.0, T0),
        (0.1, compensated),
        (0.1, compensated * (1.0 + 1e-8)),
        (0.1, 285.0),
    ] {
        experiment(x, tin, |network, config, initial, reverse| {
            let model = stamp(
                true,
                Integrator::ImplicitEuler,
                CompositionCoupling::Predicted,
            );
            for mode in [CouplingReplay::Audit, CouplingReplay::Correct] {
                // Compare equal solver histories. A warm stepper can reuse
                // factors, whereas a restart builds them from scratch.
                let mut warm = TransientStepper::new(network, config);
                warm.set_coupling_replay(mode);
                let mut continuous = initial.clone();
                for step in 0..2 {
                    let bytes = serde_json::to_vec(&continuous).unwrap();
                    let restored = serde_json::from_slice(&bytes).unwrap();
                    let mut observed = TransientStepper::new(network, config);
                    observed.set_coupling_replay(mode);
                    let solved = observed
                        .euler(reverse, &restored, DT, model.clone())
                        .unwrap();
                    let mut reference = TransientStepper::new(network, config);
                    if mode == CouplingReplay::Correct {
                        reference.set_coupling_replay(mode);
                    }
                    let expected = reference
                        .euler(reverse, &continuous, DT, model.clone())
                        .unwrap();
                    if mode == CouplingReplay::Audit {
                        assert!(reference.coupling_audit().is_empty());
                    }
                    assert_eq!(
                        serde_json::to_string(&solved).unwrap(),
                        serde_json::to_string(&expected).unwrap()
                    );
                    let attempts = observed.coupling_audit();
                    let first = &attempts[0];
                    let last = attempts.last().unwrap();
                    assert!(attempts.iter().all(|audit| audit.mode == mode));
                    if step == 0 {
                        check_prediction(initial, first, x, tin);
                        let extra = usize::from(mode == CouplingReplay::Correct && x > 0.0);
                        assert_eq!(attempts.len(), 1 + extra);
                        assert_eq!(last.corrections, first.corrections + extra);
                        assert_eq!(first.within_limits(), x == 0.0);
                        println!(
                            "final {:?}, mean pressure {} Pa",
                            last,
                            mean_pressure(&solved.values().state)
                        );
                    }
                    if mode == CouplingReplay::Correct {
                        assert!(last.within_limits());
                        assert!(last.stopping_indicator <= 1e-5);
                    }
                    let discrepancy = check_balance(&restored, solved.values(), x, tin, INPUT_KG);
                    println!("independent internal energy discrepancy {discrepancy:e} J");
                    let next = warm.euler(reverse, &continuous, DT, model.clone()).unwrap();
                    let discrepancy = check_balance(&continuous, next.values(), x, tin, INPUT_KG);
                    println!("independent internal energy discrepancy {discrepancy:e} J");
                    continuous = next.values().state.clone();
                    let dp =
                        (mean_pressure(&solved.values().state) - mean_pressure(&continuous)).abs();
                    println!("cold vs warm mean pressure difference {dp:e} Pa");
                }
            }
        });
    }
}

#[test]
fn methane_pressure_rise_and_parcel_closure_under_time_refinement() {
    experiment(0.0, T0, |network, config, initial, reverse| {
        let model = stamp(
            true,
            Integrator::ImplicitEuler,
            CompositionCoupling::Predicted,
        );
        // For pure methane, integrating rho * u = (cp / Rs - 1) * p
        // requires neither a uniform temperature nor a pressure history.
        let rs = R / M0;
        let rise = INPUT_KG * CP * T0 / (VOLUME * (CP / rs - 1.0));
        let p0 = mean_pressure(initial);
        println!("methane start {p0:.9} Pa, analytical rise {rise:.9} Pa");
        let mut errors = Vec::new();
        for count in [1, 2, 4, 8, 16, 32, 64] {
            let dt = DT / f64::from(count);
            let injected = INPUT_KG / f64::from(count);
            let mut stepper = TransientStepper::new(network, config);
            stepper.set_coupling_replay(CouplingReplay::Audit);
            let mut state = initial.clone();
            let mut floor = 0.0_f64;
            for _ in 0..count {
                let solved = stepper.euler(reverse, &state, dt, model.clone()).unwrap();
                let result = solved.values();
                let minimum = result.inverse_cfl.as_ref().unwrap().seconds;
                assert!(dt > minimum && minimum > 0.0);
                floor = floor.max(minimum);
                let (before, _, u0) = inventory(&state);
                let (after, _, u) = inventory(&result.state);
                assert!((after - before - injected).abs() <= 1e-10 * after);
                assert!((after - result.linepack_kg).abs() <= 1e-10 * after);
                assert!((u - u0 - injected * CP * T0).abs() <= 1e-10 * u.abs());
                state = result.state.clone();
            }
            let p = mean_pressure(&state);
            let column = &state.quality.as_ref().unwrap().transport.columns()["p"];
            let mass = column.parcels().map(|parcel| parcel.mass_kg).sum::<f64>();
            let mass_temperature = column
                .parcels()
                .map(|parcel| parcel.mass_kg * parcel.temperature().unwrap().kelvin())
                .sum::<f64>();
            let dp = (p - p0) - rise;
            let gap = (p * VOLUME / rs - mass_temperature) / mass;
            println!(
                "{count} steps, dt {dt} s, max floor {floor:.9} s, rise error {dp:.9} Pa, EOS gap {gap:.9e} K"
            );
            errors.push((dp.abs(), gap.abs()));
        }
        for pair in errors.windows(2) {
            let (p, t) = pair[0];
            let (next_p, next_t) = pair[1];
            assert!(next_p < p && next_t < t, "{errors:?}");
        }
    });
}

#[test]
fn two_stage_replay_uses_the_physical_span_and_no_stale_audit_for_lagged_steps() {
    experiment(0.0, T0, |network, config, initial, reverse| {
        let mut stepper = TransientStepper::new(network, config);
        stepper.set_coupling_replay(CouplingReplay::Audit);
        let model = stamp(true, Integrator::TrBdf2, CompositionCoupling::Predicted);
        stepper
            .tr_bdf2(reverse, reverse, initial, DT, model)
            .unwrap();
        let stages = stepper.coupling_audit();
        assert_eq!(stages.len(), 2);
        for (stage, seconds) in stages.iter().zip([TR_BDF2_GAMMA * DT, DT]) {
            assert_eq!(stage.span_seconds, seconds);
            assert!(
                stage
                    .residual
                    .as_ref()
                    .unwrap()
                    .mole_fraction
                    .iter()
                    .all(|&x| x <= 1e-10)
            );
        }
        let model = stamp(true, Integrator::ImplicitEuler, CompositionCoupling::Lagged);
        stepper.euler(reverse, initial, DT, model).unwrap();
        assert!(stepper.coupling_audit().is_empty());
    });
}

// Slow segregated filling at common pressure (coupling101). Only the old
// gas needs an isentrope. Eliminate the new gas temperature by energy balance.
fn filling_pressure(p0: f64, x: f64, tin: f64, injected: f64) -> f64 {
    segregated_pressure(p0, x, tin, injected, VOLUME)
}

fn segregated_pressure(p0: f64, x: f64, tin: f64, injected: f64, volume: f64) -> f64 {
    let r0 = R / M0;
    let ri = R / mass(x);
    let m0 = p0 * volume / (r0 * T0);
    let u = m0 * CP * T0 - p0 * volume + injected * CP * tin;
    let energy = |p: f64| {
        (CP / ri - 1.0) * volume * p + CP * (1.0 - r0 / ri) * m0 * T0 * (p / p0).powf(r0 / CP)
    };
    let (mut low, mut high) = (p0, 2.0 * p0);
    assert!(energy(low) <= u && u <= energy(high));
    for _ in 0..55 {
        let middle = 0.5 * (low + high);
        if energy(middle) < u {
            low = middle;
        } else {
            high = middle;
        }
    }
    if x == 0.0 {
        let exact = p0 + injected * CP * tin / (volume * (CP / r0 - 1.0));
        assert!((low - exact).abs() < 1e-7);
    }
    low
}

// A distinct limiting case with complete mixing. For prescribed mass
// and energy, the difference from this pressure follows from D + C.
fn check_mixed_closure(p0: f64, x: f64, tin: f64, b: f64, p: f64, defect_plus_covariance: f64) {
    let m0 = p0 * VOLUME * M0 / (R * T0);
    let r_mean = R * (m0 / M0 + b / mass(x)) / (m0 + b);
    let u = (m0 * T0 + b * tin) * CP - p0 * VOLUME;
    let mixed = u / (VOLUME * (CP / r_mean - 1.0));
    let residual = (p - mixed) * (1.0 - r_mean / CP) - defect_plus_covariance;
    assert!(
        residual.abs() < 1e-5,
        "mixed closure identity: {residual} Pa"
    );
}

fn pressure_and_covariance(state: &TransientState) -> (f64, f64) {
    let column = &state.quality.as_ref().unwrap().transport.columns()["p"];
    let mut pv = 0.0;
    let mut mr = 0.0;
    let mut mt = 0.0;
    for parcel in column.parcels() {
        let x = parcel.composition.fractions()[Component::Hydrogen as usize];
        let t = parcel.temperature().unwrap().kelvin();
        let mol = parcel.mass_kg / mass(x);
        pv += mol * R * t;
        mr += mol * R;
        mt += parcel.mass_kg * t;
    }
    (pv / VOLUME, (pv - mr * mt / column.mass_kg()) / VOLUME)
}

#[test]
fn pressure_closure_across_a_thermal_composition_front() {
    for (x, tin) in [
        (0.0, T0),
        (0.1, T0 * mass(0.1) / M0),
        (0.1, 285.0),
        (0.1, 315.0),
    ] {
        experiment(x, tin, |network, config, initial, reverse| {
            let model = stamp(
                true,
                Integrator::ImplicitEuler,
                CompositionCoupling::Predicted,
            );
            let p0 = mean_pressure(initial);
            for mode in [CouplingReplay::Off, CouplingReplay::Correct] {
                let mut previous = (f64::INFINITY, f64::INFINITY);
                for count in [1, 2, 4, 8, 16, 32, 64] {
                    let dt = DT / f64::from(count);
                    let injected = INPUT_KG / f64::from(count);
                    let mut state = initial.clone();
                    let mut stepper = TransientStepper::new(network, config);
                    stepper.set_coupling_replay(mode);
                    let mut work = 0;
                    let mut peak = (0.0_f64, 0.0_f64);
                    let mut floor = 0.0_f64;
                    let mut max_energy = 0.0_f64;
                    for step in 1..=count {
                        if step > 1 && step == count / 2 + 1 {
                            let bytes = serde_json::to_vec(&state).unwrap();
                            state = serde_json::from_slice(&bytes).unwrap();
                            stepper = TransientStepper::new(network, config);
                            stepper.set_coupling_replay(mode);
                        }
                        let solved = stepper.euler(reverse, &state, dt, model.clone()).unwrap();
                        let result = solved.values();
                        let minimum = result.inverse_cfl.as_ref().unwrap().seconds;
                        assert!(dt > minimum && minimum > 0.0);
                        floor = floor.max(minimum);
                        work += result.numeric_factorizations;
                        let du = check_balance(&state, result, x, tin, injected);
                        max_energy = max_energy.max(du.abs());
                        state = result.state.clone();
                        let d = stepper.ideal_pressure_defects_pa(&state).unwrap()["p"];
                        let (pq, covariance) = pressure_and_covariance(&state);
                        let cell = stepper.ideal_cell_pressure_audit(&state).unwrap()["p"][0];
                        assert!((cell.defect_pa - d).abs() < 1e-5);
                        assert!((cell.covariance_pa - covariance).abs() < 1e-5);
                        let p = mean_pressure(&state);
                        assert!((p - pq - d).abs() < 1e-5);
                        let b = injected * f64::from(step);
                        check_mixed_closure(p0, x, tin, b, p, d + covariance);
                        let reference = filling_pressure(p0, x, tin, b);
                        let error = p - reference;
                        peak = (peak.0.max(d.abs()), peak.1.max(error.abs()));
                        if step == count {
                            println!(
                                "fill Tin {tin:.3} {mode:?} n {count} ref {reference:.4} D {d:.5} C {covariance:.5} E {error:.5} peaks {peak:.3?} work {work} floor {floor:.6} du {max_energy:.2e}"
                            );
                            if x == 0.0 {
                                assert!(d.abs() < previous.0 && error.abs() < previous.1);
                            }
                            previous = (d.abs(), error.abs());
                        }
                    }
                }
            }
        });
    }
}

#[test]
fn pressure_audit_weights_interior_points_twice_and_honors_prescribed_gas_constant() {
    experiment(0.0, T0, |network, config, initial, _| {
        let stepper = TransientStepper::new(network, config);
        let mut profile = initial.clone();
        let points = profile.pipes.get_mut("p").unwrap();
        let mut middle = points[0];
        let p0 = mean_pressure(initial);
        middle.pressure_pa_abs = p0 + 2000.0;
        points.insert(1, middle);
        let d = stepper.ideal_pressure_defects_pa(&profile).unwrap()["p"];
        assert!((d - 1000.0).abs() < 1e-5);

        // A synthetic change of R at fixed parcel inventory scales PV.
        let gas = IdealGas::with_specific_gas_constant(CP, 1.1 * R / M0).unwrap();
        let mut fixed = config.clone();
        fixed.hydraulic.eos = &gas;
        let stepper = TransientStepper::new(network, &fixed);
        let d = stepper.ideal_pressure_defects_pa(initial).unwrap()["p"];
        assert!((d + 0.1 * p0).abs() < 1e-5);
    });
}

#[test]
fn pressure_audit_rejects_missing_profiles_and_nonideal_models() {
    experiment(0.0, T0, |network, config, initial, _| {
        let stepper = TransientStepper::new(network, config);
        assert!(stepper.ideal_pressure_defects_pa(initial).unwrap()["p"].abs() < 1e-5);
        let mut incomplete = initial.clone();
        incomplete.pipes.clear();
        assert!(stepper.ideal_pressure_defects_pa(&incomplete).is_err());
        let mut incomplete = initial.clone();
        incomplete.quality = None;
        assert!(stepper.ideal_pressure_defects_pa(&incomplete).is_err());
        let mut real = config.clone();
        real.hydraulic.eos = &gazflow_core::gas::eos::Gerg2008;
        let stepper = TransientStepper::new(network, &real);
        assert!(stepper.ideal_pressure_defects_pa(initial).is_err());
    });
}

#[path = "transient_coupling_audit/front104.rs"]
mod front104;
#[path = "transient_coupling_audit/parcel_volume.rs"]
mod parcel_volume;

#[path = "transient_coupling_audit/transfer.rs"]
mod transfer;
