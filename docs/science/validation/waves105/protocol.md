# Resolution of rapid ramps with the main implicit solver

## Inputs and claim before replay

Use the [24 generated cases](../generated78/inputs.jsonl), the
[fork and bridge from 100](../waves100/transfer.jsonl) and two
[reserved networks](reserved.jsonl). Report the latter separately.
The twin supply tests two simultaneous fixed-pressure boundaries.
The wheel tests four independent cycles, a 50 m reach and multiple
return paths. Both reverse their loads. Use 10 s of linear ramps,
horizontal frictionless pipes, ideal isothermal storage at 320 K,
R = 500 J/(kg K), c = 400 m/s, no convection and initial rest at
30 bar absolute. Hold relative Newton tolerance at 1e-8. Use fixed
full TR-BDF2 steps, no adaptive retries, substitutions or event logic.

Let a = 1 − 1/√2, C = c Δt/Δx and z = 2πf Δt. For a resolved
free mode, the [box scheme](../dispersion82/README.md#why-the-scores-change)
has leading phase lag per step

    (4 ((1 − 2a)³ + 2a³) − 1/C²) z³ / 12.

Cancellation would require 1/C ≈ 0.697, outside the strict 1/C < 2a
domain. Halving the cell length alone increases this lag. Halving
both step and cell length at fixed C quarters leading lag per second.
This does not predict second-order peak convergence at ramp corners.

Start with H = 0.99 × 2a × 400/8 m as in [82](../dispersion82/protocol.md).
Use the same global cap on each pipe. Round the cell count up. Assess
the actual partitions with the [existing screen](../../../../back/crates/gazflow-core/src/transient/dispersion.rs)
at 0.25, 0.5, 1 and 2 Hz. Keep the 0.001 s minimum, all knots, a
budget of 1024 cells and 320 steps per solve, and the strict floor.
At 16 Hz with H and 32 Hz with H/2 expect inverse Courant refusals.
Never solve an inadmissible grid.

| Arm | Steps/s | Maximum cell length |
|---|---:|---:|
| A | 8 | H |
| B | 8 | H/2 |
| C | 16 | H/2 |
| D | 16 | H/4 |
| E | 32 | H/4 |

## Decisions and scoring

* Predict that A to C and C to E each strictly reduce the maximum
  absolute pressure, free port flow and inventory errors on every
  case. A tie, increase or unavailable comparison defeats the universal
  claim. Require both reserved cases to show both reductions to claim
  transfer to them. Also count changes at fixed time step (A to B,
  C to D) and fixed mesh (B to C, D to E). Expect higher pressure
  error with space alone and lower with time alone. Record cell-steps
  and numerical factorizations separately from elapsed time.
* Primary comparison on a common 32 Hz clock. Linearly reconstruct
  between solver endpoints. Retain the 8 Hz observations as a secondary
  check. Use the independent [delay solution](../holdout69/acoustics.py)
  with all travel times and forcing knots on the grid. As in
  [100](../waves100/README.md), require every free pressure and port
  flow point error and range overshoot within 5% of its own maximum
  absolute excursion from rest, inventory error at most 1 g, and
  absolute step and signed cumulative mass defects at most 1e-7 kg.
  Check nodal balance within 1e-8 kg/s at every accepted endpoint.
  Keep all failures. For n4 in tree-0-pulse, report the sampled
  minimum, its timing and the interval of disputed low settings.
* On both reserved cases n2 drives the first pressure front at n1
  over 350 m. The 0.5 s ramp begins there at 1.375 s, before any
  reflected wave returns. In [1.25, 2] s use exact before and after
  levels and the [80 crossing rule](../precision80/score.py) on solver
  endpoints. Retain all directed 10%, 50%, 90% brackets and count
  misses of the exact times. Missing or multiple crossings remain
  unresolved. Require interpolated midpoint within 62.5 ms of 1.625 s
  and 10% to 90% width within 125 ms of 400 ms.
* Require all screens and complete traces on E before claiming that
  this final resolution suffices. Numerical verification on these
  linear passive networks cannot validate active devices, nonlinear
  operation, unsampled extrema or field performance.
