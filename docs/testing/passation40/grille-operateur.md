# Prepare and observe the GasLib-40 session

Return only the engineer’s sheet and the dossier’s supporting documents. This checklist, the transcription file, and the reader remain with the operator. Assign a test code at the session start. Use a person who did not participate in the preparation of this study or its automatic tests. Record their experience with network studies in a non-nominal form.

## Folder and environment

1. Use a source instance and a target local instance isolated from each other, at the same delivery SHA. Before the session, verify on the target that the necessary catalog is available and that the identifiers of the three source executions are absent. Prepare a new browser profile and edition access for the target instance in protected mode. Record on the operator side the SHAs of the two installations, the binary fingerprint, the network revision, the initial database state, and the browser version, without exposing any secret.
2. Take three ZIP files from the **same** set of consignments and the **same** delivery campaign. Return the consignments, the three ZIP files named by variant, and the corresponding submission report. Provide access links to the installation and the standalone sheet as a breakdown. Preserve the detailed reference results and service traces outside the participant's folder. The submitted report includes the study references. Require a verification on replay, even if some figures are already present in this report.
3. Prepare an additional ZIP from a copy of the nominal case. From the root of the repository, execute `python3 -B scripts/passation40/alterer.py nominal.zip supplement.zip`. The script reduces the duration by one second in `scenario.json` and preserves the original manifest. It requires a new destination file. Keep the ZIP intact. Present this copy at the end of the session and record the service's response. The check focuses on the integrity of a component, including whether the ZIP can be opened as a file. A truncated ZIP is subject to a separate check.
4. If the retained revision provides a record of a real bank interruption or a dedicated reference case already verified, have it reviewed in sequence and observe the last accepted step, the last published state, or their absence, along with the identifier and reason. Keep this result distinct from the three variants of item 40 and the integrity rejection. Without a reproducible artifact, mark this observation as "to be done".

## Observables to note throughout the test

| Observable | Expected outcome or item to collect |
|---|---|
| Trace origin | Three recognized variants on a single revision. Full fingerprint of the consignes. Source identifiers cross-verified with archives. The injection or facility loss is derived from the actual consignes carried by the archive. On pilot v1, injection from `source_2` is zero from the moment of unavailability. For another campaign, verify the documented modification in its own records. |
| Replay on a distinct installation | Three new identifiers, inventory and summary compared to original results and replay artifacts matched against their consignes. Upon reactivation, the address or archive search retrieves the execution just produced. Capture the visible element linking the replay to the consignes. |
| Compare against the fixed schedule | Integration and publication schedules are separately verified in the technical documents. On screen, same nodes and comparison axes, number of common points, difference, and reported time. The exported report identifies the correct results. If the schedules differ, note the discrepancy and limit comments to comparable time instances. |
| Identify an extremum | Minimum nodal pressure on accepted steps, location, instant, and coverage. If a step containing the minimum is missing from the published output, retain the extremum in the summary and flag the missing detail. Record the path used to recover the node and the instant. |
| Interpret the service and status | The final inventory is qualified based on the actual time reached. The requested flow, reconstructed withdrawals at controlled instants, and any delivered mass represent distinct observables. Public observations do not measure the local dynamics of this network. A completed calculation is insufficient to verify margins, machine environment, and coverage. |
| Reject a corrupted dossier | Rejection associated with the supplementary ZIP file, message copied, no value from the previous execution assigned to this ZIP. Observe whether the version includes a expired link or residual result. Distinguish between a failed attempt due to rights and an actual rejection by integrity check. |
| Read an interruption | When a dossier is available, coverage size, last step time, outcome and reason consistent with the dossier. In case of no status, no pressure or inventory values are reported. |

For each line, record the actually traversed path, active time, waiting time, requested aids, described difficulty, and observable evidence. Indicate "realized alone", "realized with aid", "blocked", or "to be done". A correctly identified expected integrity rejection satisfies its own observable. A numerical disagreement, aid provided, and absence of documentation are recorded separately. Do not interrupt the test to avoid actions outside the installation or loss of the dossier. Note any possible aid and resume the session without rephrasing the participant's response.

