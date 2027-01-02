//! Choice of the next step length: floors, calendar stops and the error controller.

use super::*;

/// Relative margin above the inverse-CFL floor (`07-numerics.md`). The floor is read on the state
/// at the start of the step but also checked on the candidate state, where it can be slightly
/// larger; a step set exactly on the first floor is then refused. The margin dominates that
/// variation, measured on GasLib-4197 at the order of 1e-8 per step reduction.
pub(super) const INVERSE_CFL_MARGIN: f64 = 1e-6;
/// Relative roundoff allowance on absolute calendar instants.
const CALENDAR_ROUNDOFF: f64 = 8.0 * f64::EPSILON;
/// Safety factor for proposals only. Acceptance still uses unit normalized error.
pub(super) const ERROR_SAFETY: f64 = 0.9;

/// Smallest step set above an inverse-CFL `bound`: the relative margin, plus a few ulps of the
/// absolute time so that the end of the step moves in floating point.
pub(super) fn step_above_floor(bound: f64, time: f64) -> f64 {
    bound * (1.0 + INVERSE_CFL_MARGIN) + CALENDAR_ROUNDOFF * (time + bound).max(1.0)
}

/// Step redone after a refusal on a state of the step: the received `seconds` scaled by the
/// refusing floor over the received stage (`ratio`), with the same margin.
pub(super) fn redo_after_refusal(seconds: f64, ratio: f64, time: f64) -> f64 {
    step_above_floor(seconds * ratio, time)
}

/// Refuse reductions that cannot advance to a strictly earlier representable endpoint.
/// A smaller duration alone is insufficient after calendar fitting or floating-point rounding.
pub(super) fn shorter_step(
    time: f64,
    stop: f64,
    end: f64,
    proposed: f64,
    limits: StepControl,
    reserve: f64,
    ceiling: f64,
) -> Option<f64> {
    let candidate = fit_interval(stop - time, proposed, limits, reserve, ceiling)?;
    let (next_end, seconds) = step_end(time, stop, candidate, limits, reserve);
    (time < next_end && next_end < end).then_some(seconds)
}

pub(super) fn fit_interval(
    remaining: f64,
    proposed: f64,
    limits: StepControl,
    physical_minimum: f64,
    study_ceiling: f64,
) -> Option<f64> {
    let choice = fit_next_step(remaining, proposed, limits, physical_minimum);
    if limits.adaptive {
        return choice;
    }
    // Reserve the absolute-time roundoff allowance through the end of the interval.
    // The physical floor used to accept a step is still evaluated on its actual state.
    let later_floor = physical_minimum + CALENDAR_ROUNDOFF * remaining;
    if choice.is_some_and(|step| {
        let tail = remaining - step;
        tail == 0.0 || (tail / study_ceiling).ceil() <= (tail / later_floor).floor()
    }) {
        return choice;
    }
    // A projected floor can change on the next state. If there is no witness at
    // these fixed bounds, retain the local rule and its physical checks.
    fit_even_tail(remaining, limits, later_floor, study_ceiling).or(choice)
}

/// Try an admissible first step followed by equal steps at the projected fixed bounds.
/// The first-step and tail bounds also impose the ratio at their interface.
pub(super) fn fit_even_tail(remaining: f64, limits: StepControl, floor: f64, ceiling: f64) -> Option<f64> {
    let ratio = limits.max_step_ratio;
    let first_min = limits.min_seconds.max(floor / ratio);
    let first_max = limits.max_seconds.min(ceiling * ratio);
    if first_min > first_max || floor > ceiling {
        return None;
    }
    let tail_min = floor.max(first_min / ratio);
    let tail_max = ceiling.min(first_max * ratio);
    // For n tail steps, the extreme totals occur at the extreme feasible first steps.
    let n = ((remaining - first_max) / tail_max).ceil().max(1.0);
    if !n.is_finite() || remaining < first_min + n * tail_min {
        return None;
    }
    let low = first_min
        .max(remaining - n * ceiling)
        .max(remaining / (1.0 + n * ratio));
    let high = first_max
        .min(remaining - n * floor)
        .min(remaining / (1.0 + n / ratio));
    if low > high {
        return None;
    }
    let first = (remaining / (1.0 + n)).clamp(low, high);
    let later = (remaining - first) / n;
    (later >= floor.max(first / ratio) && later <= ceiling.min(first * ratio)).then_some(first)
}

pub(super) fn fit_next_step(
    remaining: f64,
    proposed: f64,
    limits: StepControl,
    physical_minimum: f64,
) -> Option<f64> {
    let candidate = proposed.clamp(limits.min_seconds, limits.max_seconds);
    if remaining <= candidate {
        return Some(remaining);
    }
    // Leave room for another step that respects both the physical floor and the ratio.
    let split = candidate
        .min(remaining - physical_minimum)
        .min(remaining / (1.0 + limits.max_step_ratio.recip()));
    if split >= limits.min_seconds {
        // The next step is capped at `ratio * split`, a cap that yields only to its own floor
        // `physical_minimum`. A tail beyond that reach but short of two floors is stranded: the
        // step after a restart, held to the larger floor of the study integrator, meets it when
        // the restart step is shorter than that floor divided by the ratio.
        let tail = remaining - split;
        let reach = (limits.max_step_ratio * split).max(physical_minimum);
        if tail <= reach || tail >= 2.0 * physical_minimum {
            return Some(split);
        }
        // Lengthen the step until the next one reaches the end, or shorten it to leave room for
        // two steps at the floor.
        let longer = remaining / (1.0 + limits.max_step_ratio);
        let shorter = remaining - 2.0 * physical_minimum;
        if longer <= limits.max_seconds && remaining - longer >= physical_minimum {
            Some(longer)
        } else if shorter >= limits.min_seconds {
            Some(shorter)
        } else if remaining <= limits.max_seconds {
            Some(remaining)
        } else {
            None
        }
    } else if remaining <= limits.max_seconds {
        Some(remaining)
    } else {
        None
    }
}

pub(super) fn step_end(
    time: f64,
    stop: f64,
    seconds: f64,
    limits: StepControl,
    physical_minimum: f64,
) -> (f64, f64) {
    if seconds >= stop - time {
        return (stop, seconds);
    }
    let end = time + seconds;
    // Rounding the end time up can consume the room reserved by fit_interval.
    // Move the split one float earlier only when both steps still meet the limits.
    if end < stop && stop - end < physical_minimum.max(seconds / limits.max_step_ratio) {
        let earlier = end.next_down();
        let elapsed = earlier - time;
        let remaining = stop - earlier;
        if elapsed >= limits.min_seconds
            && remaining >= physical_minimum.max(elapsed / limits.max_step_ratio)
            && remaining <= limits.max_seconds.min(elapsed * limits.max_step_ratio)
        {
            return (earlier, elapsed);
        }
    }
    (end, seconds)
}

pub(super) fn resize_factor(error: f64, method: Integrator, quality: bool, controls: StepControl) -> f64 {
    let exponent = -1.0 / (order(method, quality) + 1.0);
    (ERROR_SAFETY * error.powf(exponent)).clamp(controls.max_step_ratio.recip(), controls.max_step_ratio)
}

pub(super) fn order(method: Integrator, lagged_transport: bool) -> f64 {
    match (method, lagged_transport) {
        (Integrator::TrBdf2, false) => 2.0,
        // The lagged parcel coupling brings the coupled method to order one.
        _ => 1.0,
    }
}
