# Work package 69 protocol before computation

## Reserved inputs

Cross both new trees with both new nominations. Keep all four results.
Do not use these cases for parameter selection. Compare the core solver
with an independent analytical solution and assess numerical convergence
separately. These synthetic tests provide no instrumented network data.

Start at rest at 3 MPa absolute throughout. As in the
[work package 66 protocol](../transient/independant66/protocole.en.md),
use horizontal pipes, ideal gas with R = 500 J/(kg K), 320 K,
isothermal storage, no convection and no friction. The wave speed is
400 m/s. Hold pressure fixed at s. The table gives length and diameter
in metres for each pipe oriented from the first to the second node.
Letters j and k denote junctions with no external flow.

| Tree | sj | ja | jb | jc | jk | kb | kc |
|---|---|---|---|---|---|---|---|
| Star | 800, 0.9 | 1600, 0.7 | 1200, 0.5 | 1000, 0.8 | absent | absent | absent |
| Cascade | 1200, 0.8 | 1600, 0.6 | absent | absent | 600, 0.7 | 800, 0.6 | 1000, 0.5 |

Use the following piecewise linear **injections** at (a, b, c) in kg/s.
Negative values are withdrawals. Both nominations reverse at a before any
wave returns there. The second has a short pulse and opposing loads.

| Time (s) | Swing | Pulse |
|---:|---|---|
| 0 | 0, 0, 0 | 0, 0, 0 |
| 1 | 0, 0, 0 | 0, 0, 0 |
| 3 | -1, 0, 0 | 0.8, 0, 0 |
| 4 | -1, -0.5, 0 | 0.8, -1.2, 0.4 |
| 6 | 1, -0.5, -0.6 | -0.8, 0.6, -0.4 |
| 8 | 1, 0.4, -0.6 | -0.8, 0.6, -0.4 |
| 8.5 | 0.75, 0.4, -0.5 | -0.8, -1.2, 0.8 |
| 9 | 0.5, 0.4, -0.4 | -0.8, 0.6, -0.4 |
| 12 | -0.5, -0.4, 0.5 | 0.8, -0.6, 0.4 |
| 16 | 0, 0, 0 | 0, 0, 0 |
| 20 | 0, 0, 0 | 0, 0, 0 |

## Analytical solution

At each port let Y = πD²/(4c). The incoming pressure wave w equals
the outgoing wave at the opposite port delayed by L/c, with zero
prehistory. The outward mass flow is Y(p′ − 2w), with p′ the nodal
pressure perturbation. Thus p′ is zero at s and
(Q + 2ΣYw)/ΣY elsewhere for external injection Q. Dispatch p′ − w
to the opposite end. This recurrence includes all reflections and
transmissions within 20 s. Evaluate at multiples of 62.5 ms. Delays
and knots are multiples of half a second, so no temporal interpolation
of wave history is needed. The initial mass is ΣLYp₀/c. Add the exact
integral of total external injection including the free flow at s by
trapezoids, exact here because the signals are linear between samples.

## Fixed checks

Use TR-BDF2 with the default relative Newton tolerance of 10⁻⁸, starting
from a new steady state each time. Cross 50, 25 and 12.5 m cells with
250, 125 and 62.5 ms steps. The inverse CFL condition
Δt > Δx/(2c(1 − 1/√2)) excludes three pairs per case. Require the
solver to reject those before advancing. Reject missing or substituted
steps, nonfinite data and unexpected changes of grid or integrator.
Require step and signed cumulative mass defects ≤ 10⁻⁷ kg and nodal
balance at prescribed injections and junctions ≤ 10⁻⁸ kg/s at every step.

Apply the following criteria from work package 66 to the new signals.

* Compare all free nodal pressures and all free pipe end flows including
  the supply. Use each probe's maximum absolute analytical excursion
  from rest as its scale. On the finest grid require a maximum point
  error and overshoot outside the analytical range each ≤ 5% of that
  scale and an absolute inventory error ≤ 0.001 kg at all step ends.
* At a the exact pressure perturbation is Q/Y until 7 s. On [0, 3.5]
  and [3.5, 7] s check the first two fronts at 10%, 50% and 90% of
  each change. Require a unique crossing in the expected direction,
  interpolated midpoint bias ≤ 62.5 ms in magnitude and 10% to 90%
  width error ≤ 125 ms relative to 1.6 s. Record the enclosing steps,
  including misses of the exact time. For a free flow reversal also
  check both signs of the upstream ja flow between 5 and 10 s.
* Require each probe's maximum error at the 80 common step ends to
  decrease strictly with each simultaneous halving of cell length and
  time step. Report changes at fixed time step and fixed cell length
  separately, including increases. No separate monotonicity assumption.
  Compare linepack errors separately from local signal convergence.

For an additional work package 68 comparison, if available, start from
25 m and 250 ms with a candidate at 12.5 m and 125 ms. Use the existing
5 Pa numerical target together with 0.001 kg/s and 0.001 kg for each
axis, 1,024 cells and 320 steps per run. Keep these inter-grid verdicts
separate from analytical accuracy. Neither constitutes an error bound.
Preserve all rejections without modifying inputs or thresholds.
