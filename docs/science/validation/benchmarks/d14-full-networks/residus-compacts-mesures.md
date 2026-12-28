# D14 · Compact residuals on GasLib-135

For the published day on GasLib-135, median simulation time falls by
**5.0%**, from 10.666 to 10.134 s. The ratio of medians is 1.052×.
The candidate is faster in 15/20 pairs and the median relative change
within pairs is −2.58%. Median peak RSS changes by -548 KiB. The two
versions record 0/20 and 0/20 simulations below the 2 s target, respectively.

| Measurement | Reference `ff83678` | Candidate `0b26a3a` |
|---|---:|---:|
| Median simulation time (s) | 10.666 | 10.134 |
| 95th percentile simulation time (s) | 11.419 | 10.928 |
| Maximum simulation time (s) | 11.442 | 11.440 |
| Median process time (s) | 11.637 | 11.101 |
| Median CPU time (s) | 18.096 | 17.440 |
| Median peak RSS (KiB) | 586902 | 586354 |
| Median assembly time (s) | 5.403 | 5.191 |
| Median history time (s) | 0.998 | 0.965 |
| Median Newton time (s) | 6.296 | 6.031 |
| Median preparation time (s) | 0.728 | 0.683 |
| Median results time (s) | 1.661 | 1.596 |

The candidate separates pipe residuals and their balance scales from
derivatives and spatial terms. Scalar evaluation can therefore write to a
smaller buffer. Assembly time decreases in 17/20 pairs and is included in
Newton time. Full process timing also covers import, initialization and
serialization. [Computing compact residuals](residus-compacts.md)

## Protocol and scope

The comparison uses the exact executable from `ff83678` and the candidate
identified by SHA-256 prefix `0b26a3a`. Both binaries are instrumented
with `d14-timings`. Initial screening favored the candidate in two of three
pairs. The main series uses the same binaries, with one warmup pair followed
by twenty pairs in alternating order, two Rayon threads and a two-CPU
quota without pinning. The scenario uses TR-BDF2 step doubling with a
maximum step of 300 s. [Benchmark protocol](README.md)

All 42 runs of the main series reach 86 400 s with 3 533 cells, 288
accepted steps, no rejections, 1 728 stages and two numerical factorizations.
The sample and terminal-state hashes, call counters and diagnostics agree
with the reference. [Condensed record](residus-compacts-mesures.json)

The candidate is faster in 9/10 pairs when it runs first and in 6/10 when
it runs second. The magnitude of the gain remains exploratory on this shared
workstation. The comparison covers the published GasLib-135 day with a
fixed gas table and 29 stations forced into bypass.
