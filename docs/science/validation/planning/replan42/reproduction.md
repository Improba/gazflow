# Reproduction on a disposable work copy

The historical fingerprints of this campaign precede inventory correction. Use revision `0f47d54` to reproduce the engine outputs identically.

Restart the [active40 procedure](../actif40/reproduction.md) until the creation of file `actif40.rs`, including preparation of the steady-state point C12. From the root of the copy, apply the [benchmark correction](replan42.patch) to a new file. No change to the calculation library is necessary.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan42
test ! -e "$src/replan42.rs"
patch -s -o - "$src/actif40.rs" < "$lot/replan42.patch" > "$src/replan42.rs"
echo "fc58117809bbbc9deef1f1d61fcc9df96fbe72addfbaea6e86c4b2bacb66c622  $src/replan42.rs" | sha256sum -c -
```

Use the offline backend container limited to two CPUs without affinity, with a shared Cargo registry and target directory, documentation under `/app/docs`, the corpus under `/app/back/dat` and file `c12-582.jsonl` mounted read-only at `/steady`. Run all subsequent commands from `/app/back`. Prepare a fresh results directory with two empty subdirectories `estimate` and `plans`. State files are created in exclusive mode. Keep XML files, logs, states, measurements and executables outside the repository.

## Simulated day

Mount the results folder under `/results`. The first calendar ends at midnight. It contains no J2 command. The state file is written at the end of integration from a snapshot taken at 21 h.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/replan42
cargo build --offline --locked --release -p gazflow-io --example replan42
target/release/examples/replan42 /steady day1 /results/h21.json > /results/day1.jsonl
python3 -B "$lot/mesures.py" /results/day1.jsonl > /results/mesures.json
```

## Estimation followed by restart

In a second container, mount only the two inputs `h21.json` and `mesures.json` from the read-only results folder under `/h21` and `/mesures`, and its subfolder `estimate` under `/out` in write mode. Preserve the common volumes indicated above.

```sh
target/release/examples/replan42 /steady estimate /h21 /mesures /out/h24.json > /out/estimate.jsonl
```

In a third container, use as sole input from the two previous steps the `estimate/h24.json` input in read-only under `/h24`. Mount `plans` under `/out`. Each process reopens the same state file.

```sh
set -eu
for plan in hold quarter
do
  target/release/examples/replan42 /steady "$plan" /h24 > "/out/$plan.jsonl"
done
```

## Check after calculation

Rebuild the complete folder under `/results`. The reader requires the fingerprints of the J1 steps and the binary identity of the 72 reconstructed lines. Other compilers or architectures may prevent this reproduction. An exception stops the publication of the account. Durations and memory vary depending on the machine.

```sh
set -eu
lot=/app/docs/science/validation/planning/replan42
python3 -B -m unittest discover -s "$lot" -v
python3 -B "$lot/refus.py" target/release/examples/replan42 /steady /results
python3 -B "$lot/temoin.py" target/release/examples/replan42 /steady /results > /results/temoin.json
python3 -B "$lot/controle.py" /results /steady dat > /results/rapport.json
```
