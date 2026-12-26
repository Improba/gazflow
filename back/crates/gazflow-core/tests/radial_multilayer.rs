//! S4. Criteria and independent continuous-cylinder reference in radial57/.
use std::f64::consts::PI;

use gazflow_core::{
    thermal::multilayer::{Annulus, Error, Gas, Input, MAX_CELLS, Model, State, Step},
    units::Temperature,
};
use serde::Deserialize;

const DATES: [u32; 4] = [3600, 86400, 604800, 2592000];
const BASE_STEPS: [u32; 4] = [30, 300, 1800, 3600];
const FINE: [usize; 3] = [8, 8, 128];

fn t(k: f64) -> Temperature {
    Temperature::from_kelvin(k).unwrap()
}

fn pipe([wall, coating, soil]: [usize; 3]) -> Input {
    Input {
        inner_radius_m: 0.300,
        gas_film_w_m2_k: 8.0,
        wall: Annulus {
            outer_radius_m: 0.312,
            conductivity_w_m_k: 45.0,
            volumetric_capacity_j_m3_k: 3_600_000.0,
            cells: wall,
        },
        wall_coating_contact_m2_k_w: 0.001,
        coating: Annulus {
            outer_radius_m: 0.316,
            conductivity_w_m_k: 0.4,
            volumetric_capacity_j_m3_k: 1_500_000.0,
            cells: coating,
        },
        coating_soil_contact_m2_k_w: 0.003,
        soil: Annulus {
            outer_radius_m: 1.500,
            conductivity_w_m_k: 1.6,
            volumetric_capacity_j_m3_k: 2_100_000.0,
            cells: soil,
        },
    }
}

fn transfers(step: &Step) -> [f64; 4] {
    [
        step.gas_to_wall_j_m,
        step.wall_to_coating_j_m,
        step.coating_to_soil_j_m,
        step.soil_to_far_j_m,
    ]
}

fn check_balance(input: Input, model: &Model, old: &State, step: &Step) -> f64 {
    let q = transfers(step);
    let mut start = 0;
    let mut peak = 0.0_f64;
    for (i, layer) in [input.wall, input.coating, input.soil].iter().enumerate() {
        let end = start + layer.cells;
        let stock: f64 = (start..end)
            .map(|j| {
                model.capacities_j_m_k()[j]
                    * (step.state.temperatures_k()[j].kelvin() - old.temperatures_k()[j].kelvin())
            })
            .sum();
        let change = q[i] - q[i + 1];
        peak = peak.max((change - step.storage_change_j_m[i]).abs());
        peak = peak.max((change - stock).abs());
        start = end;
    }
    assert!(peak < 1e-5, "material balance {peak} J/m");
    peak
}

#[test]
fn exact_steady_resistance_capacity_and_uniform_rest() {
    for mesh in [[1, 1, 1], [1, 1, 16], FINE, [1, 1, MAX_CELLS - 2]] {
        let input = pipe(mesh);
        let model = input.build().unwrap();
        let r = (1.0 / (0.300 * 8.0)
            + (0.312_f64 / 0.300).ln() / 45.0
            + 0.001 / 0.312
            + (0.316_f64 / 0.312).ln() / 0.4
            + 0.003 / 0.316
            + (1.500_f64 / 0.316).ln() / 1.6)
            / (2.0 * PI);
        assert!((model.resistance_m_k_w() / r - 1.0).abs() < 5e-14);
        let mut inner = 0.300;
        let mut start = 0;
        for layer in [input.wall, input.coating, input.soil] {
            let outer = layer.outer_radius_m;
            let c = PI * (outer * outer - inner * inner) * layer.volumetric_capacity_j_m3_k;
            let end = start + layer.cells;
            let total: f64 = model.capacities_j_m_k()[start..end].iter().sum();
            assert!((total / c - 1.0).abs() < 5e-14);
            start = end;
            inner = outer;
        }
        for gas in [265.0, 285.0, 305.0] {
            let origin = model.steady(t(gas), t(285.0)).unwrap();
            let step = model
                .step(&origin, Gas::Prescribed(t(gas)), t(285.0), 3600.0)
                .unwrap();
            check_balance(input, &model, &origin, &step);
            if gas == 285.0 {
                assert_eq!(step.state, origin);
                assert_eq!(transfers(&step), [0.0; 4]);
            }
            for heat in transfers(&step) {
                assert!((heat / 3600.0 - (gas - 285.0) / r).abs() < 1e-9);
            }
            for (a, b) in origin
                .temperatures_k()
                .iter()
                .zip(step.state.temperatures_k())
            {
                assert!((a.kelvin() - b.kelvin()).abs() < 1e-10);
            }
        }
    }
}

