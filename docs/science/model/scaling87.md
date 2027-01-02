# Acoustic similarity and Newton conditioning

The [generated networks](../validation/generated78/README.md) expose two
different errors. Similarity tests compare *solutions of the same discrete
problem in transformed coordinates*. The delay solution also tests wave
propagation on the chosen grid. Solving each implicit stage more accurately
can reduce the first error while leaving the second almost unchanged.

## Physical scales and transformations

In a horizontal pipe with constant cross section A, ideal isothermal gas
of wave speed c, no friction and no convection, let p′ be the excursion
from a common rest pressure P and q the signed mass flow. The equations
are

```text
(A/c²) ∂t p′ + ∂x q = 0
       ∂t q  + A ∂x p′ = 0.
```

With a length L, pressure amplitude B and reference area A₀ the acoustic
scales are L/c for time, A₀B/c for flow and A₀LB/c² for the change in
inventory. The nondimensional coefficients are A/A₀ in both rows.
The normalized solution depends on area ratios, length ratios, graph
connectivity and dimensionless boundary histories. In the box scheme it
also depends on the number of cells, the time grid and the integrator.

Scale lengths, diameters and times, including grid increments, by λ > 0.
Multiply the signed loads by μλ². At corresponding times, p′ scales by μ,
q by μλ² and inventory *change* by μλ³. Rest inventory scales by λ³.
This follows by substitution in the two equations, pressure continuity
and signed mass balance at junctions. It holds for a negative μ provided
absolute pressures remain admissible. It also holds for exact solves of
the linear box equations on corresponding grids with scaled histories.
Fixed pressure excursions must transform with the loads. Gravity, losses,
convection, variable properties or active control generally break this
argument.

## Scales in the implementation

