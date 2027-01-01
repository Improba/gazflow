# Transient step controller

Transient series simulations enter [`integrate_inner`](../../back/crates/gazflow-core/src/transient/step_control.rs).
The outer loop advances one accepted interval. Within it, `Controller::solve`
can try several endpoints from the same origin. A successful hydraulic solve
may still require a shorter interval to resolve an event.

The [numerical model](../science/model/07-numerics.md) defines the scheme.
The [refinement guide](refinement71.md) describes the user controls.

## Where each decision lives

| Module | Responsibility |
| --- | --- |
| [setup](../../back/crates/gazflow-core/src/transient/step_control/setup.rs) | Check duration and knots, then construct the transport boundary. After the initial equilibrium check, validate step settings, scheduled injections and event declarations. Prepare the steppers and output grid. |
| [calendar](../../back/crates/gazflow-core/src/transient/step_control/calendar.rs) | Start an interval at the last accepted time. Apply breaks, jumps, step windows and event brackets. Choose the integrator and fit each trial with the current floor and a reserve for the next step. |
| [sizing](../../back/crates/gazflow-core/src/transient/step_control/sizing.rs) | Fit the remaining time, round the endpoint, verify that a retry really ends earlier and compute error-based resizing. |
| [trial](../../back/crates/gazflow-core/src/transient/step_control/trial.rs) and [error](../../back/crates/gazflow-core/src/transient/step_control/error.rs) | Advance implicit stages, check station laws and modes, estimate local error and collect interior event witnesses. The error module also tests front steepness. |
| [attempts](../../back/crates/gazflow-core/src/transient/step_control/attempts.rs) | Drain inverse-CFL refusals, handle retries, invalidate incompatible factors and derivatives, and report a terminal failure with its interval where applicable. |
| [conditional](../../back/crates/gazflow-core/src/transient/step_control/conditional.rs) | Refine crossings, record unresolved observations, manage arming and queue delayed commands. Rebuild the active schedule from the original schedule and all queued commands. |
| [acceptance](../../back/crates/gazflow-core/src/transient/step_control/acceptance.rs) | Propose the next duration, record station changes and Euler smoothing, then prepare the sample. After observation, update retained samples, counts and time. |
| [checkpoints](../../back/crates/gazflow-core/src/transient/step_control/checkpoints.rs) | Under `c12-prefix`, restore a verified prefix or single hydraulic snapshot and check eligibility for capture. |

## State and ordering invariants

- **Run.** The controller owns the active schedule, solver caches, event state and restart history. The caller retains the samples separately so the solver can borrow the last accepted state. A discarded mode change contributes at most a time horizon. Each subsequent Euler step solves its own active equations.
- **Interval.** The origin, initial floor, stop and ceiling stay fixed across retries. The station override applies only at the endpoint where it was decided. Moving that endpoint restores the origin's override. A higher thermal stage floor can constrain retries from this origin only.
- **Candidate.** Fit a fresh duration on every attempt. Keep the physical minimum distinct from the ratio-constrained minimum and the following step's reserve. Preserve both the fitted duration and the rounded endpoint. Event timing uses the difference between endpoint times, while the next duration proposal uses the fitted duration.
- **Counters.** Implicit stages include failed and repeated trials. Mode changes, rejected error estimates and retried Newton failures increment the rejection count. A station redo, an event subdivision or a successful inverse-CFL retry request alone leaves it unchanged.
- **Events.** Try the earliest interior witness before bisecting endpoint crossings. All simultaneous triggers read the same state. Record trigger time, bracket, tolerance status and action time before applying commands in declaration order at equal action times. Retain evidence of unresolved intervals.
- **Publication.** Clear the internal stage state before calling the observer. The observer sees the preceding state, the accepted sample and its diagnostics, even off the requested output grid. Cancellation returns `Ok(None)` before retention, checkpoint capture or schedule replacement. A later error preserves diagnostics for the attempted prefix. Compact posterior replay keeps only the latest sample after observation and leaves the hydraulic detail grid unchanged.
- **Replay.** A verified C12 history replays observations in order. A [stock snapshot](../../back/crates/gazflow-core/src/transient/step_control/stock.rs) restores counters, diagnostics and the last sample, then visits only newly solved steps. Capture precedes any schedule rebuild. Each path has its own eligibility checks.

## Regression checks

The [frozen trajectories](../../back/crates/gazflow-core/tests/transient_reference.rs)
check numerical reproducibility. The [event cases](../../back/crates/gazflow-core/tests/transient_events.rs)
exercise simultaneous commands, delayed actions, missing observations and
unresolved witnesses. The [observer test](../../back/crates/gazflow-core/src/transient/step_control/tests/observation.rs)
stops at a trigger between output times and checks its scheduled action.
The [station cases](../../back/crates/gazflow-core/tests/transient_station_closure.rs)
check closure and reopening. These are software regression checks. Field
validation requires independent measurements.
