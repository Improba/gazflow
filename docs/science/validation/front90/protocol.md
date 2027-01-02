# Front 89 and 90. Protocol before computation

## Hypothesis and frozen rule

The existing [B14 step](../transient/b14/regularite.md) reveals a jump in
numerical diffusion at 21 cells, with geometry and excitation otherwise
comparable. The [production detector](../../model/07-numerics.md#restart-after-discontinuity)
uses a fraction of spatial total variation and skips short pipes. Test a
different question after a declared jump. Would free propagation at the
nominal TR-BDF2 step take either acoustic characteristic beyond its current
range by more than 5% of that range? This is a local forecast, with no
information from the reference waveform, probe distance or pipe cell count.

For one uniform horizontal frictionless pipe with constant cross section A,
constant isothermal wave speed c and no convection, subtract the pre-jump
state. Form the pressure contributions `(Δp ± c Δq/A)/2` from signed mass
flow q. Orient each array along its characteristic. Freeze incoming data at
the current endpoint and allow free outflow. For a nominal step h, write
`C = c h / Δx`, `d = 1 − 1/√2`, `s = d C`. Require `s > 1/2` as in the
stage floor. The implicit Euler map E for duration d h satisfies

```text
v[0] = u[0]
v[i] = ((u[i-1] + u[i])/2 + (s - 1/2) v[i-1]) / (s + 1/2).
```

The TR-BDF2 stability function at `z = h λ` is
`(1 + (1 − 2d) z)/(1 − d z)²`. Substituting `E = (1 − d z)⁻¹` gives
`(1 + √2) E² − √2 E`. Constant continuation preserves the offset, so
this formula applies to the whole profile. Both Euler sweeps are convex
averages, but their extrapolation may leave the input range. Check both
sides. Ignore a component with range at most `10⁻⁵` times the current mean
absolute pressure. Continue Euler if either significant component exceeds
the 5% excursion budget. No reprojection, pressure clipping or change to
hydraulic equations. Release is final until the next declared jump. Keep
the 64-step cap, count any saturation and flag it as unresolved.

Compare the unmodified controller with two **test-only** restart policies
using the same forecast at h equal to the study ceiling. On continuation,
request the existing growing step (full), or cap that request at h/2
(split) and reassess after every accepted Euler step. The split request
aims to reduce diffusion since for angular frequency ω, backward Euler's
log amplitude loss starts at `(ω h)²/2`. Two half steps halve this leading
loss. The first restart step, step fitting, Newton controls, floors and
resumption mechanics stay unchanged. Neither proposal enforces a step.
In particular the forecast is not an estimate of the actual next fitted
step, cumulative ringing, delayed reflections, boundary control changes,
variable-coefficient propagation, or nonlinear network behavior.

## Fixed experiments

Solve from rest at 5 MPa, pure methane with ideal isothermal storage,
R = 500 J/(kg K), 300 K, c = √150000 m/s, diameter 0.5 m, sealed far end.
Use fixed TR-BDF2 with ratio 2, minimum 0.1 s, default Newton tolerances
and a single instantaneous pressure step held to the end. Use all three
policies. Keep every failure, no horizon search or replacement run.

* Known geometry family. For each n in 19 through 25, length n × 62.5 m,
  upstream +10 kPa at 1.25 s, probe at 500 m, solve to 6.25 s. Score up to
  5.5 s. A uses 62.5 m and 312.5 ms, B uses 31.25 m and 312.5 ms, C uses
  31.25 m and 156.25 ms. D uses 62.5 m and 156.25 ms and must be refused
  by the inverse Courant floor before advancing. Compare A to B for space,
  B to C for time, and A to C for joint refinement.
* Reserved family. Reverse the stored direction relative to propagation.
  Apply −8 kPa at the downstream end at 1 s, seal the upstream end. For
  n = 18, 20, 21, 24, 40, 60 and 120 use n cells of 50 m, 250 ms ceiling,
  a probe 400 m from the excitation, horizon 5 s and score through 4 s.
  Report separately. These lengths include the short and long regimes.

## Checks and reporting

Record accepted endpoints, methods, actual mesh, stage floors, step counts,
rejections, balances and probe pressure and signed mass flow. Require all
non-D runs to complete with finite values, no reductions or rejections,
strict stage floors, step and cumulative mass defects at most 10⁻⁷ kg and
return to TR-BDF2. Cross-check both probe quantities at all endpoints by
the independent [B14 box recurrence](../transient/b14/check_regularity.py)
with both boundary conditions, within 0.01 Pa and 10⁻⁵ kg/s. This checks
software consistency only, distinct from physical accuracy.

For each probe, the exact incident front arrives at jump time plus distance
/ c and steps by the applied pressure and `±A Δp / c` respectively. The
minus sign applies to leftward propagation. Both scoring windows stop
before the earliest reflected return `(2L − distance)/c` after the jump.
Normalize each signal by its signed change from rest. Keep the following
at accepted instants from the jump through the scoring cut, with linear
interpolation for crossings and integrals only.

1. Record excursion above one and below zero separately (limit 5% each),
   and peak absolute precursor strictly before the exact arrival.
2. Retain all 10%, 50% and 90% crossing brackets. Require one rising
   crossing at each level, count missing, reversed or ambiguous crossings
   as unresolved, and report exact-time bracket misses separately. Keep
   the [80 targets](../precision80/protocol.md) of 62.5 ms absolute
   midpoint error and 125 ms width error against exact zero width.
3. As a second measure of numerical spreading, integrate `u(1−u)` over
   time where u is the normalized, linearly reconstructed signal restricted
   to [0,1] by saturation. This integral is zero on the exact step. A
   transition confined to 125 ms contributes at most 31.25 ms. Use that
   value as an independent diagnostic budget. It is not a gas energy loss.

Report wins, ties and losses versus production, retaining negative cases.
Require every target, no unresolved crossings, bracket containment and all
solver checks for a successful setting. No deployment decision follows
from these synthetic, sampled tests. Neither the existing restart gates
nor any previous benchmark verdict changes.
