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
