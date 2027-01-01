# D14 measurements on full GasLib topologies

The `d14_full_networks` benchmark imports entire GasLib `.net` and `.cs`
files. It checks the node count, arc count by family and object identity
before and after converting flows to SI units. When a solve converges,
it also checks coverage of pressures, flows and pipe inventories in the
result. [GasLib topologies](https://gaslib.zib.de/data.html) · [GasLib-135](https://gaslib.zib.de/testData.html)

| Network | Nodes | Pipes | Short pipes | Valves | Resistors | Stations | Regulators | Total arcs |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| GasLib-135 | 135 | 141 | 0 | 0 | 0 | 29 | 0 | 170 |
| GasLib-582 | 582 | 278 | 269 | 26 | 8 | 5 | 23 | 609 |
| GasLib-4197 | 4 197 | 3 537 | 343 | 426 | 28 | 12 | 120 | 4 466 |

The `published` scenario draws its flows from the `.scn` nominations in
the pinned corpus. The 582 and 4197 cases use `nomination_mild_618.scn`
and `nomination_hot_2476.scn`. Fixed values are preserved. For a flow
range, the benchmark takes its midpoint. Flow at the source selected as
the pressure reference remains unknown during simulation. Volumetric
flows are converted at 101 325 Pa and 273.15 K using pure methane density
from GERG-2008. This explicit choice provides a common convention across
the three networks. In `synthetic`, active outlets each withdraw 0.02 kg/s
and the same rule determines reference pressures. On the 582, the first
other inlet in lexicographic order also supplies 0.02 kg/s, activating
both gas compositions in the quality calculation.

Controls are specified explicitly. Stations with internal bypasses operate
in bypass except in the GasLib-582 variant. Active pressure regulators use
their imported setpoint when available. Other regulators use a declared
bypass if available or receive a downstream setpoint computed from data or
values declared in the benchmark. For the published nomination, GasLib-582
uses the A-H1 cross-check isolations, a reference pressure at `source_14`
and all five stations in service at 55 bar absolute. The synthetic 582
reopens external paths, shuts down stations 1 to 4 and selects internal
bypass at station 5. It closes regulators 1 and 2, whose ports are connected
by lossless external paths. For GasLib-4197, decision `dG_11_d_1` from
`GasLib-4197-v1-20211129.cdf` closes `valve_425` and `valve_427`, sets the
`compressorStation_10` bypass to forward flow and activates `controlValve_8`.
The engine applies imported fixed terminal losses in the positive-flow
branch of active regulators. The published scenario preserves that form.
For active devices, the synthetic scenario sets missing reference flows
for positive losses to each device’s maximum flow. This assumption appears
in the provenance record and selects a quadratic law for the losses in
question. Closing a device is a control action that keeps its arc in
the network. The benchmark prints control maps and hashes of the files
and conditions. [582 cross-check conditions](../../diagnostics/compressor-bypass-582/README.md) · [Regulator loss convention](../../../../architecture/adr/l5a-pertes-regulateur-gaslib.md)

The steady-state benchmark reports the median of five cold solves, excluding
import and GERG table construction. The thermal and quality study uses two
gas compositions and declared injection and ground temperatures. The transient
run uses TR-BDF2 with controlled steps between 60 and 300 s, cells up to 2 km
long and a symmetric ramp raising withdrawals by 0.01% at midday. The initial
steady-state solve is timed separately. N−1 runs the full core catalog with
fixed controls and reuses the nominal state when available. The catalog
lists pipes, short pipes, valves, pressure regulators, stations, machines and
inlets. Resistors remain in the network and have no dedicated failure type
in this catalog. In the synthetic variant each inlet can supply up to total
demand and each outlet retains its imposed flow. Reporting distinguishes
campaign completion, diagnostics and compliance with the budget.
NoVa retains its verdict and IPOPT diagnostics.

## Simulation times and thresholds

The [21 December comparison](courant.md) reports medians of 10.276 and 10.369 s
over twenty pairs with the new inverse Courant bound calculation.
Trajectory hashes match. The 2 s target remains unmet.

The [20 December report](bilan-20-decembre.md) gives a median of 9.858 s over five GasLib-135
simulations with phase timing disabled. It distinguishes the 2 s target,
the relative 20% check between versions and the limitations of comparison
with SIMONE.

The [passive layout comparison](consolidation81/README.md) measures a
single worker with two pipe storage laws on GasLib-135. The full series
digests match between builds. Both median durations remain above 2 s.

## Successive engine comparisons

The [compact residual calculation](residus-compacts.md) separates the four balance values
from local derivatives. Over [twenty pairs against `ff83678`](residus-compacts-mesures.md),
median simulation time falls from 10.666 to 10.134 s with no change in
observed outputs. All 29 stations remain in forced bypass.

[Spatial term reuse](reemploi.md) was measured against the refined density version,
using two threads and identical outputs. Median simulation time falls
from 11.026 to 9.766 s in a new paired campaign on a shared workstation.

The [continuity and friction campaign](optimisation-600bb6e.md) compares the candidate from
the first comparison with `600bb6e` on the same schedule. The subsequent
[one- and two-thread timing study](parallele.md) uses the engine with the GERG
refinement. Do not add the percentages from the two campaigns.

## Direct comparison on GasLib-135, 20 December 2026

The campaign compares `16bf133` with `fe2a512` on the published day.
The second binary prepares the isothermal table and reuses work arrays.
Both instrumented executables use two Rayon threads on a shared workstation
with a two-CPU quota and no pinning. A warmup pair precedes twenty pairs
in alternating order. The maximum step remains 300 s with the step-doubling
estimator.

| 24 h measurement | Base `16bf133` | Candidate `fe2a512` |
|---|---:|---:|
| Median simulation time (s) | 17.530 | 12.450 |
| 95th percentile simulation time (s) | 18.023 | 12.778 |
| Maximum simulation time (s) | 18.457 | 12.810 |
| Median process time (s) | 18.369 | 13.302 |
| Median CPU time (s) | 28.982 | 20.777 |
| Median peak RSS (KiB) | 585698 | 586378 |
| Median assembly time (s) | 7.256 | 6.092 |
| Median history time (s) | 2.470 | 1.238 |
| Median Newton time (s) | 10.252 | 8.279 |
| Median preparation time (s) | 0.882 | 0.620 |
| Median results time (s) | 2.873 | 1.574 |

The candidate is faster in 20/20 pairs. Median simulation time drops by
29.0%. The ratio of medians is 1.408×. Median peak RSS increases by
680 KiB. The two versions record 0/20 and 0/20 simulation runs below the
2 s target. Computational phases overlap, and process time also covers
import, initialization and serialization.

All 42 runs, including warmup, reach 86 400 s with 3 533 cells, 288
accepted steps, zero rejections, 1 728 stages and two numerical
factorizations. The serialized sample and terminal-state hashes match.
Phase counters are identical. The benchmark reduction script reproduces
the original report from the log. Observations on this shared workstation
remain exploratory. The [hourly cap test](../../transient/b13/README.md#quiet-day-on-gaslib-135-20-december-2026)
measures two estimators using one thread and a different schedule.

The [condensed record](mesures-fe2a512.json) retains the run order, measured times and counters.
It includes both paired campaigns on the 135 and all six runs on the 582.
It records the reduction scripts’ results for trajectory differences and
limit checks. Hashes identify the logs, executables and trajectories
checked during the original run. From the repository root, the following
command recomputes the statistics and compares them with the three
READMEs using the Python 3.10 or later standard library.

```bash
python3 -B docs/science/validation/benchmarks/d14-full-networks/verifier_mesures.py
```

## Reproduction

### B13, published transient on GasLib-135

Prepare the data with `scripts/fetch-import-corpus.sh` and use the prebuilt
project backend image (Rust, IPOPT, Python 3.10 or later).

#### Exploratory timing on a shared workstation

From the repository root on Linux with cgroup v2, record the resources
visible on the host and use the [CPU launcher](../../../../../scripts/cpu/budget.py).
It allocates a share of the overall budget of up to four CPUs without
setting affinity. With 22 accessible processors and a two-CPU share,
the benchmark compares one and two threads. Four threads remain unavailable.
A share below two CPUs allows only the sequential reference. Other
simultaneous GazFlow jobs must also use this launcher to stay within the
overall limit.

```bash
set -eu
D=docs/science/validation/benchmarks/d14-full-networks
mkdir -p docs/temp
out=$(mktemp -d docs/temp/b13.XXXXXXXX)
python3 -B "$D/measure_d14.py" host --shared > "$out/host.json"
python3 -B scripts/cpu/budget.py --workers 2 --scenarios 1 --threads 2 -- \
  bash -eu -c '
    D=$1
    out=$2
    cargo bench --locked -p gazflow-io --features nlp-ipopt,d14-timings \
      --bench d14_full_networks --no-run --message-format=json > "$out/build.jsonl"
    D14_BINARY=$(python3 -B -c "
import json, sys
path, = [m[\"executable\"] for m in map(json.loads, sys.stdin)
         if m.get(\"executable\") and m[\"target\"][\"name\"] == \"d14_full_networks\"]
print(path)" < "$out/build.jsonl")
    export D14_BINARY
    python3 -B -m unittest discover -s "$D" -v
    python3 -B "$D/measure_d14.py" run "$D14_BINARY" "$out/raw.jsonl" \
      --host "$out/host.json" --pairs 1 > "$out/summary.json"
  ' b13 "/app/$D" "/app/$out"
python3 -B "$D/measure_d14.py" reduce "$out/raw.jsonl"
```

The `host --shared` record specifies `mode: shared`. The log retains the
allocated share and computation limits. Launch and replay compare recorded
capacity, share and effective quota. Logical processors on the same physical
core may remain accessible. A missing quota, an excessive request or the
`--dedicated` option stops the acceptance test. Timings remain exploratory
even after twenty pairs. The report states `decision_eligible: false`.

#### Historical fixed-affinity protocol and qualification

This protocol supports replaying old logs and preparing qualification on a
machine already dedicated to the benchmark. On a shared workstation, use
the previous command. Observe the [shared budget](../../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization).
Run `host` directly on the workstation before applying Docker restrictions.
It records affinity, physical processor and core pairs, and cgroup v2 quotas
visible up to the root, and proposes one logical CPU per distinct core.
Verify that parent group quotas are visible. The command below runs a
one-pair test. Qualification conditions follow the command.

```bash
set -eu
D=docs/science/validation/benchmarks/d14-full-networks
mkdir -p bench-results
out=$(mktemp -d "$PWD/bench-results/b13.XXXXXXXX")
python3 -B "$D/measure_d14.py" host > "$out/host.json"
quota=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["cpus"])' < "$out/host.json")
cpuset=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["cpuset"])' < "$out/host.json")
docker run --rm -i --cpus="$quota" --cpuset-cpus="$cpuset" \
  -e CARGO_HOME=/usr/local/cargo -e CARGO_BUILD_JOBS=1 -e RUST_TEST_THREADS=1 \
  -e RAYON_NUM_THREADS=1 -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1 \
  -e D="/app/$D" -v "$PWD:/app:ro" -v "$out:/results" \
  -v "${GASLIB_DAT:-$PWD/back/dat}:/app/back/dat:ro" \
  -v gazflow-b13-target:/app/back/target -v gazflow-b13-registry:/usr/local/cargo/registry \
  -w /app/back "${GAZFLOW_BACK_IMAGE:-gazsim-back:latest}" bash -eu -s <<'SH'
cargo test --locked -p gazflow-core --features d14-timings --lib timings::
cargo bench --locked -p gazflow-io --features nlp-ipopt,d14-timings \
  --bench d14_full_networks --no-run --message-format=json > /results/build.jsonl
D14_BINARY=$(python3 -c '
import json
paths = [m["executable"] for m in map(json.loads, open("/results/build.jsonl"))
         if m.get("executable") and m["target"]["name"] == "d14_full_networks"]
path, = paths
print(path)')
export D14_BINARY
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/measure_d14.py" run "$D14_BINARY" /results/raw.jsonl \
  --host /results/host.json --pairs 1 > /results/summary.json
SH
python3 -B "$D/measure_d14.py" reduce "$out/raw.jsonl"
```

Before and after every run the [launcher](measure_d14.py) checks the binary hash,
CPU model, container quota and affinity. It retains all three native
one-thread limits. Before the study the benchmark checks the Rayon pool
size, declared `GAZFLOW_D14_WORKERS` budget from 1 to 4, available
parallelism and `OMP_NUM_THREADS=1`. Host capacity below two requires
limiting the single worker’s CPU time to half the available capacity.
For host quotas invisible from Docker, the initial record remains the
operator’s declaration. The launcher does not coordinate server clients
or other containers.

The same binary runs two separate comparisons, 1 versus 2 and then
1 versus 4 Rayon threads, subject to allowed thread counts. With one
thread it runs only the reference. Each comparison starts with one warmup
per variant and then alternates order for each pair. With four threads
available, the command runs eight times in all. To compare two instrumented
binaries, add `--candidate /chemin/variante --threads 1` and vary only one
parameter. Retain compiler and dependency versions, build options, inputs,
configuration and raw log. The `--dedicated` option certifies a dedicated
machine and requires at least `--pairs 20`, totaling 84 runs for the two
comparisons. Any series on a shared workstation remains exploratory
regardless of sample size. Historical eight-thread measurements remain
separate.

The reduction script rejects truncated series, out-of-order pairs and
differences in inputs, serialized trajectory, counters or diagnostics
starting with warmup. Excluding warmup, it computes median, nearest-rank
p95, maximum, speedup based on medians T(1)/T(n) and speedup divided by
thread count. The 2 s target applies only to `simulate`. Newton times
include assembly and linear solves, among other operations. Phase times
therefore cannot be added. Gas properties remain included in the times
of calling operations. Elapsed process time, CPU time and peak resident
memory in KiB also include import, preparation, in-memory sample
serialization and SHA-256 hashing. The peak includes the instrumentation’s
JSON buffer. This benchmark excludes archiving, the interface and campaigns
of concurrent scenarios.

### Other studies

In the same resource-limited container, the four variables
`GAZFLOW_D14_WORKERS=1 RAYON_NUM_THREADS=1 OMP_NUM_THREADS=1 GAZFLOW_D14_STUDY=steady`
can precede `"$D14_BINARY" --bench`. Without `d14-timings`, phase counters
and sample serialization are disabled.

`GAZFLOW_D14_DATASET` selects a network and `GAZFLOW_D14_STUDY` selects
one of `steady`, `thermal_quality`, `transient`, `n1` and `nova`.
With `GAZFLOW_D14_SCENARIO=synthetic`, the launcher uses the low flows
and controls detailed above. The benchmark prints one JSON record per
study and returns a nonzero code if a target is exceeded or a study fails
or remains unresolved.

## Historical records on the reference workstation

The [JSONL records](measurements.jsonl) retain inventories, hashes, controls, Newton iterations,
verdicts, Rayon pool sizes and pinned CPUs per run. The [D14 table](../../../model/07-numerics.md#budget-d14-on-complete-networks)
lists all ten targets. Measurements used a single Core Ultra 7 155H workstation
(Linux x86-64, Rust 1.88 in Docker). These records predate the paired campaigns
of 20 December 2026. Concurrent simulations and builds loaded the workstation
during several reruns. Measurements under heavy load are marked.

- **GasLib-135, steady state.** The first median was 6.659884 ms, followed
  by 18.870069 and 28.536634 ms under heavy load. The solver used nine
  iterations in each of the five samples of each run.
- **GasLib-135, transient.** The two runs completed 86 400 simulated seconds
  in 81.076531 s and then 567.421207 s under heavy load. Timing excluded
  steady-state initialization. In both cases the 141 pipes covered 3 533
  cells, and the ramp finished with 288 accepted steps, no rejections
  and 5 184 factorizations. The cumulative linepack balance error was
  `6.103153e-6 kg`.
- **GasLib-582, published nomination.** The first cold solve stopped at
  structural rank 574/575 with a zero numerical pivot. Times to rejection
  were 177.793 ms for the isothermal case, 551.711 ms for thermal modeling
  with both gas compositions and 662.714 ms for transient initialization.
  The discretized transient system had rank 1 810/1 811. Pseudo-transient
  continuation exhausted its iteration limit on all three runs.
- **GasLib-4197, published nomination.** With all valves open, the solver
  rejected indeterminate circulation at the station 10 bypass. CDF controls
  removed this first obstacle. The next two cold runs stopped under the
  old law, which required a reference flow for fixed regulator terminal
  losses. The two-thread check took 42.364 ms for steady state and
  59.549 ms for transient initialization. Eight threads confirmed the
  same rejections in 150.823 and 125.821 ms.
- **GasLib-4197, synthetic low flow.** Declared loss references allowed
  assembly. The Newton merit function plateaued and continuation exhausted
  its iteration limit across the 4 466 arcs after 4.118 s for steady state
  and 10.042 s for transient initialization.
- **GasLib-582, synthetic low flow.** The isothermal steady-state solve
  converged over all 609 arcs in 29.416507 ms, with four iterations in all
  five cold solves. Thermal and quality coupling was rejected after 1.790 s
  because circulation at `source_4` lacked provenance in the state passed to
  the mixer. Before correction the hydraulic probe gave `−1.387779e-17 kg/s`
  in `shortPipe_31`, oriented from `source_22` to `source_4`. Both inlets
  have exactly zero injection. The actual flow in `pipe_248` is `0.04 kg/s`.
  The relative balance residual of `1.013e-16` falls below the `1e-12`
  threshold. The contracted-flow recovery test reproduces this residual
  with both signs. After correction the probe finds exactly zero flow on
  `shortPipe_31`, with unchanged `pipe_248` flow and relative balance residual.
  In release mode all five cold solves of the thermal coupling converge
  on the same network. The median is 28.619123 s with times from 27.138
  to 30.581 s. The isothermal rerun under load gives a median of
  107.772689 ms, with four Newton iterations in all five solves.
  The isothermal transient completes 86 400 simulated seconds in
  189.532276 s on eight threads under load. It covers 896 cells across
  278 pipes with 288 accepted steps, no rejections and 5 184 factorizations.
  The cumulative linepack balance is `−6.751130e-9 kg`.
- **GasLib-582 N−1, published nomination.** The 641 requests cover 601 arcs,
  nine machines and 31 inlets. Since the nominal solve failed, the benchmark
  measures a cold diagnostic campaign and reports warm start unavailable.
  The 641 requests return in 42.450 s on eight threads under load and
  59.761 s on four threads. Both runs yield 96 isolations, eight cases of
  proven hydraulic infeasibility and 537 unresolved cases. The synthetic
  run reuses the nominal solution as a warm start. It takes 22.803 s for
  259 isolations and 382 unresolved cases across 641 requests.
- **GasLib-135 NoVa.** The continuous solve with fixed controls examines
  one configuration over all 170 arcs and replays a feasible point.
  IPOPT completes the second phase with status 0. The four-thread run
  takes 3.892 s and the eight-thread run under heavy load takes 6.564 s.
  Compliance with the 5 s budget remains unconfirmed.

## Fixed-step day on the 582 (work package 2C)

The `gazflow-io/tests/transient_day_582.rs` test uses this benchmark’s
synthetic 582 scenario with a sinusoidal withdrawal profile of ±10%,
an imposed step of 300 s and hourly output. The historical record shows
313 steps without reduction, a cumulative balance of `4.65e-8 kg` and
62 s in debug mode. [Details and assumptions](../../../model/07-numerics.md)

The core transports gas described by bulk properties during transient
runs. The `transient_global_gas.rs` test verifies this on a two-source
Y network. On GasLib-4197 the C05 test on 17 December 2026 without parcel
reduction reached 24 h in 808 accepted steps, with 701 nodal pressures
outside limits at the end. The reference with 256 parcels per pipe
stopped at 81 225 s. The C05 comparison remains incomplete and the
all-open scenario violates the published ranges. The 582 timings apply
to its own scenario. [Bulk gas properties and the C05 day](../../transient/c05/README.md)

## GasLib-135 transient reruns

Reusing factors alone (`cbbad9b`) preserves nomination, controls,
mesh, 288 accepted steps and zero rejections. It reduces numerical
LU factorizations from 5 184 to 1 730, a 66.6% decrease. The cumulative
linepack residual is `6.111289e-6 kg`, differing by `8.136285e-9 kg`
from the reference record. On the same eight cores this rerun took
645.972408 s. The workstation’s one-minute load average ranged from
56.69 to 74.41 during measurement.

Combining bypass contraction with reuse (`d3a449a`) cuts the count to
two numerical factorizations over 24 h. The nomination and control hashes
are unchanged, CPU affinity is identical and the mesh still has 3 533
cells. All 288 steps are accepted without rejection and all 29 stations
remain in bypass. The maximum local continuity residual is
`9.102e-12 kg/s`, at most `3.105e-12` relative to the dynamic terms.
The cumulative linepack residual is `1.195e-5 kg`, differing by `5.844e-6 kg`
from the reference record. The JSONL record contains the terminal-state
pressure and flow hash.

This rerun took 518.265138 s with an observed one-minute load average of
38.83 to 48.16. The 2 s target is still exceeded. Load variations between
runs prevent attributing timing differences solely to the variant.

## Full GasLib-135 transient profile

The gperftools profile of the first full run contains 25 641 CPU samples
on four Efficient cores distinct from those used for the reference
measurement. The profiled run reaches the same 86 400 simulated seconds,
3 533 cells, 288 accepted steps and 5 184 factorizations. Its instrumented
runtime of 282.374 s characterizes only this profile.

| Function | Share of samples including calls |
|---|---:|
| Local cell closure during assembly | 48.1% |
| Density calculation | 23.5% |
| Hydraulic interpolation of the GERG table | 16.2% |
| Darcy factor from Colebrook, main variant | 15.5% |
| Numerical LU factorization | 11.9% |

Inclusive percentages overlap. The 18 factorizations per accepted step
include the full-step trial and both half steps. The two approaches to test
here are factor reuse when active branches remain compatible and lower
local evaluation costs for the table and Colebrook law. Local pipe
condensation may also reduce system size. [Detailed profile](profile-135.txt)

## GasLib-135 transient, step doubling and fixed steps

`GAZFLOW_D14_ADAPTIVE=0` switches the benchmark to fixed steps
(maximum 300 s, two stages per step, [details](../../../model/07-numerics.md#fixed-step-operation-mode)).
On GasLib-135 over 24 h with 8 Rayon threads and one run per mode on
a workstation with concurrent loads, doubling takes 10.39 s before the
change and 9.94 s after (288 steps, 1 728 stages). Fixed steps take
3.24 s before and 3.33 s after (288 steps, 576 stages, no reduction).
Two further runs under a load of 6 to 7 yield 10.98 and 11.58 s for
doubling and 3.80 and 3.75 s for fixed steps. Run-to-run differences
exceed those between versions, which execute the same code on this path.
Fixed steps cut runtime by a factor of about 3. The numerics report
documents the trajectory difference between modes on `transient_reference`.

`GAZFLOW_D14_OUTPUT_EVERY=3600` adds hourly breakpoints with the same
demand curve and computes detailed results only at these times.
`GAZFLOW_D14_ON_DEMAND=0` retains the breakpoints and computes all results.
In six interleaved runs under load (6 to 7), the three variants give
10.98 to 11.99 s for doubling, excluding one 15.3 s run under load,
and 3.55 to 3.96 s for fixed steps. No difference can be attributed to
on-demand computation. Only the last stage already built the detailed
result, and balances, state and cell diagnostics still run at each step.

## Historical results on 20 December 2026, prepared gas table

The engine prepares a view of the isothermal row for single-composition
tables. Computing the residual and its first derivative no longer constructs
second derivatives. Scalar diagnostics retain all eight properties and
their validity checks. General paths remain available for mixtures,
thermal tables and second derivatives. See the [gas model](../../../model/01-gas.md).

Both instrumented executables used identical build options, two Rayon
threads and a shared two-CPU quota without pinning. Two warmups preceded
twenty alternating AB and BA pairs without any concurrent GazFlow campaign.
Simulation times exclude initialization and serialization. Elapsed process
time includes both.

| GasLib-135 measurement, 24 h | Base 16bf133 | Prepared table |
|---|---:|---:|
| Median simulation time | 18.556 s | 15.202 s |
| 95th percentile | 19.153 s | 15.613 s |
| Maximum | 19.332 s | 15.777 s |
| Median process time | 19.499 s | 16.102 s |
| Median CPU time | 30.713 s | 24.158 s |
| Median peak RSS | 572.15 MiB | 571.88 MiB |
| Median assembly time | 7.667 s | 6.408 s |
| Median history time | 2.637 s | 1.954 s |
| Median results time | 3.009 s | 1.615 s |

All twenty pairs favor the prepared table. Median simulation time falls
by 18.1%. Phase times overlap. Linear solve time stays near 0.4 s and
factorization near 0.003 s. No run takes under 2 s. All 42 runs retain
the same sample and terminal-state hashes, call counters, balances and
all 1 728 stages of the 288 accepted steps without rejection.
One additional run per binary produces two identical 2 653 739-byte
files for pressures, flows and linepack. The hashes identify executables
on this workstation and depend on the build toolchain.

| Item | SHA-256 |
|---|---|
| Base executable | `f4987009e3ac82e6a0da16e7293c305d47402e3dcc35a4951cd5204678ee7c37` |
| Executable with prepared table | `c77ff501ef9f696d3537efb19ca96e968731ab6d6fef6a9c191094c47eab8962` |
| Serialized samples | `bf79d17259f07e38ab8620bb7841164f7fc0f8ab185b1bd090347543407b505c` |
| Pressures, flows and linepack | `69fcd265a87b45e3141f5f3f5f812585ca33d66e12f349db6cd3ccdcc582ff4e` |

Rerunning the reduction script on the log produced an identical report.
This comparison of two GazFlow versions remains exploratory on the shared
workstation. See the [external benchmarks](../reperes-publics.md).

## Historical results on 20 December 2026, reuse of work arrays

Compare the binary with the prepared table from the previous campaign
against the binary that also reuses Newton arrays and cell history.
Both use the same procedure and network, 288 steps, 1 728 stages and two
threads without pinning. Base measurements differ between campaigns on
the shared workstation. Use the pairs from this series to measure the
additional effect of the change.

| Measurement | Prepared table | With reuse |
|---|---:|---:|
| Median simulation time | 14.173 s | 12.545 s |
| 95th percentile | 14.716 s | 12.798 s |
| Median process time | 15.035 s | 13.401 s |
| Median CPU time | 22.634 s | 20.901 s |
| Median peak RSS | 572.18 MiB | 572.54 MiB |
| Median history time | 1.828 s | 1.244 s |
| Median preparation time | 0.865 s | 0.625 s |
| Median Newton time | 8.990 s | 8.298 s |
| Median assembly time | 6.040 s | 6.111 s |

The first isolated run was unfavorable to reuse. All 20 alternating
pairs after warmup favor reuse, with an 11.5% drop in median simulation
time. Peak memory stays near 572 MiB and assembly cost does not fall.
Phase times overlap. No run meets the 2 s budget. The [first hourly-step test](../../transient/b13/README.md#historical-results-on-20-december-2026-before-the-final-rerun) used the prepared-table binary. The final rerun uses `fe2a512`.

The physical trajectory over 288 steps is byte-identical to that of
the base version. The reduction script finds the same sample and final-state
hashes in all 42 runs. Measurements remain indicative. Do not add the
percentages from the two series.

| Item | SHA-256 |
|---|---|
| Binary with prepared table | `c77ff501ef9f696d3537efb19ca96e968731ab6d6fef6a9c191094c47eab8962` |
| Binary with reuse | `37589fa3644e28b98acae87a244e4aaf2f86616a645a7c8059ac6d8a36f51b74` |
| Second campaign log | `fe3e82a030f197e49f60a373aed6cd4cd8c8aafbdf2f5ceda17bdfda9e8d4d10` |

### Checks in other regimes

All ten [triangle](../../transient/osiadacz_triangle/simone.md) trajectories with the initial parameters are reproduced
byte for byte. The four [Yamal](../../transient/yamal/README.md) trajectories, two synthetic D02 loads and
six [loaded 582 runs](../temoin-582/README.md) are unchanged except for timing fields.
At 300 s the 582 runs take 2.322 s, 2.358 s and 2.437 s. These three
replay timings do not form a paired comparison. Limit and refinement
checks retain the same verdict. All eight planning tests with the Cargo
feature `c12-prefix` pass, including rejections for incomplete or modified
history.
