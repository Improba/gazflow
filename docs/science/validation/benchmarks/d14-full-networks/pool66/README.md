# D14 simulation calls from a Rayon worker

## Hypothesis and protocol

The fastest configuration in [work package 60](../../../../model/newton60.md) had a median run time of 2.725 s on GasLib-135. A 26.6% reduction would be needed to reach 2 s. The 580 implicit stages require only two numerical factorizations in this case. However, assembly, evaluation of history terms and Courant checks invoke the Rayon thread pool several times per stage.

The [prototype](pool.patch) changes only the benchmark. As before, `main` calls `simulate` from the main thread. The `pool` variant invokes the same calculation inside `rayon::scope`, using the global pool of two workers already used for parallel loops. Simulation time includes entry into the call and return. The benchmark records the worker index inside the call, which is JSON null for `main` and either 0 or 1 for `pool`. This index does not measure how many workers are active during each assembly.

Both variants use the same executable compiled for the workstation's processor. The constructor supplies Newton Auto by default. The case is isothermal, with the embedded TR-BDF2 error estimator, a maximum time step of 300 s and detailed results at every step. The synthetic withdrawal ramp reaches 0.01%, and all 29 stations remain in forced bypass. This case tests neither active regulation nor composition transport.

The native binary for this campaign predates the transfer of parcel transport mode selection from the core to the caller via `TransportState::set_execution`. The binary therefore lacks this change. Both variants use a single fixed gas with composition transport disabled, so neither executes any of these transport paths.

The [benchmark driver](pool66.py) discards a warm-up pair run in the order `main` then `pool`. It measures twenty pairs, running `pool` first in odd-numbered pairs. It verifies run order, workers, binary and inputs. Each simulation must reproduce the full fingerprint, final state, balances and counters from [work package 60](../paires60.json). The percentage change for each pair is $100 (t_{pool}/t_{main} - 1)$. The p95 is the 19th of 20 values in ascending order. Cumulative CPU time and elapsed process time also include initialization and fingerprint calculation. Direct comparison with work package 60 timings would confound the effects of compilation, workstation load and the variant tested.

## Results from December 28, 2026

All [42 runs](pool66.json), including warm-up, reproduce the time series and final state fingerprints from work package 60. Each records 288 accepted steps, no rejections and a cumulative balance defect of 6.975 × 10⁻⁶ kg. The observed worker index is 0 or 1 in each of the 21 calls to the `pool` variant. Regenerating the report from the log reproduces the first report byte for byte.

| Measurement excluding warm-up | Main thread | Rayon worker |
| --- | ---: | ---: |
| Median simulation duration (s) | 3.450 | 3.447 |
| 95th percentile simulation duration (s) | 3.611 | 3.625 |
| Median process duration (s) | 4.466 | 4.422 |
| Median CPU time (s) | 5.918 | 5.851 |
| Median peak resident memory (KiB) | 588 826 | 599 052 |
| Simulations under 2 s | 0/20 | 0/20 |

Calling from a worker reduces run time in 11 of 20 pairs. The median paired change is −0.82%, with values ranging from −10.82% to +7.87%. For CPU time, the median change is −0.99%, and 15 of 20 pairs favor the worker. The small timing difference and the variability on this shared workstation do not establish a reproducible gain. Both warm-up calls also exceed 2 s. The prototype remains limited to the benchmark.

The SHA-256 fingerprint of the raw log `pool66.jsonl` is `eb4db17693387aeb0d17c2c976a3cefa5cae70080898fbf8804dcce743b3f8fd`. The report includes the binary fingerprint. The [driver tests](test_pool66.py) also verify the published statistics and check that changes to inputs, binary, calling thread, balances or fingerprints are rejected.

## Reproduction

From the repository root, prepare a working copy on the host. The new directory `$out` must be writable by the container and mounted at `/evidence/d14`. Inside the container, GasLib data and repository documentation are available at `/app/back/dat` and `/app/docs`.

```bash
set -eu
d=docs/science/validation/benchmarks/d14-full-networks/pool66
python3 -B -m unittest discover -s "$d" -p test_pool66.py
mkdir -p "$out/back"
cp -a back/Cargo.toml back/Cargo.lock back/.cargo back/crates "$out/back/"
ln -s /app/back/dat "$out/back/dat"
ln -s /app/docs "$out/docs"
patch -d "$out" -p1 --fuzz=0 < "$d/pool.patch"
touch "$out/back/crates/gazflow-core/src/lib.rs" "$out/back/crates/gazflow-io/benches/d14_full_networks.rs"
```

In the backend container under the [CPU quota](../../../../../testing/cpu-budget.md), compile with IPOPT and without per-phase instrumentation. The [script](build.sh) requires rebuilding the core and benchmark in the working copy with `RUSTFLAGS="-C target-cpu=native"`. Reserve both CPUs allocated to the command for measurements and limit native libraries to one thread.

```bash
set -eu
cd /evidence/d14/back
d=/app/docs/science/validation/benchmarks/d14-full-networks/pool66
export CARGO_TARGET_DIR=/app/back/target
sh "$d/build.sh"
python3 -B "$d/pool66.py" ../d14-pool ../runs
python3 -B "$d/pool66.py" ../runs
```

The first call reserves a new log, `pool66.jsonl`. The second reads the log and regenerates `pool66.json`. Qualification on a shared workstation remains open.

## Profile the calculation path separately

With a fixed gas, tabulated properties and isothermal storage, two adjacent cells may share a bitwise-identical pressure. The [density calculation](../../../../../../back/crates/gazflow-core/src/gas/table.rs) produces a value and a scalar slope before mapping them to the derivative components of the local pressure. A future test could retain these two scalars during a sweep and apply `map_unary` to the next cell's own variables. Reusing a `Dual<4>` directly would put the derivative in the wrong column. Such a test would exclude changes in gas or storage law and second derivatives. For 3,533 cells in 141 pipes, at most 3,392 of 7,066 port evaluations could be shared per full assembly before parallel partitioning. Each cell's mean pressure would still need separate processing. A decision requires a recent performance profile and checks of Jacobians and trajectories.
