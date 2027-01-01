# Which pipe ends are free?

During analytical preflight, before inspecting any Rust results, the
[unmodified scorer](../holdout69/loop.py) assigned a nonzero scale to six
dead-end flows. Four tree cases have unforced leaves besides the two
nominated terminals. The six apparent analytical excursions range from
5.47 × 10⁻¹⁷ to 3.22 × 10⁻¹⁶ kg/s.

| Graph | Endpoints with zero injection by construction |
|---|---|
| tree-1, either load | e1 at n2 |
| tree-2, either load | e2 at n3 and e3 at n4 |

At a junction with one pipe and no pressure boundary, the sole pipe
flow equals the signed external injection, here exactly zero. Such a flow
is determined even if the input omits the zero. Dividing a numerical
error by its analytical excursion from rest is undefined. Retain the
10⁻⁸ kg/s absolute balance check at each such port, include its pressure
in the analytical comparison and keep its flow in every paired comparison.

To implement the [free-flow criterion](protocol.md), make the implicit
zero injections explicit **only** when calling the analytical scorer.
The delay recurrence, physical inputs, solver runs and budgets stay the
same. Also record the original scorer's diagnostics with implicit zeros
for transparency. The six flow ratios based on roundoff have no physical
interpretation.
