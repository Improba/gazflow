# GERG direct on network restart 582

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The historical fingerprints of this campaign precede inventory correction. Use revision `0f47d54` to reproduce the engine outputs identically.

**On three repetitions, the 3,672 calculation lines with cache and the three midnight archives are identical bit-by-bit to the cache-free references.** The sum of integration times for replaying from 21 h to midnight and the two next-day plans has a median of 15.727 s and a maximum of 16.616 s. The cache-free historical calculation took 301.855 s, summing the three integration durations.

## Measurements from December 21, 2026

| Computation | Step | Unique reference (s) | Median with cache (s) | Maximum with cache (s) | Requests served by cache |
|---|---:|---:|---:|---:|---:|
| Replay from 21 h to midnight | 72 | 13.555 | 0.901 | 1.131 | 1,307,486 out of 1,330,953 (98.24%) |
| Maintained in J2 | 576 | 129.081 | 6.660 | 8.394 | 11,031,669 out of 11,069,771 (99.66%) |
| Increase in J2 | 576 | 159.219 | 6.201 | 9.056 | 10,712,889 out of 10,809,212 (99.11%) |

The three measured sums amount to 10.387 s, 16.616 s, and 15.727 s. Each sum covers the three integrations performed during the same step. The [report](rapport.json) provides the individual times, counters, and fingerprints of the steps. The counters from each calculation are identical. The resident peak memory usage for processes with cache reaches a maximum of 17,272 Kio. On the same executable, an additional run of 72 steps without cache takes 11.310 s and returns the same lines and the midnight archive.

The benchmark timer includes observation and serialization of steps, excluding initialization, archive writing, and final output checks. Measurements are exploratory on a shared node, using two CPUs with no affinity. Historical references and repetitions do not form alternating pairs. They are insufficient to establish a guaranteed delay. The instrumented benchmark executable carries the SHA-256 `8e68bcd56460b8ed92039a3c30b0fde7f33e583b565cd0f2a9dd776abecdcb33` fingerprint.

The instrumented benchmark targets the restart of step 582 in the kernel. The [version used by the study service](../../../../../back/crates/gazflow-study/src/gerg_cache.rs) is activated at [integration](../../../../../back/crates/gazflow-study/src/transient.rs) for GERG direct without transport or thermal effects. These durations do not measure the API or other gas models.

## Principle of the benchmark

The [same replay](../replan42/README.md) preserves the 278 pipes, gas H, a temperature of 288.15 K, and Euler implicit time steps of 150 s. The benchmark replaces only the equation-of-state adapter. It retains the same equations, solvers, thresholds, and detailed outputs.

The [experimental cache](gerg.rs) is local to a study and reserved for a single composition. It compares the 21 molar fractions bit by bit. For a different composition, evaluation directly proceeds to GERG. For the retained composition, the key contains the binary representations of absolute pressure and temperature. No value is rounded. The complete state, including derivatives, originates from [GERG-2008](../../../../../back/crates/gazflow-core/src/gas/eos/gerg.rs). Only successful evaluations are stored. When the cache exceeds 4,096 entries, the oldest insertion is removed. The steady-state check does not preheat the transient calculation, as the program clears the cache and its counters before each integration.

The counters record calls to the adapter during simulation for this composition. A served request without inversion is counted as a cache hit. Direct internal calls to other thermodynamic functions, such as station calorific calculation, are excluded from the counter.

## Reproduction

In a disposable copy, first reproduce [the reference benchmark](../replan42/reproduction.md), including its audit. Keep the reference logs and states in read-only. In the same copy, from the root of the repository, generate a second example using the [correction](cache42.patch).

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/cache42
test ! -e "$src/cache42.rs"
test ! -e "$src/gerg.rs"
cp "$lot/gerg.rs" "$src/gerg.rs"
patch -s -o - "$src/replan42.rs" < "$lot/cache42.patch" > "$src/cache42.rs"
echo "436821e67410c101b04c26bf90380a18c755fbdc941d7f6a0e1eed25cbea9fed  $src/cache42.rs" | sha256sum -c -
```

Use the backend container under the [project quota](../../../../testing/cpu-budget.md), with two CPUs without affinity. Mount point C12 under `/steady` and the reference results directory under `/ref` in read-only. Mount a new directory under `/out` in write mode. From `/app/back`, execute the three series below. The first directory is the only one to receive direct control without cache.

```sh
set -eu
unset CACHE42_DIRECT
cargo build --offline --locked --release -p gazflow-io --example cache42
bin=target/release/examples/cache42
for dir in /out/pass1 /out/pass2 /out/pass3; do
  mkdir "$dir"
  "$bin" /steady estimate /ref/h21.json /ref/mesures.json "$dir/h24.json" > "$dir/estimate.jsonl" 2> "$dir/estimate.log"
  cmp "$dir/h24.json" /ref/estimate/h24.json
  "$bin" /steady hold "$dir/h24.json" > "$dir/hold.jsonl" 2> "$dir/hold.log"
  if test "$dir" = /out/pass1; then
    CACHE42_DIRECT=1 "$bin" /steady estimate /ref/h21.json /ref/mesures.json "$dir/h24-direct.json" > "$dir/direct.jsonl" 2> "$dir/direct.log"
    cmp "$dir/h24-direct.json" /ref/estimate/h24.json
  fi
  "$bin" /steady quarter "$dir/h24.json" > "$dir/quarter.jsonl" 2> "$dir/quarter.log"
done
lot=/app/docs/science/validation/planning/cache42
python3 -B -m unittest discover -s "$lot" -v
python3 -B "$lot/compare.py" /ref /out/pass1 /out/pass2 /out/pass3
```

The [reader](compare.py) compares each raw line against reference steps and also verifies the published fingerprint in the [initial report](../replan42/rapport.json). Only duration and memory are removed from the start and end lines. The reader also requires an identical midnight archive, byte by byte.

[Graph of the six J2 integrations](temps.svg) · The [generator](figure.py) reads the report and checks the scale and medians. The command `python3 -B figure.py --check` controls the figure from this directory.

## Effect of inventory summation

After [correction of the inventory](../../transient/c05/pilotage42/README.md#inventory-published), a new run reloads the same files from 21 h and the same measurements. For 72 time steps, no restart is performed with or without cache; for 576 time steps without cache, the 1 296 inventories vary by at most 2.981 × 10⁻⁸ kg. The raw line comparisons recover the same values for all other fields across time steps. The midnight archives remain identical to the reference. The J2 integrations take 5.60 and 6.87 s for this isolated passage.

Keep the first historical run under `/avant`. On the current version, reconstruct the example with the same corrections, compile, and restart only the first run under `/apres/pass1` with the same inputs. The [comparator](stocks582.py) requires an inventory per sample, limits the deviation to 10⁻⁶ kg, and verifies that the cache remains neutral during restart. Also compare the fingerprints of the corrected steps against the [result](stocks582.json).

```sh
python3 -B "$lot/stocks582.py" /avant /apres/pass1 > /tmp/stocks582.json
cmp "$lot/stocks582.json" /tmp/stocks582.json
```
