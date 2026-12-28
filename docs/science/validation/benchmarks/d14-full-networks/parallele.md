# D14 · One or two threads with the refined density calculation

The [previous comparison](optimisation-600bb6e.md) used two engine versions with two threads each.
Here a single binary includes the [GERG refinement](../../cases/gerg-nist-grid/README.md). Only the number of
Rayon threads changes. The shared-workstation measurements cannot attribute
a gain or loss to the density correction.

<!-- chiffres:fils -->
| Threads | Median simulation time (s) | 95th percentile (s) | Median process time (s) | Median CPU time (s) | Median peak RSS (MiB) | Under 2 s |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 16.935 | 18.605 | 17.835 | 17.870 | 571.832 | 0/20 |
| 2 | 11.150 | 11.704 | 12.061 | 19.241 | 571.621 | 0/20 |
<!-- fin:fils -->

The one-thread median divided by the two-thread median is **1.519**.
The second thread reduces simulation time in all twenty pairs. CPU time
accumulates work across process threads. Peak resident memory covers the
whole process. The 95th percentile is the nineteenth of twenty sorted
observations. The 2 s target applies to simulation. The test contains
no SIMONE timing.

## Workload and checks

The [condensed record](parallele.json) identifies the binary, inputs, samples and
terminal state. The [reader](measure_d14.py) checks all 42 runs, including two warmups.
Each covers 24 h with 3 533 cells, 288 steps, no rejections, 1 728 stages
and two factorizations. The run imposes the published nomination, with
all 29 stations forced into bypass. The maximum step is 300 s with the
step-doubling estimator. Both thread counts yield matching hashes and
physical diagnostics.

The [time-step comparisons](../../transient/b13/README.md) use the same binary and return hourly results.
The reports with caps of [300 s](horaire-300.json) and [3 600 s](horaire-3600.json)
accept both estimators against the 150 and 75 s references at the
predefined thresholds. They do not measure differences between outputs.
These trajectories cover neither mode changes nor fast fronts.

## Differences between versions

The three GasLib files have identical hashes. However, the [flow conversion](../../../../../back/crates/gazflow-io/benches/support/full_network.rs)
uses GERG density at normal conditions. It changes from 0.7174442220849302 to
0.7174442220849301 kg/m³ between `fe2a512` and the refined version. This
one-unit difference in the last bit changes the hashes of the network and
conditions converted to SI units. Output hashes also differ. These two
versions therefore cannot form a pair with identical outputs.

The [trajectory differences](ecarts-288.json) cover the 288 step ends of the single-threaded
B13 step-doubling variant with a 300 s cap. The [reader](../../transient/b13/compare_builds.py) verifies the four
trajectories of each campaign separately. It then compares the 135 pressures,
170 flow rates and linepack at each doubling step without interpolation.
Maximum absolute differences reach 1.65 × 10⁻⁷ Pa at `sink_30`,
1.19 × 10⁻¹⁰ kg/s at `pipe_140` and 4.17 × 10⁻⁷ kg for linepack.
These include the combined effects of conversion and calculation. Their
small magnitude on this quiet day gives no guarantee for regime changes.

## Reproduction

Follow the [shared-machine procedure](README.md) with two CPUs and no pinning.
From `back` in the container, after building the instrumented binary and
mounting the host record, run the following commands.

```sh
D=../docs/science/validation/benchmarks/d14-full-networks
python3 -B "$D/measure_d14.py" run "$D14_BINARY" /results/raw.jsonl --host /results/host.json --pairs 20 > /results/summary.json
python3 -B "$D/compact_scaling.py" /results/raw.jsonl > /results/parallele.json
```

The [reduction script](compact_scaling.py) checks the raw log before extracting measurements.
Replay the four trajectories for each cap separately using the B13 protocol.
Timings depend on the machine and concurrent work.

To compare the two conversions after the B13 tests, pass the `step300`
directory of the `fe2a512` binary first, followed by that of this version.
The report gives the program hashes.

```sh
python3 -B "$D/../../transient/b13/compare_builds.py" /base/step300 /results/step300
```
