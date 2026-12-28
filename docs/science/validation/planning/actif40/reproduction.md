# Replay the two 48-hour plans

Use the [procedure C12](../../nominations/c12-582/README.md#reproduction-and-origin) to verify the public files of GasLib-582 and obtain `c12-582.jsonl`. This journal contains the steady-state point with compression and draw-offs published. Upload it into a new results directory, accessible for writing in the container under `/evidence`. Do not version XML files, logs, or executables.

From the root of a disposable work copy, generate the 48-hour benchmark. The original C12 program remains unaltered. The first correction introduces regulator control; the second tightens Newton's method; the third extends the schedule and integration duration.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/actif40
base=$lot/../decision38
tmp=$(mktemp -d)
test ! -e "$src/actif40.rs"
patch -s -o - "$src/c12_day_582.rs" < "$base/decision38.patch" > "$tmp/decision38.rs"
patch -s -o - "$tmp/decision38.rs" < "$base/newton.patch" > "$tmp/decision38_strict.rs"
patch -s -o - "$tmp/decision38_strict.rs" < "$lot/continu.patch" > "$src/actif40.rs"
echo "960972d8e49dc4ea27b0af19eb1ba31dba13e0d5a06c7b8c4a8e5a0f680e7428  $src/actif40.rs" | sha256sum -c -
```

In the backend container limited to two CPU cores with no affinity, starting from `/app/back`, with the corpus under `dat/` and documents under `/app/docs`, execute sequentially the two simulations. Each simulation calls the transient solver once for 172,800 seconds. The detailed logs collectively occupy approximately 250 MiB.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/actif40
python3 -B -m unittest discover -s "$lot" -v
cargo build --locked --release -p gazflow-io --example actif40
for plan in hold quarter
do
  target/release/examples/actif40 /evidence/c12-582.jsonl "$plan" 150 > "/evidence/$plan.jsonl"
done
python3 -B "$lot/campagne.py" /evidence/c12-582.jsonl dat \
  /evidence/hold.jsonl /evidence/quarter.jsonl > /evidence/rapport.json
```

The code 2 signals unexploitable components, including a control, a clock, or a service that has been modified. The code 1 generates a report with rejection reasons and `economics: null`. The code 0 initiates the comparison. A decision at `null` under a defined scale then indicates that the cost deviation does not exceed the numerical threshold.

Compare the `samples_sha256` fields from the local report to the [reference report](rapport.json). They cover the 1,152 time steps per plan. The full log fingerprints also depend on time, memory, and the steady-state log. The reader enforces binary equality of the first 576 steps against the [strict 24-hour replay](../decision38/quarterstrict.json). Another compilation or architecture may prevent this exact reproduction.

Each log check reiterates the seven modifications introduced by reader C12 at the first time step, including masked fuel, pressure, density, and a customer flow rate. The [benchmark tests](test_campagne.py) include a clock failure at midnight, a corrupted control command on day two, two service errors that cancel each other, and a hidden fault on day two masked by accumulation.

## Second-day counter-test

Retain the same disposable copy. From its root, generate the [modified benchmark](revision.patch). The [complementary protocol](revision.json) alters only day two of the daily ramp-up schedule. The single schedule includes both days from the outset to verify whether future modifications leave all prior steps unchanged.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/actif40
test ! -e "$src/revision40.rs"
patch -s -o - "$src/actif40.rs" < "$lot/revision.patch" > "$src/revision40.rs"
echo "4d6a3a22b2ed5e9f700f770769a84a02714be90a88834ca29efff8ee0c5a9769  $src/revision40.rs" | sha256sum -c -
```

In the same backend container and under identical constraints, compare the new log to that of the daily ramp-up scenario.

```sh
set -eu
lot=/app/docs/science/validation/planning/actif40
cargo build --locked --release -p gazflow-io --example revision40
target/release/examples/revision40 /evidence/c12-582.jsonl switch 150 > /evidence/switch.jsonl
python3 -B "$lot/campagne.py" --revision /evidence/c12-582.jsonl dat \
  /evidence/quarter.jsonl /evidence/switch.jsonl > /evidence/contre.json
```

The [second report](contre.json) measures the difference `quarter_minus_variant_eur`, the cost of the daily upward plan minus the cost of the revised plan. A positive value favors revision beyond the numerical threshold. Block `shared` covers full lines up to 27 h inclusive. The reader rejects a modification to the last of these lines and the absence of divergence at the next step.
