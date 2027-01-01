# Generated networks, work package 78

Freeze [the generator](generate.py) and [all inputs](inputs.jsonl) before
solving. Seed 0x78AB2027, input SHA-256
`61b660da8bfd7d5498e554e98e5b7b23087863fe27e5a044f774beb2ab5d6dd7`.
The generator uses the high part of a 32-bit linear congruential draw.
For each of four families (recursive tree, ring, parallel links and
ladder), take three sizes. Cross every graph with both a swing and a short
pulse at two load ports. Keep all 24 cases, including interrupted runs.
This extends [work package 75](../holdout69/protocol75.md) after seeing its
results. There is no parameter selection or claim of statistical coverage.

## Seven fresh solutions per case

Use horizontal, frictionless pipes, ideal isothermal gas with R = 500 J/(kg K)
at 320 K and no convection. Start at rest at 3 MPa absolute, held at n0.
The two signed injections vary linearly between knots. Use TR-BDF2 at
relative Newton tolerance 10⁻⁸, 25 m cells and 125 ms steps for 10 s.
Apply each change separately to the baseline.

1. Bijectively rename nodes and edges in reverse numerical order and
   reverse both storage orders.
2. Reverse pipes of even index including the supply.
3. Combine the renaming and reordering with reversal of **all** pipes.
4. Multiply lengths, diameters, cell length, step size and all times by
   λ = 0.5. Multiply injections by λ².
5. Repeat for λ = 2.
6. Multiply the original signed injections by −1.5.

Require 80 accepted steps on each specified calendar, no reductions and
the specified integrator and cell counts. Reject incomplete, duplicate,
malformed or nonfinite observations. Check the fixed pressure, step and
cumulative mass defects ≤ 10⁻⁷ kg and nodal balance at every non-pressure
node ≤ 10⁻⁸ kg/s. Require both signs beyond ±10⁻⁸ kg/s on the free
junction side of at least one of the two terminal pipes during each run.

## Independent verdicts

* **Representation.** At time zero and all step ends compare every nodal
  pressure, every pipe point's pressure and oriented mass flow and total
  inventory. Undo pipe reversal by reversing the point order and flow sign.
  Keep maxima ≤ 0.001 Pa, 10⁻⁸ kg/s and 10⁻⁷ kg.
* **Similarity.** The wave speed stays 400 m/s. Scaling space and time
  together preserves travel time in steps. Port admittance scales as area.
  Thus pressure stays unchanged, flow scales by λ² and inventory by λ³.
  Compare in the transformed units with the same absolute budgets. For
  injection scaling alone, scale flow and excursions in pressure and
  inventory from rest by −1.5. Keep this linearity check separate.
* **Analytical accuracy.** On each baseline compare at all 81 times with
  the independent [travel-delay recurrence](../holdout69/acoustics.py)
  and [scorer](../holdout69/loop.py) at 8 Hz. Delays and knots are whole
  ticks. Include all free pressures and free endpoint flows, including
  supply. Keep ≤ 5% maximum point error and ≤ 5% overshoot relative to
  each signal's own peak absolute analytical excursion from rest. An
  undefined relative scale invalidates that comparison. Require ≤ 0.001 kg
  absolute inventory error independently of the internal balance check.

Report each failed comparison and preserve the maxima, affected analytical
probes and interrupted runs. Reject the overall campaign if any check
fails. A run missing its baseline cannot pass a paired check. Do not encode
an expected failure pattern as success. These checks cover one resolution
in dimensionless coordinates. They cannot establish convergence, accuracy
for real gas or active equipment, or agreement with field measurements.
