# Dispersion 82 protocol before computation

Use the five known [precision 80 cases](../precision80/protocol.md) and
one [reserved three-load loop](reserved.json), with the same pipe and
boundary conventions. The new input lists time in seconds, then signed
injections at a, b and c in kg/s. Use linear interpolation, horizontal
frictionless pipes, ideal isothermal storage (R = 500 J/(kg K), 320 K),
no convection, initial uniform rest at 3 MPa, pressure held there at s.
The sound speed is 400 m/s. No field data or operating devices are involved.

## Locked selection rule

For a plane wave of prescribed spatial wavenumber k = 2πf/c on an infinite
uniform pipe, evaluate the box symbol x = 2(c Δt/Δx) tan(k Δx/2).
Set a = 1 − 1/√2. TR-BDF2 multiplies this mode by
R = (1 − i(1 − 2a)x)/(1 + iax)² per step. Rank by the largest
hypot(log |R|, arg R + 2πf Δt)/Δt over the realized pipe partitions
and f = 0.25, 0.5, 1, 2 Hz. Use continuous phase from zero. Minimize
this complex logarithmic error rate, breaking ties by fewer cell-steps
and then input order. Hypothesis: the spatial phase advance partly
offsets the temporal lag, so at equal steps the selected mesh can improve
accuracy over Courant 2. Neither the sampled frequencies nor free waves
model all the spectral content of ramp corners or reflected signals.

* Enumerate fixed steps 125, 62.5, 31.25 and 15.625 ms in this order.
  For each, use maximum cell lengths c Δt times 0.99 × 2a, 1/1.75,
  1/2 and 1/4, in this order. Round counts up as in the solver.
  Require a uniform calendar landing on every knot, strict inverse CFL
  (Δt > Δx/(2ac)), frequencies below both Nyquist limits, at most
  1024 cells total and 1280 steps per run. Keep refusals. Select once
  without consulting any numerical trajectories or the delay reference.
* Compare three fresh solves per case, E from 80 (62.5 ms, 100/7 m),
  the selection and a control at the selected step with target Courant 2.
  Use the same budgets. Keep all failures, no substitute grid. Relative
  Newton tolerance stays at 10⁻⁸. Require fixed TR-BDF2, no step
  reductions, exact calendars, finite results, nodal residuals within
  10⁻⁸ kg/s and both step and signed cumulative mass defects within 10⁻⁷ kg.

## Comparisons

Use the independent [delay recurrence](../holdout69/acoustics.py) at
64 Hz. All delays and load corners align. Compare every free nodal
pressure, free pipe end flow and total inventory at solver endpoints
and separately on the common 64 Hz grid with linear reconstruction.
Retain each maximum absolute error and the point and range overshoot
limits of 5% of each signal's own exact excursion from rest. Keep the
absolute 0.001 kg inventory limit. Count strict decreases, increases and
ties against each control, separately for inventory. Evaluate the new
case separately from the known five. These comparisons do not supply a
continuous error bound. Better ranking or conservation does not confer
acceptance.

For the known loop repeat the two supply front checks of 80. For the new
loop the first path a to j to s takes 2.1875 s, the next via k takes
3.71875 s. Check the first rise and fall of sj.s in [2.5, 3.25] and
[3.25, 4.125] s with exact midpoints 2.9375 and 3.6875 s. For both loops
use exact end levels, unique directed crossings at 10%, 50%, 90%,
linear interpolation and the exact 400 ms width. Keep missing or ambiguous
crossings unresolved, record bracket misses and retain the 62.5 ms
midpoint and 125 ms width error limits. No tuning after measurement.
