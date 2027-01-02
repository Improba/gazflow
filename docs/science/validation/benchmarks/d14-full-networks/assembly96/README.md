# D14 after the solver generality campaign

## Retained solver

The [protocol](../../../../../plans/generality-86-97.md#evaluation-policy)
compares reference `623c3cdf` with `a6348e46`. The latter is also the
final solver source after withdrawing the interpolation experiment.
The [measured samples and identities](paired86.json) cover the combined
changes, including [ordered single-worker assembly](../../../../model/assembly96.md).
They cannot attribute a speed change to any individual modification.

Use the [GasLib-135 D14 inputs](../README.md) with a 0.01% withdrawal
ramp and 29 stations in forced bypass. Each run simulates one day with
3,533 cells. Measurements used a Core Ultra 7 155H on Linux x86-64,
CPU 16, one worker, Rust 1.88 release builds and no concurrent GazFlow
jobs. Exclude one warm-up pair per law. Alternate execution order for
eight timed pairs per law. The ratio is the candidate duration divided
by its paired reference duration. Its median need not equal the ratio
of the two medians.

| Storage | Median before (s) | Median after (s) | Paired ratio min / median / max | Faster pairs |
|---|---:|---:|---:|---:|
| Isothermal | 5.545 | 5.047 | 0.814 / 0.920 / 1.094 | 6/8 |
| Thermal relaxation | 7.508 | 7.333 | 0.951 / 0.980 / 0.997 | 8/8 |

Both medians meet the 20% regression criterion. **All 36 executions
miss the 2 s objective.** The isothermal result varies substantially
between pairs. This is a local timing comparison under passive controls,
without evidence of performance on active station networks.

All 36 executions, including warm-ups, match the corresponding
[earlier inputs, trajectory hashes, balances and counters](../consolidation81/results.json).
Each run accepts 288 steps, rejects none and completes 580 implicit
stages. Isothermal storage uses two numerical factorizations and has
a signed linepack balance error of +6.98 × 10⁻⁶ kg. Thermal relaxation
uses four and has a balance error of −1.07 × 10⁻⁷ kg. These residuals
measure conservation, not the physical accuracy of inventory.

## Separate control for the withdrawn interpolation change

The [interpolation candidate](../../../holdout97/constant-boundaries.md)
changes both time-series hashes and both final-state hashes. Comparing
times across that change would confound different trajectories. The
[second experiment](paired97.json) therefore compares `5ddb1277` with
`623c3cdf` carrying the identical change to `schedule.rs`. Its measurements
are excluded from the retained solver comparison.

| Storage | Median before (s) | Median after (s) | Paired ratio min / median / max | Faster pairs |
|---|---:|---:|---:|---:|
| Isothermal | 4.988 | 4.930 | 0.978 / 0.989 / 0.999 | 8/8 |
| Thermal relaxation | 7.341 | 7.328 | 0.982 / 0.990 / 1.013 | 7/8 |

Within this comparison all 36 trajectories agree with their controls
and all miss 2 s. The step, stage and factorization counts match the
first experiment. The balance errors are +6.97 × 10⁻⁶ and −1.13 × 10⁻⁷ kg,
respectively. This passive benchmark cannot rule out the observed active
station failure.

## Reproduce

Use the [release build procedure](../consolidation81/README.md#repeat-locally)
with the unversioned GasLib corpus mounted for each worktree. Use distinct
Cargo targets and save the benchmark executables. For the second control,
take only the file `back/crates/gazflow-core/src/transient/schedule.rs`
from `5ddb1277` into a clean copy of the reference. Rebuild the workspace
crates. From the repository root in Docker, choose a free CPU and fresh
paths for each log.

```sh
d=docs/science/validation/benchmarks/d14-full-networks/consolidation81
taskset -c 16 python3 -B "$d/paired.py" /tmp/paired86.jsonl --run /tmp/base86 /tmp/head86
taskset -c 16 python3 -B "$d/paired.py" /tmp/paired97.jsonl --run /tmp/base97 /tmp/head97
```
