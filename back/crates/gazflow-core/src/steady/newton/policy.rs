//! Schedule a differentiated trial using the preceding solve of the same stage.

use super::{LinearizationContext, Newton, TANGENT_SLOTS};
use crate::options::{EosModel, FrictionLaw, Integrator, PipeStorage};
use crate::transient::NewtonPolicy as Policy;

#[derive(Clone, Copy, Default)]
struct History {
    last_updates: u32,
    #[cfg(any(test, feature = "d14-timings"))]
    excess: u32,
}

/// The D14 renewal experiment expects at most two updates per quiet stage.
#[cfg(any(test, feature = "d14-timings"))]
const EXTRA_UPDATES: u32 = 8;

#[derive(Clone, Default)]
pub(super) struct Schedule {
    policy: Policy,
    history: [History; TANGENT_SLOTS],
}

impl Schedule {
    pub(super) fn new(policy: Policy) -> Self {
        Self {
            policy,
            ..Self::default()
        }
    }

    /// Consume history before solving. A failed stage cannot seed a prediction.
    /// Euler shares the trapezoid's factor slot but cannot supply its history.
    pub(super) fn prepare(
        &mut self,
        solver: &mut Newton<'_, '_>,
        context: LinearizationContext,
    ) -> bool {
        if self.policy == Policy::Reference {
            return false;
        }
        let history = std::mem::take(&mut self.history[context.slot]);
        let model = context.model;
        if solver.options.integrator != Integrator::TrBdf2
            || model.pipe_storage != PipeStorage::ThermalRelaxation
            || model.quality
            || model.thermal
            || model.convective_term
            || model.eos != EosModel::Gerg2008
            || model.friction != FrictionLaw::ColebrookWhite
            || !solver.system.tabulated_boxes()
        {
            return false;
        }
        // A cold stage can teach the next stage but never use a stale prediction.
        if solver.numeric.is_none() {
            return true;
        }
        match self.policy {
            Policy::Reference => return false,
            Policy::Predict => solver.predict_update = history.last_updates,
            #[cfg(any(test, feature = "d14-timings"))]
            Policy::Refresh if history.excess >= EXTRA_UPDATES => {
                #[cfg(feature = "d14-timings")]
                let _event = crate::timings::scope("newton_refresh");
                solver.numeric = None;
            }
            #[cfg(any(test, feature = "d14-timings"))]
            Policy::Refresh => self.history[context.slot] = history,
        }
        true
    }

    pub(super) fn record(&mut self, slot: usize, updates: u32, _refactored: bool) {
        let history = &mut self.history[slot];
        history.last_updates = updates;
        #[cfg(any(test, feature = "d14-timings"))]
        if self.policy == Policy::Refresh {
            history.excess = if _refactored {
                0
            } else {
                history.excess.saturating_add(updates).saturating_sub(2)
            };
        }
    }
}

#[cfg(test)]
mod tests;
