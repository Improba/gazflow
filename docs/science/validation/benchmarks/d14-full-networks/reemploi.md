# D14 · Reusing spatial terms in pipes

On the published day for GasLib-135, median simulation time falls by
**11.4%**. The new engine is faster in 20/20 pairs. The ratio of medians
is 1.129×. Median peak RSS changes by 1182 KiB. The two versions record
0/20 and 0/20 simulations below the 2 s target, respectively.

| Measurement | b064405 | f6262c7 |
|---|---:|---:|
| Median simulation time (s) | 11.026 | 9.766 |
| 95th percentile simulation time (s) | 11.487 | 10.072 |
| Maximum simulation time (s) | 11.563 | 10.463 |
| Median process time (s) | 11.942 | 10.655 |
| Median CPU time (s) | 19.146 | 16.700 |
| Median peak RSS (KiB) | 585396 | 586578 |
| Median assembly time (s) | 5.965 | 5.076 |
| Median history time (s) | 1.275 | 0.928 |
| Median Newton time (s) | 6.755 | 5.870 |
| Median preparation time (s) | 0.651 | 0.645 |
| Median results time (s) | 1.524 | 1.519 |

## What changed

The [pipe engine](../../../model/02-pipe.md#cell-history-and-newton-tables-in-transient-mode) reuses the spatial term for an identical hydraulic
state in a pipe system with a fixed gas table. The [cache tests](../../../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs)
compare residuals and Jacobians with a fresh calculation. All 29 stations
on GasLib-135 are forced into bypass. These results do not measure the cost
of active compression or a composition change.
Newton time includes assembly, so these times cannot be added.

## Reproduction and scope

Use the [benchmark protocol](README.md) and the two revisions
[`b064405`](https://github.com/Improba/gazflow/commit/b0644056b49adb60d1c4651de82a4724cd6549a1)
and [`f6262c7`](https://github.com/Improba/gazflow/commit/f6262c747d04b3ddfe794fae0f2a85e8991aa2a4).
The first binary is the one used in the one- and two-thread comparison.
Only formatting changed in the candidate code after timing.
Both programs are instrumented with `d14-timings`. Use two Rayon threads
and a two-CPU quota without pinning on a shared workstation. Discard one
warmup pair, then run twenty pairs in alternating order with a maximum
step of 300 s. Process time also includes import and serialization.

The [condensed record](reemploi.json) retains all 42 runs. Each covers 24 h with
3 533 cells, 288 accepted steps, no rejections, 1 728 stages and two
factorizations. The sample and terminal-state hashes match those from the
[one- and two-thread campaign](parallele.json).
The [verification script](verifier_mesures.py) recomputes the statistics and checks hash
continuity. This shared-workstation measurement cannot qualify the 2 s
target. The records contain no SIMONE timings.
