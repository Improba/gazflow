//! Nodal fictitious capacity for globalization of the stationary solve.

use crate::assembly::system::PseudoTime;
use crate::result::ConvergenceReport;

use super::newton::{Failure, Newton};

const INITIAL_STEP: f64 = 1.0;
const STAGE_ITERATIONS: u32 = 6;
const MAX_REJECTIONS: usize = 8;

pub(super) fn recover(
    solver: &mut Newton<'_, '_>,
    mut failure: Failure,
) -> Result<ConvergenceReport, Failure> {
    let Some((mut baseline, _)) = solver.steady_residual() else {
        return Err(failure);
    };
    let mut step = INITIAL_STEP;
    let mut rejected = 0;
    let mut rejection_reason = None;
    while rejected < MAX_REJECTIONS && solver.iteration < solver.options.max_iterations {
        let old = solver.state.clone();
        let pseudo = PseudoTime {
            old: &old,
            inverse_step: 1.0 / step,
        };
        let stage = solver.stage(Some(pseudo), STAGE_ITERATIONS);
        if stage.is_ok()
            && let Some((next, _)) = solver.steady_residual()
            && next < baseline
        {
            baseline = next;
            rejected = 0;
            rejection_reason = None;
            step = (step * 4.0).min(1e12);
            match solver.stage(None, STAGE_ITERATIONS) {
                Ok(report) => return Ok(report),
                Err(steady_failure) => {
                    failure = steady_failure;
                    baseline = solver
                        .steady_residual()
                        .map_or(baseline, |(value, _)| value);
                }
            }
        } else {
            solver.state = old;
            rejection_reason = Some(stage.err().map_or_else(
                || "fictitious step did not improve the undamped residual".into(),
                |failure| failure.reason,
            ));
            rejected += 1;
            step *= 0.25;
        }
    }
    if let Some((_, report)) = solver.steady_residual() {
        failure.report = report;
    }
    let detail = rejection_reason.unwrap_or_else(|| "iteration budget exhausted".into());
    failure.reason = format!(
        "{}; pseudo-transient continuation did not converge: {detail}",
        failure.reason
    );
    Err(failure)
}