#[test]
fn finite_gas_charge_conserves_energy_and_reverses_heat_flow() {
    let mut input = pipe([3, 5, 24]);
    input.wall_coating_contact_m2_k_w = 0.0;
    input.coating_soil_contact_m2_k_w = 0.0;
    let model = input.build().unwrap();
    let origin = model.steady(t(285.0), t(285.0)).unwrap();
    let c = 25_000.0;
    for dt in [0.05, 300.0, 86_400.0] {
        let run = |initial| {
            let gas = Gas::Finite {
                initial_k: t(initial),
                capacity_j_m_k: c,
            };
            let step = model.step(&origin, gas, t(285.0), dt).unwrap();
            check_balance(input, &model, &origin, &step);
            let change = c * (step.gas_k.kelvin() - initial);
            assert!((change + step.gas_to_wall_j_m).abs() < 1e-7);
            assert!((265.0..305.0).contains(&step.gas_k.kelvin()));
            step
        };
        let hot = run(305.0);
        let cold = run(265.0);
        for (a, b) in transfers(&hot).into_iter().zip(transfers(&cold)) {
            assert!(a > 0.0 && b < 0.0 && (a + b).abs() < 1e-8);
        }
        for (a, b) in hot
            .state
            .temperatures_k()
            .iter()
            .zip(cold.state.temperatures_k())
        {
            assert!(a.kelvin() >= 285.0 && *a <= hot.gas_k);
            assert!(b.kelvin() <= 285.0 && *b >= cold.gas_k);
            assert!((a.kelvin() + b.kelvin() - 570.0).abs() < 1e-11);
        }
    }
}

#[test]
fn restart_is_exact_and_rejects_mismatched_materials_or_mesh() {
    let input = pipe([1, 1, 16]);
    let model = input.build().unwrap();
    let mut state = model.steady(t(289.0), t(285.0)).unwrap();
    for _ in 0..100 {
        state = model
            .step(&state, Gas::Prescribed(t(305.0)), t(285.0), 36.0)
            .unwrap()
            .state;
    }
    let bytes = serde_json::to_vec(&state).unwrap();
    let restored: State = serde_json::from_slice(&bytes).unwrap();
    let resume = |m: &Model, s: &State| m.step(s, Gas::Prescribed(t(275.0)), t(290.0), 60.0);
    let continued = resume(&model, &state).unwrap();
    let restarted = resume(&input.build().unwrap(), &restored).unwrap();
    assert_eq!(continued, restarted);
    assert!(continued.gas_to_wall_j_m < 0.0 && continued.soil_to_far_j_m < 0.0);
    check_balance(input, &model, &restored, &restarted);

    let mut changed = input;
    changed.coating_soil_contact_m2_k_w *= 2.0;
    for incompatible in [changed, pipe([1, 2, 15]), pipe([1, 1, 32])] {
        let other = incompatible.build().unwrap();
        assert_eq!(resume(&other, &restored), Err(Error::IncompatibleState));
    }
    let mut damaged = serde_json::to_value(&state).unwrap();
    damaged["temperatures_k"] = serde_json::json!([285.0]);
    let truncated = serde_json::from_value(damaged.clone()).unwrap();
    assert_eq!(resume(&model, &truncated), Err(Error::IncompatibleState));
    damaged["temperatures_k"] = serde_json::json!(vec![285.0; MAX_CELLS + 1]);
    assert!(serde_json::from_value::<State>(damaged).is_err());
}

#[test]
fn rejects_bad_inputs_and_unrepresentable_steps() {
    for mesh in [[0, 1, 1], [1, 1, MAX_CELLS - 1], [1, usize::MAX, 1]] {
        assert_eq!(pipe(mesh).build().unwrap_err(), Error::InvalidMesh);
    }
    let input = pipe(FINE);
    for bad in [
        Input {
            inner_radius_m: 0.312,
            ..input
        },
        Input {
            gas_film_w_m2_k: f64::INFINITY,
            ..input
        },
        Input {
            wall_coating_contact_m2_k_w: -0.1,
            ..input
        },
        Input {
            coating_soil_contact_m2_k_w: f64::NAN,
            ..input
        },
        Input {
            wall: Annulus {
                conductivity_w_m_k: 0.0,
                ..input.wall
            },
            ..input
        },
        Input {
            soil: Annulus {
                volumetric_capacity_j_m3_k: -1.0,
                ..input.soil
            },
            ..input
        },
    ] {
        assert_eq!(bad.build().unwrap_err(), Error::InvalidProperties);
    }
    let model = input.build().unwrap();
    let state = model.steady(t(280.0), t(280.0)).unwrap();
    let step = |gas, dt| model.step(&state, gas, t(280.0), dt);
    for v in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert_eq!(
            step(Gas::Prescribed(t(300.0)), v),
            Err(Error::InvalidDuration)
        );
        let bad = Gas::Finite {
            initial_k: t(300.0),
            capacity_j_m_k: v,
        };
        assert_eq!(step(bad, 30.0), Err(Error::InvalidProperties));
    }
    assert_eq!(
        step(Gas::Prescribed(t(300.0)), f64::MIN_POSITIVE),
        Err(Error::NumericalRange)
    );
    assert_eq!(state, model.steady(t(280.0), t(280.0)).unwrap());
}

#[derive(Clone, Copy, Deserialize)]
struct Sample {
    time_s: u32,
    gas_w_m: f64,
    far_w_m: f64,
    gas_j_m: f64,
    far_j_m: f64,
}

