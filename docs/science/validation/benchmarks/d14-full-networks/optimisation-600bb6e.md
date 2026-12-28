# D14 · Cost of Newton reporting and the Colebrook law

On the published day for GasLib-135, median simulation time falls by
**13.8%**. The new engine is faster in 20/20 pairs. The ratio of medians
is 1.160×. Median peak RSS changes by -180 KiB. The two versions record
0/20 and 0/20 simulations below the 2 s target, respectively.

| Measurement | fe2a512 | 600bb6e |
|---|---:|---:|
| Median simulation time (s) | 12.854 | 11.081 |
| 95th percentile simulation time (s) | 13.587 | 11.665 |
| Maximum simulation time (s) | 13.825 | 11.753 |
| Median process time (s) | 13.755 | 11.959 |
| Median CPU time (s) | 21.306 | 19.246 |
| Median peak RSS (KiB) | 585834 | 585654 |
| Median assembly time (s) | 6.181 | 5.928 |
| Median history time (s) | 1.280 | 1.275 |
| Median Newton time (s) | 8.472 | 6.732 |
| Median preparation time (s) | 0.654 | 0.658 |
| Median results time (s) | 1.627 | 1.535 |

This measurement predates the [GERG inversion refinement](../../cases/gerg-nist-grid/README.md).
Bitwise agreement applies only to the two versions in this table.

## What changed

The [convergence report](../../../../../back/crates/gazflow-core/src/assembly/system.rs) queries a flag for each equation instead of
looking up each continuity row in an ordered tree. The [scalar friction law](../../../model/02-pipe.md)
skips a repeat Newton iteration once the same floating-point value has
been reproduced exactly. Derivative calculations retain all five iterations.
Both changes were measured together.
Newton time includes assembly, so these times cannot be added.

## Reproduction and scope

Use the [benchmark protocol](README.md) and the two revisions
[`fe2a512`](https://github.com/Improba/gazflow/commit/fe2a51207a4d12c6a49ea585a614c52123463435)
and [`600bb6e`](https://github.com/Improba/gazflow/commit/600bb6efa3e1930fdbbef7dfb57f5e74a0b3cd85).
The first binary was the candidate in the previous campaign.
Both programs are instrumented with `d14-timings`. Use two Rayon threads
and a two-CPU quota without pinning on a shared workstation. Discard one
warmup pair, then run twenty pairs in alternating order with a maximum
step of 300 s. Process time also includes import and serialization.

The [condensed record](mesures-600bb6e.json) retains all 42 runs. Each covers 24 h with
3 533 cells, 288 accepted steps, no rejections, 1 728 stages and two
factorizations. The sample and terminal-state hashes match those from the
[previous campaign](mesures-fe2a512.json).
The [verification script](verifier_mesures.py) recomputes the statistics and checks hash
continuity. This shared-workstation measurement cannot qualify the 2 s
target. The records contain no SIMONE timings.
