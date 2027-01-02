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
