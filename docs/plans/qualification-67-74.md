# Generality and reproducibility campaign, work packages 67 to 74

Baseline `1ca02397`. Read the [previous trials](calculs-61-66.md) before comparing
results. Retain the failed cases and historical timings. No new default physical
model or adjustment of the 5 Pa criterion is part of this campaign. A solver
agreement or an analytical test on an idealised model cannot qualify a field
network. Use bounded Docker jobs, at most four CPUs overall on the workstation.

## Decisions before comparison

| Package | Scientific or engineering question | Acceptance and counterexamples |
|---|---|---|
| 67 | Can a planning restart be independent of network size and the time of day? | Compare against fresh runs. Refuse incompatible histories, including an earlier slope change caused by moving a future knot. Keep the final independent replay. |
| 68 | Where do pressure, flow and inventory still depend on resolution? | Compare fresh solves on nested grids at identical times, change each axis separately, report incompatible or noncontracting series as unresolved. Keep separate physical units. Do not extrapolate through control switches. |
| 69 | Does the evidence extend to new networks and nominations? | [Reserved protocol](../science/validation/holdout69/protocol.md), committed before solving. Include reflections, reversals, absolute inventory and phase. Report every failed probe and distinguish observed convergence from analytical accuracy. |
| 70 | Is the CPU allowance consistent across launchers? | Test affinity, quotas, smaller user caps, 1 and 32 CPUs, nested and concurrent work. Target at most four compute workers by default, at most half the available CPUs with a one-worker floor. |
| 71 | Can the caller request refinement reproducibly? | Exercise opt-in controls through the study interfaces, reject invalid limits before solving and preserve old defaults. Keep experimental parallelism internal. |
| 72 | Can an imported network accidentally inherit demonstration controls? | Restrict defaults to a versioned built-in profile. Exercise collisions, overrides and replay as well as the genuine demo. |
| 73 | Can a public number be attributed to the wrong study? | Generate performance passages from the archives, check workload, units and pairing, and require swapped numbers and labels to fail. |
| 74 | Does the same solver give compatible results on two processors? | Run the native architecture protocol below. Keep all timings, even when they are slower. |

## Native architecture protocol

Use the [Osiadacz triangle](../science/validation/transient/osiadacz_triangle/simone.md)
with the versioned input, both friction laws and all five existing grids.
Run the same revision and locked dependencies with Rust 1.88.0 in release
mode on x86-64 and AArch64 Linux, one Rayon worker. Exclude builds. Run one
warm-up and five fresh processes per host. Time the entire example including
initialisation and JSON output. Report medians and ranges. Avoid ranking
processors from these heterogeneous hosted machines.

Require 49 half-hour samples including the initial point in each of ten cases,
all expected accepted steps, zero rejected steps, finite signals and at most
0.00001 kg absolute cumulative mass defect over all steps. Across repeat runs
and architectures allow at most 0.001 Pa, 0.000001 standard m³/s and 0.0001 kg
in pressure, flow and linepack respectively. These are numerical reproducibility
budgets, much tighter than the published physical discrepancies. Require the
same input digest and schedule. Reject missing hosts or comparators, duplicate
cases, malformed reports and emulation as performance evidence. A failed
comparison must remain visible even if both individual runs succeed.

## Findings and use

* **67**. [History eligibility](../science/model/checkpoint67.md) now depends on
  shared physical inputs and the commands on each side of a knot. Synthetic
  planning replays cover a 75 s frozen period and two locked periods. Keep
  a cold replay and measure the actual benefit before enabling reuse. This
  remains behind `c12-prefix`.
* **68**. The [five-run comparison](../science/model/refinement68.md) tests
  spatial and temporal contraction separately. Local reversals, incompatible
  event sequences and noncontracting errors can leave a case unresolved.
  A declining maximum over the network alone is insufficient.
* **69**. [All four reserved tests](../science/validation/holdout69/README.md)
  fail the 1 g inventory criterion. The short pulses exceed the local 5%
  target at 19 of 21 probes. [One further halving](../science/validation/holdout69/followup.md)
  improves 42 of 42 signals at shared times but leaves all four inventory
  failures. The largest defect in the internal balance is below 3 × 10⁻¹¹ kg.
  Compute the error in the integrated supply separately. Refining only in
  space often increases the error here. These experiments cannot validate
  active stations, mixture transport or the GasLib-4197 startup settings.
* **70**. [Compute budgets](../testing/cpu-budget.md) bound local worker pools
  and managed launches. Multiple independent processes need a shared quota
  to enforce an aggregate limit. A host with 32 visible CPUs allows at most
  four compute workers per local budget.
* **71**. [Local step ceilings and parcel refinement](../architecture/refinement71.md)
  are explicit study options. They are distinct from the five-run diagnostic.
  Keep a control case when the direction of transport changes.
* **72**. The [versioned demo profile](../architecture/demo72.md) requires
  matching provenance. Imported networks and custom nominations require
  their own operating assumptions.
* **73**. The [public timing examples](../../README.md#performance),
  [benchmark report](../performance.md) and [width comparison](../science/validation/transient/c05/pilotage60/README.md)
  use generated passages. Run `python3 -B scripts/check_science.py` to check
  them or add `--write-tables` to regenerate. The archived runs are unchanged.
* **74**. The [archived native workflow](../testing/workflow-history/native74.yml) used
  a 30-day artifact lifetime. [Run both sides locally](../testing/README.md#hosted-budget-and-local-suites). The comparison
  checks the largest pairwise difference at each sample over all twelve
  runs, including warm-ups. Recheck downloaded reports from the same
  checkout with `python3 -B scripts/native74/triangle.py "$(git rev-parse HEAD)" X64.json ARM64.json`.
  The report records the exposed CPU description, affinity, visible cgroup
  quota, kernel, compiler and binary digest. Unit tests exercise malformed
  reports, mismatched host labels and missing hosts. Single-machine repeats only test reproducibility on that host.

## Follow-up 75, transfer beyond trees

The [loop protocol](../science/validation/holdout69/protocol75.md) tests
whether representation affects the result. The [measurements](../science/validation/holdout69/transfer75.md)
separate orientation, renaming, storage order and amplitude. The same
analytical solver now uses explicit graph endpoints for both the original
trees and the cycle. Preserving orientation invariance cannot certify
a pulse or the inventory. Keep the 10⁻¹¹ interrupted run separate from
the completed 10⁻¹⁰ comparison.
