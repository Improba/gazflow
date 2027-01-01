use super::*;
use crate::transient::integrator::INITIAL_BDF_WEIGHT;

const W: f64 = EXPLICIT_WEIGHT;
const D: f64 = IMPLICIT_WEIGHT;
const C: [f64; 3] = [0.0, TR_BDF2_GAMMA, 1.0];

fn pipe_state(pressures: &[f64]) -> TransientState {
    let points: Vec<_> = pressures
        .iter()
        .map(|p| serde_json::json!({"pressure_pa_abs": p, "density_kg_m3": 20.0, "mass_flow_kg_s": 1.0}))
        .collect();
    serde_json::from_value(serde_json::json!({
        "pressure_pa_abs": {},
        "pipes": {"line": points},
        "element_inlet_flow_kg_s": {}
    }))
    .unwrap()
}

/// Pressure change over `n` points: a smooth profile whose cell increments fall from 1.5 to 0.5
/// of their mean (largest cell 1.5 times the mean share), or a step carried by one or two cells.
fn change(n: usize, smooth: bool) -> TransientState {
    let base = 3e6;
    let pressures: Vec<f64> = (0..n)
        .map(|i| {
            let x = i as f64 / (n - 1) as f64;
            if smooth {
                base + 1e4 * (x + 0.5 * x * (1.0 - x))
            } else {
                base + 1e4 * ((x - 0.5) * (n - 1) as f64).clamp(0.0, 1.0)
            }
        })
        .collect();
    pipe_state(&pressures)
}

#[test]
fn a_step_set_on_the_floor_clears_a_floor_that_grew_by_8e_9() {
    // pipe_1827[1] of GasLib-4197 at t = 21 890.6 s: floor 3.304217038 s at the start of the
    // step, 8e-9 higher (relative) on the candidate state.
    let start_floor = 3.304217038;
    let candidate_floor = start_floor * (1.0 + 8e-9);
    let time = 21_890.625;
    // Before the margin the step sat on the floor plus a few ulps and was refused.
    let old_step = start_floor + 8.0 * f64::EPSILON * (time + start_floor);
    assert!(old_step <= candidate_floor);
    assert!(step_above_floor(start_floor, time) > candidate_floor);
    const { assert!(INVERSE_CFL_MARGIN > 100.0 * 8e-9) };
}

#[test]
fn a_refusal_on_the_candidate_state_redoes_the_step_above_the_candidate_floor() {
    let time = 21_890.625;
    let seconds = 3.304217011; // received by the candidate check
    let candidate_floor = 3.304217038;
    let ratio = candidate_floor / seconds;
    let redo = redo_after_refusal(seconds, ratio, time);
    assert!(redo > candidate_floor * (1.0 + INVERSE_CFL_MARGIN));
    assert!(redo < candidate_floor * (1.0 + 2.0 * INVERSE_CFL_MARGIN));
}

#[test]
fn a_smooth_non_uniform_profile_of_22_points_is_not_a_front() {
    let before = pipe_state(&[3e6; 22]);
    // The largest cell carries about 1.5 / 21 = 7 % of the variation: above 5 %, below 3 / 21.
    let smooth = change(22, true);
    let largest_share = {
        let steps: Vec<f64> = smooth.pipes["line"]
            .windows(2)
            .map(|w| w[1].pressure_pa_abs - w[0].pressure_pa_abs)
            .collect();
        steps.iter().cloned().fold(0.0, f64::max) / steps.iter().sum::<f64>()
    };
    assert!(largest_share > FRONT_MAX_CELL_SHARE && largest_share < 3.0 / 21.0, "{largest_share}");
    assert!(!front_is_steep(&smooth, &before));
    // A jump carried by a single cell is still a front, on 22 and on 41 points.
    assert!(front_is_steep(&change(22, false), &before));
    let before = pipe_state(&[3e6; 41]);
    assert!(front_is_steep(&change(41, false), &before));
}

#[test]
fn retry_respects_the_next_step_and_the_representable_endpoint() {
    let limits = StepControl {
        min_seconds: 1.3,
        max_seconds: 100.0,
        max_step_ratio: 4.0,
        ..Default::default()
    };
    // A 4.75 s retry would fit two Euler steps, but not the next TR-BDF2 step.
    assert_eq!(
        shorter_step(12.0, 21.5, 21.5, 4.75, limits, 8.82, 100.0),
        None
    );
    assert_eq!(
        shorter_step(12.0, 29.0, 21.5, 4.75, limits, 8.82, 100.0),
        Some(4.75)
    );
    let t = 2.0_f64.powi(54);
    assert_eq!(t + 3.0, t + 4.0);
    assert_eq!(
        shorter_step(t, t + 20.0, t + 4.0, 3.0, limits, 1.3, 100.0),
        None
    );
    assert_eq!(
        shorter_step(t, t + 20.0, t + 4.0, 1.5, limits, 1.3, 100.0),
        None
    );
}

