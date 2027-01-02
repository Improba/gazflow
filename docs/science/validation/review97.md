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
