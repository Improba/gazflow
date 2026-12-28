# D10 · Consolidated acceptance test offline

The acceptance test re-reads proofs R12 to R15 from their original files, verifies their fingerprints, and reconstructs the coverage and periods without usable results. The [expected proofs](../../scripts/d10/protocole.json) distinguish deposit items from external historical records. The input files are opened in read-only mode. Consolidation executes no solver and uses no network service.

## Measured data

The available public data used here are the aggregated demand time series ODRÉ from D03. Retrospective reception dates, civil exclusions, forecast coverage, errors, and periods without observation remain tied to their respective series and availability scenarios. In 2025, the main scenario compares the four methods on 8 616 of 8 760 emissions per distribution series, and on 7 728 central emissions. The method retained according to 2024 remains below 90% empirical coverage across each of the five series in the main scenario. The sensitivity scenario at 24 h includes forecasts by method and zero common interval among the four methods. It allows no method selection on this subset. UTC periods without forecast in this scenario are dated based on the method retained in the main scenario, identified in `methode_des_absences`. Local hydraulic measurements synchronized remain absent. [Forecast D03](forecast-d03/README.md)

The [January to October 2026 interval test](forecast-d03/resultats26.md) is a distinct experiment. The re-read D10 remains linked to the 2025 fingerprints. It does not validate the results of this extension, which fails in ten cases against qualification criteria.

The [R14 fault and ambiguity resolution reference case](r14-horloge.md) separately measures a masked loss, a false alarm, and a delayed detection at 300 s. The 627 reserved intervals retain their initial score.

## Simulations and reference cases

| Proof | Preserved results and coverage |
| --- | --- |
| D01 | H₂-SimNet `down` is a public simulation. The replay restarts at the same second and recovers 210,000 values across 14 pathways. PS2 and MFS4 remain hidden. The synthetic hourly reference provides 148 identical entries across the two replay archives, including one correction and one duplicate. |
| D02 statistical data | The 15,000 reserved points from each pipe remain reported. PS2 yields an average absolute error of 107,649.84 Pa compared to 39,736.07 Pa for persistence, with 0% coverage. MFS4 gives 0.55868 kg/s versus 0.82408 kg/s and 82.01% coverage. PS2 fails both criteria, while MFS4 fails the coverage criterion. The 2,979 extrapolations remain visible. |
| D02 hydraulic | On 4,200 time steps of an analytical pipe, the ratio provides UTCs without estimation for each method. The window publishes 4,194 states. On the 4,191 common points, its average absolute error is 35.532 Pa versus 110.427 Pa for persistence. The empirical interval of this reference case covers all published states. |
| D04 | 15 cycles, 40 complete windows in continuous operation and 32 after restart. The report dates the two expired catch-up periods and the five emissions whose state was unavailable or too old. The maximum pressure deviation is 67.412 Pa. The budget overrun test remains explicit. |
| D05 | The ten reserved trajectories total 627 time steps. Five out of seven losses are detected, with three unique localizations and two ambiguous ones. Two losses are missed, one of which is entirely masked. The three drifts and five unavailability events are detected, and the non-observable periods remain detailed. |
| D07 historical | 105 arrivals, 100 identifiers, five duplicates, and one correction. The simulated cut occurs after package 40. The three adapters produce identical archives, and the reference case recognizes as expired a measurement aged 61 s. Actual authorizations are subject to the current protected acceptance test. |

The [D02 hydraulic results](estimation-d02-results.md), [H₂-SimNet statistics](../science/validation/series/h2-simnet-d02/results.md), [D04](anticipation-d04.md), and [D05](incidents-d05.md) describe their respective protocols. These tests apply to isolated benches. The ODRÉ solicitations from a fictitious pipe remain hydraulic simulations.

## Reproduce and add common checks

Starting from the deposit root, use Python 3.11 or higher. `preuves_historiques` refers to the root `implementation` of the previous session. Relative paths and fingerprints are fixed in the protocol.

```bash
python3 -B -m unittest discover -s scripts/d10 -v
python3 -B scripts/d10/recette.py --archives "$preuves_historiques" > d10-historique.json
```

