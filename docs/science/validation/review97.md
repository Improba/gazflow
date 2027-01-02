# Solver review for an independent reader

This is an internal, model-assisted review of the solver at `a6348e46`.
The reviews address numerical analysis, thermodynamics and measurement.
They are not external peer review or certification. The original
[matched networks](holdout97/README.md) are known results. All further
checks here are retrospective audits, never new holdouts.

## A second construction of the analytical reference

The [original reference](holdout97/protocol.md) assumes matched areas
and reduces the entire graph to one pipe. Check that reduction without
using matched areas, projection fractions or the global reflection sum.
Use the actual graph, including each decimal diameter. A segment of
12.5 m takes exactly one tick at 32 Hz at 400 m/s. Propagate pressure
perturbations by their local delays along each edge. At a node of
pressure perturbation x with incoming waves w_i, outgoing waves are
x − w_i. Positive flows into the edges are Y_i (x − 2 w_i), with
Y_i = A_i / c. Enforce their sum equal to the specified injection.
Only the source has prescribed pressure. Integrate total mass by the
boundary flows. Linear interpolation and a linear scattering law keep
the flows piecewise linear at all ticks, so the trapezoid over each
tick integrates them exactly in real arithmetic. This argument would
fail for a noncommensurate delay or an unaligned knot.

Use decimal arithmetic with at least 35 significant digits. Before
comparison, set the cross-check budgets to 10⁻⁷ Pa, 10⁻¹¹ kg/s and
10⁻⁸ kg for the two reference calculations. These are numerical agreement
checks, far below the physical limits. Include all times, signed flows,
interior probes and inventories. Recount the 5% and 1 g failures using
the second construction and the unmodified archive.

### Results

The [local graph check](holdout97/test_scattering.py) uses 40-digit
arithmetic and converts outputs to binary64 for comparison with the
original solution. Over nine graphs and 257 dates per graph the largest
differences are 4.66 × 10⁻¹⁰ Pa, 8.89 × 10⁻¹⁶ kg/s and 9.10 × 10⁻¹³ kg,
rounded up. The new reference independently recovers 128/141 free
signals outside the point error budget on the coarse grid, 77/141 on
the fine grid and all nine inventory failures on each grid. The two
references share ideal acoustic physics and prescribed data. This
agreement checks the reduction. It cannot establish field accuracy.

## Findings by discipline

| Question | Finding | Implication |
|---|---|---|
| Is the stopping test a bound on solution error? | [Newton audit](../model/07-numerics.md#criteria-and-diagnostics). With a retained factorization and a changed step, a one-cell case misses a 1.20632 × 10⁻⁸ kg/s increment in either direction. A fresh solve recovers it. | Do not interpret a small reported step as a current-tangent certificate. The absolute discrepancy is tiny in this witness. The effect on large networks is unknown. |
| Is the discrete wave solution accurate? | [Elimination](generated78/schur87.md) and [manufactured forcing](manufactured92/README.md) support the discrete equations and local orders. The graph calculation above confirms large continuous-solution errors. | Verify accuracy at the intended resolution. Neither local consistency nor algebraic convergence guarantees a resolved front. |
| Can the measurements resolve the front? | [Exact step on the observed calendars](front90/README.md#sampling-control). Joint targets are impossible on 126/168 records. On the other 42 the sampled step passes, while simulated widths and diffusion fail. | Preserve original verdicts. For new experiments check sampling feasibility before interpreting propagation error. |
| Does closure of energy imply correct pressure? | [Methane control](../model/coupling94.md#independent-pressure-check-for-pure-methane). At 10 s the mean pressure rise error falls from +963.501 Pa to +0.235 Pa over six halvings despite balances passing throughout. | The identity depends on constant gas properties. A hydrogen mixture still needs a separate reference. |
| Does a correct scalar identity establish network robustness? | [Constant commands](holdout97/constant-boundaries.md). Two independent passive tests pass but a station startup stalls. | Withdraw the candidate. A passive transfer check cannot clear active operation. |

## Reproduce the review

From the repository root, with the archived evidence in this checkout,
run the following offline checks. The final scorer returns status 1
with a report of the known scientific failures. A missing file or an
exception is not an expected verdict.

```sh
d=docs/science/validation
python3 -B "$d/holdout97/test_scattering.py"
python3 -B -m unittest discover -s "$d/front90"
python3 -B "$d/holdout97/score.py" > /tmp/holdout97-review.json
```

From `back/` in Docker, run the direct numerical checks.

```sh
cargo test --locked --profile validation -p gazflow-core \
  --test transient_tangent_review --test transient_coupling_audit -- --nocapture
```

## Questions for external reviewers

1. **Numerical mathematics.** Starting with [the hydraulic rows](../model/02-pipe.md),
   derive the stage operators and boundary work independently. Can the
   accepted correction be bounded with a reused factorization as the
   time step and active set vary? Include a regime where the estimate
   must fail. Separate convergence on smooth fields from jump propagation.
2. **Physics.** Starting from material and energy balances, specify
   which temperature and composition fields are needed to reconstruct
   volume-mean pressure in a nonuniform mixture. Check the treatment
   of reversal, ordered transfers, pressure work and neglected kinetic
   energy. Identify the measurements required to falsify the model.
3. **Validation.** Reserve new independent graphs, including switching
   equipment, and fix tolerances, sampling rates and reporting intervals
   before evaluating a proposed correction. Keep previous failures as
   regressions. Use synchronized measurements with documented uncertainty
   where available and identify missing observations explicitly.

Record the reviewed commit, assumptions, derivation, evidence, uncertainty,
counterexamples and scope of each conclusion. No independent human opinion
has been obtained in this review.