fn simulate(input: Input, divisor: u32) -> [Sample; 4] {
    let model = input.build().unwrap();
    let mut state = model.steady(t(285.0), t(285.0)).unwrap();
    let mut last_time = 0;
    let (mut gas_j_m, mut far_j_m) = (0.0, 0.0);
    let mut peak = 0.0_f64;
    let result = std::array::from_fn(|i| {
        let time_s = DATES[i];
        let count = (time_s - last_time) * divisor / BASE_STEPS[i];
        assert_eq!(count * BASE_STEPS[i], (time_s - last_time) * divisor);
        last_time = time_s;
        let dt = f64::from(BASE_STEPS[i]) / f64::from(divisor);
        let (mut gas_w_m, mut far_w_m) = (0.0, 0.0);
        for _ in 0..count {
            let step = model
                .step(&state, Gas::Prescribed(t(305.0)), t(285.0), dt)
                .unwrap();
            peak = peak.max(check_balance(input, &model, &state, &step));
            assert!(
                step.state
                    .temperatures_k()
                    .iter()
                    .all(|v| (285.0..=305.0).contains(&v.kelvin()))
            );
            gas_j_m += step.gas_to_wall_j_m;
            far_j_m += step.soil_to_far_j_m;
            gas_w_m = step.gas_to_wall_j_m / dt;
            far_w_m = step.soil_to_far_j_m / dt;
            state = step.state;
        }
        let stock: f64 = model
            .capacities_j_m_k()
            .iter()
            .zip(state.temperatures_k())
            .map(|(c, t)| c * (t.kelvin() - 285.0))
            .sum();
        assert!((gas_j_m - far_j_m - stock).abs() < 1e-3);
        Sample {
            time_s,
            gas_w_m,
            far_w_m,
            gas_j_m,
            far_j_m,
        }
    });
    eprintln!("peak material residual {peak:.3e} J/m");
    result
}

#[test]
fn continuous_step_reference_separates_space_and_time_refinement() {
    let reference: [Sample; 4] = serde_json::from_str(include_str!(
        "../../../../docs/science/validation/transient/radial57/reference.json"
    ))
    .unwrap();
    assert_eq!(reference.map(|s| s.time_s), DATES);
    let compare = |mesh, divisor| {
        let rows = simulate(pipe(mesh), divisor);
        let mut peak = 0.0_f64;
        for (s, r) in rows.into_iter().zip(reference) {
            assert!(r.gas_w_m > 0.0 && r.gas_j_m > 0.0);
            let errors = [
                (s.gas_w_m - r.gas_w_m) / r.gas_w_m,
                (s.far_w_m - r.far_w_m) / r.gas_w_m,
                (s.gas_j_m - r.gas_j_m) / r.gas_j_m,
                (s.far_j_m - r.far_j_m) / r.gas_j_m,
            ];
            assert!(errors.iter().all(|e| e.is_finite()));
            let max = errors.into_iter().map(f64::abs).fold(0.0_f64, f64::max);
            peak = peak.max(max);
            eprintln!(
                "{mesh:?} /{divisor} {} s   {:.6} {:.6} {:.6} {:.6}   {:.6} %",
                s.time_s,
                s.gas_w_m,
                s.far_w_m,
                s.gas_j_m,
                s.far_j_m,
                max * 100.0
            );
        }
        peak
    };
    let coarse = compare([1, 1, 1], 4);
    let reduced = compare([1, 1, 16], 4);
    let medium = compare([2, 2, 32], 4);
    let dense = compare([4, 4, 64], 4);
    let base = compare(FINE, 1);
    let half = compare(FINE, 2);
    let fine = compare(FINE, 4);
    assert!(coarse > 0.03 && reduced < 0.03);
    assert!(fine < 0.005 && fine < medium && fine < dense);
    assert!(fine < half && half < base);
}

#[test]
fn film_soil_and_contact_sensitivities_at_fixed_resolution() {
    let baseline = simulate(pipe(FINE), 4);
    for factor in [0.8, 1.2] {
        let mut film = pipe(FINE);
        film.gas_film_w_m2_k *= factor;
        let mut soil = pipe(FINE);
        soil.soil.conductivity_w_m_k *= factor;
        let mut contacts = pipe(FINE);
        contacts.wall_coating_contact_m2_k_w *= factor;
        contacts.coating_soil_contact_m2_k_w *= factor;
        for (name, variant, sign) in [
            ("film", film, 1.0),
            ("soil", soil, 1.0),
            ("contacts", contacts, -1.0),
        ] {
            let rows = simulate(variant, 4);
            let differences =
                std::array::from_fn::<_, 4, _>(|i| rows[i].gas_w_m - baseline[i].gas_w_m);
            eprintln!("{name} x{factor}   {differences:.6?} W/m");
            for (row, base) in rows.into_iter().zip(baseline) {
                assert!((row.gas_j_m - base.gas_j_m) * sign * (factor - 1.0) > 0.0);
            }
        }
    }
}
