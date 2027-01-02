# Pressure fronts across the 21-cell threshold

[Protocol frozen at `a2ceb7af`](protocol.md) ·
[Model and scope](../../model/07-numerics.md#optional-acoustic-front-diagnostic) ·
[Diagnostic](../../../../back/crates/gazflow-core/src/transient/step_control/front.rs) ·
[Experiment](../../../../back/crates/gazflow-core/src/transient/step_control/front90.rs) ·
[Independent checks](evaluate.py)

## Decision

**Keep the production controller.** The forecast removes the abrupt change
in restart duration between 20 and 21 cells here. Neither experimental
policy meets all predeclared targets, and neither does production. All
167 resolved widths exceed 125 ms and all 168 diffusion integrals exceed
31.25 ms. One flow width remains unresolved. The [sampling control](#sampling-control)
shows that 126 of 168 signals cannot meet the joint targets on their
accepted calendars. Every resolved simulated front is also wider than
the exact step reconstructed on the same calendar. This analytical
experiment supplies no field measurement or industrial qualification.

## What the forecast measures

For a uniform pipe the two scalar acoustic waves travel in opposite
directions. The diagnostic estimates range excursions after **one** free
TR-BDF2 step. It uses two implicit Euler recurrences per direction and
combines their results algebraically. The sweeps require constant extra
memory and work proportional to the number of cells. No special treatment
applies at 21 cells. Even for a single cell, the algebra gives a prediction
under the stated boundary assumptions. It does not imply spatial resolution.

Use matching arrays of `PipePointState` in the same orientation. The first
argument is the current profile, the second is the last one before the jump.
Here the nominal step is 312.5 ms, the cell length 62.5 m and the speed
√150000 m/s.

```rust
use gazflow_core::transient::{PipePointState, front};

fn forecast(now: &[PipePointState], before: &[PipePointState])
    -> Result<front::Forecast, front::Refusal>
{
    front::Screen {
        diameter_m: 0.5,
        cell_m: 62.5,
        speed_m_s: 150_000_f64.sqrt(),
        step_s: 0.3125,
    }.assess(now, before)
}
```

Check the underlying model before use. The API can check array sizes and
numerical inputs. It cannot verify the caller's geometry, wave impedance,
pre-jump equilibrium or boundary assumptions. A prescribed pressure fixes
the sum of two characteristics. Holding the incoming characteristic fixed
is only a free-wave approximation when the outgoing wave changes. The
forecast cannot be carried across another command, reflection or junction,
or used to certify a nonlinear, thermal, adaptive or active network.

Only the offline Rust test can use `at_risk()` to continue Euler steps.
Full uses ordinary step growth. Split limits that request to half the
study ceiling. The latter is reassessed at each accepted step. All three
methods use the actual controller, stage solves, calendar and strict floors.
The public diagnostic has no effect on production results.

## The threshold at a fixed cell length

Grid A varies the length of the pipe, keeping 62.5 m cells, a 312.5 ms
ceiling and a pressure probe 500 m from the excitation. The exact incident
wave is identical there until reflection. The table gives pressure results
for the two adjacent geometries. Positive delays mean late arrivals.

| Cells | Policy | Euler steps | Overshoot | Delay (ms) | Width (ms) | Precursor |
|---:|---|---:|---:|---:|---:|---:|
| 20 | production | 1 | 10.259% | 48.15 | 501.73 | 8.55% |
| 21 | production | 4 | 2.634% | 90.13 | 1254.87 | 30.59% |
| 20 | full | 2 | 4.752% | 77.43 | 863.43 | 22.15% |
| 21 | full | 2 | 4.751% | 77.43 | 863.43 | 22.15% |
| 20 | split | 2 | 7.424% | 43.55 | 654.91 | 29.05% |
| 21 | split | 2 | 7.424% | 43.55 | 654.91 | 29.05% |

At 20 cells the first Euler step takes 156.25 ms. The nominal-step
forecast predicts a 9.03% excursion. A second Euler step of 312.5 ms
reduces the forecast to 1.85%, while a second step of 156.25 ms reduces
it to 3.08%. Both release the restart. The split policy then takes a
275.48 ms TR-BDF2 step at its floor with margin. The subsequent 7.424%
peak illustrates why a one-step nominal forecast cannot bound the
eventual probe maximum.

## Independent refinements and reserved direction

B halves the cell length from A at fixed ceiling. C halves the ceiling
from B. D halves the ceiling from A at unchanged spacing. The reserved
family sends a negative step in the opposite direction over 18 to 120
cells. Each row gives the worst result across seven lengths and both
pressure and flow. Each maximum can come from a different probe.
Diffusion denotes the time integral of the saturated transition function
in the [protocol](protocol.md), in ms. Stages are totals for seven runs.
The accepted endpoints used for peaks can differ between methods.

| Grid | Policy | Overshoot (%) | Delay (ms) | Width (ms) | Diffusion (ms) | Precursor (%) | Stages |
|---|---|---:|---:|---:|---:|---:|---:|
| A | production | 10.26 | 93.65 | 1335.98 | 292.73 | 30.59 | 269 |
| A | full | 5.35 | 77.44 | 863.44 | 210.37 | 22.15 | 280 |
| A | split | 7.42 | 43.55 | 654.91 | 145.25 | 29.05 | 294 |
| B | production | 13.81 | 97.84 | 1349.01 | 328.43 | 30.60 | 263 |
| B | full | 8.51 | 90.91 | 902.66 | 231.10 | 22.84 | 280 |
| B | split | 7.22 | 59.24 | 772.27 | 180.79 | 36.20 | 287 |
| C | production | 7.95 | 47.64 | 1136.93 | 246.28 | 36.76 | 496 |
| C | full | 6.32 | 43.97 | 474.61 | 111.41 | 24.12 | 560 |
| C | split | 6.78 | 33.81 | 409.40 | 91.72 | 36.65 | 560 |
| Reserved | production | 10.26 | 74.92 | 1269.01 | 277.46 | 30.59 | 239 |
| Reserved | full | 4.76 | 61.96 | 690.77 | 160.92 | 22.15 | 280 |
| Reserved | split | 7.42 | 34.84 | 523.93 | 113.93 | 29.05 | 294 |

* A to B increases all 42 absolute midpoint errors. B to C lowers all
  42 and all 41 comparable widths. In C the 100 ms study minimum limits
  the split request of 78.125 ms. Against A, C reduces all 42 midpoint
  errors but increases every precursor. The ceiling is controlled during
  refinement. Restart durations, actual accepted times and Courant
  numbers need not stay fixed. These comparisons do not give an order of
  convergence for a discontinuity.
* Among the 42 known signals per policy the 5% overshoot limit fails on
  7 production, 29 full and 42 split signals. The 62.5 ms midpoint limit
  fails on 24, 28 and zero respectively. Full and split each reduce
  overshoot for 6 signals and increase it for 36 versus production.
  Both reduce width for 37 and increase it for 4, with one unavailable
  comparison. No ties occur on these metrics.
* On the 14 reserved signals full meets both peak and midpoint targets.
  Compared with production its overshoot falls for 4 and rises for 10.
  Split meets every midpoint target but misses all 14 overshoot limits.
  Both alternatives reduce 10 widths and increase 4. Lower worst-case
  overshoot can coexist with more individually degraded signals.
* No signal goes below its normalized initial level. Of 504 crossing
  targets, 327 unique brackets miss the exact arrival. On grid B, n = 19
  (38 actual cells), the production flow crosses 90% upward in
  [2.96875, 3.28125] s and downward in [5.15625, 5.46875] s. Its width
  is unresolved. The midpoint is unique. At 5.46875 s normalized
  pressure and flow are 1.138149 and 0.861561. Their half-sum gives
  0.999855 for the outgoing wave from the source. Their half-difference
  gives 0.138294 for the returning wave, which should be zero until
  about 6.091 s. Here the large pressure excess comes almost entirely
  from the numerical precursor of the reflection.

## Sampling control

This retrospective check leaves the frozen protocol and verdicts intact.
For each completed run, sample the exact unit step at the accepted times
and apply the same linear reconstruction to both normalized signals.
Only the calendar comes from the simulation. The exact arrival lies
strictly between consecutive times a and b in every run. With h = b − a,
the reconstructed step has width 0.8h, diffusion h/6 and midpoint
error (a + b)/2 minus the exact arrival time.

| Grid | h (ms) | Exact step width (ms) | Exact step diffusion (ms) | Joint width bound (ms) | Joint diffusion bound (ms) | Exact step passes |
|---|---:|---:|---:|---:|---:|---:|
| A and B | 312.50 | 250 | 52.08 | 227.27 | 44.70 | 0/84 |
| C | 156.25 | 125 | 26.04 | 113.64 | 22.35 | 42/42 |
| Reserved | 250.00 | 200 | 41.67 | 181.82 | 35.76 | 0/42 |

The **joint lower bounds** apply to any trace satisfying the excursion
and crossing requirements. All three rising brackets must contain the
exact arrival, so they must share the segment [a, b]. Its endpoints lie
in [−0.05, 0.1] and [0.9, 1.05]. The slope is at most 1.1/h. Width is
therefore at least 0.8h/1.1. The integral of u(1 − u) from 0.1 to 0.9
is 59/375, giving diffusion of at least (h/1.1) × 59/375.
Both bounds exceed the budgets on A, B and Reserved.

The same endpoint ranges put the midpoint between a + 8h/19 and
a + 11h/19. On B with split steps this implies at least 90.58 ms
absolute error if the other crossing and excursion checks pass. The
sampled exact step is 115.26 ms late there. Across all grids, 64 of
168 simulated midpoints are closer to the arrival than the sampled
exact midpoint. Interpolation and propagation errors can cancel, so
these delays cannot isolate a physical phase error.

**What the simulations add.** Compared with the sampled step, all 167
resolved widths are larger by at least 201.38 ms and all 168 diffusion
integrals by at least 55.13 ms. All 42 signals on C fail both budgets
even though the sampled step passes. The exact samples have no overshoot,
precursor, ambiguous crossing or bracket miss. The corresponding simulated
departures therefore require changes in the endpoint values. The control
does not separate the effects of the mesh, time integrator and restart.

## Software and conservation checks

All 21 D trials stop before advancing. The 156.25 ms ceiling lies below
the full TR-BDF2 floor of about 275.48 ms. The other 84 trials complete
with 2,205 accepted steps, 4,102 implicit stages and no rejections or
reductions. All clear the strict stage floor. At 60 and 120 cells in
the reserved family, production takes 17 Euler steps without resuming
TR-BDF2 by 5 s. These two runs fail the return check. None reaches the
64-step cap.

Maximum absolute differences from the independent discrete recurrence
are 9.43 × 10⁻⁵ Pa and 3.93 × 10⁻⁸ kg/s or less. Absolute step and
cumulative mass defects stay below 3.33 × 10⁻¹¹ kg and 1.98 × 10⁻¹⁰ kg.
The direct trapezoidal and BDF recurrence reproduces every experimental
restart decision. The [archived endpoint records](trace.log.gz) retain
all 105 trials, including floor refusals.

## Reproduction

From the repository root, with the backend Docker image available, run

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --lib transient::step_control::front -- --include-ignored --nocapture --test-threads=1 > /tmp/front90.log
python3 -B docs/science/validation/front90/test_evaluate.py
python3 -B docs/science/validation/front90/evaluate.py docs/science/validation/front90/trace.log.gz > /tmp/front90-archive.json
python3 -B docs/science/validation/front90/evaluate.py /tmp/front90.log > /tmp/front90.json
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test transient_restart --test transient_acoustics
```

The log records every accepted time, probe pressure and signed mass flow,
source pressure, stage floor, method, step and cumulative mass defects.
The scorer reconstructs the prescribed excitation independently. It uses
the [B14 characteristic recurrence](../transient/b14/check_regularity.py)
with **both** physical boundary conditions for the software comparison.
It separately recomputes the experimental decisions by trapezoidal and
BDF stages with frozen inflow. Physical accuracy uses only the analytical
incident step, with no numerical solution as a reference.

The report includes the maximum normalized excursion forecasts after
each experimental Euler step. For each probe, `brackets` lists the 10%,
50% and 90% crossings, each with start, end, interpolated time and a
rising flag. Each `comparisons` vector counts decreases, ties, increases
and unavailable pairs on absolute values. Single-grid names compare
against production. Two-grid names compare the latter grid to the former
under the same policy.

Each completed trial also records `sampling.exact_step` and
`sampling.joint_lower_bounds` in seconds for time quantities. The bounds
are null if arrival coincides with a sample, since adjacent brackets
can then share that endpoint. The exact step takes its new value at arrival.
