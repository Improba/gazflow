# D14 cost of sharing storage density

Compare the [storage candidate](../../../../model/perf102.md) at
`a9e40e5e` with `a5804da3`. The only other core change outside tests is
a pressure diagnostic which the benchmark does not call. The mesh has
3,533 cells on 141 pipes. The day uses the [GasLib-135 protocol](../README.md)
with a 0.01% withdrawal ramp and 29 stations in forced bypass. No active
control, GUI, export or network measurement is assessed.

## Method

The [runner](../consolidation81/paired.py) requires identical inputs,
trajectory and final-state hashes, counters and mass balances for every
pair, including warm-ups. It reverses order each pair. The first pair
per law is excluded from all timing statistics. The median of eight
paired ratios measures a different statistic from the ratio of medians.
The primary engineering question is whether more scenarios fit in a
fixed time budget.

Follow the [release build procedure](../consolidation81/README.md#repeat-locally)
with the unversioned data mounted in both trees and separate targets.
The measurement used Rust 1.88, Linux x86-64 on a Core Ultra 7 155H,
CPU 16, one worker and no concurrent GazFlow jobs. From `back/` in Docker
with the two binaries saved under `/qa`, run

```sh
taskset -c 16 python3 -B ../docs/science/validation/benchmarks/d14-full-networks/consolidation81/paired.py /qa/pairs.jsonl --run /qa/base /qa/head > /qa/paired.json
```

## Results

All 36 executions match. The [inputs and numerical identities](paired.json)
also match the [previous retained D14 run](../assembly96/paired86.json).
Every simulation accepts 288 steps and rejects none. There are 580
implicit stages with two numerical factorizations for isothermal
storage and four for thermal relaxation.

| Storage | Median before (s) | Median after (s) | Paired ratio min / median / max | Faster pairs |
|---|---:|---:|---:|---:|
| Isothermal | 5.780 | 5.843 | 0.899 / 1.016 / 1.179 | 2/8 |
| Thermal relaxation | 8.369 | 7.769 | 0.829 / 0.933 / 0.985 | 8/8 |

**Retain the shared evaluation for its thermal benefit.** The median
paired duration falls by 6.7% in relaxation. The isothermal median
paired duration rises by 1.6%. Both pass the existing 20% regression
gate and miss the 2 s objective. Do not promise faster isothermal
studies. The single-worker D14 sample does not establish a general
speedup on other networks or processors. The work saved in the focused
test excludes the cost of checking eligibility and passing density
and derivative values between cells.

A regression threshold is a guard against large slowdowns. Passing it
alone would not warrant extra code. The consistent thermal result,
unchanged trajectories and shared physical identity across storage
laws justify one implementation here. Treat isothermal cost as a
follow-up when measuring throughput on other machines.
