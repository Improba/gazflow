# Precision 80 protocol before computation

## Scope and inputs

Repeat the four [tree and nomination pairs](../holdout69/cases.json) from
[69](../holdout69/protocol.md) unchanged over 20 s. Their results are already
known. Reserve one additional loop with a pressure source s, two junctions
j and k and signed injections at a and b. Pipe identifiers below also give
the stored orientation. Use the same linear, frictionless isothermal model,
horizontal pipes, uniform rest at 3 MPa, R = 500 J/(kg K), 320 K and wave
speed 400 m/s. Compare against the independent
[delay recurrence](../holdout69/acoustics.py). No operating measurements,
active devices, discontinuities, convection or heat transport enter this test.

| Pipe | Length (m) | Diameter (m) |
|---|---:|---:|
| sj | 450 | 0.75 |
| ja | 675 | 0.6 |
| jk | 450 | 0.7 |
| ka | 900 | 0.5 |
| kb | 675 | 0.8 |

Interpolate these injections linearly. Pressure stays fixed at s and the
loop runs for 12 seconds. The short reversal at a precedes a slower opposing
ramp at b. The first wave travels 1125 m from a via j to s in 2.8125 s.
The longer path via k first contributes at 5 s.

| Time (s) | a (kg/s) | b (kg/s) |
|---:|---:|---:|
| 0 | 0 | 0 |
| 0.5 | 0 | 0 |
| 1 | -1 | 0 |
| 1.25 | -1 | 0 |
| 1.75 | 0.5 | 0 |
| 2 | 0.5 | 0 |
| 4 | 0.5 | -0.75 |
| 6 | -0.5 | 0.75 |
| 8 | 0 | 0 |
| 12 | 0 | 0 |

## Fixed comparisons

Use fresh stationary departures and fixed TR-BDF2 at the default relative
Newton tolerance of 10⁻⁸. Compare the following five grids per case.
Round each pipe's cell count up. No tuning after observing results.

| Grid | Maximum cell length (m) | Step (ms) | Purpose |
|---|---:|---:|---|
| A | 25 | 125 | Pilot at Courant number 2 |
| B | 12.5 | 125 | Space only from A, time only to C |
| C | 12.5 | 62.5 | Paired refinement from A |
| D | 200/7 | 125 | Less spatial subdivision at fixed step |
| E | 100/7 | 62.5 | Paired refinement from D |

D and E test a hypothesis. The temporal and spatial dispersion of the box
scheme can partly offset one another. A coarser mesh at fixed step could
reduce phase error. Use a Courant number of 1.75 on both trees and 16/9 on
the loop, above the strict inverse CFL floor of 1/(2(1 − 1/√2)).
Require that shortening the step alone from A or D to 62.5 ms fails
before advancing. Keep the floor, all tolerances and the default solver
unchanged. Limit each run to 1024 cells and 320 steps.

Require exact calendars, no step substitutions, finite records, prescribed
nodal balances within 10⁻⁸ kg/s and both step and signed cumulative mass
defects within 10⁻⁷ kg. Retain all failed runs and probes. Check the signs
of ja inlet flow between 5 and 10 s on the trees.

## Metrics

* Score every free nodal pressure, all free pipe end flows including supply
  and total inventory. Compute the exact signals every 31.25 ms. All delays,
  slopes' breakpoints and reflected corners align with this finer calendar.
  Use exact integrals of the piecewise linear external flows for inventory.
  Compare separately at solver endpoints and on this common 31.25 ms grid
  using piecewise linear reconstruction of the numerical output. The second
  error includes output interpolation. It is not a continuous error bound.
  Keep the 5% maximum point error and range overshoot criteria per probe,
  relative to its own maximum exact excursion from rest, and the 0.001 kg
  absolute inventory criterion. Report increases and ties, including for
  the spatial and temporal controls. Do not select a winner by discarding
  failed probes.
* Compare A to C and D to E numerically, without the analytical solution.
  Distinguish shared endpoint gaps from fine-only gaps against the coarse
  chord. Measure separately the fine values outside the range of their own
  two surrounding fine values at pilot dates. This quantifies excursions
  lost by thinning even with perfect sampled agreement. Count probes that
  would miss an exceedance of 5 Pa, 0.001 kg/s or 0.001 kg on shared dates
  alone. These are diagnostics, with no change to the verdicts of 68 or 69.
* At s on the loop test the first rising supply front over [3, 3.875] s
  and the following falling front over [3.875, 4.875] s. Use exact levels
  at the ends of each window. Check unique crossings in the expected
  direction at 10%, 50%, 90% of each change. Retain missing or ambiguous
  crossings as unresolved. Record crossing brackets and interpolated
  times. Keep the 62.5 ms midpoint and 125 ms width error limits of 69,
  here relative to exact midpoints 3.5625 and 4.3125 s and width 0.4 s.
  Report misses of each bracket separately from the interpolation errors.
  A correct first arrival does not establish accuracy after reflections.
