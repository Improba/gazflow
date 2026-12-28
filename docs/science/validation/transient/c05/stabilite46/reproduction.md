# Reproduction on the 4,197-node network

The two series compare revision `ac75ff5` against two evolutions. The first reuses only unchanged mixtures. The second adds shortcuts on parcels. The measurements use both versions on the same machine, under Docker, with a two-CPU shared quota and no affinity. Other workloads may affect execution times. No passage is removed from the series.

## Build the three versions

From the root of the revision containing this folder, create temporary copies. For the intermediate variant, keep `batches.rs` from the reference case and remove the single zero-input jump in `transport.rs`.

```sh
set -eu
zone=$(mktemp -d)
q=back/crates/gazflow-core/src/quality
for lot in temoin melange transport; do
  mkdir "$zone/$lot"
  rev=HEAD
  if test "$lot" = temoin; then rev=ac75ff5; fi
  git archive "$rev" | tar -x -C "$zone/$lot"
done
cp "$zone/temoin/$q/batches.rs" "$zone/melange/$q/batches.rs"
python3 -B - "$zone/melange/$q/transport.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
s = p.read_text()
skip = "                    if mass_kg == 0.0 {\n                        continue;\n                    }\n"
assert s.count(skip) == 1
p.write_text(s.replace(skip, ""))
PY
```

## Mixing fronts with imposed flows

Reuse the [LU benchmark commands](../lu42/reproduction.md) with the reference case under `/ref` and, in turn, the variants under `/app`. Omit checking the old source fingerprints. Retain checking the `case.json` file. In the unit copy loop of Rust, replace `for unit in mixing transport` with `for unit in mixing transport batches`. Use a new results folder for each variant. The benchmark compares the two states and the serialized balances, then checks their fingerprints on ten alternating pairs after warming-up. The [reader](../colonnes45/comparer.py) verifies the fingerprints of both cases and computes gains on medians and per pair. The reports [mixing only](melange.json) and [full version](transport.json) preserve microseconds. The compilation profile is `validation`.

## Integration of 24 hours with control

Follow the [daily preparation](../pilotage42/README.md#calculation-reproduction). With the three executables `echelle40` compiled in profile `release`, the same input files and the same control commands, preserve complete exports, execution-separated logs. The reference case is the binary from the [previous comparison](../colonnes45/README.md#pilot-day) after ordered traversal. Its SHA-256 fingerprint is `44b21067f4fe414f980b4bcd91ca5fac53b52b0b6657e962fcdf4778ca6c8e96`.

For each folder, `before` designates the reference case and `after` the variant. Name the four files with extension `.json` in this order.

| Folder | 1 | 2 | 3 | 4 |
|---|---|---|---|---|
| melange | 1-after | 1-before | 2-before | 2-after |
| transport | 1-before | 1-after | 2-after | 2-before |

From the root, using Python 3.11 or higher, launch the following check.

```sh
lot=docs/science/validation/transient/c05/stabilite46
python3 -B "$lot/verifier.py" /resultats/melange /resultats/transport
```

The script also re-reads the two archived front reports. To verify new short timings, pass each `rapport.json` to the `colonnes45` reader. Daily control requires the same fingerprint as the reference with compensated sum. It neutralizes both durations and peak memory. The reduction is 100 × (1 − after / before) for each pair. The control against original and study limits is detailed in the [inventory balance](../pilotage42/README.md#inventory-published).

## Two then four threads

From `back`, under Linux, use the same binary in profile `release` for the four tests. Set up the repository, including `scripts/r08-4197`, the corpus in `back/dat`, and the same initial guess prepared for control. Use a Docker quota of four CPU cores without affinity and without any other concurrent GazFlow campaign. The output directory must be fresh.

```sh
lot=../docs/science/validation/transient/c05/stabilite46
python3 -B "$lot/threads.py" target/release/examples/echelle40 /amorce /resultats/essais > /resultats/threads.json
python3 -B "$lot/threads.py" target/release/examples/echelle40 /amorce /resultats/essais --relire > /resultats/relecture.json
cmp /resultats/threads.json /resultats/relecture.json
```

[The script](threads.py) sets `RAYON_NUM_THREADS` to 2, 4, 4, and then 2. The OpenMP, MKL, and OpenBLAS libraries are limited to one thread. Each command launches a new process. Every 500 ms, the reader counts the Linux tasks of this process in `/proc`. The expected maximum is the requested number plus the main thread. This counting does not indicate how many threads are working simultaneously. Only certain operations, such as hydraulic assembly, use the Rayon group.

The monotonic timer runs from launch to end of the process, including reading, initial state, integration, and writing. Compilation, initial guess preparation, and subsequent Python checks are excluded. The total CPU time accumulates user and system time of the child processes. Duration indicators are independent of the verdict on the trajectory. A re-read resumes the recorded durations and rechecks the raw data, limits, mass balance, and fingerprints of the binary and the initial guess. The [integration tests](test_threads.py) in continuous integration verify archived figures without re-running four simulations.
