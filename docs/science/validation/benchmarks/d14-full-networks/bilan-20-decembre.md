# What do GazFlow runtimes measure?

**None of the five reference simulations on GasLib-135 meets the 2 s target.**
On the triangle, a day takes a few tens of milliseconds. Size, settings
and timing scope differ. The comparison with SIMONE uses [published curves](../../transient/osiadacz_triangle/simone.md).
Comparing speeds requires a SIMONE measurement under the same conditions.

[Records from 20 December 2026](mesures-20-decembre.json) · [Validation matrix](../../README.md) · [D14 protocol](README.md)

## Two 24 h simulations

Both series use engine revision [f20088e](https://github.com/Improba/gazflow/commit/f20088ebd23ad72e844e9d8746efd49087753e98)
in Docker on a shared Core Ultra 7 155H with a two-CPU quota and no
exclusive assignment. The first run of each series is excluded.

| Case | Scope | Rayon threads | Measurements | Median | Minimum | Maximum |
|---|---|---:|---:|---:|---:|---:|
| GasLib-135 | Simulation only | 2 | 5 | 9.858 s | 9.787 s | 10.088 s |
| Triangle | Full process | 1 | 20 | 30.287 ms | 27.246 ms | 39.259 ms |

### GasLib-135, quiet day

Demand rises by 0.01% up to noon and then returns to its initial level.
All 29 stations remain in forced bypass. TR-BDF2 with step doubling covers
3 533 cells in 288 accepted steps without rejection, capped at 300 s.
The internal 2 s target applies to the `simulate` call. Timing excludes
the initial steady state and hash checks. Phase timers are off.

All six runs, including warmup, reproduce the sample and terminal-state
hashes of the [instrumented benchmark](residus-compacts-mesures.json). Median peak resident memory
for the process is 202 068 KiB. Verification streams the samples.
The old benchmark kept a JSON buffer in memory, so the memory difference
cannot establish a solver improvement. To estimate the benefit of compact
residuals, use the [paired comparison](residus-compacts-mesures.md) over twenty pairs with identical
instrumentation on both sides.

**Where does the remaining time go?** Subtract Newton time from each of
the twenty instrumented candidate simulations and take the median of
the differences. The remaining **4.109 s median** excludes assembly,
which is already part of Newton time. If other operations cost the same,
speeding up Newton alone would be insufficient to reach 2 s. This estimate
uses only the [instrumented measurements](residus-compacts-mesures.json).

### Three-pipe triangle

Timing includes startup, input reading, steady-state solution, 480 steps
of 180 s and JSON output for 49 timestamps. The 95th percentile is
35.815 ms, the nineteenth of twenty sorted times. All 21 outputs reproduce
the main case line from the [full program](../../../../../back/crates/gazflow-core/examples/simone_triangle.rs) byte for byte.
Differences from the 343 curve readings are reproducible. Linepack stays
below the SIMONE readings at every timestamp. Reproducible output may
retain a physical bias or a discrepancy due to input data.

## How does the step cap affect results?

The [three-peak benchmark](../../transient/b13/pointes/README.md) samples boundary conditions on the hour
and computes results at each accepted step. With a 1% peak and a 3 600 s
cap, median times are **2.280 s** for step doubling and **1.567 s** for
the embedded estimator. The latter takes under 2 s in five of five runs
for simulation alone and three for the full process. The 75 s reference
reveals a 139.64 kg dip in linepack between hourly readings.

With a 10% peak, both methods stop at noon at the benchmark’s 60 s floor.
With a requested minimum of 15 s, doubling meets the numerical criteria
at a 300 s cap in **21.923 s** on one run. At a 3 600 s cap, it finishes in
6.346 s but exceeds the 10 kg linepack threshold. The embedded method still
fails at both caps. Step doubling remains the default.

## GitHub regression check on 20 December

[Check 135](https://github.com/Improba/gazflow/actions/runs/50678457844) compares `f20088e` with `32c8b22`. Docker tests and
validation cases pass. **The performance check fails on both attempts.**
The [comparison script](../../../../../scripts/compare-bench.py) rejects any increase strictly above 20% in
unrounded Criterion medians for each operation. This is a relative
threshold between revisions. The transient 2 s target is an absolute time.

| Operation | [First run](https://github.com/Improba/gazflow/actions/runs/50678457844/job/156378451279) | [Second run](https://github.com/Improba/gazflow/actions/runs/50678457844/job/156395171238) |
|---|---:|---:|
| Factorization with 100 000 unknowns | 3.039 to 4.909 ms (+61.6%) | 5.897 to 5.385 ms (−8.7%) |
| Compressibility and derivatives on the mixture table | 649 to 686 ns (+5.7%) | 769 to 947 ns (+23.1%) |
| Comparisons above threshold | 1 of 54 | 1 of 54 |
| GasLib steady-state cases above threshold | 0 of 12 | 0 of 12 |

Each column compares the base revision followed by the proposed revision
on the same machine. Both revisions share the same Git tree for `back` and
the same measurement scripts. No operation exceeds the threshold on both
runs. These observations cannot establish the cause of the differences.

### Local check using the same binary

After one excluded warmup, ten consecutive runs of the same binary per
operation give five pairs. From the first to the second run of each pair,
changes range from −3.83% to +5.89% for factorization and −4.65% to +9.21%
for compressibility derivatives. Both local series stay below the threshold.
They assess repeatability on this machine and leave both GitHub verdicts unchanged.

For the next engine change, set the protocol and thresholds in advance,
alternate versions, verify trajectories and include a check using the same
binary on the measurement machine.

## Reproducing the checks

The [condensed record](mesures-20-decembre.json) separates simulation seconds, process milliseconds
and Criterion nanoseconds. Both triples for each GitHub comparison contain the
integer medians shown in the logs and the published change to one decimal
place. The comparison script retains the unrounded changes. Run
`python3 -B scripts/check_science.py` from the repository root to verify
archived figures without the solver.

To repeat the measurements, use a copy of engine `f20088e` and the scripts
from this report. Keep outputs outside the repository. Run Cargo commands
from `back` in the development container.

1. **GasLib-135.** Prepare the corpus following the [D14 protocol](README.md#reproduction).
   To add only streaming hashing to the launcher, apply the last block of
   the [peak test patch](../../transient/b13/pointes/lanceur.patch) starting at line 13, with `tail -n +13 lanceur.patch | patch --fuzz=0 fichier.rs`,
   to `crates/gazflow-io/benches/d14_full_networks.rs`. Verify the SHA-256
   `gaslib135.launcher_sha256`. Build with
   `cargo bench --locked -p gazflow-io --features nlp-ipopt --bench d14_full_networks --no-run`.
   Use the executable reported by Cargo with `--bench`, the variables from
   [measure_d14.py](measure_d14.py) for the published transient and two threads
   (`RAYON_NUM_THREADS=2`, `GAZFLOW_D14_WORKERS=2`).
   Keep the original schedule without adding output times. Record `duration_ms`
   six times, convert to seconds and discard the warmup.
2. **Triangle.** Copy `simone_triangle.rs` to `triangle_seul.rs` in the same
   directory. Keep `const GRIDS: [(usize, u32); 1] = [(1, 180)];` and
   `for fixed in [false]` in this copy. Verify `triangle.launcher_sha256`.
   Build with `cargo build --locked --release -p gazflow-core --example simone_triangle --example triangle_seul`.
   With `RAYON_NUM_THREADS=1`, run `target/release/examples/triangle_seul`
   21 times on [reference-input.json](../../transient/osiadacz_triangle/reference-input.json). Use a monotonic clock and time
   until all output has been read. Compare each output with the first line
   from `simone_triangle`, including the newline.
3. **Criterion.** The [GitHub commands](../../../../../scripts/bench-ci.sh) measure the full series. For the
   local check on `32c8b22`, build the core `sparse_saddle` and `gas_eos`
   benchmarks in the bench profile with no extra options. Run each executable
   with `--bench --noplot --exact` followed by `sparse_saddle/factorize/100000`
   or `gerg_simplex_table/compressibility_with_derivatives`, respectively.
   Use a separate Criterion directory per run and retain each process median.