#[test]
fn rounding_a_split_preserves_room_for_the_last_step() {
    let time = 1153.6309127947286;
    let stop = 1200.0;
    let physical_minimum = 8.815461511646465;
    let limits = StepControl {
        min_seconds: physical_minimum,
        max_seconds: 40.0,
        max_step_ratio: 4.0,
        ..Default::default()
    };
    let seconds = fit_interval(stop - time, 40.0, limits, physical_minimum, 40.0).unwrap();
    assert!(stop - (time + seconds) < seconds / limits.max_step_ratio);
    let (end, seconds) = step_end(time, stop, seconds, limits, physical_minimum);
    assert!(seconds >= physical_minimum);
    let remaining = stop - end;
    let next_minimum = physical_minimum.max(seconds / limits.max_step_ratio);
    assert!(remaining >= next_minimum);
    let next_limits = StepControl {
        min_seconds: next_minimum,
        ..limits
    };
    assert_eq!(
        fit_interval(remaining, 40.0, next_limits, physical_minimum, 40.0),
        Some(remaining)
    );
}

#[test]
fn a_restart_step_never_strands_a_tail_beyond_the_reach_of_the_next_floor() {
    // Euler restart at its floor 1,0911 s, next adaptive TR-BDF2 floor 7,4503 s, 9,5 s left.
    let euler_floor = 1.0910905422694364;
    let reserve = 7.450432254386526;
    let limits = StepControl {
        min_seconds: euler_floor,
        max_seconds: 48.0,
        max_step_ratio: 4.0,
        ..Default::default()
    };
    // Before: a step at the Euler floor left 8,41 s, more than max(4 × 1,09, 7,45) s and less
    // than two floors.
    let seconds = fit_next_step(9.5, euler_floor, limits, reserve).unwrap();
    let tail = 9.5 - seconds;
    assert!((seconds - 1.9).abs() < 1e-12, "{seconds}");
    assert!(tail >= reserve && tail <= limits.max_step_ratio * seconds);
    // With ordinary floors (reserve at the step minimum and a ratio of at least two) the rule
    // never applies: the split is unchanged.
    assert_eq!(fit_next_step(9.5, 2.0, limits, euler_floor), Some(2.0));
    // Room for two floors after the step: unchanged too.
    assert_eq!(fit_next_step(20.0, euler_floor, limits, reserve), Some(euler_floor));
}

#[test]
fn imposed_step_anticipates_a_tail_that_cannot_be_partitioned() {
    let limits = StepControl {
        adaptive: false,
        min_seconds: 2.2038675817766347,
        max_seconds: 4.0,
        ..Default::default()
    };
    let duration = 8.15290068633246;
    // A 4 s first step strands a tail too long for one step and too short for two.
    let tail = duration - limits.max_seconds;
    assert!(tail > limits.max_seconds && tail < 2.0 * limits.min_seconds);
    let mut time = 0.0;
    let mut previous: Option<f64> = None;
    let mut steps = 0;
    while time < duration {
        let seconds = fit_interval(
            duration - time, limits.max_seconds, limits, limits.min_seconds,
            limits.max_seconds,
        ).unwrap();
        let (end, actual) = step_end(time, duration, seconds, limits, limits.min_seconds);
        assert!(actual >= limits.min_seconds && actual <= limits.max_seconds);
        if let Some(last) = previous {
            assert!(actual <= last * limits.max_step_ratio);
            assert!(last <= actual * limits.max_step_ratio);
        }
        assert!(end > time);
        time = end;
        previous = Some(actual);
        steps += 1;
    }
    assert_eq!(steps, 3);
}

#[test]
fn imposed_step_preserves_feasible_splits_and_refuses_impossible_durations() {
    let limits = StepControl {
        adaptive: false,
        min_seconds: 0.2754834477223,
        max_seconds: 0.3125,
        ..Default::default()
    };
    let fit = |remaining| fit_interval(
        remaining, limits.max_seconds, limits, limits.min_seconds, limits.max_seconds,
    );
    assert_eq!(fit(1.25), Some(0.3125));
    assert_eq!(fit(0.46875), None);
    // No integer n admits n * floor <= duration <= n * ceiling.
    assert_eq!((0.78125_f64 / limits.max_seconds).ceil(), 3.0);
    assert_eq!((0.78125_f64 / limits.min_seconds).floor(), 2.0);
    assert_eq!(fit_even_tail(0.78125, limits, limits.min_seconds, limits.max_seconds), None);
}

fn moment(b: &[f64; 3], power: i32) -> f64 {
    b.iter().zip(C).map(|(b, c)| b * c.powi(power)).sum()
}

