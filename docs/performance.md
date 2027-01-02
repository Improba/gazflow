# Simulation performance

[Documentation](README.md) · [Validation matrix](science/validation/README.md) · [CPU budget](testing/cpu-budget.md) · [Benchmark procedure](testing/README.md#scientific-validation-and-performance)

## How to compare timings

Start with the same network revision, demand, station controls, gas properties and time step policy. Compare the resulting pressures, delivered flows and final linepack before comparing speed. Record the processor, [thread limit](../deployment/README.md#thread-count), solver revision and whether initialization, setpoint search and export are timed.

In the [shared-density study](science/validation/benchmarks/d14-full-networks/perf102/README.md),
the thermal simulation ran faster in eight of eight pairs on GasLib-135,
with a median paired time reduction of 6.7%. Isothermal runs were slower
in six pairs, with a median paired increase of 1.6%. The respective
candidate medians of 7.769 s and 5.843 s both exceed 2 s. The trajectories
and counters matched in all 36 runs, including warm-ups. These numbers
cover one worker with the stations bypassed.

The [generality campaign](science/validation/benchmarks/d14-full-networks/assembly96/README.md)
preserved GasLib-135 trajectories and counters in all 36 runs. Median
paired times decreased by 8.0% under isothermal storage and 2.0% under
thermal relaxation. The respective candidate medians of 5.047 s and
7.333 s both miss the 2 s target. The test uses one worker and forced
bypasses. It does not isolate a single code change.

In the [Colebrook follow-up](science/validation/benchmarks/d14-full-networks/friction85/README.md)
the candidate took 5.041 s in isothermal mode and 7.507 s with thermal
relaxation (medians for a GasLib-135 day). Both laws miss the 2 s target.
Despite fewer friction updates in isolation, the candidate ran faster
in only three of eight pairs for each law. Compare each campaign against
its own reference on the same host.

The [earlier single-worker comparison](science/validation/benchmarks/d14-full-networks/consolidation81/README.md)
checks complete GasLib-135 trajectories before comparing time. Median
paired time fell by about 7% for both storage laws on the test host.
Both variants still exceed the 2 s target. For five-run refinement, the
[compact Rust diagnostic](science/model/memory79.md) reduces peak resident
memory by 75.5% and 81.6% on two constructed networks.

The [native triangle protocol](plans/qualification-67-74.md#native-architecture-protocol)
compares complete processes on two Linux architectures. One process solves
ten cases, each lasting one simulated day. Its timings have a different scope
from the following network benchmarks.

<!-- chiffres:native74 -->
### Native triangle comparison

The [paired run](https://github.com/Improba/gazflow/actions/runs/53120352100)
at `a01f1c38` used one Rayon worker and a two-CPU quota. Across
both hosts and all twelve executions, the maximum difference was zero
for every sampled pressure, standard flow and inventory. The largest
absolute cumulative mass defect was 1.180e-06 kg.

| Linux host | Median (s) | Minimum (s) | Maximum (s) |
|---|---:|---:|---:|
| `x86_64` | 2.644 | 2.598 | 2.740 |
| `aarch64` | 3.792 | 3.788 | 3.821 |

Each row excludes one warm-up and covers five measured processes.
The [archived summary](science/validation/transient/osiadacz_triangle/native74.json)
records processor identifiers, binaries and individual times. Hardware
and runner load differ. These observations cannot isolate the effect of
the instruction set or establish accuracy against measurements.
<!-- fin:native74 -->

## Runtime for one simulated day

<!-- chiffres:GasLib-135 -->
### GasLib-135 on 28 December 2026

The [thread placement experiment](science/validation/benchmarks/d14-full-networks/pool66/README.md) used isothermal storage, the embedded TR-BDF2 estimator, a 300 s maximum step and a 0.01% withdrawal ramp. All 29 stations stayed in bypass. Each run accepted 288 steps. All 42 runs, including warm-up, reproduced the reference trajectories and final state fingerprints.

| Where the solver ran | Median simulation time | Median process time |
|---|---:|---:|
| Main thread | 3.450 s | 4.466 s |
| Rayon worker | 3.447 s | 4.422 s |

Neither variant reached the 2 s target. The experiment changes where the solver starts within the same two-worker configuration. It does not measure scaling with the number of threads.
<!-- fin:GasLib-135 -->

### Results from 27 December 2026

On [GasLib-135 with Newton Auto](science/model/newton60.md#comparison-as-of-december-27-2026), all 80 measured pairs reproduce
the reference trajectories and balances. Median time savings range
from **13.27 to 14.81%** depending on the storage law and error estimator.
With thermal relaxation and the step-doubling estimator, the median
falls from 13.900 to 12.062 s. The 2 s target remains unmet.
The default Newton policy is Auto. It can anticipate Jacobian evaluation
on eligible TR-BDF2 stages with fixed composition and a GERG table. The
table is opt-in. Direct calculations and mixture transport use the
reference method.

<!-- chiffres:GasLib-4197 -->
On [GasLib-4197, nomination 1590](science/validation/transient/c05/pilotage60/README.md#cross-check-without-new-correction), the controller adjusts the final
pressure at one source. With the same setpoint and 120 refined pipes,
one day takes **1 169 s at a maximum step of 75 s** and **1 556 s at
37.5 s**. The corresponding linepack deficits are 0.042 and 0.809 kg.
These individual timings exclude the setpoint search. They exceed the
target of 300 s per day.
<!-- fin:GasLib-4197 -->

The [controller with a restart at hour 23](science/validation/transient/c05/reprise62/README.md) reproduces the eight days
of the uniform-class configuration. Running the two cold-start checks
concurrently reduces the observed total time to **37 min 38 s** with
the revised transport model. This measures the full campaign. The
executable and machine load also changed between campaigns. At the finer time step, the final deficit
is 0.760 kg. [Automatic pipe selection](science/validation/transient/c05/calcul66/README.md) is evaluated separately on
nominations 1590 and 2476. The maximum difference from hourly pressures
with fine classes is 2.16 Pa across these two tests.

The [validation matrix](science/validation/README.md#work-packages-61-to-66) details the assumptions, thresholds and
limitations of these numerical comparisons.

### Timings before Newton Auto

| Network and scenario | Median runtime | Timing scope |
|---|---:|---|
| [GasLib-135, 10% peak and refill](science/validation/transient/b13/pointes/campagne/stock/grilles.md) | 6.48 s | Command with an isothermal GERG table, 29 stations in bypass and shorter steps after slope changes |
| [GasLib-582, two next-day schedules](science/validation/planning/cache42/README.md) | 6.66 s and 6.20 s | Integration of each plan with caching, excluding preparation |
| [GasLib-4197, 39 modified limits](science/validation/transient/c05/stabilite46/README.md) | 144.51 s with two threads and 140.95 s with four | Benchmark command with the initial guess already prepared, including reads and writes |

Note dated 25 December 2026. These timings used isothermal pipe storage.
The three rows above have not been timed again. With thermal relaxation,
the [default storage law](science/README.md#transient-pipe-storage), the GasLib-135 D14 day takes 12.2 s instead of
8.1 s on the same machine, a factor of 1.5 ([measured cost](science/model/02-pipe.md#thermal-relaxation-storage)).
On the 4 197-node network (direct equation of state, no table), a day
with 300 s steps took 295 s with relaxation versus 304 s with isothermal
storage in a single run on 25 December 2026. No overhead was measured.

In the four historical GasLib-4197 tests with 39 modified limits, each
day finishes in under five minutes. All 325 observations agree.
The 38 original pressure ceilings and the regulator’s minimum flow
remain violated. The timings exclude both setpoint search and
preparation of the initial guess.

The [54 comparisons at revision `1c341f2`](science/validation/benchmarks/performances-22-decembre.md) meet the 20% increase
threshold then in force against `410eb55`. Across the twelve GasLib
steady-state runs, the maximum increase is 2.3%. These tests do not
measure speed relative to SIMONE.
CI now measures the base and head revisions in four alternating rounds.
It blocks a pull request if a benchmark’s median increase exceeds 25%,
with increases over 10% in at least three of four rounds and a median
absolute difference above 10 ns, or if the geometric mean of the median ratios across all
benchmarks exceeds 1.10. On `main`, CI reports without blocking
([rule and reproduction](testing/README.md#scientific-validation-and-performance)).

[Detailed results by campaign](science/validation/benchmarks/performances-22-decembre.md#simulated-days) · [Comparison with SIMONE curves](science/validation/transient/osiadacz_triangle/simone.md)

<details>
<summary>Historical timings from 20 and 21 December 2026</summary>

On 21 December, the [Courant control comparison](science/validation/benchmarks/d14-full-networks/courant.md) on **GasLib-135**
gives a **median of 10.369 s** for a quiet day, compared with 10.276 s
for the previous version under the same conditions. Time savings over
the day remain uncertain. None of the twenty runs of the new engine
meets the internal target of 2 s. All 29 stations are forced into bypass.
Speed relative to SIMONE remains unknown.

The two measurements from 20 December below cover different scopes.

| 24 h case | Median runtime | What the measurement covers |
|---|---:|---|
| GasLib-135, demand up 0.01% at noon | 9.858 s | Simulation only, two threads, maximum step 300 s, five runs |
| Three-pipe triangle | 30.287 ms | Full process, one thread, 180 s step, twenty runs |

[Measurements, conditions and limitations](science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md)
· [Comparison with SIMONE curves](science/validation/transient/osiadacz_triangle/simone.md)

</details>

## Sampling and time step

**Is one output per hour enough?** For a [1% demand peak](science/validation/transient/b13/pointes/README.md), simulated
linepack at 21 h 38 min 45 s falls **139.64 kg below the lower of the
two hourly readings**. To verify a linepack margin, also examine the
times between readings.

![Simulated linepack between hours 21 and 22 on GasLib-135, sampled every 75 seconds.](assets/stock-horaire.svg)

[Paired comparison of reuse](science/validation/benchmarks/d14-full-networks/reemploi.md) · [Public comparisons](science/validation/benchmarks/reperes-publics.md) · [Model limitations](science/limitations.md)

**Which time step should I choose?** For the [10% peak](science/validation/transient/b13/pointes/raffinement.md), with the
requested minimum reduced to 15 s, step doubling meets the hourly
criteria with a cap of 30 minutes. At one hour, the linepack difference
reaches **11.61 kg** against a 10 kg limit relative to the 37.5 s run.
The mesh also affects linepack. These results apply to the tested
scenario with all 29 stations in bypass.