[Preparation](../../../back/crates/gazflow-core/src/assembly/system/prepare.rs)
sets the pressure reference to the largest prescribed absolute pressure,
with a previous-state fallback for a transient without one. The flow
reference Q is the maximum of 1 kg/s and the largest absolute grouped
injection. For the studies here the pressure reference is P.
[Assembly](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
uses p/P and q/Q as coordinates, P² for the momentum row and Q for
continuity. The [report](../../../back/crates/gazflow-core/src/assembly/system/results.rs)
also checks mass residuals against local throughflow with a dimensionless
floor of 0.001. Pipe continuity has separate stock and dynamic checks with
a rounding allowance for differences of stored masses.

Two consequences matter near rest. Q does not track the factor |μ|λ²
whenever the floor intervenes. And the step norm uses the larger of one
and each absolute scaled coordinate. Near rest the pressure test therefore
resolves changes relative to P, even when B is much smaller. Neither
a relative tolerance on this step nor a small mass defect supplies a
relative error bound on a small pressure wave.

### One cell with prescribed upstream pressure

Consider a step from rest with upstream pressure P and a prescribed
downstream withdrawal. Let h be the implicit stage coefficient in seconds,
ℓ the cell length, v = (p_out − P)/P, r = q_in/Q and u = q_out/Q.
Define

```text
θ = ℓ / (2 c h)             β = A P / (c Q).
```

With zero history increments the scaled continuity and momentum rows are

```text
F_c = β θ v + u − r
F_m = −(2 + v) [v + (θ/β)(r + u)].
```

The [fitted pressure difference](../../../back/crates/gazflow-core/src/elements/pipe.rs)
and [inertia](../../../back/crates/gazflow-core/src/transient/pipe.rs)
share the factor p_in + p_out. It is positive, so the momentum root here
satisfies a linear equation. Its product form still has a state-dependent
Jacobian away from the root.

Linearize at rest. In a tangent solve with right-hand side b only in
the momentum row, the downstream balance gives δu = 0, continuity gives
δr = βθ δv, and momentum gives

```text
δv = −b / [2(1 + θ²)]
δr = −βθ b / [2(1 + θ²)].
```

One entry of the Jacobian has magnitude βθ and the inverse has an entry
of magnitude βθ/[2(1 + θ²)]. Hence its infinity-norm condition number
is at least β²θ²/[2(1 + θ²)]. This is a local example in the solver's
coordinates. It gives no bound on a complete network's solution error.
The [unit test](../../../back/crates/gazflow-core/src/steady/newton/tests.rs)
checks the signed response through the actual assembled sparse solve.

For example, use a 0.8 m diameter, P = 3 MPa, Q = 1 kg/s, c = 400 m/s,
ℓ = 25 m and h = (1 − 1/√2) × 0.125 s for TR-BDF2. Then β ≈ 3,770 and
θ ≈ 0.854. The lower bound is about 3.0 × 10⁶. A momentum perturbation
of 10⁻⁸ alone would give a linearized inlet response of about 9.3 × 10⁻⁶
kg/s. This example does not assume that such a correction passes the
step test. Choosing the acoustic flow scale AP/c makes β unity for this
cell. A network has many areas and sharing one pressure at a junction
constrains the possible scalings. The solver retains its existing scales.
The [independent pressure reduction](../validation/generated78/schur87.md)
eliminates both cell flows before solving. Its conditioning estimate
concerns a different matrix, with different units and a different norm.

## Optional Newton policy

The [frozen test](../validation/generated78/protocol88.md) evaluates a
combined change in how closely each passive implicit stage is solved.
Set `config.newton_policy = NewtonPolicy::Refine` in the Rust
[transient configuration](../../../back/crates/gazflow-core/src/transient/study.rs)
before constructing the stepper. Record this choice alongside the model
stamp for replay. It is absent from the stamp and study API. The default
remains [Auto](newton60.md). Retained active devices and C12 prefix sessions
use Reference under this option. Stationary solves are unchanged.

1. Keep the symbolic sparse ordering. Assemble and factor the current
   Jacobian for each direction. This removes the error from using a
   previously factored matrix with a different state, reference flow or
   time coefficient. It leaves the conditioning of the equations unchanged.
2. At convergence with iteration budget left, use the
   [componentwise work test](../../../back/crates/gazflow-core/src/steady/newton/scaling.rs)
   below. If triggered, try one full Newton correction. Reuse the current
   direction if it already certified the step. The existing extra work at
   [near-roundoff tolerances](07-numerics.md#precision-close-to-rounding)
   remains available.
3. [Newton](../../../back/crates/gazflow-core/src/steady/newton.rs)
   keeps the converged state unless the trial is representable, preserves
   the pressure margin and passes the existing step, residual and continuity
   tests on full reassembly. Both proposed and represented steps must pass.
   The original squared residual norm must be normal and the new norm
   squared at most (1 − 2 × 10⁻⁴) times the original. Count each factorization
   attempt and each accepted correction. A failed optional solve leaves the
   already certified state and convergence report intact.

At scaled state x let S = |J| |x|, taking absolute values entry by entry.
For coordinate perturbations satisfying |δx| ≤ a |x|, the linearized
residual change obeys |J δx| ≤ a S. Try extra work if any |Fᵢ| exceeds
8 ε Sᵢ, where ε = 2⁻⁵². This tests whether such small state perturbations
alone can explain the residual to first order. The factor eight is a
work heuristic. The test does not model all errors in evaluating F, the
stored history or the linear solve. It supplies neither a convergence
criterion nor a guarantee that a correction will be useful.

For invertible diagonal row and coordinate changes R and D, take
x′ = D x, F′ = R F and J′ = R J D⁻¹. Then S′ = |R| S and the comparison
is invariant in exact arithmetic, including sign changes. No division is
needed at zero flow. Nonfinite accumulated scales disable this optional
trigger. Scaling a physical excursion about a nonzero rest pressure is
affine in absolute pressure. The invariance proof does not cover that
change, the ordinary step norm or the Armijo merit. A favourable paired
comparison alone cannot identify the cause of the historical failures.

## Results on the generated networks

**Refine passes all 144 paired checks. Both policies fail the analytical
criteria on every baseline.** All 168 runs per policy completed 80 steps
without reductions and passed the balance and reversal checks. After
excluding the new policy, tolerance and work fields, all 168 Auto records
matched the parsed [original archive](../validation/generated78/trace.log.gz),
including the complete baseline traces.

The table reports maximum absolute gaps after the prescribed transformation
in the transformed units. Budgets are 0.001 Pa, 10⁻⁸ kg/s and 10⁻⁷ kg.
The first three rows of each policy test representation. The next two
scale geometry and time together. The last multiplies signed loads by
−1.5. Zero observed gap at half size is specific to these cases.

| Policy | Change | Available | Within gap budgets | Pressure (Pa) | Flow (kg/s) | Mass (kg) |
|---|---|---:|---:|---:|---:|---:|
| Auto | relabel | 24 | 24 | 5.59e-09 | 6.48e-12 | 3.64e-12 |
| Auto | reverse | 24 | 24 | 6.05e-09 | 5.58e-12 | 7.28e-12 |
| Auto | combined | 24 | 24 | 6.05e-09 | 6.48e-12 | 7.28e-12 |
| Auto | half | 24 | 1 | 0.00138 | 2.01e-07 | 7.1e-08 |
| Auto | double | 24 | 0 | 0.000408 | 1.02e-06 | 9.42e-07 |
| Auto | invert | 24 | 0 | 0.00058 | 3.65e-07 | 1.74e-07 |
| Refine | relabel | 24 | 24 | 4.66e-09 | 4.13e-12 | 7.28e-12 |
| Refine | reverse | 24 | 24 | 4.66e-09 | 4.13e-12 | 7.28e-12 |
| Refine | combined | 24 | 24 | 3.73e-09 | 4.13e-12 | 7.28e-12 |
| Refine | half | 24 | 24 | 0 | 0 | 0 |
| Refine | double | 24 | 24 | 5.12e-09 | 1.89e-11 | 5.82e-11 |
| Refine | invert | 24 | 24 | 8.8e-08 | 4.91e-11 | 1.46e-11 |

| Policy | Numerical factorizations | Maximum step defect (kg) | Maximum cumulative defect (kg) | Maximum node imbalance (kg/s) |
|---|---:|---:|---:|---:|
| Auto | 716 | 3.85 × 10⁻¹⁰ | 3.52 × 10⁻⁹ | 3.55 × 10⁻¹⁵ |
| Refine | 76,440 | 1.03 × 10⁻¹¹ | 5.62 × 10⁻¹¹ | 2.22 × 10⁻¹⁵ |

Against the independent travel-delay solution, the same 367 of 534 free
signals exceed 5% with each policy. In each campaign 11 of 24 baselines
exceed the overshoot criterion and all 24 exceed 1 g inventory error.
Across the baselines the largest change in peak relative error is below
0.000013 percentage points. The largest change in peak inventory error
is below 1.13 × 10⁻⁷ kg. The [paired archive](../validation/generated78/paired88.json.gz)
includes every case, the identities of failed probes and the individual
balance, gap and work records.

The result supports a contribution from the numerical solution of the
implicit stages to the similarity failures. It does not isolate a single
mechanism. The 107-fold increase in factorization count makes Refine an
expensive diagnostic. It gives no evidence of improved wave resolution,
convergence under refinement, accuracy on active systems or agreement
with measured networks. The production policy remains unchanged.

The [independent pressure reduction](../validation/generated78/schur87.md)
eliminates both flows of each cell and bounds the condition number in
the resulting coordinates. It agrees with Refine on all 24 baselines
within the original gap budgets and fails on the same 367 analytical
signals. This additional check separates the two sources of error.

## Reproduction

The [decision](../validation/generated78/protocol88.md) was frozen in
`b23d7eae`. From the repository root run the
[Rust experiment](../../../back/crates/gazflow-core/tests/generated_networks.rs)
twice, using the same build. The work count sums the reported numerical
factorizations over accepted steps including both stages. It excludes
stationary initialization. No wall-clock speed follows from these counts.

```sh
for policy in auto refine
do
  python3 -B scripts/cpu/budget.py --workers 1 -- \
    cargo test --locked --profile validation -p gazflow-core --test generated_networks \
    "emit_scaling88_$policy" -- --ignored --nocapture --test-threads=1 > "/tmp/$policy.log"
done
dir=docs/science/validation/generated78
python3 -B "$dir/test_generated78.py"
python3 -B "$dir/test_paired88.py"
python3 -B "$dir/paired88.py" /tmp/auto.log /tmp/refine.log --summary
```

The [paired scorer](../validation/generated78/paired88.py) verifies the
policy, tolerance and work fields and calls the unchanged
[original scorer](../validation/generated78/score.py). Omit `--summary`
for the complete JSON report. Any scientific failure produces exit status
1, independently of the success of the collection tests.
