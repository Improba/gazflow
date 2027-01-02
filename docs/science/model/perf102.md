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

## Implementation and local control

[System assembly](../../../back/crates/gazflow-core/src/assembly/system.rs)
enables reuse only with no cell-specific gases. The inline pass has
one box per retained cell, in history order. It reads the same pressure
point from the same immutable state with the same scaling. The previous
outlet cannot cross a pipe boundary. [Storage laws](../../../back/crates/gazflow-core/src/transient/pipe.rs)
must both be isothermal, or both use thermal rows with identical
reference pressure, offset, linear and quadratic coefficients by bits
and no expansion. Isentropic and separately expanded responses remain
independent. The ordinary isothermal cache still takes precedence.

At fixed gas and response the density is a unary function of pressure.
The two ports' normalized dual seeds differ by a permutation of the
pressure lanes. The same permutation commutes with the lane-wise
operations of the interpolant and its correction. [Box evaluation](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
therefore moves the derivative bits directly. There is no division by
the pressure scale or reconstruction of a slope. A scalar pass carries
only the primal value in a constant dual. No density survives the pass
in the new temporary.

From `back/` in Docker, run the [focused suite](../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
with

```sh
cargo test --locked --profile validation -p gazflow-core --lib assembly::system::reuse_tests
```

The two-cell control counts calls on the single worker and compares
outputs to two-worker assembly. For each of the scalar and differentiated
passes the expected counts are three for shared isothermal, near-line
and between-line responses, four for changed laws, offsets or slopes.
An invalid second inlet must fail on call three at the second box.
Both schedules use the same local equations. This is a regression and
work-count check, independent of any measurements of gas properties.

## Observed outcome

All four focused tests passed, including the call counts above, the
invalid second inlet and exact equality of the assembled quantities.
On [GasLib-135](../validation/benchmarks/d14-full-networks/perf102/README.md)
the trajectory checks agree in all runs. The observed benefit is confined
to thermal relaxation. The complete day remains above budget with both
laws. Call counts from the two-cell test cannot measure whole-day savings.
