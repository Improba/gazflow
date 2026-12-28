# R14 · Reference failure during a simulated loss

**Benchmark result.** On the first reference case, a detected loss, a masked loss, and a false alarm yield a precision and recall of 0.5. On the second, the first emission occurs **300 s after the onset of the loss**, beyond the 120 s reserved benchmark period. Both observations reveal limitations in detection. The reproduction of the reference cases confirms the code's behavior, without validating the detection delay under these new scenarios.

The [protocol](r14-horloge.json) was frozen prior to execution. It handles two distinct design trajectories among the 627 reserved slots of [D05](incidents-d05.md). The Rust detector receives only the observations and D05 thresholds. The reader then performs one-to-one matching of D05 annotations. It independently checks balances, candidates, hours, and absences. The confirmation thresholds and historical verdicts remain unchanged.

An [experimental variant with independent inventories](r14-inventaires.md) reduces the second reference case delay to 60 s. Across twelve additional trajectories, its maximum remains at 240 s, and an additional false alarm appears. The results of the two historical reference cases below remain those of D05.

## Two trajectories per minute

Minute 0 corresponds to the synthetic Unix origin. The indicated intervals include both endpoints. Two sequential control volumes each retain 100 000 kg and a nominal flow rate of 10 kg/s. Pressures are fixed at 6 MPa absolute. The prescribed loss of 1 kg/s reduces the downstream flow by the same amount. These signals isolate the diagnostic calculation. They neither simulate leak dynamics nor sensor reliability.

| Reference case | Reference failure | Unusable balance after startup | Losses and first emissions |
| --- | --- | --- | --- |
| 18 slots | Minutes 10 to 12 | Minutes 10 to 13 | Loss from 3 to 8, emission at 4. Loss from 10 to 12 is entirely masked. False alarm at 16. |
| 10 slots | Minutes 2 to 4 | Minutes 2 to 5 | Pressure drop from 2 to 8, emission at 7. |

The balance for minute 0 is also missing on each trajectory due to lack of prior inventory. Both pressures become unexploitable during the absence of reference. In both cases, the unavailability alarm is triggered 60 seconds after the interruption. Upon recovery, the calculation requires two consecutive inventories associated with a reference, followed by two consecutive balances exceeding the threshold. On the second reference case, the reference returns to 5, the first balance to 6, and detection occurs at 7. The 300-second delay includes the entire outage.

On the first reference case, the inlet flow rate error bound is widened to 0.30 kg/s from minute 3 to 5. At the first emission, both sections are candidates. At minute 6, only the downstream section remains a candidate, **120 seconds after the alert and 180 seconds after the onset of the pressure drop**. The initial assignment remains ambiguous in the score. Subsequent resolution requires a correct assignment within the same episode before the end of the pressure drop. A limited replay restricted to minutes 0 to 5 reproduces the same diagnostics until the last ambiguous minute.

At minutes 15 and 16, an artificial measurement error of −1 kg/s exceeds the declared outlet flow rate bound. Thus, there is no actual loss. The alarm at minute 16 is false despite a unique assignment. The false positive rate per negative interval on this trajectory is 1/9. An emission exactly at the target time or after it, a duplicated hour, and a grid jump are each rejected without partial diagnosis. An explicit gap preserves the grid.

## D10 comparison

The reader [compare_r14.py](../../scripts/incidents-d05/compare_r14.py) separately verifies the D05 and H₂-SimNet fields of [D10](recette-d10.md). It reconstructs the loss decision from the D05 archives and recalculates scores on the ten reserved simulations. The identifiers and development and evaluation seeds are disjoint. The windows of a single simulation remain intact. The two additional trajectories serve neither for calibration nor for recalculation of the reserved score.

| Reserved operating mode | Time slots | Losses detected | Unique locations at emission | Ambiguous cases | False positives per negative interval |
| --- | ---: | ---: | ---: | ---: | ---: |
| Steady state | 241 | 2/3 | 1 | 1 | 0/198 |
| Transition | 193 | 1/2 | 1 | 0 | 0/171 |
| Peak | 193 | 2/2 | 1 | 1 | 0/147 |

The five reserved detections occur after 60 s. A transition loss is completely masked. The [H₂-SimNet pieces](../science/validation/series/h2-simnet/README.md) describe the nominal `down` scenario simulated, whose labels are zero. The 210 000 values of 14 routes cover 15 000 seconds evaluated. The time windows of this scenario do not constitute independent incident simulations. This source establishes no recall of a real incident.

## Offline reproduction

From the root of the mirror in the test container D05, select a writable proof directory in `PREUVE`, with a subdirectory `temoin` that still does not exist. The Rust example is that of `gazflow-study`. No server or network is required.

```bash
(cd back && cargo build --offline --locked -j 1 -p gazflow-study --example diagnose_d05)
S=scripts/incidents-d05
python3 -B "$S/clock_r14.py" --replay "${CARGO_TARGET_DIR:-back/target}/debug/examples/diagnose_d05" "$PREUVE/temoin" > "$PREUVE/score.json"
python3 -B "$S/clock_r14.py" "$PREUVE/temoin" | cmp - "$PREUVE/score.json"
python3 -B "$S/counter_r14.py" "$PREUVE/temoin"
```

The following commands require the external directory of D10 and its previously generated JSON report.

```bash
python3 -B "$S/compare_r14.py" "$ARCHIVES" "$D10" "$PREUVE/temoin" > "$PREUVE/rapprochement.json"
python3 -B "$S/counter_r14.py" --archives "$ARCHIVES" --d10 "$D10" "$PREUVE/temoin"
```

The reference run has reproduced the score byte by byte. Sixteen detector pieces and four historical fields from D10 have succeeded. The index links observations, annotations, diagnostics, rejections, and file fingerprints. Fingerprints identify the preserved run. A binary reconstructed in a different environment may differ. The detector and server D10 are two distinct executables.

| Reference piece | SHA-256 |
| --- | --- |
| Protocol before test | `cb3f4dfcef8f1a7c188021c0956745131f603c84b43587efd84f0d3a0d508a37` |
| Rust example executed | `3cc373bf4cd97282f2ead27693645b9649206aa183e21875c2cb70e9804bca60` |
| Piece index | `75eddfd5f25c54d166f0818667fcdc15ff835f0ef10aa70d44b0d52eb3facdf4` |
| Score of the two reference cases | `27113fea91fb8807aab075bce4bbdef371bacd23302fd73c7e811631271b1285` |
| D10 ce23221 | `30ca4dbca6ca6e403dce539e65a9e358df182ac6443677387ff76d4dadbb4ca4` |
| Comparison | `3bc9ddc5d9bf0bf8e52747ccdd7801ad3bc4bb269c5758d55305be2e41f30262` |

## Rereading of December 21 with journal restart

The [monitoring log](surveillance40.md) needs to re-read types `Location`, `Alarm`, `Balance`, and `Assessment`. The [R14 control](../../scripts/incidents-d05/clock_r14.py) checks the current Rust source fingerprint, then, in memory, the initial protocol fingerprint after removal of these four additions from `Deserialize`. The protocol, scenarios, detection rules, and scorer remain unchanged. The new indexes also indicate the current source fingerprint. The historical index above retains its original value. The two score files for the twelve independent [control runs](r14-inventaires.md) reproduce their fingerprints.
