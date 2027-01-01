# Transfer to a loop and invariance checks

Freeze the [case](loop75.json) before running it. The graph contains a
cycle with unequal travel times. The identifiers do not encode connectivity.
The protocol extends [the acoustic study](protocol.md) after the tree results
were known. Keep those data and their original verdicts separate.

Use the same rest state, gas, frictionless linear equations, solver and
tolerances. Integrate the linear boundary histories over 10 s at 25 m and
125 ms. Check the original and the following representations independently
against one another at the initial point and all 80 step ends.

1. Bijectively rename nodes and edges, changing lexical order.
2. Reverse node and edge storage order.
3. Reverse alternate pipes, including the supply pipe. Compare points in
   reverse order and negate the mass flow in those pipes.
4. Combine the preceding transformations.
5. Apply all three and multiply every prescribed injection by −1.5.
   In the linear acoustic model the flow and perturbations of pressure
   and inventory must scale by the same factor. This is a separate test
   of linearity, inapplicable to nonlinear thermodynamics or friction.

Require maximum differences of at most 0.001 Pa, 10⁻⁸ kg/s and 10⁻⁷ kg,
including all internal pipe points for pressure and flow. Keep the 10⁻⁷ kg
limits on individual and cumulative balance defects. Require identical
step calendars and no reductions. Report failures without relaxing budgets.

Independently compare the untransformed numerical solution to the travel
delay recurrence at every accepted time. Keep the original 5% local signal
and overshoot limits and 0.001 kg absolute inventory criterion. Include
every free node and every free pipe end, including supply. This single grid
cannot establish convergence. Preserve the result even if the invariance
tests pass and the analytical comparison fails.
