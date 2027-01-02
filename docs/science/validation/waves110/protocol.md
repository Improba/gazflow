# Planning a fixed TR-BDF2 grid under a cell-step budget

## Before replay

Use the [105 protocol](../waves105/protocol.md) unchanged for physics,
solver settings, forcing duration and numerical limits. Test the 24
[generated cases](../generated78/inputs.jsonl), [fork and bridge](../waves100/transfer.jsonl)
as regressions and two [reserved cases](reserved.jsonl) separately.
The original [twin and wheel failures](../waves105/README.md#reserved-evaluation-failed)
stand. The new cases have different geometries and loads. Delta has
three pressure supplies feeding a triangular circuit. Bowtie joins two
cycles at a vertex and contains a 25 m link. Both reverse their loads,
use knot intervals that are powers of two in seconds, and initially
excite n1 via a 350 m pipe from n2 only.

For a fixed step h, the [leading lag](../dispersion82/README.md#why-the-scores-change)
decreases with cell length up to the strict inverse Courant limit.
Try one cap (2 − √2) c h / (1 + 10⁻⁶) for each of 8, 16, 32 and 64
steps per second. This small clearance assumes **constant** c = 400 m/s.
Use actual uniform partitions rounded up per pipe. Screen all knots
and modes at 0.25, 0.5, 1 and 2 Hz, including the reciprocal of the
0.5 s pulse ramp duration. Keep the 0.001 s minimum step, 320 steps
and 1024 cells at most. Retain the 64 Hz refusal. Reject a candidate
also when its steps times total cells exceeds the supplied budget.
Minimize the worst sampled complex logarithmic error rate, breaking
ties by fewer cell-steps then candidate order. Verify independently by
complex arithmetic. This finite search gives no global optimality or
network error bound.

## Comparisons and decisions

* Replay C, D and E exactly as in 105. Plan P at the cost ceiling of D
  for each case and Q at that of E. The ceilings precede the solves.
  Check the mesh, calendar, selections, refusals, actual cell-steps
  and numerical factorizations. A cell-step count is a work proxy.
* Primary prediction against D, which has twice the spatial resolution
  of C at the same time step before rounding. P uses strictly fewer
  cell-steps and reduces **each** case maximum absolute pressure, free
  port flow and inventory error on the 32 Hz clock. A tie, increase,
  invalid or incomplete comparison defeats the universal claim. Require
  both reserved cases to meet these conditions to claim transfer.
* Compare P with C and Q with E separately to test the incremental
  benefit over the direct near-floor choice. Expect limited savings
  and possible identical partitions. Report decreases, ties, increases,
  lost and gained strict passes. No assumption of better errors here.
* Use the [independent delay solution](../holdout69/acoustics.py) at
  32 Hz. Interpolate solver endpoints linearly. All knots and delays
  align on this clock. No 8 Hz reference for the 25 m delay. Require
  exact imposed pressures, nodal residuals within 1e-8 kg/s, absolute
  step and signed cumulative mass defects within 1e-7 kg. Apply the 105
  limits of 5% of each signal's own exact excursion to both point and
  range errors and 1 g to inventory. Record the n4 low setting interval
  and timing on tree-0-pulse. For each new case use the 105 n1 front
  window [1.25, 2] s, 1.625 s midpoint, 400 ms width, crossing brackets,
  misses and unresolved rule on accepted endpoints. Keep 62.5 ms phase
  and 125 ms width limits. Require all checks to call a case resolved.
  Preserve every rejection or unavailable comparison. Accuracy gains
  alone cannot establish resolution, active switching or field validity.
