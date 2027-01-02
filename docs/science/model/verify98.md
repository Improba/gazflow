# Checking the Newton direction at a passive endpoint

The [one-cell audit](07-numerics.md#criteria-and-diagnostics) identifies
two ways a small reported step can conceal a larger correction. A retained
factorization can represent an earlier time step. A line search can also
make the displacement small even when the new state needs a large
correction. Both effects concern the nonlinear solve of a **discrete**
implicit stage.

## Optional rule

Set `config.newton_policy = NewtonPolicy::Verify` before constructing
a Rust `TransientStepper`. The [configuration](../../../back/crates/gazflow-core/src/transient/study.rs)
preserves this request on cache resets, including for direct gas evaluation.
Record the policy separately for replay. It is absent from the model stamp.
The default remains [Auto](newton60.md). Retained active laws and sessions
using a C12 prefix follow `Reference`. Stationary solves are unchanged.

Let x denote the scaled state of one passive implicit stage, F its scaled
equations and J their assembled Jacobian at x, for the current time term
and fixed stage data. Require the existing hydraulic residual and relative
mass checks. If both reported norms and every entry of F are zero in
floating point, return a zero step. Otherwise require

```text
J(x) d = −F(x)
max_i |d_i| / max(1, |x_i|) ≤ relative_tolerance.
```

The [Newton loop](../../../back/crates/gazflow-core/src/steady/newton.rs)
can use compatible cached factors for intermediate iterations. At each
nonzero candidate satisfying the two residual checks it discards the old
numerical factors, retains symbolic analysis, factors the current matrix
and solves for d. The reported step at acceptance is the full norm above.
No optional correction moves the accepted state afterward, even for
near-roundoff requests.

If d is too large, it supplies the next search direction while updates
remain. The original pressure domain, line search and stagnation limits
apply. Every new candidate must pass the same check, including after a
damped step. A final direction check consumes a factorization but no
state update. A missing or failed solve, or an excessive remaining step
at the update limit, prevents acceptance.

## Evidence and limits

* The [one-cell regression](../../../back/crates/gazflow-core/tests/transient_tangent_review.rs)
  checks both flow signs. Require the second port increments within
  10⁻¹⁵ kg/s of the discrete prediction on continuation and restart. The
  first increment is below the step tolerance and may be missed.
* The [unit tests](../../../back/crates/gazflow-core/src/steady/newton/tests.rs)
  exercise zero residual, missing symbolic analysis and cold and warm
  factors. A synthetic stale matrix forces a half step. Its displacement
  is 0.975 times the tolerance, but the next full correction is 1.4 times
  that tolerance. With one update allowed, verification must fail.
* The [transfer protocol](../validation/transfer98.md) fixes two additional
  graph predictions and their acceptance budgets independently of the
  original single cell.

This experimental check can cost an extra numerical factorization per
candidate and can reject stages close to roundoff. It bounds the computed
linearized correction. Conditioning, floating-point error, nonlinear
solution error, unresolved waves and coupled transport require separate
evidence. The tests supply no measurement of industrial accuracy.
