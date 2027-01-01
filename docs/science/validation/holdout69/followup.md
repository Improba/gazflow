# Additional experiment after the first work package 69 results

The [initial protocol](protocol.md) gives four failures on absolute
linepack, even though the balance defects remain small. Two cases
also exceed the local 5% test. Retain the initial grids and verdicts.

Before any further runs, add exactly one uniform halving of both
increments on all four cases, to 6.25 m and 31.25 ms. A smaller time
step alone would violate the inverse CFL condition. Extend the budget
to 640 steps and keep 1,024 cells. Keep all physical settings, checks
and absolute thresholds unchanged. Evaluate the analytical recurrence
at 31.25 ms, with the same physical time windows. Compare errors on
the 80 dates from the original protocol to those at 12.5 m and
62.5 ms, including probes whose errors increased on that grid.
Keep this diagnostic separate from the original reserved test.

At every grid, partition the inventory error into two observable terms.

* Integrate the difference between observed and exact supply flow by
  endpoint trapezoids. The prescribed loads are identical. The analytical
  trapezoid is exact on each grid because the signal is piecewise linear
  on half-second intervals.
* Subtract this integral from the inventory error. This gives the difference
  between numerical storage and endpoint integration, including the initial
  mass discrepancy and any discrete balance drift. The solver uses internal
  stages. This term alone cannot be interpreted as a quadrature error against
  the continuum solution.

Report both terms at the instant of largest absolute error, their individual
maxima over time and the maximum absolute signed cumulative balance defect.
