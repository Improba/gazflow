# Resolution and sampling of rapid manoeuvres

[Protocol frozen at `920ac585`](protocol.md) · [New loop](loop.json) ·
[Rust experiment](../../../../back/crates/gazflow-core/tests/transient_precision80.rs) ·
[Independent scorer](score.py)

## What is measured

The [earlier numerical comparison](../../model/refinement68.md) samples
the pilot calendar. A pressure peak can be invisible there. Given two
independently solved histories of one study, the optional
[`NestedReplays` diagnostic](../../../../back/crates/gazflow-core/src/transient/precision.rs)
checks every fine step end. It keeps three signed differences at their
first absolute maximum, separately for each projected quantity.

* **Shared** compares the two solutions at departure and all pilot dates.
* **Interior** compares each additional fine observation to a straight
  line through the surrounding pilot values. Both numerical resolution
  and interpolation contribute. A difference on a monotone curve need
  not signal a peak.
* **Excursion** uses the fine solution alone. It records how far each
  additional observation falls below or rises above the range of its
  immediate neighbours on the pilot calendar. This measures the effect
  of discarding observations, even if the two solves agree at every
  retained point.

For example, after a fresh pilot and a separate finer solve,

```rust
use gazflow_core::transient::precision::NestedReplays;

let pair = NestedReplays::new(&schedule, &pilot, &fine)?;
let pressure = pair.probe(|s| s.pressure_pa_abs.get("j").copied())?;
let inventory = pair.probe(|s| s.linepack_kg(&network))?;
```

The caller must supply the same network, physical settings, commands,
initialisation and probe locations. The method checks the model options,
solver settings except the step ceiling, pipe identifiers, full retention
and strict nesting. Every pilot interval must have a fine interior sample
and matching endpoint. Use continuous signals. Conditional events, known
command jumps, mode changes and integrator changes preclude comparison.
An unobserved peak between two fine steps can still escape detection.
Neither this diagnostic nor the analytical comparisons below modify
production defaults or the previous numerical verdicts.

## Analytical accuracy

The [complete report](results.json) covers all 25 solves. Ten further
attempts, shortening the step alone from A or D, hit the inverse Courant
floor before advancing. The cases combine the four previously studied
[tree and nomination pairs](../holdout69/README.md) with one new loop.
All use isothermal, frictionless linear acoustics. Only the loop was new
at registration. This is a comparison with an analytical model, without
measurements from an operating network.

**All five inventories still exceed the 1 g limit on every grid.**
The maximum signed balance defect in absolute value is 2.30 × 10⁻¹² kg
or less per step and 1.26 × 10⁻¹¹ kg or less cumulatively. Nodal continuity
errors are below 9 × 10⁻¹⁶ kg/s. Conservation of the computed mass does
not establish agreement with the analytical inventory.

Each comparison below uses the same 32 Hz calendar. The 55 signals
comprise every free pressure and free pipe end flow across all cases.
At a on the loop both incident flows are free because only their sum
is prescribed. Count improvements by strict reduction of each signal's
maximum absolute error. All other comparisons increased, with no ties.
Using only each run's own endpoints gives the same counts and exceptions.

| Change | Reduced errors out of 55 | Reduced inventory errors out of 5 | Exceptions |
|---|---:|---:|---|
| A to B, twice the cells at 125 ms | 1 | 0 | Only cascade swing `jk.k` improves |
| B to C, halve the step at 12.5 m | 54 | 5 | Cascade swing `jk.k` |
| A to C, halve both increments | 53 | 5 | Cascade swing `jk.k`, `kb.k` |
| A to D, fewer cells at 125 ms | 53 | 5 | Cascade swing `jk.k`, `kb.k` |
| C to E, fewer cells at 62.5 ms | 52 | 5 | Star pulse `ja.j`, loop `ja.j`, `kb.k` |
| D to E, halve both increments | 55 | 5 | None |

D and E use Courant numbers 1.75 on the trees and 16/9 on the loop.
A and C use 2. The benefit of fewer cells at fixed time step is consistent
with partial cancellation of spatial and temporal dispersion. These
observations do not establish an optimum or justify reducing the safety
margin on nonlinear networks. The chosen steps are feasible here because
the wave speed is constant and breakpoints align.

The following maxima compare C and E on the common 32 Hz calendar.
Relative error uses each probe's own exact excursion from rest. The
listed failures concern the 5% point error criterion, excluding inventory.