#[test]
fn embedded_weights_satisfy_the_order_conditions() {
    let hat = [(1.0 - W) / 3.0, (3.0 * W + 1.0) / 3.0, D / 3.0];
    let advance = [W, W, D];
    // Third order: sum b = 1, sum b c = 1/2, sum b c^2 = 1/3.
    assert!((moment(&hat, 0) - 1.0).abs() < 1e-15);
    assert!((moment(&hat, 1) - 0.5).abs() < 1e-15);
    assert!((moment(&hat, 2) - 1.0 / 3.0).abs() < 1e-15);
    // The remaining order-three condition involves the stage matrix, not just c.
    let ac = [0.0, D * C[1], W * C[1] + D];
    let tree: f64 = hat.iter().zip(ac).map(|(b, v)| b * v).sum();
    assert!((tree - 1.0 / 6.0).abs() < 1e-15);
    // The advancing weights are second order and not third order.
    assert!((moment(&advance, 0) - 1.0).abs() < 1e-15);
    assert!((moment(&advance, 1) - 0.5).abs() < 1e-15);
    assert!((moment(&advance, 2) - 1.0 / 3.0).abs() > 0.01);
    // The estimate weights are b - b_hat.
    let estimate = [(4.0 * W - 1.0) / 3.0, -1.0 / 3.0, 2.0 * D / 3.0];
    for i in 0..3 {
        assert!((estimate[i] - (advance[i] - hat[i])).abs() < 1e-15);
    }
    assert!((D - (1.0 - TR_BDF2_GAMMA) / (2.0 - TR_BDF2_GAMMA)).abs() < 1e-15);
}

/// One TR-BDF2 step of `y' = a·y + g(t)` with the stage equations of the integrator
/// (trapezoidal stage, then BDF2 stage with its weights), solved exactly.
fn step(a: f64, g: impl Fn(f64) -> f64, t: f64, y0: f64, h: f64) -> (f64, f64) {
    let stage = D * h;
    let tm = t + TR_BDF2_GAMMA * h;
    let ym = (y0 + stage * (a * y0 + g(t) + g(tm))) / (1.0 - stage * a);
    let y1 = ((1.0 - INITIAL_BDF_WEIGHT) * ym + INITIAL_BDF_WEIGHT * y0 + stage * g(t + h))
        / (1.0 - stage * a);
    (ym, y1)
}

#[test]
fn raw_embedded_estimate_overstates_the_error_of_a_stiff_decay() {
    // Independent rational stability functions for y' = z y over one unit step.
    for z in [-0.1_f64, -1.0, -100.0, -10000.0] {
        let (middle, end) = step(z, |_| 0.0, 0.0, 1.0, 1.0);
        let (estimate, _) = embedded_estimate(1.0, middle, end, z);
        let denominator = (1.0 - D * z).powi(2);
        let stability = (1.0 + (1.0 - 2.0 * D) * z) / denominator;
        let defect = (3.0 * std::f64::consts::SQRT_2 - 4.0) * z.powi(3) / (6.0 * denominator);
        assert!((end - stability).abs() < 1e-14);
        assert!((estimate - defect).abs() < 1e-14 * defect.abs().max(1.0));
        if z <= -100.0 {
            assert!((end - z.exp()).abs() < 0.05);
            assert!(estimate.abs() > 40.0);
        }
    }
}

#[test]
fn embedded_estimate_follows_the_true_local_error() {
    let exact = |t: f64| 0.5 * (t.sin() - t.cos()) + 1.5 * (-t).exp();
    let g = |t: f64| t.sin();
    let mut previous: Option<f64> = None;
    for h in [0.4, 0.2, 0.1, 0.05] {
        let t = 0.7;
        let y0 = exact(t);
        let (ym, y1) = step(-1.0, g, t, y0, h);
        let z1 = h * (-y0 + g(t));
        let (estimate, z3) = embedded_estimate(y0, ym, y1, z1);
        // The formulation of the integrator is the (w, d) form: z3 is h f(y_{n+1}).
        assert!((z3 - h * (-y1 + g(t + h))).abs() < 1e-14, "z3 at h={h}");
        let error = y1 - exact(t + h);
        let ratio = estimate / error;
        assert!((0.7..1.5).contains(&ratio), "estimate/error {ratio} at h={h}");
        if let Some(coarse) = previous {
            // Local error of order three: halving the step divides it by about eight.
            let gain = coarse / estimate.abs();
            assert!((6.0..10.0).contains(&gain), "gain {gain} at h={h}");
        }
        previous = Some(estimate.abs());
    }
}

#[test]
fn derivative_history_does_not_need_the_previous_derivative() {
    let (a, g) = (-3.0, |t: f64| (2.0 * t).cos());
    let (t, y0, h) = (0.2, 0.9, 0.3);
    let (ym, y1) = step(a, g, t, y0, h);
    let z3 = stage_derivative(y0, ym, y1);
    assert!((z3 - h * (a * y1 + g(t + h))).abs() < 1e-13);
}

mod observation;
