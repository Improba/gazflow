//! Two independent D14 experiments. Neither changes the production Newton policy.

use super::{LinearizationContext, Newton, TANGENT_SLOTS};
use crate::options::{Integrator, PipeStorage};

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(feature = "d14-timings"), derive(Default))]
enum Policy {
    #[cfg_attr(not(feature = "d14-timings"), default)]
    Reference,
    Predict,
    Refresh,
}

#[cfg(feature = "d14-timings")]
impl Default for Policy {
    fn default() -> Self {
        match std::env::var("GAZFLOW_D14_NEWTON").as_deref() {
            Ok("candidate") => Self::Predict,
            Ok("refresh") => Self::Refresh,
            _ => Self::Reference,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct History {
    last_updates: u32,
    excess: u32,
}

/// Count work over successive solves with one set of factors. A typical quiet
/// stage takes at most two updates. Do not refactor for one extra correction.
const EXTRA_UPDATES: u32 = 8;

#[derive(Clone, Default)]
pub(super) struct Experiment {
    policy: Policy,
    history: [History; TANGENT_SLOTS],
}

impl Experiment {
    /// Return whether this solve may supply the next stage's history, even on a
    /// cold start. In particular, Euler shares the trapezoid's factor slot only.
    pub(super) fn prepare(
        &mut self,
        solver: &mut Newton<'_, '_>,
        context: LinearizationContext,
    ) -> bool {
        let history = std::mem::take(&mut self.history[context.slot]);
        if solver.options.integrator != Integrator::TrBdf2
            || context.model.pipe_storage != PipeStorage::ThermalRelaxation
            || context.model.quality
            || context.model.thermal
            || !solver.system.tabulated_boxes()
        {
            return false;
        }
        if self.policy == Policy::Reference || solver.numeric.is_none() {
            return true;
        }
        if self.policy == Policy::Predict {
            solver.predict_update = history.last_updates;
        } else if history.excess >= EXTRA_UPDATES {
            // Start the stage from its normal seed with a fresh Jacobian.
            #[cfg(feature = "d14-timings")]
            let _event = crate::timings::scope("newton_refresh");
            solver.numeric = None;
        } else {
            self.history[context.slot] = history;
        }
        true
    }

    pub(super) fn record(&mut self, slot: usize, updates: u32, refactored: bool) {
        let history = &mut self.history[slot];
        history.last_updates = updates;
        history.excess = if refactored {
            0
        } else {
            history.excess.saturating_add(updates).saturating_sub(2)
        };
    }
}

#[cfg(test)]
mod tests;
