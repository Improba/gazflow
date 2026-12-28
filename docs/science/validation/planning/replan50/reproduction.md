# Replay the two temporal grids from day 582

## Prepare the reference cases and benchmarks

Start from the [steady-state C12](../../nominations/c12-582/README.md#reproduction-and-origin) controlled case and the nomination `cold_3104`. Keep executable data, measurements, states, and logs outside of storage. The [fingerprint of the campaign](provenance.json) identifies the actual Newton version executed. Protocols E and F designate historical inputs to enable byte-level comparison. The mention of the experimental correction in E describes the reference case 49. **No engine correction is applied here.**

The tested snapshot on day 582 preserves `gazflow-core/src/quality/mixing.rs` from `4183e1a` and uses the new `gazflow-core/src/steady/newton.rs`. The comparison of the 200 production Rust files focuses on the compilation moment copy. It does not extend to subsequent modifications. To reproduce this snapshot, verify the two fingerprints of the manifest before compilation.

Prepare examples C and D in a disposable copy following the [procedure 49](../replan49/reproduction.md), up to generation of `replan49d.rs`. To compare operating modes, also require the reference case logs and reports of C and D. In the absence of archives, generate them on a copy of revision `4183e1a`, with its own Cargo target, following the same sections C and D. The rejection of the forward-looking maintenance at this revision is expected. Store the reports under `verification/rapport.json` for C and `verification/rapport_d.json` for D. Verify their step fingerprints against the [results C](../replan49/rapport_c.json) and [results D](../replan49/rapport_d.json).

From the root of the disposable copy of the integrated version, modify only the examples. Verify the engine and example fingerprints without using the previous library corrections.

```sh
set -eu
src=back/crates/gazflow-io/examples
lot=docs/science/validation/planning
for pair in '49c 49e' '49d 49f' '49c 50' '50 50b'
do
  set -- $pair
  trial=49
  case "$2" in 50*) trial=50 ;; esac
  test ! -e "$src/replan$2.rs"
  patch --batch --fuzz=0 -s -o - "$src/replan$1.rs" < "$lot/replan$trial/replan$2.patch" > "$src/replan$2.rs"
done
sha256sum back/crates/gazflow-core/src/steady/newton.rs "$src"/replan49[ef].rs "$src"/replan50*.rs
```

Use a backend container limited to two CPU cores, offline, with common mounts from 49 and a dedicated Cargo target for the integrated version. In each container, starting from `/app/back`, retrieve the variables below. The last example may also be compiled separately on the same target, as in this campaign.

```sh
export RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 OMP_NUM_THREADS=1
lot=/app/docs/science/validation/planning/replan50
bin=target/release/examples
cargo build --offline --locked --release -p gazflow-io --example replan49e --example replan49f --example replan50 --example replan50b
python3 -B -m unittest discover -s "$lot" -v
```

## Redo E and F at 300 s

Restart launches of [E and F](../replan49/reproduction.md#test-e-experimental-correction-based-on-newton) on already built examples. Use new folders `e` and `f`. Respect the termination check after holding E and the separate setups of inputs. Compute the two F forecasts and freeze the fingerprints of the **two** files `choice.json` before the common realizations of E. Then produce `e/verification/rapport_e.json` and `f/verification/rapport_f.json` with historical controllers, reusing the realizations and the beginning of J1 of E for F. Verify classification authorizations and step fingerprints against historical reports [E](../replan49/rapport_e.json) and [F](../replan49/rapport_f.json).

The additional control `python3 -B "$lot/compare50.py" /archives` requires complete historical logs under `/archives/replan49e` and `/archives/replan49f`, and the new logs under `/archives/rejeu50/e` and `/archives/rejeu50/f`. It verifies measurements, selections, and archives byte by byte. On the logs, it compares each raw step, then the header and tail fields, including out-of-duration entries and memory peak records. A regenerated steady-state file may alter the file's fingerprint, even if the steps are identical. This strict identity check requires the same steady-state file.

## New reference at 150 s

Create a results directory named neuf with subdirectories `day1`, `truth`, `estimate`, `plans`, `actual` and `verification`. Keep `day1` from E in read-only. Mount its state of 18 h under `/h18` and `truth` under `/out`.

```sh
"$bin/replan50" /steady truth /h18 /out/actual.json > /out/truth.jsonl
```

Mount only the journal obtained under `/truth` in read-only mode and `estimate` under `/out`, in addition to the common setups.

```sh
python3 -B "$lot/mesures50.py" /truth > /out/mesures.json
```

If `cmp` confirms the identity of the measurements with F, restart `estimate/estimate.jsonl`, `estimate/h24.json`, and both logs of `plans` from F. Otherwise, re-estimate and re-forecast F using the new measurements and the same archive of 18 h. Do not mount the simulated real state or its log during these three calculations.

Mount only the two forecasts under `/plans` and an empty directory under `/out`. Record the choice at the root of the results and preserve its fingerprint before **the four realizations**.

```sh
python3 -B "$lot/choix50.py" /plans > /out/choice.json
sha256sum /out/choice.json
```

For each scenario, mount `truth/actual.json` under `/actual` in read-only mode, and its own directory `actual` as empty under `/out`. Use `exe="$bin/replan50"` then `exe="$bin/replan50b"`. The two plans can share simultaneously the two CPUs of the container. Wait for the end of both processes before the control.

```sh
for plan in actual_hold actual_quarter
do
  "$exe" /steady "$plan" /actual > "/out/$plan.jsonl"
done
```

For the replays, mount the full results for E and F under `/e` and `/f`, the first scenario under `/results` and the second under `/variant`. The two scenarios share `choice.json`, `day1`, `truth`, `estimate` and `plans`. The two `actual` logs are the only files that differ. Verify both selection fingerprints against the recorded fingerprint, then check the reports in a separate directory.

```sh
sha256sum /results/choice.json /variant/choice.json
python3 -B "$lot/controle50.py" /results /steady dat /e /f > /out/rapport.json
status=0
python3 -B "$lot/controle50.py" --b /variant /steady dat /e /f > /out/refus.json 2> /out/refus.log || status=$?
test "$status" = 1
grep -Fx "ValueError: pas absent ou décalé" /out/refus.log
test ! -s /out/refus.json
```

The first run B exits the expected grid. The strict reader stops immediately. Generally, an inconsistency originating from the input or a physical control failure at the step interrupts the re-read. A detected imbalance, inventory, or operating mode deviation at the final check produces code 1, `validated: false`, with reasons in `failures` and `scoring: null`. The state error limits of 42 are published separately.

## Errors after decision and diagnosis of rejection

Execute the [error tracking](suivi50.py) on A and its report. It also re-reads the intermediate steps of the reference to verify their fingerprints, then compares the states on only the 288 common dates.

```sh
python3 -B "$lot/suivi50.py" /results /out/rapport.json > /out/suivi.json
```

For B, produce the [grid log](grille50b.py) of the two runs and store it under `/variant/verification/grille.json` during the complementary re-read. Generate separately the diagnostic reader, using GNU patch in a working copy. Compare its fingerprint against the manifest. This operation applies exclusively to the Python reader.

```sh
python3 -B "$lot/grille50b.py" /variant/actual > /out/grille.json
patch --batch --fuzz=0 -s -o - "$lot/controle50.py" < "$lot/diagnostic_b.patch" > /out/diagnostic_b.py
sha256sum /out/diagnostic_b.py
```

Re-run the B assembly with the read-only log and the generated reader. This reader verifies the fingerprints of the steps, the clocks, the number of rejections, and the end of both logs. It accumulates the durations of accepted steps, then maintains the rejection. A complete report with code 1 is expected.

```sh
status=0
PYTHONPATH="$lot" python3 -B /out/diagnostic_b.py --b /variant /steady dat /e /f > /out/diagnostic.json || status=$?
test "$status" = 1
python3 -B -c 'import json
r = json.load(open("/out/diagnostic.json"))
assert r["diagnostic_only"] and not r["validated"] and r["scoring"] is None
assert all(k + "/grid" in r["failures"] for k in ("actual_hold", "actual_quarter"))'
```
