//! Optional conflict safeguard for the quasi-steady pipe window.

use crate::{
    measurement_replay::Replay,
    state_estimation::{Estimate, EstimationError, EstimationMethod, Estimator, Issue},
};

/// Keep the current Huber estimate when the fit would narrow the interval
/// below the disagreement between gauges currently observable together.
/// Report the method actually used and preserve all window diagnostics.
pub fn estimate(
    estimator: &Estimator,
    replay: &Replay,
    method: EstimationMethod,
) -> Result<Estimate, EstimationError> {
    let window = estimator.estimate(replay, method)?;
    if method == EstimationMethod::Snapshot
        || window.pressure_age_ms != Some(0)
        || !window.issues.contains(&Issue::PressureConflict)
    {
        return Ok(window);
    }

    // An isolated gauge can dominate inverse-variance weights just because
    // missing flow precluded checking the other gauges at that instant.
    let mut current = estimator.estimate(replay, EstimationMethod::Snapshot)?;
    if current.issues.contains(&Issue::PressureConflict)
        && window.outlet.is_some() == current.outlet.is_some()
        && let (Some(fit), Some(anchor)) = (window.inlet, current.inlet)
        && fit.nominal_95_half_width < anchor.nominal_95_half_width
    {
        current.issues.extend(window.issues);
        current.issues.sort_unstable();
        current.issues.dedup();
        return Ok(current);
    }
    Ok(window)
}
