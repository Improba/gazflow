# A posteriori checks of spatial and temporal resolution

[RefinementStudy::posterior](../../../back/crates/gazflow-core/src/transient/adaptation/posterior.rs)
compares the same candidate against two pilot runs and two reserved, finer
runs. Its evidence is **numerical agreement at sampled instants** within a
single model and solver. The [analytical tests](../validation/holdout69/protocol.md)
address a separate question.

## Five independent replays

Declare the study and absolute thresholds for pressure (Pa), mass flow
(kg/s) and total pipe inventory (kg) before running the comparison. The
positive cell and accepted-step budgets in `PosteriorPolicy` apply separately
to every run. Write `N` for the supplied cell counts, including any explicit
per-pipe refinement, and `h` for the supplied time ceilings.

| Run | Inertial pipe cells | Time ceilings |
|---|---:|---:|
| Spatial pilot | N | h/2 |
| Temporal pilot | 2N | h |
| Candidate | 2N | h/2 |
| Spatial control | 4N | h/2 |
| Temporal control | 2N | h/4 |

The time divisor applies to the global and local ceilings, startup proposal
and post-jump ceiling. Physical dates and interval lengths stay fixed.
Single-cell pipes with algebraic momentum retain one cell. Parcel grouping,
constitutive laws, boundary schedules, initialisation procedure, solver
tolerances and minimum steps are common to the five runs. Each starts from
a new steady solve on its own grid, on the left of the first command.
A change in initial inventory is part of the spatial comparison. No run
uses states or correction history from another one.

An error returned by the method means that the candidate or its inputs
failed. In a completed report, inspect both axes. If a pilot or control fails,
its original [replay stop](adaptation57.md) remains in that axis alongside
the results of the other attempts. A missing run precludes a positive verdict.
The implementation keeps all accepted samples in memory, even when the
study normally retains only requested output dates. Size both budgets
accordingly.

## Comparability and coverage

* For space, the entire accepted time sequence and integrators must match.
  A purely algebraic grid gives no spatial comparison.
* For time, every interval on one level must contain at least one internal
  endpoint on the next and end at exactly the same instant. This applies to
  both pairs, including quiet periods. Halving a nominal ceiling may leave
  some intervals unchanged or move a stop. Either case makes the comparison
  unresolved.
* Require complete histories and matching active modes at shared dates.
  An intervening mode change, different station switch intervals, different
  firing or action times, or unresolved event monitoring prevents a decision.
  The original event records remain in each run. There is no interpolation
  across switches.
* Compare the initial state and **every accepted pilot endpoint** on each
  axis. The two gaps on that axis use identical observations. A temporal
  comparison does not assess an extremum visible only between pilot dates.
  The temporal and spatial time sets may differ. The report counts accepted
  pilot endpoints separately from the initial state.

## Absolute differences and local marks

At each observed location and time let `a`, `b`, `c` be the pilot, candidate
and control values. Evaluate `d1 = b - a` and `d2 = c - b`. Report the
maxima of their absolute values separately for all nodal pressures, all
element inlet and pipe outlet flows in stored orientation, and total pipe
inventory. The following rules hold independently on each axis.

1. Missing or nonfinite data make the comparison unresolved. A reversal of
   sign between two nonzero increments or a nonzero second gap with
   `|d2| >= |d1|` also makes it unresolved. Count these cases point by point,
   including very small differences. Roundoff can therefore prevent a
   conclusion. Two identical zero gaps indicate sampled agreement only.
2. Otherwise, a control maximum strictly greater than its absolute threshold
   yields `above_tolerance`. Equality is accepted. All other comparable
   cases yield `within_tolerance`. An unresolved axis takes precedence
   in the overall verdict. Even then the available maxima remain visible.
3. Spatial pilot gaps exceeding the thresholds mark inertial pipes carrying
   a discrepant flow or incident to a discrepant pressure. The global
   inventory has no unique attribution to a pipe. Temporal pilot gaps
   exceeding any threshold mark the preceding pilot interval for half its
   duration as a step ceiling. Adjacent marks with identical ceilings merge,
   following the same rule as `pressure_refinement`. These marks use only
   `d1`. They propose locations for a fresh study, with its own feasibility
   check, budgets and independent controls. No local proposal inherits
   the five-run verdict.

This procedure supplies no estimate of the exact solution, convergence
order, combined space-time error, physical operating margin or accuracy
against field measurements. It does not assess thermal or constituent
profiles, refine parcel classes or transfer states between grids.
The [earlier indicator-based algorithm](adaptation57.md) and the standard
solver settings are unchanged.

## Reproduction

Run from the repository root with the backend image available.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test transient_refinement68 -- --nocapture
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --lib transient::adaptation::posterior
```

The [synthetic regression](../../../back/crates/gazflow-core/tests/transient_refinement68.rs)
uses a horizontal frictionless ideal gas pipe at 320 K and 3 MPa initial
pressure. The demand rises linearly from zero to 2 kg/s over four seconds
and stays there until 8 s. The test also covers constant rest, a short
algebraic pipe, missing controls and the inverse Courant floor.

## Results on the 2 km pipe

With implicit Euler, the candidate uses 16 cells and 0.5 s steps. The
absolute comparison thresholds are 5 Pa, 0.001 kg/s and 0.001 kg.
At rest both axes pass. The ramp gives the following maximum absolute
differences from the candidate, including the initial state.

| Pair | Accepted pilot endpoints | Pressure (Pa) | Mass flow (kg/s) | Inventory (kg) |
|---|---:|---:|---:|---:|
| Spatial pilot, 8 cells | 16 | 10.321874 | 0.023005 | 0.030680 |
| Spatial control, 32 cells | 16 | 2.475638 | 0.005723 | 0.007631 |
| Temporal pilot, 1 s | 8 | 195.044602 | 0.245019 | 0.932395 |
| Temporal control, 0.25 s | 8 | 110.427776 | 0.181555 | 0.575272 |

Pressure alone clears the spatial threshold. Both mass flow and inventory
exceed theirs, so the spatial verdict is `above_tolerance`. On the time
axis the three maxima decrease, yet one inventory observation fails the
contraction test. The temporal and overall verdicts remain `unresolved`.
The pilot pairs mark the single pipe and the entire 8 s interval.

With an initial ceiling of 0.5 s the candidate still runs, but the spatial
pilot and temporal control violate their respective inverse Courant floors.
On the 80 m algebraic pipe with an 8 s ceiling, the 4 s schedule stops
leave the candidate and temporal pilot on the same partition. Both tests
return `unresolved`. In a separate valve test, a requested 0.01 s pressure
crossing bracket is unattainable. Even with the command deferred beyond
the horizon, both verdicts remain unresolved.

The [four reserved cases](../validation/holdout69/README.md#refinement-and-counterexamples)
exercise this method on branching trees and signed nominations. An independent
scorer recomputes the gaps and contraction counts from archived trajectories.
Both axes remain unresolved in all four cases.
