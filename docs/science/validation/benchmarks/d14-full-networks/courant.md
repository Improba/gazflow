# Cost of the inverse Courant check on GasLib-135

For the quiet day, median simulation time rose from **10.276 to 10.369 s**.
The median paired relative change was **−2.10%**. The candidate is faster in
13/20 pairs, including 7/10 when it runs first and 6/10 when it runs second.
None of the 40 measured runs met the 2 s target. The [measurements](courant.json) also include warmup.

| Median | Reference | Candidate |
|---|---:|---:|
| Simulation (s) | 10.276 | 10.369 |
| Process (s) | 12.622 | 12.534 |
| CPU time (s) | 19.754 | 19.665 |
| Peak resident memory (KiB) | 202100 | 201982 |

**The time saving over the day remains uncertain.** Comparing the two medians
gives a 0.91% increase. Comparing adjacent runs and taking the median of the
changes gives a 2.10% decrease. Workstation load varied during the campaign.
After the first six pairs triggered continuation, the candidate won 7/14 times
with a median paired change of +0.32%. The reduction in local evaluations can
be measured independently of these timings.

## Work avoided

Adjacent cells share a pressure at their junction. The [cell sweep](../../../../../back/crates/gazflow-core/src/assembly/system/transient.rs)
reuses the previous density and isothermal speed of sound when the absolute
pressures match bit for bit. This requires a fixed, shared gas table.
A local table per cell disables reuse. Extra memory is limited to one entry
per task, with no sharing across threads or sweeps. Complexity remains linear
in the number of cells.

The [64-cell test](../../../../../back/crates/gazflow-core/src/transient/pipe.rs) counts 65 property evaluations for 128 endpoints.
Each endpoint retains the velocity check with its own area and flow.
Tests cover a one-unit change in the last bit of pressure, excessive velocity
rejection, local gases and the selection order for the first rejection and
equal maxima in serial and parallel execution.

## Comparison on 21 December 2026

The reference is the binary from the [20 December report](bilan-20-decembre.md), built from
`f20088e`. The Git tree for `back` is identical at `ae9d35b`.
The candidate also includes the [restart fix](../../transient/b04-conditional-events.md#restart-after-a-jump). The record includes
hashes for the three source files measured and both executables.
After timing, five blocks in `step_control.rs` were reformatted without
changing the operations. The measurements cover the full versions.

Replay the [D14 benchmark](README.md) with Rust 1.88.0 and `nlp-ipopt`, without
`d14-timings`, using two Rayon threads and two shared CPUs without pinning.
Demand rises by 0.01% at noon and all 29 stations remain in bypass.
Use TR-BDF2 step doubling with a 300 s cap. Hashes are computed after
simulation. Process time includes hashing and initialization.

The warmup pair runs the reference first, then the candidate. Subsequent
pairs alternate order, with the candidate first in odd-numbered pairs.
The protocol calls for continuing the same series after six pairs if at
least three favor the candidate and the median change
`100 × (candidate time / reference time − 1)` is negative. The first six
pairs all favor the candidate and remain in the set of twenty. This
continuation rule and varying workstation load limit the conclusions.
The timings cannot establish speed relative to SIMONE.

All 42 runs agree on sample and final-state hashes, diagnostics and
counters. Each day reaches 86 400 s with 3 533 cells, 288 accepted steps,
no rejections, 1 728 stages and two numerical factorizations. This agreement
applies to the reference trajectory. Behavior with variable composition
remains untested here.
