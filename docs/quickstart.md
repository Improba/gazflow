# Getting started

For your first run, follow steps 1–4 and compare the daytime and peak cases on GasLib-11. If you have the [desktop application](../deployment/README.md#desktop-application), [start at step 4](#4-validate-a-nomination). The interface labels below match the French application.

[Documentation](README.md) · [Choose a study](parcours.md) · [Command line](#run-calculations-from-the-command-line) · [Model assumptions](science/README.md) · [Shutdown](#shutdown)

## Prerequisites

- Docker
- Docker Compose

## 1. Download a dataset

```bash
./scripts/fetch_gaslib.sh GasLib-11
```

## 2. Start the environment

```bash
./scripts/dev.sh
```

## 3. Open the application

On a [protected server](testing/access-and-restore-d06.md), enter your personal token in the application over HTTPS or a loopback connection. The token stays in memory in that tab. Signing out or reloading clears the session. In protected mode, **Étude transitoire** returns results at the end of the run. To approve a version, open **Dossiers → Archives d’étude**, review the report and limitations, then check the confirmation box and choose **Approuver cette version** with the validation or administration role.

- Interface at `http://localhost:9000`
- Server API at `http://localhost:3001`

The application opens on **Étude de réseau** (`/`). On small screens the menu collapses, leaving the full width for the study. Once you open a network, navigation keeps its identifier in memory for other forms. You still need to enter study-specific parameters. An archived run or a plan package uses its own stored data. If a requested network is missing from the catalog, select another network.

| Question | Where to go |
| --- | --- |
| Can the network deliver the requested flows? | **Faisabilité → Étude de réseau → Nomination** |
| What changes with a second nomination or the loss of an asset? | **Comparer les nominations** or **Indisponibilités N-1** |
| How much can be delivered at an exit? | **Capacité par sortie** |
| How do pressure and linepack change throughout the day? | **Planification → Étude transitoire** |
| How long can a standalone ideal reservoir supply gas? | **Étude transitoire → Autonomie d’un réservoir** |
| How do I prepare a variant from a timestamped state? | **Plan de transport J/J+1** |
| Where can I check the route or edit an asset? | **Réseau → Carte et révisions** |
| How do I review a run or retrieve its decision? | **Dossiers → Archives d’étude** |

The API uses absolute pressure and signed mass flow. [Units and input fields](architecture/api-v2.md)

With the Lecture role, select **Reprendre une étude** or use the folder at the upper right on mobile. Find the run by network, type, status or part of its identifier. **Examiner les pressions** opens the results of a nomination or steady-state calculation. Approval applies to the displayed version.

## 4. Validate a nomination

A French commercial nomination specifies daily quantities in kWh at 25 °C per point and direction. Here you study a network state in kg/s. To convert energy into flow, specify the time profile, calorific value and reference conditions.

1. Open **Étude de réseau** and select **GasLib-11**.
2. In **Composition du gaz**, select **G20, méthane pur**. Keep the withdrawal factor at **1** and retain **Respecter les débits nominés**. Select **Nomination du jour** or **Nomination de pointe**, then **Vérifier la nomination**. The **Charger le jour** and **Charger la pointe** buttons prepare these values without starting the calculation.
3. Read the verdict, then the pressure margin at exits when network bounds are available. Record the exit name and the number of points covered. Next, examine **Configurations examinées**. This table lists the selected options, the first diagnostic for each discarded configuration and whether a verified operating point exists. **Gaz combustible des stations** indicates whether the reference inlet can also supply the fuel calculated during replay. A feasible result includes a separate hydraulic replay. The proof fields explain certified infeasibility.
4. Save the JSON or ZIP, or choose **Voir sur la carte** to examine the network and archived study. GasLib-11 opens in **Schéma** because it lacks geographic coordinates. Click a node to read its absolute pressure.

To study the same network over 24 h, select **Simuler une journée** below the verdict. The link remains available when you reopen the result if the network still matches and you have permission to run calculations. Check the settings for the new study.

| G20 demonstration | Nominated flows at the file’s normal conditions | Minimum requested at `exit01` | Verified result |
|---|---|---|---|
| Daytime | 300 000 m³/h at entry and exit | 20 barg | Two stations in forced bypass |
| Peak | 589 000 m³/h at entry, 587 000 m³/h at exit | 46 barg | Two active stations |

The [demo settings](architecture/demo72.md) apply only to the original installed network and the nominations listed in its demo profile. For a saved revision or a custom nomination, supply the reference node and initial pressure explicitly.

The search starts at 60 bar absolute at `entry01`. For each station it can keep the study command or force bypass, giving four combinations in all. With the default H gas, the peak search may end without a verified operating point. Feasibility then remains open. The [assumptions for both demonstrations](science/validation/nominations/README.md#gaslib-11-demonstrations-in-the-interface) detail the fuel balance and differences from the scientific benchmark `nominated_study`. The `gazflow-back run` engine uses the form’s assumptions.

### Interpret the verdict

For the daytime case at `exit02`, the margin above the network minimum is
48.00709 − 40 = **8.00709 bar**. All three exits are covered.

[At peak demand](assets/marges-nomination.png), examine two separate checks.

- **Réseau aux sorties**. At `exit02` and `exit03`, 42.46157 bar absolute minus 40 gives **2.46157 bar**. Inlets remain visible in the table. The 0.39833 bar margin at `entry02` relates to a network pressure ceiling at an inlet.
- **Nomination**. At `exit01`, the requested minimum of 46 barg corresponds to 47.01325 bar absolute with the [model’s atmospheric reference](science/model/00-conventions.md). Pressure reaches 47.29004 bar absolute, giving a difference of **0.27679 bar**.

**Points nominés** ranks points by nomination pressure margin.
**Non fournie** indicates a missing limit. A negative margin remains
visible alongside the available tolerance. **Tous les points en CSV**
also exports points hidden by the filter. Flows are signed in kg/s.
Absolute pressures, margins and tolerances are in Pa. The file uses
semicolons as delimiters and commas as decimal separators.

- **Nomination vérifiée** means a configuration passed hydraulic replay.
- **Infaisabilité démontrée** requires proof. Review its assumptions.
- **Faisabilité indéterminée** leaves the question open. Review the trials under **Configurations examinées**. Each station’s controls appear with the reason for rejection. **Décisions et diagnostic** and **Journal technique de la recherche** retain the engine’s original terminology.

To see the difference, run the peak case with **Gaz H** and a factor of 1.
The search finds no verified point within the demonstration budget.
Next select **Charger le jour** and increase the factor to **2**.
This time maximum injections fall short even before accounting for fuel.
The deficit reaches about **65.41667 kg/s**.
Expand **Justification du moteur** to find the value and tolerance.
These two tests use different assumptions.

[Verification criteria and scope of proofs](science/model/08-nova.md)

## 5. Follow a transient run

1. Open **Étude transitoire**, choose the network and set the initial absolute pressure reference.
2. Enter the duration in seconds. In **Demande au cours de la journée**, choose the withdrawal node and enter positive demand in kg/s. **Options avancées** provides access to the other conditions and the model.
3. Leave **Résultats à conserver** blank to keep each accepted step. Enter **1** for the final state alone or **24** over **86 400 s** for one output per hour, from hour 1 to hour 24. The form accepts 1 to 10 000 results. Each requested time forces the solver to end a step. Outputs too close together may conflict with the minimum step. The summary reports extrema between outputs. Keep all steps to examine the detailed shape of the peak.
4. Start the study and move through results with the slider. The counter distinguishes published results from accepted steps. If the run stops, the JSON archive contains the outputs already published, the reason for stopping and the time of the last accepted step, even between outputs.

5. Read **Résolution du calcul**. If an extreme is absent from the curve,
   check the node, time and difference from the published extreme at that
   node. A peak between accepted steps can still go undetected. See the
   [resolution guide](testing/transient83.md).

6. For a run with stations, open **Stations sur les pas acceptés** and expand each asset. Check the step count per mode and coverage of each flow. Record the time of the smallest margin and, if applicable, the first violation. Reaching a control limit can still satisfy the constraint. Older results may contain reports only for published outputs.

For a first run, keep all accepted steps. Before reducing the output frequency, [check how much can happen between hourly readings](performance.md#sampling-and-time-step). For other configurations, see [model and time step settings](#set-the-model-and-time-step).

## 6. Import, edit and archive

**Réseau → Importer un réseau** accepts GasLib files, geospatial layers with their typed mapping or CSV tables. To try **Tables CSV**, select all eleven files from the [GasLib-11 example](testing/corpus/synthetic/tables-gaslib-11) together. Examine the flagged assumptions and click **Exporter les tables CSV** to retrieve the network and its steady-state conditions. After import, **Carte et révisions → Éditer** saves a revised typed topology. The revision is checked against the fingerprint of the open version.

If **Minima d’entrée à vérifier** appears for a GasLib topology, verify the source of the bounds with the provider. Confirm the 0 barg interpretation or enter a confirmed absolute minimum for each asset. Exporting the review lets you reuse the decisions with the same topology and atmospheric pressure. The receipt shows the original values and applied minima. [GasLib-39 acceptance test](testing/corpus/README.md#gaslib-39-boundary-zero-diagnosis)

To share the converted network, extract the ZIP and include
`inlet_pressure_review.json`, if present, with the CSV files in **Tables CSV**.
Check the row for each asset under **Déclaration externe**.
Pressures are already in absolute Pa. The [declaration](architecture/import-tables.md#transferring-reviewed-minimum-pressures) omits the
original justification text. Keep the `.scn` nominations and original
GasLib review separately.

In protected mode the Lecture and Validation roles can find history and diagnostics in **Carte et révisions → Révisions**. They can export tables and examine results. To run NoVa or approve an archived version, use the Validation or Administration role. [Interface permissions](testing/access-and-restore-d06.md)

Select the network in **Carte et révisions → Éditer**. Use **Ajouter un nœud** to create a point, then check which component lacks a pressure reference. In **Ajouter un ouvrage**, connect the point to the network. Check absolute pressure bounds and coordinates. Try splitting a pipe, then click **Annuler la dernière action**. Compare the draft with the loaded version. **Enregistrer la révision** changes the current network for subsequent studies. Reopen an older revision to compare and edit it before saving.

**Dossiers → Archives d’étude** lists recent runs. Search by network, type, status, short reference or identifier fragment. From the nomination, **Ouvrir dans les archives** opens the displayed result. Expand **Identifiant complet** in the selected study to obtain the reference to share. Paste a reference to open another saved result or open a JSON archive from your computer. An archived v1 result carries its historical model label. If the server rejects a new transient request, the previous result remains available in the archives. It disappears from the page to avoid attributing its data to the rejected request.

To read the GasLib-40 comparison with unchanged demand, select the JSON produced by the independent reader under **Lire un fichier JSON GazFlow**. The local summary shows the stated preference or the reason the ranking remains open. The displayed quantities come from the file. Open **Provenance déclarée** to find the fingerprints of the setpoints and both logs to verify with the independent reader. [GasLib-40 protocol](science/validation/transient/b14/choix40.md)

To review an **R23 free water and hydrate profile**, select the offline diagnostic JSON in the same field. Record distances from the pipe origin, free water status and hydrate status. Filter by hydrate status or pipe and check the reason for indeterminate sections. **Provenance déclarée** shows the model and observation fingerprint reported in the file. [Example and review scenario](testing/hydrates-e08-profile.md)

## Shutdown

Run this in a second terminal at the repository root.

```bash
./scripts/stop.sh
```

## More workflows

[Change demand](#check-a-change-in-demand) · [Steady state](#calculate-a-steady-state) · [Command line](#run-calculations-from-the-command-line) · [Linepack recovery](#restore-linepack-using-source-setpoints) · [Measurement replay](#check-a-shift-after-an-interruption)

### Check a change in demand

- **Comparer les nominations** compares two requests on the same network. Check each case’s gas, nomination and pressure reference. When reading the result, distinguish a verified point, established infeasibility and an inconclusive search.
- **Capacité par sortie** requires a nomination, an exit and a maximum factor. With 1.10, the engine explores withdrawals up to 110% of nominal. The verified fraction is a tested value. It guarantees no higher capacity.
- **Indisponibilités N-1** studies each selected asset separately. For fixed controls, specify a positive pressure per connected component and enter signed flows in kg/s. Readjustable controls, comparison and capacity search require the IPOPT engine.

The forms for these three studies use absolute pressures in bar. **Configuration JSON** keeps pressures in Pa and provides access to detailed parameters. When changing the calculation method, check for incompatible parameters in the configuration. Run-specific settings do not follow the network to another page.

The link `/?run=<run_id>` opens a v2 NoVa or steady-state run. If you change parameters, rerun the calculation before reading the new margins.

### Calculate a steady state

1. On GasLib-11, choose **Stationnaire**, then **G20, méthane pur**. Select `entry01` at **60 bar abs**.
2. Choose **Ajouter un débit**, select `exit01` and enter **−2.5 kg/s**. A withdrawal is negative in this form. Flow at the pressure reference balances the network.
3. Choose **Toutes en dérivation**, then **Calculer le régime**. This explicit command suits this example. For other studies, choose each command according to the actual station state. Set active compression controls under **Injections et commandes des organes**.
4. Check convergence and pressures. A converged equilibrium does not guarantee that a nomination is satisfied. [Steady-state example](testing/calcul-steady.json)

Under **Options explicites (JSON)**, you can reuse the three objects
`model_options`, `solver_options` and `closure` from a study. The form
also passes `pipe_storage` and `composition_coupling`. These two options
describe the transient simulation and do not change the steady-state
equilibrium. To reproduce an older day, use the [replay package](contracts/study-v1/README.md#reading-earlier-versions).

### Run calculations from the command line

From the repository root, with Docker, the network from step 1 and Docker
Compose, run the [peak case](testing/calcul-pointe.json) directly. The `-T` option preserves the
JSON stream. This command builds the engine if necessary. You can leave
the web service and browser closed.

```bash
docker compose build back
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back -- run - < docs/testing/calcul-pointe.json > resultat.json
```

For successive studies, build once in release mode. Then reuse the
binary on the build volume, here for the steady-state case.

```bash
docker compose run --rm --no-deps -T back cargo build --release --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
docker compose run --rm --no-deps -T back target/release/gazflow-back run - < docs/testing/calcul-steady.json > resultat.json
```

**From the interface**, open [Calcul en ligne de commande](assets/nomination-gaslib11.png)
and choose **Télécharger calcul.json**. This file describes the current
form, including changes made since the last verdict. Substitute it for
the input file in the commands above. If the binary is already on your
search path, change to `back/` and use `gazflow-back run calcul.json`
or `gazflow-back run - < calcul.json`.
Run `gazflow-back --help` to list the options. With no arguments, the
binary starts the server.

**For a transient simulation**, prepare the day in **Étude transitoire**
and download the calculation as above. For a first test, use the
[60 s example](testing/calcul-transient.json) with the optimized binary.

```bash
docker compose run --rm --no-deps -T back target/release/gazflow-back run - < docs/testing/calcul-transient.json > resultat.json
```

In **Étude transitoire**, select `resultat.json`, then **Lire les résultats**.
Check the network revision and coverage. At 60 s the imposed pressure at
`entry01` is back to 40.2 bar abs. At 30 s it was 39.9 bar abs against
a lower bound of 40 bar abs. The **−0.10 bar** margin remains in the
six-step summary even with only the final output. The exit code is 0.
To inspect the details, rerun the calculation retaining all steps.
Changing the schedule may also change the solver’s steps.

| Engine code | Interpretation |
|---|---|
| 0 | Steady-state or transient convergence, or verified nomination. Examine the margins. |
| 3 | Ill-posed calculation, failure to converge or search without a verified point. Read the diagnostic in the result. |
| 4 | Proven infeasibility. Read the proof assumptions. |
| 2 | Rejected input, for example a fingerprint mismatch. Check the file and catalog. |
| 1 | Environment unavailable or internal error. Check engine messages and verify that IPOPT is available for NoVa. |

Codes **0, 3 and 4** write a JSON result to standard output.
Keep this file even for codes 3 or 4. Read `result.status` for steady-state
and transient runs or `result.outcome.verdict` for a nomination.
The `replay` field contains the hydraulic replay of a verified nomination.
Codes **1 and 2** report errors on standard error.

The `run` command processes one calculation per file, up to 2 MiB, using
the GasLib catalog installed under `back/dat/`. The binary includes both
demonstration nominations. Fingerprints identify the network and referenced
nomination. If the data have changed, check the revision and prepare a new
export. The engine neither queries the server database nor creates archives
there. In protected mode, use the authenticated service.
[Format and traceability](architecture/api-v2.md#local-calculation)

### Restore linepack using source setpoints

From the repository root, try this [two-inlet network](science/validation/planning/stock59/case.json).
The file contains the network and a 180 s transient study. The calculation
preserves the first 60 seconds, then adjusts both flows to restore initial
linepack to within 0.01 kg.

```bash
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --bin gazflow-back -- stock - < docs/science/validation/planning/stock59/case.json > stock.json
```

In `stock.json`, check `accepted` before reusing `planning.program`.
In this example, code 0 requires confirmation at 10 s and then at 5 s.
Code 3 retains the trials and reason for rejection. Read `verification`
to see whether the same setpoints pass on the finer grid.

To change the target, set `request.target_stock_kg` in kg. The tolerance
`request.stock_tolerance_kg` must be positive and is capped at 1 kg.
The [replanning acceptance test](science/validation/planning/stock59/README.md#re-evaluate-a-forecast) shows how to increase future demand
without changing past decisions.

**Two reports share the name `stock.json`.** For the local command
above, the overall verdict is `accepted`. The `planning.verified` field
refers to the tuning replay and can be populated even when fine-step
verification fails. The [GasLib-4197 benchmark](science/validation/transient/c05/pilotage60/README.md) uses a dedicated
launcher and publishes its verdict in `decision.verified`.
That report traces the external controller’s trials. To run the local
command, use the `case.json` input file.

### Check a shift after an interruption

The [monitoring benchmark](testing/surveillance42/README.md) creates files for seven scenarios using
Docker. For a local request, the command
`gazflow-back replay-shift requete.json journal.sqlite 24` stops after
the 24th action. To resume, remove the number and keep both files.
Redirect each output to a separate JSON file.

Open **Transitoire**, select the result JSON, then **Lire les résultats**.
Check the first receipt, pending acknowledgments and indeterminate minutes.
The browser reads this report locally. An expired plan no longer has
a setpoint. This view cannot issue any network command.

#### Recover after disk loss

Follow the [log backup procedure](testing/reprise49/README.md) before simulating the loss.
Restore into a new directory from the latest verified copy and its
external reference. In the benchmark, the copy contains 24 actions
and one acknowledgment is pending. Review this recovery point first,
then replay the next 38 actions if available. Verify that there are
30 unique receipts at the end of replay.

#### Distinguish a loss from inconsistent measurements

Open the [reports with and without cumulative readings](testing/surveillance45/README.md) in
**Transitoire**. Compare the two files in the `0-multiple` series
at minutes 15 to 17. In the file with cumulative readings, three
contradictions prevent a conclusion that a loss occurred.
In `0-late-registers.result.json`, look at minutes 4 and 5.
A late reading makes both intermediate checks impossible.
A consistent cumulative reading does not guarantee independent measurements.

#### How long is a balance unavailable?

In `0-late-registers.result.json`, open **Voir les interruptions par tronçon**.
At 00:06 the meter reading check can resume. Calculating the change in
linepack also requires the previous state. The balance therefore remains
unavailable through the 00:06 close. The second interruption runs from
00:10 to 00:12. Each section has six minutes without a balance out of
19 after initialization. The same minutes are affected upstream and downstream.

To get the timestamps in JSON, run the following command at the repository
root, substituting your file path.

```sh
python3 -B docs/testing/surveillance46/auditer.py rapport essais/0-late-registers.result.json
```

The [availability diagnostic](testing/surveillance46/README.md) gives the exclusive end bound.
The view displays the last included closing time.

With a [new log](testing/surveillance47/README.md), look for **Écart persistant des débits, à vérifier**
on a row where the balance is unavailable. Check flows and inventories
over two intervals, then trace the origin of the meters. The verdict
may remain **Indéterminé**. An older log retains the decisions made
by its own version.

## Speed up a GERG calculation with a table

Start in **direct mode**. At fixed temperature and composition, the engine
automatically reuses [exactly matching GERG states](science/model/01-gas.md#reuse-a-direct-evaluation) during integration.
No additional JSON setting is needed.

For a comparison with a table, open **Options avancées**, then
**Paramètres physiques et numériques** in **Étude transitoire**.
With GERG-2008 at fixed temperature and composition, enable **Table GERG isotherme**
and select **Appliquer les paramètres**. On the command line, add
`"gerg_isothermal_table": true` to `request`. This setting is optional.
The 60 s example above uses ideal gas and must keep the option disabled.

The table interpolates gas properties between 1 and 250 bar absolute.
Outside this range it extrapolates. The table is built at the gas
temperature. The default thermal relaxation storage model adds each
cell’s temperature deviation without further settings. Check the table
reference in the summary and keep the schedule, mesh and controls to
repeat the calculation in direct mode. Compare margins, linepack and
critical times. To [investigate a dip in linepack](science/validation/transient/b13/pointes/minima.md#identify-a-timestamp-to-examine-in-its-own-file), keep all step ends.
[Local engine comparison protocol](science/validation/transient/b13/pointes/campagne/cli.md)

## Transient settings and transport plans

### Set the model and time step

In **Options avancées → Paramètres physiques et numériques**, choose the gas, equation of state and temperature in kelvins. Set the maximum cell length in meters or, for a single pipe, the cell count. Choose the integrator and time step bounds in seconds. Click **Appliquer les paramètres** before running the calculation. The **Modèle et recettes d’injection (JSON)** field provides access to specialized options.

The form has no pipe storage field. The default is [thermal relaxation](science/model/02-pipe.md#thermal-relaxation-storage). For an isothermal calculation, add `"pipe_storage": "isothermal"` to `model_options` in the JSON. The result stamp identifies the law used. [Example on a 1 600 m pipe](testing/transient-timeline-b09.md#configure-the-model-without-json)

For a rapid change, open **Raffinement local (facultatif)**. Try a short
window around the change, apply the settings and compare the results with
the original study at identical times. Look at pressure and flow as well
as total inventory. The [request examples and limits](architecture/refinement71.md)
also cover startup, jumps and optional parcel refinement. Leaving the fields
blank keeps the original settings.

### Test a generic envelope

The following object defines a station command in the initial conditions for a transient run. Insert it under the station identifier in `stations`, keeping the other network conditions. Flows are mass flows, the ratio is dimensionless and power is in watts.

```json
{
  "command": "simplified",
  "configuration_id": "courbe-essai",
  "setpoint": {"quantity": "outlet_pressure_pa_abs", "value": 4500000},
  "model": {
    "kind": "generic",
    "adiabatic_efficiency": 0.8,
    "envelope": [
      {"ratio": 1, "min_kg_s": 1, "max_kg_s": 16, "max_power_w": 2000000},
      {"ratio": 2, "min_kg_s": 3, "max_kg_s": 8, "max_power_w": 1000000}
    ]
  }
}
```

For an unconstrained test, replace the model with `{"kind": "free"}` and name the new configuration. The result displays the ratio and preliminary power estimate. Use the detailed catalog for energy consumption or nomination validation.

### Check the next day’s linepack

Open a transient result with **Lire les résultats**. The table
**Quel stock reste-t-il le lendemain ?** compares complete 24 h periods
already calculated from the initial state. For a 48 h study, retain at
least the 24 h and 48 h checkpoints. The table opens on the most recent
periods. Page through the days in groups of seven. A calendar day of
23 h or 25 h requires a separate check of clock times.

A negative change means gas has been drawn from linepack. The last column
reports the pressure difference of greatest magnitude between matching
nodes, retaining its sign. This requires two published outputs. The
initial summary may supply the starting mass without every pressure.
In that case the first pressure comparison is unavailable.

For the [two-week run with recovery](science/validation/transient/b13/pointes/campagne/stock/quinzaine.md#open-the-fourteen-days-in-the-browser), open `lecture-out.json` and enter
**2 619** kg without a thousands separator in the tolerance field. The
band is centered on the initial mass. The first deviation occurs on day 8
and linepack returns to the band on day 9. The assessment covers all
available checkpoints, even when viewing the first week. Then try 30000 kg
to see how the threshold affects the assessment. This setting only changes
how the result is read. It does not change setpoints. A missing checkpoint
prevents a conclusion for that day.
To [adjust source setpoints](#restore-linepack-using-source-setpoints), use the local `stock` command separately
with its control file.

[14-day example](assets/stock-336h.png) · [48 h example](assets/stock-48h.png) · [Generate a day or week for the CLI](science/validation/transient/b13/pointes/campagne/stock/grilles.md)

### Compare two days

1. In **Réseau → Importer un réseau → GasLib**, load the [fictitious pipe](testing/corpus/synthetic/odre/conduite.net), keeping atmospheric pressure at 101 325 Pa. In **Étude transitoire**, select the imported network, then **Charger la journée ODRÉ**.
2. Click **Calculer la journée**. For the data from 14 March 2025, check the maximum nodal pressure at the downstream node at 2:01. It exceeds the maximum of the 24 hourly outputs by 72.46 mbar. Only the shape of the consumption profile comes from public data. The network and pressures belong to the fictitious study. This difference was recorded with isothermal storage before 25 December 2026 and has not been recalculated with the default thermal relaxation law.
3. Select **Retenir comme référence**, then **Dupliquer la journée**. In **Transitions**, select **Paliers lissés sur 10 min**, then **Calculer la variante**. The shared slider shows the pressures from both studies and their difference at common times. Differences in extrema cover the entire network and require two complete horizons. Keep the same grid to isolate the profile’s effect. The displayed pressure margin uses network bounds at published outputs. For GasLib-11 nomination margins at delivery points, see the [A10 acceptance test](science/validation/demo/README.md).
4. **Dossier d’étude ZIP** downloads inputs, engine version and schedules. Select this file on the **Étude transitoire** page of a second installation, then choose **Rejouer le ZIP**. The page URL reopens the replay result on that installation, including the reason if the run was rejected. Opening a **Résultat JSON** file displays it without recalculating. After reloading, select the local JSON again to view it. Older results may lack a summary or replay package.

### Study reservoir autonomy

In **Étude transitoire**, open **Autonomie d’un réservoir**. Enter the volume, temperature, gas constant and initial inventory, then fill in the envelope and phases. Requested injection and withdrawal rates are in kg/s and must be positive or zero. **Charger le témoin R05** fills in a synthetic case.

Select **Calculer la tenue**, then read when a limit is first reached, final inventory and cumulative shortfall. The reference case reaches the floor at 3 600 s and accumulates 1 200 kg of unmet demand by 4 000 s. With 2 kg/s at both ports over 4 000 s, the result stays in equilibrium and shows service for at least 4 000 s. On a protected server the calculation requires Édition or Administration. **Exporter le dossier réservoir** saves the parameters and result in a local JSON file. **Rouvrir les paramètres du réservoir** reloads the inputs before another run on the service. [Reference model and limitations](science/validation/transient/b07-reservoir.md)

### Schedule a gas day by date

In **Étude transitoire**, select **Journée gazière datée**. Choose the date, local start time and time zone. For 25 October 2025 at 06 h in `Europe/Paris`, the local end time of 06 h the next day falls at 90 000 s. In **Chronologie des manœuvres**, the two occurrences of 02:30 on the 26th correspond to 73 800 s (UTC+02:00) and 77 400 s (UTC+01:00). Check the offset and integrated withdrawal before running the calculation. A controlled component must exist in the network. The [full acceptance test](testing/transient-timeline-b09.md) adds a delayed action on threshold crossing.

### Check a day with compression

In **Journées avec compression**, load the original campaign `.b14` file on the benchmark revision of GasLib-11, 40 or 135. GazFlow must recognize the file’s byte fingerprint. On the 40-node network the B14 and B14-BIS files are not interchangeable. Check the campaign, select **Nominal** and open **Consignes horaires et provenance** to verify withdrawals and imposed pressures. For B14-BIS, record the study settings and each active station’s setpoint. Select **Calculer la journée**. If states are published, keep the nominal case as the reference and run **Pointe**, then **Indisponibilité**. Expand the initial equilibrium diagnostic and record the verdict or its absence. Check the duration reached, margins, balance and linepack. Record the reason and identifier for any rejection. To resume the study, use **Rejouer le ZIP**, then attach the **Fichier de consignes .b14 du dossier**. The banner identifies the variant when exactly one request matches. After reloading the page, attach the file again to restore the banner. [B14 guide](testing/etude-b14.md)

On GasLib-11 with the intact B14 v1 reference case, choose the variant, then enable **Précision renforcée (tolérance relative 1e-10)** before the run if needed. Disable the option to restore the reference tolerance of 1e-8. **Quitter B14 et réinitialiser le formulaire** returns to the original setup. Higher-precision runs remain subject to the same checks and may be rejected.

On GasLib-11 with the **B14-SERVICE** file, select one of the three days. For **Pointe**, read the hourly speed of CS02 in rpm under **Consignes horaires et provenance**, then check setpoint tracking in the station summary. The model and tolerances come from the file. After ZIP replay, attach the original B14-SERVICE setpoints to recover the displayed settings. [B14 guide](testing/etude-b14.md)

#### Reading example on GasLib-40

With the [B14 v1 campaign file](testing/etude-b14.md) for the GasLib-40 revision, select
**Nominal**, then **Calculer la journée**. In **Analyse des résultats**,
select node `sink_12` and **Courbes XY**. Keep absolute nodal pressure
on the vertical axis and elapsed time on the horizontal axis.

![The sink_12 pressure curve drops to a morning low, then rises before declining toward the end of the day.](assets/pression-gaslib40.png)

[Enlarge the curve](assets/pression-gaslib40.png)

The slider is at 24 h. To find the low point, move back to **7 h 40**,
or 27 600 s from the start. The recorded minimum is approximately
**51.402 bar absolute** (5 140 219 Pa). The 288 outputs describe a
synthetic day. A lower value between two outputs remains possible.
These values were recorded on 20 December 2026 with isothermal storage
and have not been recalculated with the default thermal relaxation law.
The limit shown above the curve concerns the machine control.
It does not measure the node’s pressure margin.

[Screenshot source](assets/README.md) · [Time step and mesh checks](science/README.md#checking-the-numerical-solution)

### Prepare and compare two days of transport

To prepare two days, open **Plan de transport J/J+1**. Load the timestamped state and the nominations for J and J+1. For nodes without nominations, use **Prévision de soutirage datée** with the forecast prepared for this revision. Check the issue date and physical duration of each day. With a steady-state reconstruction of gas quality, complete **Hypothèses de coût**, then supply the charges specific to each variant. Set the cutoff, freeze the reference and change future setpoints. Read **Passé jusqu’à la coupure**, the observed constraints, final linepack and coverage of the energy estimate. If the history cannot be verified at the cutoff, replay the plans to check the steps between outputs as well. If the cost difference is missing, read the reason below the allocated cost. Select **Examiner les sorties** to read a result in the plan without rerunning the calculation. Before leaving, select **Exporter le dossier calculé** to keep requests and variants. When reopening, click **Relire les calculs** to compare the results retrieved from the queue. [Inputs and acceptance test](testing/transport-plan-c10.md)

The same closing gas mass may contain a different amount of energy on a gross calorific value (PCS) basis. A cost difference requires the two inventories to agree in PCS energy as well. After you change a variant, **Rejouer les plans** calculates the new results. Until then, the table states that it shows the last calculated package.

To review both plans from the GasLib-40 benchmark, open **Comparer deux plans sur 49 h**, attach the reader’s report and enter the SHA-256 fingerprint received separately. Click **Lire le rapport 49 h**. Find the cutoff after day J, the final linepack difference B minus A, the service results and the reason cost is unavailable. **Provenance du rapport** lists the fingerprints of the setpoints, network and logs. [GasLib-40 report](science/validation/planning/plan49.md#re-read-the-report-in-gazflow)

On the D04/D07 benchmark, load the estimated state at the start of day J and verify its validity at decision time. The nominations and forecast carry their issue dates. **Archiver pour décision** replays the converged selection and opens its result in the catalog for review. [D08 workflow](testing/transport-plan-d08.md)

Links to the archived run and map appear after verification. The map shows the time of the last published output, which may precede the requested end.

### Trace a violation

Choose the **Nœud observé** before clicking **Exporter le rapport comparatif**. The `pressure_comparison` block records the node, number of common times, both absolute pressures in Pa and their signed and absolute differences at the point of greatest discrepancy. Time is in elapsed seconds.

In **Analyse des résultats**, open a constraint. The tabs retain the selected object and time. Check time and provenance, then choose **Carte temporelle**, **Courbes XY** or **Table et groupes**. If the time comes from the off-grid summary, read the minimum in the summary, then click **Revenir aux sorties publiées** to view the details actually available. The **Exporter le rapport comparatif** button preserves summaries and event coverage for both variants.

## Prepare a rupture drill

In **Étude transitoire**, choose the network in the form, then open
**Préparer un exercice de rupture** below the day’s actions.
Select the first pipe in the desired direction, then add adjacent sections.
The initial kilometer marker is halfway along the first pipe.
Enter the new position measured from the start of the route. Check the
resulting section and distance in the network’s reference direction.
Specify the exercise time, hole diameter in mm or as a percentage of the
local diameter and back pressure in bar absolute.

Choose **Exporter la fiche**, then **Relire une fiche** with the same revision.
These operations stay local. The instructor’s sheet is independent of
the day’s controls. [Geometry checks and limitations](science/validation/transient/e06/README.md#scientific-scope).
The engine continues to reject hydraulic rupture simulations on this network.

## Track an expansion wave in an isolated tube

1. In **Étude transitoire**, open **Onde de détente en tube isolé**.
   The 123.308 m tube contains ideal nitrogen at 51.3 bar absolute.
   The break is 61.654 m from the closed left end. Sensor positions
   are also measured from this end.
2. Select **Calculer la détente**. The sensors at both closed ends
   detect the front at 179.74 ms. The series ends at the first return
   to the break at 310.60 ms. Move the slider to read all four pressures
   and the total mass discharged from both sides.
3. Select **Charger les capteurs SINTEF** and rerun the calculation.
   All four positions are now on the right half. From 181.18 ms, the
   cards compare the drop from the initial state with the drop measured
   in test 11. At the final point, check the discrepancy at PT215.
   The ideal drop is 35.56 bar, the measured drop is 20.13 bar and the
   [steel wall calculation](science/validation/transient/e06/tube49/paroi/README.md) gives 20.82 bar. This third value is
   precomputed for the test tube. The report file includes the reference
   series. The `tube` command recalculates only the ideal solution.
   Editing the inputs clears the report. Observations are available
   only for the test’s exact parameters and order.
4. Choose **Entrée du tube** for the SI parameters and **Rapport du tube**
   to retain the series and any observations as well. The CLI returns
   the calculated quantities.
5. To compare all **16 sensors** and export the series to CSV, generate
   the [standalone report](science/validation/transient/e06/tube49/mesures/README.md#open-the-offline-report). The report opens on sensor PT215 at
   the final instant.

From the repository root, with `tube.json` in the current directory,
run the following command.

```bash
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --bin gazflow-back -- tube - < tube.json > resultat-tube.json
```

**Another test.** Reload the nitrogen example. Place the break at 10 m,
keep only the closed ends as sensors by entering `0 ; 123,308` and
rerun the calculation. The front does not reach the right end before
the run stops. **Hors fenêtre** says nothing about pressure later on.

[JSON example](science/validation/transient/e06/tube49/azote.json) · [Assumptions](science/validation/transient/e06/tube49/README.md) · [Discrepancies with the test](science/validation/transient/e06/tube49/mesures/README.md)

## Compare two vessel blowdowns

In **Étude transitoire → Décharge de cuve**, select **Comparer les décharges**.
Move the slider to 21 s. Pressure in the thermally insulated vessel is
already below 1.5 bar absolute. The constant-temperature vessel is still
above it. **Entrée CLI** saves `cuve.json`. **Rapport de cuve** also saves
both series. Editing an input clears the displayed result.

To replay the downloaded file from the repository on a local workstation,
place `cuve.json` in the current directory and run the following command.

```sh
docker compose run --rm --no-deps -T back cargo run --quiet --locked -p gazflow-server --bin gazflow-back -- vessel - < cuve.json > resultat-cuve.json
```

To test a fixed-temperature wall, select **Ajouter l’échange thermique fini**,
enter **20 W/K** and rerun the calculation. At 21 s, the third curve shows
about 254 K and 1.85 bar absolute. The gas then warms up.
Under these assumptions, reaching 1.5 bar takes 24.37 s.
Conductance UA applies to the whole vessel. Multiply a coefficient
in W/(m²·K) by the heat transfer area in m².

The input file adds the optional field `"wall_conductance_w_k": 20`.
Its value must be strictly positive. Omit the field to retain only
the two reference curves. [File ready for replay](science/validation/transient/e06/cuve/etude/air-paroi.json).

[Air example and verification](science/validation/transient/e06/cuve/etude/README.md) ·
This standalone study does not simulate an asset rupture.

## Check an automatic closure

In **Étude transitoire**, open **Fermeture sur une conduite isolée**,
then **Charger l’exemple de fermeture** and **Calculer la conduite isolée**.
With the reference case’s 64 cells, the calculated pressure triggers
closure at 6.75 s. The margin curve shows a first reading below the limit
at 6.5 s, before closure. The downstream minimum remains below the lower
limit. Lower the threshold to 29.9925 bar absolute and run again.
The valve stays open and the pressure violation persists. Export the
package for each variant before editing the inputs. The [case and its
physical scope](science/validation/transient/ondes/suivi/commande.md) are also available from the command line.
