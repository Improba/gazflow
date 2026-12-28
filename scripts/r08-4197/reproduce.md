# R08 · Independent replay without Newton probe

Two checks respond to distinct questions.

- The [historical readers](radial.md#reproduction) verify the archive chain and require the fingerprints of the reference cases, including instrumented journal E. The iteration start value at step 28 and the stagnation of Newton are valid only based on this evidence.
- The [replay reader](reproduce.py) explicitly requires `--fresh`. It performs a new campaign A to G on the same XML files, the same network, the same controls, and the same physical criteria. It rejects any trace of a probe. It indicates `archived_logs_verified=false` and `newton_diagnostics="not_measured"`, including if a solver rejection mentions the same objects.

The replay mode does not require any existing journal. The only external files in input are the three GasLib files cited in the [A/B sheet](README.md). Use a fresh directory outside the repository. Each pair `.log` and `.status` preserves the two merged flows and the Rust process code. An explicit numerical rejection remains distinct from a compilation error or an interrupted test.

## Execution

From the root of the repository, set `DAT` to the real corpus mounted by the backend service. The output directory must have an absolute path accessible to Docker. The six following commands perform only steady-state studies. Command E chains E17, E62, and E120.

```bash
set -eu
a=scripts/r08-4197
OUT=$(mktemp -d)
printf '%s\n' "$OUT"
run_sector() {
    local key=$1 target=$2 rc=0
    shift 2
    docker compose run --rm --no-deps -T "${mounts[@]}" back \
        cargo test --locked --release -p gazflow-io --test "$target" "$@" \
        > "$OUT/$key.log" 2>&1 || rc=$?
    printf '%s\n' "$rc" > "$OUT/$key.status"
    return "$rc"
}
mounts=()
run_sector r08 r08_4197 -- --ignored --test-threads=1 --nocapture
python3 -B "$a/read.py" "$DAT" "$OUT/r08.log" > "$OUT/ab.json"
run_sector c r08_4197_group c_group -- --ignored --exact --nocapture
digest=$(sha256sum "$OUT/r08.log" | cut -d' ' -f1)
warm=(-v "$OUT/r08.log:/evidence/r08.log:ro" -e "R08_FRESH_AB_SHA256=$digest")
mounts=("${warm[@]}")
run_sector d r08_4197_restart d_from_b -- --ignored --exact --nocapture
mounts=()
run_sector e r08_4197_isolated isolated_additions -- --ignored --exact --nocapture
mounts=("${warm[@]}")
run_sector f r08_4197_scaled f120_local_guess -- --ignored --exact --nocapture
run_sector g r08_4197_radial g_radial_sectors -- --ignored --exact --nocapture
python3 -B "$a/reproduce.py" --fresh "$DAT" "$OUT" > "$OUT/replay.json"
```

D, F, and G verify the SHA-256 of the bytes of the newly mounted A/B journal read-only and declare `fresh_ab=true`. Without the variable `R08_FRESH_AB_SHA256`, these tests always require the original A/B fingerprint. The replay reader recalculates the A/B fingerprint and the two adapted initial guesses from F and G. Any modification of this journal after computation invalidates the chain.

## Reading the verdict

The report separately preserves solver rejections and successful resolution results. It checks balances, nominations, imposed references, islands, operating modes, and margins. For G, it reconstructs the twelve sectors and their intervals from the XML files, then compares the identifiers of the 28 nodes and 62 pipes expected. The output `effect` describes the result of each trial. `matches_outcome` indicates whether this result matches the verdict observed during the initial campaign.

The reference series includes the explicit rejections of C, D, and E120 on the 28th and `sink_178`, the change of anchoring of island 83 in E17, and the locally validated effects in E62, F120, and G. A return code of 0 requires reproduction of these verdicts and the A/B effect. A different verdict results in a return code of 2 and remains visible in the report. A return code of 1 signals the absence, invalidity, or incompatibility of a proof. `radial_effect` separately provides the result of G. Global feasibility remains outside the scope.

For the six new journal tests, launch `python3 -B scripts/r08-4197/test_reproduce.py "$DAT" "$OUT"`. The published files and GasLib attribution are referenced in the [A/B sheet](README.md). Keep the corpus, journals, and calculation reports outside the repository.

## Replay without 18 December 2026 sonde

The six processes have led to 0. The reader has reproduced the nine verdicts A, B, C, D, E17, E62, E120, F120, and G. The three solver rejections and the change in reference of E17 are preserved. The check of the six converged states retrieves the same numerical values in the pressure, flow rate, injection, density, operating mode, and internal pressure tables as in the initial campaign. G leaves 669 nodes and 1 967 pipes outside limits.

The complementary comparison has sorted each field's entries by identifier after JSON decoding. The end records, including rejections, also match. The full logs differ. The new campaign measures no Newton internal state. The reader's three counter-tests have passed.

| Element | SHA-256 of the rejection replay |
| --- | --- |
| Reader `reproduce.py` | `ca91d3269b72995545f6f053eda336fa3a3a1fc0e8e76d89fb8e3b2eac1c1831` |
| `r08.log` | `2911ec39b345e4f6133480be761e67843ed1e367ffdc12054c500b8ba822940f` |
| `c.log` | `2f19b143dad7c82a9fbbb21587024b2ad3ad5560d4f75c4e94d20a220f6dcd80` |
| `d.log` | `097a32f18f05c2e6efa7ce0c85a290fd2a0aa13abeadd839dbe1877615554dd1` |
| `e.log` | `86ff2a15910b125cb9450e0114b2ff07bc33dd2a949173083ba71ed7a9737172` |
| `f.log` | `a251b69a5f511cc94ed447b77202104b3c5ef9af16fd4bf333fbffbdc9ebf550` |
| `g.log` | `b4629f4a3b606c5465e774a0ae6ae82813855e5eb4e615070d85a545aae68cef` |
