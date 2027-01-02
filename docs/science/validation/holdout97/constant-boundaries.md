# Exact reproduction of constant commands

## Separate regression after the reserved test

The [original result](README.md#conservation-and-fixed-pressure) on
`a6348e46` remains the only reserved evaluation. The following
verification uses known cases. Its purpose is to test a general
interpolation invariant for all scalar hydraulic commands. It does not
change any acceptance limit or select a numerical setting.

In real arithmetic L(a,b,w) = (1−w)a + wb. For equal finite endpoints
the map has the exact fixed point L(a,a,w) = a for every w in [0,1].
Rounding the two products separately and then their sum can move the
result even when the prescribed value is representable. Move the
constant-endpoint guard from the station ramp alone to the common
interpolator. Retain the previous operation order on varying endpoints.
No tolerance-based equality, pressure threshold or network identifier
is involved. Traces with constant data inside a linear interval can
change their last bits and subsequent solver decisions.

## Verification plan

1. Test exact identity for negative and positive scalars over multiple
   binary exponents, subnormals, extreme finite values, and non-dyadic
   weights. Require identical results to the previous expression on
   unequal inputs, including adjacent values. Check the public schedule
   for simultaneous constant and varying commands.
2. Repeat the 18 known cases of [97](protocol.md) with the same scorer.
   Require all 3,474 fixed-pressure observations to agree exactly.
   Report every other verdict separately. Do not use any of these
   observations for calibration.
3. Keep the 36-run paired performance comparison for the frozen release
   candidate separate from this arithmetic change. Run the final build
   with the same D14 inputs and both storage laws. Compare complete
   fingerprints, counters and balance defects. If the arithmetic change
   alters trajectories, check against the reference solver with exactly
   the same isolated interpolation change. Only compare timings with
   identical physics, controls and output records.

## Independent transfer protocol

The original 97 graphs have already been observed. Test instead two
new networks with unequal path delays, from rest at 320 K and c = 400 m/s,
horizontal frictionless pipes and isothermal storage. Pipe names encode
the two endpoints. Each pair below gives length in m and diameter in m.

* Asymmetric tree at 4,121,559 Pa. sj (375, 0.62), ja (175, 0.41),
  jk (225, 0.56), kb (300, 0.39), kc (125, 0.27).
* Bridged mesh at 5,351,111 Pa. sj (225, 0.44), sk (400, 0.73),
  jk (175, 0.35), ja (150, 0.52), kb (325, 0.31), kc (250, 0.43).

Use fixed 25 m cells, TR-BDF2 at 0.125 s, 73 intervals and a single
linear transition from zero to signed injections (−0.5, 0.125, −0.25)
kg/s at (a,b,c). Require bitwise constant source pressure at each
accepted end, including when a naive interpolation would differ.
Require a varying flow to demonstrate real excitation, no step reductions,
and both step and cumulative mass residuals within 10⁻⁷ kg. This tests
the constant input invariant, without claiming wave accuracy.

## Results for candidate `5ddb1277`

**Rejected for production.** Run the following transfer tests at the
[experimental revision](https://github.com/Improba/gazflow/commit/5ddb1277bc735e1998fdfeaa56c7f3c1cac78ef8).
The independent network tests in `transient_constant_boundaries.rs`
pass the fixed-pressure, excitation, step and balance criteria on both
graphs. The tree and mesh each reproduce 73/73 pressures exactly. The
previous weighted expression evaluated on the same dates misses six
and one respectively. Run from `back/` in Docker at that revision with

```sh
cargo test --locked --profile validation -p gazflow-core --test transient_constant_boundaries -- --nocapture
```

The [known-case replay](README.md#replay) has zero fixed-pressure
discrepancies in 3,474 observations, down from 42. The diagnostic against
the original weighted formula records a nonzero gap as expected.
The independent analytical verdicts remain negative. On the finer grid,
77/141 signal checks and 9/9 inventory checks still fail. The two
area-equivalence failures on the fork persist. This establishes exact
reproduction of a constant command in the common scalar interpolator.
It does not establish accuracy of wave propagation or inventory.

## Broader regression and decision

The full validation-profile suite on the same candidate fails four tests.
Repeat with the following command at `5ddb1277`.

```sh
cargo test --locked --profile validation -p gazflow-core --test station_ramp --test transient_reference
```

* In [C8](../../../../back/crates/gazflow-core/tests/station_ramp.rs)
  the Newton merit function stalls over [899.125, 900.125] s after
  18 iterations. The largest reported residual is the unit speed equation.
  The station fails to complete its startup. This is a convergence failure.
* In the [meshed reference](../../../../back/crates/gazflow-core/tests/transient_reference.rs)
  both storage laws change stored trajectories. Thermal relaxation still
  uses 34 samples and seven rejections. Its first stored time changes from
  158.9266519091306 to 158.92828647501992 s. The parallel test compares
  against the same archived values. Its failure alone does not demonstrate
  disagreement between sequential and parallel assembly.

Returning to the original interpolation restores the station solve and
all three frozen trajectory checks. No baselines, tolerances or controller
limits were changed. The 42 pressure discrepancies remain in production.
The experiment establishes the local algebraic property on passive
networks only. It also exposes sensitivity of an active solve to a small
change in its input history. The largest residual does not identify the
cause of stagnation. A future study should isolate the active constraints,
linearization and accepted step near switching, then transfer any remedy
to independent active networks before reconsidering exact interpolation.
