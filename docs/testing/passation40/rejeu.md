# GasLib-40 · Open three studies on a clean service

**The 864 time steps are recovered.** The peak reduces pressure to `sink_12` of 37,480.95 Pa below nominal after 7 h 40. This is the largest absolute deviation among the 288 comparable instants. The unavailability is then replayed and reopened via its link. A corrupted file must be rejected, even if the three prior calculations succeeded.

| Folder | Local replay duration (s) | Minimum nodal margin (bar) | Node | Time instant |
|---|---:|---:|---|---|
| Nominal | 2.300 | 20.821 | innode_7 | 21 h 20 |
| Peak | 2.314 | 20.828 | innode_7 | 22 h 00 |
| Unavailability | 2.301 | 21.013 | source_1 | 0 h 05 |

The calculations cover all nodal boundaries, from 1.01325 to 81.01325 bar absolute, at 288 time steps per study. The first instant is at 300 s. The delivery pressure and the margin at the nearest boundary address two distinct questions. The deviation from nominal is insufficient to assert that a boundary has been crossed.

## Passage controls

The [Chromium test](../../../scripts/test-passation40-browser.cjs) uses an empty database and an editor account on a local protected service. The browser and the server each have at most one CPU with no affinity. The durations of the [log](navigateur.json) span from the request for replay to JSON reading in the pilot, once per case. These durations exclude service startup, file selection, and full screen rendering.

The pilot monitors each margin on the 40 pressures, at the instant, the coverage, the inventory at 24 h, the comparative export report, and the calculation catalog. Two rejection controls and a supplementary study follow for this instance.

* A duration altered by one second in the ZIP without updating the manifest results in HTTP 400. The previous result and its link are removed from view.
* The CLI result of GasLib-11 is interrupted at 60 s out of 60.001 s requested. The overrun at 30 s is preserved. The last millisecond falls below the minimal duration of a time step.
* The [48-hour calculation](../../science/validation/transient/b13/pointes/campagne/stock/README.md) reveals the drop on the second day. [Table capture](../../assets/stock-48h.png).

None of these three controls adds execution to the catalog. Run the [acceptance test with evidence](grille-operateur.md#keep-the-generated-report-on-a-clean-service) with the following additional variables for the rejection controls. The 48-hour file is optional.

```sh
export GAZFLOW_PASSATION40_TAMPERED="$DOSSIER/complement.zip"
export GAZFLOW_PASSATION40_PARTIAL="$DOSSIER/partiel.json"
export GAZFLOW_PASSATION40_CYCLE="$DOSSIER/deux-jours-out.json"
```

The [ZIP control](../../../scripts/passation40/alterer.py) produces the complement. For the partial case, restart the [CLI and HTTP reference case](../../../back/crates/gazflow-server/tests/offline_transient.rs) with the last slope break at 60 s. The binary of this test produced the code 3 and a readable result.

## Engine change

The original folders date back to `fb7224f`. The strict comparison of the [reader](../../../scripts/passation40/rapport_reprise.py) fails to declare the ZIPs identical. The [controlled migration](migration.json) uses an explicit option added to the operator grid command.

```sh
--moteur-cible-sha256 8b940a8a4d142750177e93c7b26987d084afd0fb295e090c27b0e4fb24be82e5
```

Provide the condensate of the tested binary independently of the ZIP. The locally used binary does not carry an embedded Git revision. If the binary carries one, also specify `--revision-cible`. The starting version remains mandatory for these archives. Each manifest is verified. Network, scenario, schedule, and publication match byte by byte. The compilation profile, options, and dependency lock remain unchanged. The only allowed enrichment of the synthesis is the nodal balance, recalculated from each pressure. The published states, the model, the equilibrium diagnosis, and other synthesis values coincide. The replay schedule is checked against the scenario schedule. This reader targets these three days without violation.

The software test does not constitute human approval. The [submission form](fiche-ingenieur.md) and the observation grid remain separate from this correction.

## Weekly control

A second full pass also performs a check on the [pilot week](../../science/validation/transient/b13/pointes/campagne/stock/grilles.md#a-continuous-week). The variable `GAZFLOW_PASSATION40_WEEK` refers to the CLI file consisting of 1,092 time steps on the refined mesh. Chromium re-reads the seven linepacks and the seven variations, and verifies the absence of a new calculation. The [complete table](../../assets/stock-168h.png) originates from this additional pass.
