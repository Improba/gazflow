# D08 · Plan J/J+1 from the estimated state on benchmark D04

This workflow resumes the D/D+1 plan from the D04 reconstruction of a horizontal isothermal pipe. It links the state to normalized D07 events, retains plan versions and produces an archive for review with D06 validation permissions. The plan is an offline study package. [C10 plan](transport-plan-c10.md) · [D04](anticipation-d04.md) · [D07](connecteurs-d07.md) · [D06](access-and-restore-d06.md)

Before proposing a variant to the decision, verify **All steps are consistent up to the cut-off**. Upon reactivation, **Re-read the calculations** aligns the evidence of the plan with the archive. The control uses outputs and available trace logs up to the cut-off. [Verification of the past](transport-plan-c10.md#inputs-and-documentation)

## From measurement to the dated state

1. Normalize a local source by the protected connector D07. Preserve the complete v3 folder including `observations.json`, `replay.json`, `journal.json`, `ingest-context.json`, and `mapping.json`. The D07 replay restores previously received readings at the decision instant. The offline reader checks the ingestion certificate against the folder's fingerprint. Verification with D06 occurs at publication to the simulated collector.
2. Provide **the same observation archive** to benchmark D04. The cycle report includes the pressure and flow rate profile and the actual model used to start the short simulations D04. The log also contains `planning-network.json` and the exact revision of the pipe.
3. Execute `scripts/d08/prepare.py` with the two directories and the physical start time of J in milliseconds UTC. The program checks archive fingerprints, checkpoint D01, reception dates, network origin, and D04 validity. The produced file `gazflow-plan-initial/d08-v1` contains the cycle state, state fingerprints, log, and replay. It becomes immutable upon creation.
4. In **Transport Plan J/J+1**, select revision D04 and load this file under **Initial State Date**. Both reference nominations must declare `issued_at_utc` no later than the start of J. The reconstructed state corresponds to the physical start of J. The decision follows its publication and remains within its validity period. Pressure must not exceed 60 seconds from the decision time. A cut prior to the decision or a re-nomination issued after the decision is rejected.
5. Optionally import forecast D03 and activate **Use forecast at covered nodes instead of nominations** to replace the selected nodes' setpoints. The setpoints at opening instant must match the estimated state. The forecast must be issued no later than the start of J. The folder retains the nominations file and the substitution option. [D03 Conversion Parameters](transport-plan-c10.md#d03-forecast-with-fixed-emission)

In the reference case, the inlet pressure is maintained at the estimated state value and the withdrawals from the time step come from dated inputs. The short-term calculations D04 and their pressure forecasts are not extended over two days. The interface does not transmit an estimated profile from a previous instant up to day J. It requires a reconstruction of D04 at the opening of day J, which limits the case to current decisions made at the beginning of this physical phase. The connector and archive provide provenance evidence, without verifying the truth of the source data. The composition tracking required for C09 uses a different initial state mode.

## Version and decision

The freeze locks the state, the decisions, the appointments, the forecast, and the cut in the document. For D08, the queued request stores in `calendar_origin.source` a SHA-256 fingerprint of the complete plan and the selection. This fingerprint distinguishes, for example, two nomination revisions with identical values. Approvals D06 are separately applied to the persisted fingerprint of the result and the ZIP. The calculated document also retains the B11 identifiers and fingerprints necessary to reload the previous calculation.

After a converged replay, **Archive for decision** submits the request for the selected variant in batch calculation. The plan checks the consistency of provenance, revision, and boundary fingerprint before proposing the link **Decision on…**. The link opens the archive in the catalog. In protected mode, a validator can examine this precise archive and approve it. A subsequent modification of the plan is calculated and archived under new references. [Circuit D06](access-and-restore-d06.md)

## Acceptance test on the synthetic bench

Use the protected disposable server and the Docker-built test binaries. Preparation D02 produces separate observations and an analytical reference. The acceptance test D08 transmits only the observations to the connector, after removing all downstream truth sensors. On the benchmark, `108000000` corresponds to 2 January 1970 at 06 h UTC. The corresponding cycle D04 can be realized with a historical pressure data set aged by 60 s. A decision made one second later renders this state expired.

```bash
"$EXAMPLES/estimate_d02" prepare "$PROOF/d02"
python3 -B scripts/d08/fixture.py "$PROOF/d02/observations.json" "$PROOF/raw"
python3 -B scripts/d07/connecteurs.py ingest --transport historian \
  --input "$PROOF/raw/historian.json" --mapping "$PROOF/raw/mapping.json" \
  --decision-ms 108000000 --replay-bin "$EXAMPLES/replay_d07" --output "$PROOF/d07" \
  --access-url "$GAZFLOW_D06_URL" --token-file "$GAZFLOW_D06_TOKEN_FILE"
"$EXAMPLES/anticipate_d04" "$PROOF/d07/observations.json" "$PROOF/d04" 108000000
python3 -B scripts/d08/prepare.py "$PROOF/d04" "$PROOF/d07" "$PROOF/etat.json" --start-ms 108000000
GAZFLOW_D08_STATE="$PROOF/etat.json" GAZFLOW_D08_NETWORK="$PROOF/d04/planning-network.json" \
  node scripts/test-d08-browser.cjs
```

The acceptance test installs the exact network into the disposable database, opens a first version under nominations and substitutes a synthetic forecast in D03 format. It checks rejections from a expired state and a subsequent renomination after the decision. It verifies the published history before archiving the renomination once, then reloads the plan dossier and retrieves the same B11 calculation and the same archive. It also re-reads the prior plan. The D03 comparison on ODRÉ data is separated. Scenario D08 is timestamped on the analytical benchmark clock, and structural forecasts from the acceptance test are generated for this clock. Preparation tests start with `python3 -B -m unittest discover -s scripts/d08 -v`.

The script downloads the archived proposal's ZIP and loads the same bytes twice in **Transient** using **Replay ZIP**. The proposal retains its variant ID, D08 source, B11 calculation and starting archive. The server assigns an ID to each new calculation. For both replays, the script compares the verified ZIP components, the schedule of steps actually accepted, projections at published times and the mass balance against the original. It uses `python3` and the existing ZIP reader `scripts/validate-demo-studies.py` to check the manifests. This check covers neither cost nor the impact on service.

The manifest attests to the bytes of each component in the ZIP, including `network.json`. The acceptance test also compares the decoded network to the one actually installed. It then compares the model's fingerprint to that of the network revision. The two JSON serializations may order fields differently.

On the protected server, journal `rejeu_proposition.approbations` records the distinct revision and the validation pending status of the three archives. A human decision is made by an authorized validator on the selected archive. The script submits no approval. Outside protected mode, this field is `null` since the service does not provide this status. The acceptance test verifies two executions on the same service and does not measure restoration after loss of a database or on another engine.

## R13, forecast subsequent to the decision

This check applies to the same folder C10 calculated on state D08. The first forecast version is the one used for the calculation on the 48 hours. It is distinct from the initial nomination-only plan, which the acceptance test continues to read. The folder retains the nominations `D08-J-v1` and `D08-J1-v1` as well as the re-nomination `D08-J1-v2`.

The benchmark attempts three substitutions at reopening, without removing the calculations from the dossier.

1. The v2 forecast is issued at 06 h 00 min 01 s UTC, one second after the decision. The D03 format prohibits issuing a forecast for an already open time slot. The v2 therefore covers the remaining 47 hours from 07 h. The expected rejection specifically targets emission occurring after the start of J. A rejection for incomplete coverage or for incompatible calculation fails the test.
2. With forecast v1, only the pressure changes from 60 to 61 seconds of age. The publication, decision, and validity end times D04 remain fixed. The value of 60 seconds is that actually provided by the real cycle. The value of 61 seconds is a synthetic counter-test on this state.
3. In a separate copy of v2, the first available hour increases from 8 MWh PCS at 0 °C, resulting in an additional withdrawal of 0.125 kg/s for that hour. This hour belongs to the frozen past before the 24-hour cut-off. The same emission rejection is required.

After each rejection, the exports from the open plan and the calculated dossier must remain identical to dossier v1. The browser then reloads v1, re-reads the calculations, and replays the ZIP proposal twice. The unit test R13 also verifies the rejection of a substitution with identical flow rate but different identifier. It shifts the decision between 60 and 61 seconds to a longer validity D04 to decouple the two limits.

To activate the three substitutions and preserve the pieces, replace the last browser command above with the following commands, on a protected server and with a `r13` directory still not yet existing. Keep the reader's output separate from journal D10. If the pilot adds the server's fingerprint, preserve it at the beginning of this same journal.

```bash
GAZFLOW_D08_STATE="$PROOF/etat.json" GAZFLOW_D08_NETWORK="$PROOF/d04/planning-network.json" \
  GAZFLOW_D08_R13_DIR="$PROOF/r13" node scripts/test-d08-browser.cjs > "$PROOF/d08.log"
node scripts/d08/verify-r13.cjs "$PROOF/r13" "$PROOF/d08.log"
```

The [R13 reader](../../scripts/d08/verify-r13.cjs) uses Python 3.11 or later and the existing D10 reader in protected replay mode. It controls piece fingerprints, the link with the D10 summary, the schedule, hourly values, versions, the two queries and their history, the balance, and replay identifiers. The pieces contain no tokens. Integrity is relative to preserved acceptance test files, without original signatures. A single old D10 log does not demonstrate R13.

In the front container, unit testing is initiated by `npm test -- src/utils/transportPlan.spec.ts`. This acceptance test neither validates the accuracy of real-time forecasts nor performs an automated selection among multiple suppliers. The start of J and the decision coincide here. The rule for forecast issuance applies to the start of J, while the rule for re-nomination applies to the decision.