| Case | Pressure C / E (Pa) | Flow C / E (kg/s) | Inventory C / E (g) | Largest relative error C / E | Failed signals C / E |
|---|---:|---:|---:|---:|---:|
| Star swing | 70.00 / 62.05 | 0.06309 / 0.05537 | 6.626 / 5.030 | 3.21% / 2.54% | 0 / 0 |
| Cascade swing | 62.17 / 49.61 | 0.05769 / 0.04659 | 5.295 / 4.074 | 2.46% / 1.95% | 0 / 0 |
| Star pulse | 598.48 / 517.72 | 0.44018 / 0.36686 | 37.585 / 27.656 | 11.87% / 10.07% | 9 / 9 |
| Cascade pulse | 310.88 / 295.80 | 0.38649 / 0.35746 | 38.634 / 29.519 | 16.03% / 15.25% | 10 / 9 |
| Loop | 95.90 / 94.81 | 0.06715 / 0.06226 | 10.469 / 8.241 | 6.45% / 6.07% | 8 / 4 |

The only overshoot beyond 5% is 7.24% at b on the star pulse with B.
On E, 22 of 55 point errors exceed 5%, including all nine star pulse
signals and the four loop flows `ja.a`, `ka.a`, `sj.j`, `sj.s`.
All failed probes by grid are retained in the report.

## What the pilot calendar misses

Over 55 local signals and five inventories, the interior discrepancy
exceeds the shared maximum 29 times for A versus C and 34 times for D
versus E. No probe crosses a numerical threshold solely because of these
additional observations. The [synthetic regression](../../../../back/crates/gazflow-core/tests/transient_precision80.rs)
demonstrates a missed 12 Pa peak or trough with zero shared gap.

Thinning C to the pilot calendar loses a pressure dip of 80.14 Pa at b
on the star pulse at 15.1875 s. Thinning E loses a supply flow peak of
0.12854 kg/s at 13.5625 s and an inventory dip of 7.204 g at 13.0625 s
in that case. These are excursions within one numerical solution.
Separately, the loop inventory error against the analytical solution on E
is 7.298 g at solver endpoints and 8.241 g when linear interpolation
is included. The two comparisons answer different questions.

## First two supply fronts on the loop

All 30 directed crossings were unique and their brackets included the
exact dates. Positive midpoint errors indicate late arrival. Positive
width errors indicate a wider 10% to 90% front than the exact 400 ms.
The midpoint and width limits are 62.5 and 125 ms, respectively.

| Grid | Bracket (ms) | Midpoint error, rise / fall (ms) | Width error, rise / fall (ms) |
|---|---:|---:|---:|
| A | 125 | 19.53 / 16.51 | 47.83 / 24.20 |
| B | 125 | 36.81 / 30.53 | 84.74 / 31.02 |
| C | 62.5 | −2.50 / −2.26 | 9.18 / 15.66 |
| D | 125 | 13.13 / 11.58 | 37.29 / 24.37 |
| E | 62.5 | −3.17 / −3.30 | 4.00 / 7.16 |

E narrows the width errors relative to C but increases both absolute
midpoint errors. The small interpolated biases do not narrow the
brackets or qualify later reflections, active switching, mixture
transport or industrial operation.

## Reproduction

Run at repository root with the backend Docker image available.

```sh
docker compose run --rm --no-deps -T back cargo test --locked -p gazflow-core --test transient_precision80
docker compose run --rm --no-deps -T back cargo test --locked --profile validation -p gazflow-core --test transient_precision80 -- --ignored --nocapture > /tmp/precision80.log
python3 -B docs/science/validation/precision80/test_score.py
python3 -B docs/science/validation/precision80/score.py /tmp/precision80.log > /tmp/precision80.json
```

The scorer recomputes all numerical peak times and signed differences
from the emitted trajectories. It checks every node balance and computes
exact signals by the [independent delay model](../holdout69/acoustics.py)
at 32 Hz. In the JSON report `accepted` covers the actual solver endpoints
including departure and `dense` covers the common 32 Hz calendar with
linear interpolation of numerical output. Their difference measures the
change in the observed maximum when sampling support changes. Neither
calendar provides a continuous error bound. Pressure errors are in Pa,
flow in kg/s, total inventory in kg and times in seconds. Relative errors
and overshoots are fractions. A flow label such as `ja.a` names a pipe and
the observation end, with flow signed along the stored orientation.
