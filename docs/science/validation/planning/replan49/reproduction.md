# Replay the test with separate inputs

Prepare the data and initial point `c12-582.jsonl` according to the [procedure C12](../../nominations/c12-582/README.md#reproduction-and-origin). The log must be checked by `audit.py`. The published test reuses a copy of the historical steady-state log C12. Timestamps and durations of a new calculation may alter the fingerprint of the steady-state log and all archives that reference it.

From the root of a disposable working copy of the historical revision `4183e1a1f0bf73d8ec8d753b5064976f8a0cd797`, reconstruct the bench without modifying the library. This revision is the one preceding the [integrated refinement](../newton50/README.md). To test the new engine, follow instead the [current protocol](../replan50/README.md).

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning
tmp=$(mktemp -d)
test ! -e "$src/replan49.rs"
patch -s -o - "$src/c12_day_582.rs" < "$lot/decision38/decision38.patch" > "$tmp/base.rs"
patch -s -o - "$tmp/base.rs" < "$lot/decision38/newton.patch" > "$tmp/strict.rs"
patch -s -o - "$tmp/strict.rs" < "$lot/actif40/continu.patch" > "$tmp/actif.rs"
patch -s -o - "$tmp/actif.rs" < "$lot/replan42/replan42.patch" > "$tmp/replan42.rs"
patch -s -o - "$tmp/replan42.rs" < "$lot/replan49/replan49.patch" > "$src/replan49.rs"
echo "20c88121c8825e285a09b464742d2f238908131c90ad777e743b3d0973e71b19  $src/replan49.rs" | sha256sum -c -
```

Use the backend container limited to two CPU cores, disconnected from the network. Mount the sources and `dat` under `/app/back`, documents under `/app/docs`, the registry and Cargo target shared between runs, and the steady-state log read-only under `/steady`. Keep outside the repository the data, executables, measurements, states, and logs. Prepare five empty directories `day1`, `truth`, `estimate`, `plans`, and `actual` under a new results directory. For each run, starting from `/app/back`, define these variables.

```sh
set -eu
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/replan49
exe=target/release/examples/replan49
```

## Preparation and reference

Mount `day1` under `/out`.

```sh
cargo build --offline --locked --release -p gazflow-io --example replan49
python3 -B -m unittest discover -s "$lot" -v
"$exe" /steady day1 /out/h18.json > /out/day1.jsonl
```

In a new container, mount only `day1/h18.json` under `/h18` in read-only mode and `truth` under `/out`, in addition to the common volumes.

```sh
"$exe" /steady truth /h18 /out/actual.json > /out/truth.jsonl
```

Mount `truth/truth.jsonl` under `/truth` in read-only mode and `estimate` under `/out` to produce the measurements.

```sh
python3 -B "$lot/mesures.py" /truth > /out/mesures.json
```

## Estimation and decision

Mount `day1/h18.json` under `/h18` and `estimate/mesures.json` under `/mesures` in read-only mode, as well as `estimate` under `/out`. The log and the reference simulated state are no longer mounted.

```sh
"$exe" /steady estimate /h18 /mesures /out/h24.json > /out/estimate.jsonl
```

For the negative test, mount instead of `/out` a new directory and keep the two read-only entries. The second reception is deferred by one second after the decision.

```sh
python3 -c 'import json
obs = json.load(open("/mesures"))
obs[1]["received_s"] = 86401
print(json.dumps(obs))' > /out/late.json
status=0
"$exe" /steady estimate /h18 /out/late.json /out/h24.json > /out/late.jsonl 2> /out/error.log || status=$?
test "$status" = 1
grep -Fx "Error: sensor or time" /out/error.log
test ! -s /out/late.jsonl
test ! -e /out/h24.json
```

Mount `estimate/h24.json` under `/h24` in read-only mode and `plans` under `/out`.

```sh
for plan in hold quarter
do
  "$exe" /steady "$plan" /h24 > "/out/$plan.jsonl"
done
python3 -B "$lot/choix.py" /out > /out/choice.json
sha256sum /out/choice.json
```

Preserve the fingerprint before execution and place `choice.json` at the root of the results.

## Executions and checks

Mount `truth/actual.json` under `/actual` in read-only mode and the directory `actual` under `/out`.

```sh
for plan in actual_hold actual_quarter
do
  "$exe" /steady "$plan" /actual > "/out/$plan.jsonl"
done
```

Finally, mount the complete results under `/results`. Check that the fingerprint of `choice.json` matches the one preserved before execution. The reader recalculates this choice from the only forecasts and verifies the seven logs.

```sh
sha256sum /results/choice.json
python3 -B "$lot/controle.py" /results /steady dat > /results/rapport.json
```

The option `--j1`, before the three paths, allows partial re-reading already at the end of estimation. It provides no economic verdict. In full mode, an inconsistent entry triggers an exception. A balance or inventory rejection generates a report with `validated: false`, the reasons in `failures`, `scoring: null`, and error code 1. Compare the fingerprints of the steps, the balances, and the economic differences against the [published report](rapport.json). The durations vary with the machine.

## Preparation incidents

Two Docker starts without integration failed: first because the read-only copy did not contain the directory `back/dat`, then because a mount masked the existing Cargo examples. The complete disposable copy, with `back/dat` and `back/target` prepared, compiled successfully. A launcher reading error occurred during runtime after the complete writing of `day1` and the 18 h state. Execution resumed at `truth`, preserving the 216 steps and their archive.

## Two additional restarts

Starting from the working copy where `replan49.rs` has just been generated, build the two variants separately from the same file.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan49
for suffix in b c
do
  test ! -e "$src/replan49${suffix}.rs"
  patch -s -o - "$src/replan49.rs" < "$lot/replan49${suffix}.patch" > "$src/replan49${suffix}.rs"
done
echo "d48c2c7ea3a220564dd479af601b0f28339bd09d94dea1b243657e81ca95c13c  $src/replan49b.rs" | sha256sum -c -
echo "9f73ddeb96ba195b17b868d7be61ab99825fd76c3e2a8432946b87e8c8ece780  $src/replan49c.rs" | sha256sum -c -
```

In the backend container, compile these benchmarks.

```sh
cargo build --offline --locked --release -p gazflow-io --example replan49b --example replan49c
```

### Test B, restart of six hours

Keep the first campaign. Add directories `review` and `review2` to its root. In `review`, copy the directory `truth` from the first campaign. For `review2`, create an empty directory `truth` and generate a new reference within it using the same archive at 18 h. Use the reference setup from the above reference step.

```sh
target/release/examples/replan49b /steady truth /h18 /out/actual.json > /out/truth.jsonl
```

For each restart, create a new subdirectory `estimate`. Mount the reference log of this restart under `/truth` in read-only and under `estimate` under `/out`.

```sh
python3 -B "$lot/mesures_b.py" /truth > /out/mesures.json
```

Remove the mount of the log. Mount the common state at 18 h under `/h18` in read-only, keeping only the estimation directory concerned under `/out`, in addition to the common volumes.

```sh
target/release/examples/replan49b /steady estimate /h18 /out/mesures.json /out/h24.json > /out/estimate.jsonl
```

For replay, mount the first campaign enriched with the two restarts under `/results`. Code 1 unconditionally signals a rejection of the balance.

```sh
python3 -B "$lot/controle_b.py" /results /steady dat > /results/rapport_b.json
```

### Test C, Newton tightened

Restart the entire first campaign in a new directory, replacing `exe` with `target/release/examples/replan49c`. Keep the same measurement and classification scripts, and the separation of mounts. Once the decision is recorded, execute the two runs. For this variant, both forecasts were executed simultaneously within the same container limited to two CPU cores. The two runs then shared the same quota. Wait for both processes to complete before launching the next step. Individual run times are not directly comparable to sequential calculations.

```sh
python3 -B "$lot/controle.py" --strict /results /steady dat > /results/rapport_c.json
```

For the [maintenance diagnosis](diagnostic.py), place the C report under `verification/rapport.json` within the C results. The reader checks the fingerprint of the steps before computing decimal flow rates at ports, cell defects, and the balance of the second half of J2.

```sh
python3 -B "$lot/diagnostic.py" /results /steady dat > /results/diagnostic.json
```

### Test D, decision after enriched restart

Start from the same example directory as B and C. The runs of C must have passed the checks even if one forecast is rejected. Verify the absence of any pattern starting with `actual` in `failures`. Reuse directories `day1`, `truth`, and `actual` from C in read-only. Create new directories `estimate` and `plans`.

```sh
patch -s -o - "$src/replan49b.rs" < "$lot/replan49d.patch" > "$src/replan49d.rs"
echo "0ad636b54433c58f822280e264785bd964b4f9409d2bd5c2739986d65e320cd2  $src/replan49d.rs" | sha256sum -c -
```

In Docker, compile the example `replan49d`. Rebuild setup B using the reference log of C to generate `mesures.json` by `mesures_b.py`. Launch the estimation of B using `replan49d` and the 18 h state of C. For forecasts, mount the measurements and the estimated state in read-only under `/mesures` and `/h24`, the directory `plans` under `/out`.

```sh
for plan in hold quarter
do
  target/release/examples/replan49d /steady "$plan" /h24 /mesures > "/out/$plan.jsonl"
done
python3 -B "$lot/choix.py" /out > /out/choice.json
```

The two published forecast calculations share simultaneously the quota of two CPU cores. Place `choice.json` at the root of D's results. Mount under `/results` the five indicated directories and the choice of D for retrospective control.

```sh
python3 -B "$lot/controle_d.py" /results /steady dat > /results/rapport_d.json
```

### Test E, experimental correction based on Newton

Use exclusively a second disposable copy and its own target Cargo. Prepare `replan49c.rs` as indicated above. Verify the engine fingerprint before and after the correction. No modification of the engine is necessary for the four previous tests.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan49
newton=back/crates/gazflow-core/src/steady/newton.rs
echo "7039dbd65d92fecdbb4fa371aca660f24fd40c4b7aaa6a19eae19670f7947f66  $newton" | sha256sum -c -
patch -s "$newton" < "$lot/newton.patch"
echo "f15ccb6b5d30bc1e7555dd4c3c07ba965caa80e4d39578f9d9d449410b70bd9c  $newton" | sha256sum -c -
patch -s -o - "$src/replan49c.rs" < "$lot/replan49e.patch" > "$src/replan49e.rs"
echo "1ff506bddd1b142c6be7e4be0475c52d6ecf9ee0e890a31ce72942520433f165  $src/replan49e.rs" | sha256sum -c -
```

Compile `replan49e` in the container. Repeat procedure C completely in a new results directory, up to the sole inclusion of the forecast maintenance. Mount the logs of C and their report `verification/rapport.json` in read-only under `/strict`. The results of E are under `/results`.

```sh
python3 -B "$lot/controle_e.py" --hold /results /steady dat /strict > /results/hold.json
```

Stop if this command fails. In case of success only, compute forecast `quarter`, save the choice by `choix.py`, then compute the two realizations as for C. Maintain the separation between estimation, forecasts, and realizations. For the final control, use the same setups as for the maintenance control.

```sh
python3 -B "$lot/controle_e.py" /results /steady dat /strict > /results/rapport_e.json
```

### Test F, enriched forecasts on the experimental copy

Only after acceptance of the forecasted maintenance in E, restart from a separate copy with the unchanged Newton correction of E. Reconstruct example D in this copy and apply correction F.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning/replan49
patch -s -o - "$src/replan49d.rs" < "$lot/replan49f.patch" > "$src/replan49f.rs"
echo "c251bbe1f9a4889a56c5cd4dfdcd9f7da32553f219689caf090913d36f84a7ab  $src/replan49f.rs" | sha256sum -c -
```

Compile `replan49f` in the container. Repeat exactly the estimation and forecasts of D, replacing the example with `replan49f` and using inputs from E instead of those from C. Forecasts can be computed during the integration of E's realizations. Evaluate costs only if these two realizations are acceptable.

Use for control the logs of C and the report `verification/rapport.json` under `/strict`, the forecasts of D and the report `verification/rapport_d.json` under `/enriched`, the forecasts and selection of F under `/results`. Also include `day1`, `truth`, `actual` from E and E's report under `/results/reference.json` in read-only mode. Re-reading requires the same step fingerprints as E for reused sequences. It compares the operating modes of new forecasts to those of D and the actual realizations to those of C.

```sh
python3 -B "$lot/controle_f.py" /results /steady dat /strict /enriched > /results/rapport_f.json
```
