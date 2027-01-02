# Reusing storage density at a shared pipe point

## Protocol before implementation

[Single-worker assembly](assembly96.md) visits pipe boxes in order. With
one uniform gas and equal storage laws, an internal pressure point has
one density, even when the two momentum equations use different mean
pressures. The current box evaluates storage at both ends except for
an existing exact isothermal cache hit. For N boxes in P pipes the
prediction for a full differentiated pass is N + P storage evaluations
instead of 2N when every internal pair is eligible. For the
[D14 mesh](../validation/benchmarks/d14-full-networks/README.md)
that is 3,674 instead of 7,066, saving 3,392 evaluations. A scalar
pass can save fewer. This is a work count, not a timing prediction.

Limit reuse to the ordered inline pass with a fixed pressure spline,
the same point and identical isothermal or tabulated thermal laws.
Different temperature histories or pressure responses at the same
pressure must force recomputation. Carry only the preceding outlet
within this pass. Swap the two local pressure derivative lanes, including
signed zeros. Both half-volumes, both friction evaluations, continuity,
convection and all error checks retain their existing definitions.

Use the split assembly as an independent execution path on a synthetic
multi-cell pipe with reversal and convection. Check residuals, scales,
mass balances and all Jacobian entries by bits, including different
responses at a shared point and an invalid offset. Check that the
eligible path actually eliminates work. Retain the parallel-pipe,
restart and perturbed-state controls in the assembly reuse suite.
Require identical full D14 trajectory and balance checks under both
storage laws before interpreting [paired timings](../validation/benchmarks/d14-full-networks/assembly96/README.md).
Keep the 20% median regression gate and 2 s objective. Report dispersion.

The decision is whether a study can run more scenarios in a fixed time
budget. No pressure, flow, inventory, switching or step change is allowed.
These are computational checks. The bypassed D14 stations do not establish
performance under active controls or agreement with field measurements.