## Deliverables and delivery conditions

Reuse the [timing protocol](../temps-etude-f1.md) and the [study guide](../etude-b14.md). Produce report F1 and the [station and outputs control](../../science/validation/transient/b14/station40.md) together with the ZIPs and exports from the same campaign. The passage reader requires the three series of 288 instants from the 40 and the associated control. Rejections on other networks remain recorded in the overall acceptance test.

Keep separately the balance reconciliation, the trace of a rejected component, and the executable fingerprints. An isolated passage does not measure delay under load nor physical validity on site.

## Optional numerical reconciliation

Only transcribe the target fields into a copy of `reponses-vierges.csv`. Numerical values may retain a decimal comma. In `rejeux`, place the JSON exports of this session, downloaded from the server, under `nominal.json`, `pointe.json` and `indisponibilite.json`. The file submitted by the participant may remain on paper. The script does not read any comments or identities and does not assess its behavior.

From the root of the repository, indicate in `DOSSIER` the session directory and in `REVISION` the expected full Git SHA on both installations.

```sh
python3 -B scripts/passation40/verifier.py \
  --revision "$REVISION" --consignes "$DOSSIER/journees.b14" \
  --rapport "$DOSSIER/rapport-f1.json" --controle "$DOSSIER/controle40.json" \
  --archives "$DOSSIER/archives" --rejeux "$DOSSIER/rejeux" "$DOSSIER/reponses.csv"
```

Omit `--revision` reserves the trial for a repetition on a motor without SHA in the folders. Times and counts are exact. The reader accepts rounding to the nearest millimeter of kg or Pa. Record the total number of steps fully covered for the minimum pressure. Missing values are noted as "unavailable".

The reader reconciles the fingerprints of the setpoints, ZIPs, and original results. To verify the binary and other dependencies, retain the delivery audit that actually measured them. The new exports are used to compare the schedule, status, summary, and detailed values of rejections against the original. Human opening proofs, rejections, and comprehension remain in the grid. The reader's results distinguish agreement (0), values in discrepancy (1), and incomplete or inconsistent components or responses (2).

## Keep the generated report on a clean service

At the beginning of this browser comparison acceptance test, use a disposable target service with an empty results catalog. With the usual variables described in the [study guide](../etude-b14.md), also specify the third ZIP transmitted and a new output directory.

```sh
GAZFLOW_PASSATION40_OUTAGE_ZIP="$DOSSIER/indisponibilite.zip" \
GAZFLOW_PASSATION40_EVIDENCE="$DOSSIER/reprise-verifiee" \
node scripts/test-passation40-browser.cjs
```

The browser replays the three transfers on the same installation, records the actual comparative report downloaded from the nominal and point-wise replays, then reopens the unavailability. It retains the three ZIP files and exports the JSON from the target. `reprise.json` verifies the identifiers observed in the initial and final catalogs and links each component to its fingerprint. The replay exports carry the local identifier `replay-network-…`. The matching process uses the network revision.

```sh
python3 -B scripts/passation40/rapport_reprise.py \
  --revision "$REVISION" --consignes "$DOSSIER/journees.b14" \
  --rapport "$DOSSIER/rapport-f1.json" --controle "$DOSSIER/controle40.json" \
  --archives "$DOSSIER/archives" --rejeux "$DOSSIER/reprise-verifiee"
```

The reader requests the `comparatif.json` file produced by the interface and the three pairs of archive and result files from the target. It cross-references the components of each ZIP with those of the transfers, compares projections and balances against the preserved results, and verifies the signed difference at `sink_12`, its timestamp, and the number of common points. `--revision` is omitted only for a pilot whose original ZIP files indicate the absence of Git revision. The reading establishes consistency of components and results within this scope. The measurement of the running binary and the session with the engineer follow their dedicated checks.