To consolidate current results, use the full output of the [protected test D07](connecteurs-d07.md), the output of the [navigator test D08](transport-plan-d08.md), and the JSON from the [continuity benchmark D09](continuite-d09.md). The consolidation verifies the 16 test names from D07, the rejection of test completion, and confirmation of v3 certification. It checks the fingerprints of the D08 plans and the two rejection reasons. It then verifies the sealed criteria from D09, the coverage upon reactivation, the missing time slot, and the validation of a restored certificate in the D09 v2 report. Previous evidence without an attestation remains accessible with an incomplete status for this verification. A recorded failure remains visible with its reason and step.

```bash
python3 -B scripts/d10/recette.py --archives "$preuves_historiques" \
  --d07-log "$d07_log" --d08-log "$d08_log" --d09-report "$d09_report" \
  --require-current > d10-consolide.json
```

No trace: a check retains status `absent`. A trace provided without sufficient evidence takes status `incomplet`. With `--require-current`, the code 1 signals an open verification, without removing the report. The code 2 signals a reading or integrity issue with a historical evidence. A separate count preserves known scientific failures, even after receiving all current evidence. Reverse tests cover a modified fingerprint, the absence of a reserved target, a truncated trajectory, and the omission of controls D07, D08, and D09. Documentation consolidates distinct acceptance test results from F3. A field validation and performance and maneuver demonstrations B14 require their own evidence.

The D09 v2 check also compares the submitted time slot's fingerprint and date against those of the lost input, verifies rejection of expired revisions, and compares the three successive states of the network, correspondence, and measurement freshness. A restoration attestation is insufficient in case of contradiction. D07 and D08 remain distinct receipts. In the absence of a common fingerprint of the binary in their logs, this consolidation alone is insufficient to identify a unique delivery revision.

## Verify the common binary before delivery

Also attach the [D06 rights test](access-and-restore-d06.md). For each of the two browsers D06 and D08, retain the journal from a single run. The pilot checks in the container that the active server correctly executes the targeted file, then records the `sha256sum /build/debug/gazflow-back` line before the terminal JSON summary. A missing fingerprint remains unknown. A duplicate summary, a repeated JSON field, or an interrupted output does not allow conclusion.

```bash
python3 -B scripts/d10/recette.py --archives "$preuves_historiques" \
  --d06-log "$d06_log" --d07-log "$d07_log" --d08-log "$d08_log" \
  --d09-report "$d09_report" --require-current --require-same-server --require-proposal-replay > d10-livraison.json
```

D06 must report the three roles: reader, editor, and validator, the re-read after approval, preparation checks, and reconnection after return. The number of steps must be compatible with campaign blocks of 1 to 16 steps. D10 controls the test summary. This summary contains neither the detailed browser log of rights nor the fingerprint of the approved study.

In `rapprochement_serveur`, D10 compares the fingerprints of the two executables recorded in the browser logs with the `server_sha256` of D09. Known divergent fingerprints yield `echec`, even if individual tests have succeeded. A missing component without divergence yields `incomplet`. Providing `--d06-log` adds D06 and this comparison to the current balance. `--require-same-server` also imposes these controls if the D06 log is missing and triggers the same requirements as `--require-current`. Code 1 preserves the failure report.

The delivery acceptance test also requires `--require-proposal-replay`. This independent option triggers two new runs of the D08 proposal ZIP. The control verifies the variant and calculation identifiers, the format of the five fingerprints, three distinct archives, and three distinct revisions, each pending validation. Equality of outputs and balances is verified by the browser test. D10 does not open the ZIP. If decisions are not observable or if the log predates this test, the strict mode signals an incomplete proof. A replay proof provided but contradictory invalidates the control even in simple re-reading.

In strict mode, D09 must also demonstrate a protected capture with attestation, an offline inventory identical after restoration, and pressure drops consistent with the number of tasks, blocks, and audit lines. The report indicates how many approvals existed during this capture. A capture without approval does not prove the restoration of a human decision. D06, D08, and D09 pertain to distinct studies. Neither the server identity nor the technical replay is valid as approval or validation in real operation.

Without delivery options and without journal D06, the three-control re-reading of D07 to D09 remains available. A contradiction between the fingerprints of D08 and D09 always invalidates the balance. Two plan creations in D08 have distinct identifiers. The control compares the two plans in a single pass. It neither proves the replay of the same plan across passes nor confirms the identity of the front or Git revision. The rights journal of D07 does not link its result to the same executable. Journal fingerprints allow recovery of the files read, without authenticating their producer.
