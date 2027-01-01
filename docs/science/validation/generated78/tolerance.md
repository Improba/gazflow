# Secondary control of the Newton stopping tolerance

## Decision before the additional solves

The [primary study](README.md) at 10⁻⁸ failed 47 of 48 similarity pairs
and all 24 inverted loads. This follow-up was chosen after seeing those
results. It is a sensitivity test on known cases, independent of the
primary verdict.

Repeat all seven runs for each of the same [24 cases](inputs.jsonl).
Change only the relative Newton tolerance to 10⁻¹⁰. Use the same initial
conditions, fixed grids, continuity tolerance, 80-step budget and all
[original criteria](protocol.md). Pair each transformation with a new
baseline at 10⁻¹⁰. Compare the results with the archived 10⁻⁸ campaign.
Retain all interruptions and unavailable comparisons. Do not retry at
another tolerance or substitute a different time grid.

For each of the two geometric scales and the −1.5 load multiplier, require
all 24 pairs to complete and satisfy the original balance, reversal and
gap budgets (0.001 Pa, 10⁻⁸ kg/s and 10⁻⁷ kg). Keep representation checks
separate. Report the independent analytical comparisons at 10⁻¹⁰ for
every available baseline, retaining the 5% local error and overshoot
limits, 0.001 kg inventory limit and [dead-end treatment](ports.md).
Tighter algebraic convergence does not imply smaller discretization
errors. This experiment makes no change to default settings.
