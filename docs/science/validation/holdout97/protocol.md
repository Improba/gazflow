# Matched networks and a finite image solution, work packages 93 and 97

Freeze [generate.py](generate.py), [nine inputs](inputs.jsonl) and this
protocol before solving. The high bits of a 32-bit linear congruential
generator with seed `0x97A12027` determine the five lengths, signed
pulse magnitudes and selected knot dates. Input SHA-256 is
`3c514b033359de9051e12976dcca22f60dbf0dce545ca8521fe00335b341f958`.
Keep every attempt, including failed runs and unavailable comparisons.
Use no holdout data for fitting, grid selection or retries.

## Hypothesis and independent solution

An arbitrary number of zero-volume junctions and matched bypasses can
carry a one-dimensional solution exactly. Direct every pipe towards
increasing distance x from the supply. All paths to a node have the same
length. At each internal node the sum of incoming areas equals the sum of
outgoing areas. Every cross section has total area A. Let the common
pressure be p(x,t) and let each pipe of area B carry B/A times the flow
q(x,t) in a single pipe of area A. This satisfies the linear pipe laws
p_t + (c²/B) q_pipe,x = 0 and q_pipe,t + B p_x = 0, pressure continuity
and Kirchhoff balance. For uniqueness subtract two solutions. The integral
of B p²/(2c²) + q_pipe²/(2B) changes only by boundary fluxes p q_pipe.
These cancel at junctions and vanish for homogeneous boundary differences.
The initial difference is zero. This argument assumes no losses,
convection, gravity, thermal dynamics or additional junction storage.

With length L, speed c, delay T = L/c and terminal withdrawal d(t), take
d = 0 for t < 0 and use linear interpolation at the specified knots.
The inward wave launched at the terminal has flow

    w(t) = sum over k >= 0 of (-1)^k d(t - 2 k T).

Only finitely many terms contribute. The return wave from the supply
has the same flow sign and the opposite pressure sign. Write W for the
same sum applied to the exact piecewise-quadratic primitive of d from
rest, D. At any physical time use

    l = w(t - T + x/c), r = w(t - T - x/c)
    p = p0 + c (r - l) / A,  q = r + l
    M = p0 A L / c² + 2 W(t - T) - D(t).

Indeed p(0,t) = p0, q(L,t) = d(t) and the supply flow is 2 w(t - T).
The reference therefore uses neither a network recurrence nor numerical
integration of computed flows. Several delays are half a coarse step.
The [previous network campaign](../generated78/protocol.md) remains
independent.

## Fixed controls

Start at rest at 3 MPa absolute, held at s. Apply injection −d(t) at t
and zero elsewhere except s. Positions `x` and section locations `cuts`
are in units of 12.5 m. Knot pairs give seconds and kg/s. Use horizontal
frictionless ideal gas at 320 K with specific gas constant 500 J/(kg K),
isothermal storage, c = 400 m/s and no convection. Use fixed TR-BDF2,
relative Newton tolerance 10⁻⁸ and minimum step 0.001 s.

For the fork, fan and braid use the single pipe, a chain divided at the
four interior sections and the matched graph. Diameter ratios use
unit vectors (3,4)/5, (2,3,6)/7 and, on the braid, the outer product of
(3,4)/5 and (5,12)/13 between two sets of branches. The sum of squared
ratios across each section is one. The cases vary length, diameter,
branching and sign of the first pulse together. They cannot isolate the
effect of any one of these changes.

Run all nine geometries at 12.5 m and 1/16 s, then at 6.25 m and 1/32 s.
Require 128 and 256 accepted TR-BDF2 steps respectively to reach 8 s,
the specified mesh, no reductions and exact calendars. Do not silently
replace any run. At rest and every accepted time require finite samples,
positive absolute pressures and mass, fixed supply pressure, nodal
residuals ≤ 10⁻⁸ kg/s away from s and absolute step and signed cumulative
mass defects ≤ 10⁻⁷ kg. Require both supply flow signs beyond ±10⁻⁸ kg/s.

## Verdicts

* **Structural equivalence.** Compare serial and network runs to the
  single pipe on the same grid at every accepted time including rest.
  Compare nodal pressures and both flows on each pipe (one at each
  end) with the single pipe at the corresponding sections, scaling
  reference flows by B/A. Require maxima ≤ 0.001 Pa, 10⁻⁸ kg/s and
  10⁻⁷ kg for pressure, flow and total inventory respectively.
* **Analytical accuracy.** At the same instants check every free nodal
  pressure, every free pipe end flow and inventory against the image
  solution. On the single pipe also check pressure and flow at the four
  interior sections. Exclude only the fixed pressure and the prescribed
  terminal flow from relative scoring. Require maximum absolute point
  error and overshoot beyond the sampled exact range each ≤ 5% of the
  individual exact peak absolute excursion from rest, with a nonzero
  scale. Require maximum absolute inventory error ≤ 0.001 kg.
* **Refinement.** On the 129 common dates require strictly smaller peak
  absolute error for each free signal and inventory on the fine grid.
  Report ties and increases. This tests one joint refinement at constant
  Courant number. It does not measure an asymptotic order or bound
  between-sample error.

Keep verdicts separate. Reject the overall campaign if any check fails.
Reject malformed, duplicate, incomplete or nonfinite data. Preserve
failures and report maxima and affected probes. This is a deterministic
analytical test of a special solution family. It gives no evidence about
uncorrelated path delays, unmatched junctions, variable gas properties,
active devices or accuracy on an instrumented network.
