# Which numerical differences matter for a study?

The [review](review97.md) exposed two different problems. A reused
factorization can leave a small direction unresolved. A converged
implicit solution can also flatten a pressure dip. The second effect
is much larger on the examples below. Keep the original scientific
verdicts. Use this review to decide where further work is justified.

## How to decide

At planning, after the first quantitative comparison and before adoption,
record the decision, observable, time horizon and margin. Compare like
quantities in physical units. Include measurement resolution, calibration,
geometry and boundary uncertainty when available. Ask whether signs,
limit crossings, mode changes, peak timing, usable stock or accumulated
mass would change. Repeat with independent networks in the applicable
regime. Record runtime or a clearly identified proxy for work.

* Use exact identities to detect defects in algebra, indexing, orientation
  and conservation. A last-bit failure can be a valuable warning. First
  establish whether it affects convergence, decisions or accumulated error.
  The [station startup](holdout97/constant-boundaries.md) is a reason
  to retain an apparently small discrepancy as a regression example.
* Use the reference excursion when the question concerns sensor response
  to a transient. Compare absolute pressure against an actual pressure
  limit when the question concerns admissibility. An almost zero excursion
  is a poor denominator. Give the absolute gap in either case.
* Record the origin of each threshold. The 5% excursion and 1 g inventory
  limits in [78](generated78/protocol.md) are predeclared synthetic
  verification targets. They do not represent instrument uncertainty,
  contractual tolerances or regulatory limits. Never adjust them after
  seeing a result. Derive separate acceptance criteria from the intended
  use before a new qualification.

## Application to 24 signed acoustic inputs

The [calculation](generated78/impact98.py) compares the ordinary implicit
solution with a linear lossless travelling-wave solution at the same
81 dates per graph. For each of 24 trajectories, take the largest absolute
discrepancy over all observed nodes or pipe ends and times. The middle
column is the median of those 24 maxima. The last column is the largest
change caused by switching from Auto to [Verify](../model/verify98.md)
on the same mesh. This comparison uses absolute differences. No simulated
instrument resolution or field uncertainty has been supplied.

| Quantity | Median maximum error | Worst error | Largest Auto to Verify change |
|---|---:|---:|---:|
| Pressure | 284 Pa | 1,078 Pa | 0.000408 Pa |
| Port mass flow | 0.223 kg/s | 0.558 kg/s | 0.000000256 kg/s |
| Total linepack | 0.0180 kg | 0.0781 kg | 0.000000118 kg |

**Pressure margin.** At node n4 of `tree-0-pulse`, starting at 30 bar
absolute, the minimum sampled pressure is 29.95247 bar by the reference
and 29.96326 bar by the implicit solver, both at 7 s. The gap of about
10.78 mbar is only 0.036% of the starting pressure, yet about 23% of
the pressure drop. A lower bound strictly between these minima changes
the verdict at this node. No such operating limit is assumed. The
calculation makes no statement about a site or an unobserved peak.

**Flow and inventory.** In that same case at 10 s the reference flow
at the n1 end of e0 is 1.476 kg/s versus 0.918 kg/s in the implicit
calculation. A point error cannot be multiplied by a whole day to
estimate a delivery deficit. The largest inventory discrepancy occurs
at 9.625 s. It is 78 g against 12,164 kg initially, about 6.4 parts per
million of the initial stock and 4.9% of the maximum excursion of
1.602 kg. That scale matters for resolving this small disturbance.
Failure of the gram-level test alone does not establish a material
error in operational stock.

## Decision and next evidence

Keep Auto as the default. The [verification policy](transfer98.md)
increases numerical factorizations by a factor of about 36 on the
168 runs while barely changing the original 24 pressure traces.
That factor measures work, not wall time. Reserve Verify for diagnosing
sensitivity to tangent reuse. Do not spend additional iterations solely
to improve the representation count.

Prioritize resolving pressure extrema, timing and flow transients.
The [characteristic calculation](acoustic99/README.md) provides a
restricted reference. Further generalization should first quantify the
effect of dissipation, actual valve timing and boundary uncertainty on
a specified margin. Use synchronized records of pressure, flow and
commands at sufficient sampling resolution where available. Neither
the synthetic pressure example nor the factorization comparison
establishes field performance.

Run the scale analysis from the repository root. The optional second
command uses the [Verify output](transfer98.md#additional-cost-and-transfer-study).
It adds the last column of the table.

```sh
python3 -B docs/science/validation/generated78/impact98.py
python3 -B docs/science/validation/generated78/impact98.py --verify /tmp/verify98.log
```
