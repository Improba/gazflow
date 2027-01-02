//! Schedule a differentiated trial using preceding solves of the same stage.

use super::{LinearizationContext, Newton, System, TANGENT_SLOTS};
use crate::options::{EosModel, FrictionLaw, Integrator, PipeStorage};
use crate::transient::NewtonPolicy as Policy;

#[derive(Clone, Copy, Default)]
struct History {
    last_updates: u32,
    credit: i8,
    #[cfg(any(test, feature = "d14-timings"))]
    excess: u32,
}

/// A local work estimate, independent of clocks and thread scheduling.
/// A useful probe saves a scalar assembly. Charge two such units for
/// differentiating too early. Bound credit so a single waste suspends Auto.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Outcome {
    #[default]
    Observe,
    Saved,
    Wasted,
    Interrupted,
}

#[derive(Default)]
pub(super) struct Trial {
    pub(super) target: u32,
    auto: Option<History>,
    outcome: Outcome,
}

impl Trial {
    fn adaptive(history: History) -> Self {
        Self {
            target: if history.credit > 0 {
                history.last_updates
            } else {
                0
            },
            auto: Some(history),
            ..Self::default()
        }
    }

    /// Keep Predict unchanged. Auto falls back for the rest of this solve.
    pub(super) fn interrupt(&mut self) {
        if self.auto.is_some() {
            self.target = 0;
            self.outcome = Outcome::Interrupted;
        }
    }

    pub(super) fn differentiated(&mut self, needed: bool) {
        self.outcome = if needed {
            Outcome::Saved
        } else {
            Outcome::Wasted
        };
    }

    fn next(self, updates: u32) -> History {
        if self.outcome == Outcome::Interrupted || updates == 0 {
            return History::default();
        }
        let mut history = self.auto.unwrap_or_default();
        let delta = match self.outcome {
            Outcome::Saved => 1,
            Outcome::Wasted => -2,
            Outcome::Observe if history.last_updates == 0 => 0,
            Outcome::Observe if history.last_updates == updates => 1,
            Outcome::Observe => -1,
            Outcome::Interrupted => unreachable!(),
        };
        history.credit = (history.credit + delta).clamp(-2, 2);
        history.last_updates = updates;
        history
    }
}

/// The D14 renewal experiment expects at most two updates per quiet stage.
#[cfg(any(test, feature = "d14-timings"))]
const EXTRA_UPDATES: u32 = 8;

#[derive(Clone)]
pub(super) struct Schedule {
    policy: Policy,
    history: [History; TANGENT_SLOTS],
}

// An unconfigured internal cache must stay inert. Only a study can opt in
// after checking overrides that are not recorded in the model stamp.
impl Default for Schedule {
    fn default() -> Self {
        Self::new(Policy::Reference)
    }
}

impl Schedule {
    pub(super) fn refines(&self, system: &System<'_>) -> bool {
        self.policy == Policy::Refine && !system.has_active()
    }

    pub(super) fn verifies(&self, system: &System<'_>) -> bool {
        self.policy == Policy::Verify && !system.has_active()
    }

    pub(super) fn new(policy: Policy) -> Self {
        Self {
            policy,
            history: Default::default(),
        }
    }

    /// Consume history before solving. A failed stage cannot seed a prediction.
    /// Euler shares the trapezoid's factor slot but cannot supply its history.
    pub(super) fn prepare(
        &mut self,
        solver: &mut Newton<'_, '_>,
        context: LinearizationContext,
    ) -> bool {
        if matches!(self.policy, Policy::Reference | Policy::Refine | Policy::Verify) {
            return false;
        }
        let history = std::mem::take(&mut self.history[context.slot]);
        let model = context.model;
        let isothermal = self.policy == Policy::Auto && model.pipe_storage.is_isothermal();
        if solver.options.integrator != Integrator::TrBdf2
            || !(model.pipe_storage == PipeStorage::ThermalRelaxation || isothermal)
            || model.quality
            || model.thermal
            || model.convective_term
            || model.eos != EosModel::Gerg2008
            || model.friction != FrictionLaw::ColebrookWhite
            || !solver.system.tabulated_boxes()
        {
            if self.policy == Policy::Auto {
                self.history = Default::default();
            }
            return false;
        }
        // A cold stage can teach the next stage but never use a stale prediction.
        if self.policy == Policy::Auto {
            let previous = if solver.numeric.is_none() {
                if isothermal {
                    self.history = Default::default();
                }
                History::default()
            } else {
                history
            };
            solver.trial = Trial::adaptive(previous);
            return true;
        }
        if solver.numeric.is_none() {
            return true;
        }
        match self.policy {
            Policy::Reference | Policy::Refine | Policy::Verify | Policy::Auto => unreachable!(),
            Policy::Predict => solver.trial.target = history.last_updates,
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

    pub(super) fn record(&mut self, slot: usize, updates: u32, refactored: bool, trial: Trial) {
        if self.policy == Policy::Auto {
            // Refactoring may replace a shared isothermal tangent. Relearn
            // both ranks, even when only one stage requested the new LU.
            if refactored {
                self.history = Default::default();
            }
            self.history[slot] = trial.next(updates);
            return;
        }
        let history = &mut self.history[slot];
        history.last_updates = updates;
        #[cfg(any(test, feature = "d14-timings"))]
        if self.policy == Policy::Refresh {
            history.excess = if refactored {
                0
            } else {
                history.excess.saturating_add(updates).saturating_sub(2)
            };
        }
    }
}

#[cfg(test)]
mod tests;
