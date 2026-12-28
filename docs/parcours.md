# Choosing a study in GazFlow

[Documentation](README.md) · [Step-by-step guide](quickstart.md) · [Models and evidence](science/README.md)

For a first study, start with the demand to be met. Then check whether
the network can sustain delivery over time and whether the days you compare
provide the same service. Keep the revision, starting conditions and diagnostics.

## Which study should I choose?

| Question | Workflow | What to examine |
|---|---|---|
| What happens if an asset is unavailable? | [N-1 outages and capacity](parcours.md#checking-a-delivery) | Exits served, binding limits and cases with no verified solution |
| When is pressure lowest? | [A day with compression](quickstart.md#check-a-day-with-compression) | Node pressure curve, time of the minimum and time step |
| Which plan should I choose for tomorrow? | [Transport planning for today and tomorrow (D/D+1)](quickstart.md#prepare-and-compare-two-days-of-transport) | Demand served, starting state, final linepack and cost difference at comparable service and linepack levels |
| When does a wave reach a sensor? | [Isolated nitrogen tube](quickstart.md#track-an-expansion-wave-in-an-isolated-tube) | Direct arrival, echo, pressure drop and discrepancy with the experiment |
| When does the vessel reach a given pressure? | [Vessel blowdown](quickstart.md#compare-two-vessel-blowdowns) | Sensitivity to cooling and mass discharged |
| Where should I place an incident for a drill? | [Route preparation](quickstart.md#prepare-a-rupture-drill) | Direction, kilometer marker, diameter and network revision, without simulating an accident |
| Does a suspicious flow rate indicate a loss? | [Shift review after an interruption](quickstart.md#check-a-shift-after-an-interruption) | Section, balance availability, receipt time and type of signal |
| How can I keep a study reproducible? | [Import, revisions and archives](quickstart.md#6-import-edit-and-archive) | Network revision, assumptions, controls and run identifier |

## Worked examples

[Delivery limits](examples/network.md) · [Transport planning](examples/planning.md) · [Measurement replay](examples/monitoring.md) · [Standalone experiments](examples/experiments.md)

## Checking a delivery

**Étude de réseau** offers steady-state calculation and nomination validation (NoVa). A steady-state calculation requires an absolute pressure reference and explicit flow conditions. NoVa distinguishes a nomination verified by hydraulic replay, proven infeasibility and a search that found no verified operating point.

The study log lists the decisions evaluated and their diagnostics. The fuel option allows the reference inlet to cover the stations’ fuel gas demand calculated during replay as well.

To reproduce both GasLib-11 demonstrations, select **G20, méthane pur** and follow the [quick start guide](quickstart.md#4-validate-a-nomination).

**Comparer les nominations**, **Capacité par sortie** and **Indisponibilités N-1** use the network’s nodes, nominations and assets. Guided fields display pressures in bar absolute. JSON configuration remains available in API units. [Workflow and checks](testing/parcours-etude.md).

[Compressor stations](science/model/04-station-control.md#modeling-levels) can use an unconstrained setpoint, a generic envelope or a detailed catalog. Simplified power estimates exclude drive consumption.

## Tracking pressures and linepack over time

From the **Étude de réseau** result, **Simuler une journée** opens the same network in the transient study, even after reopening it from the archives. The run requires a new configuration.

The [transient timeline](testing/transient-timeline-b09.md) converts a local day into elapsed seconds. It accepts flow and pressure profiles, compositions, scheduled maneuvers and threshold triggers.

In **Étude transitoire → Options avancées → Paramètres physiques et numériques**, specify the gas, temperature, mesh and time steps as required by the study. **Appliquer les paramètres** updates the model for the day. The JSON editor provides access to the other options. [Inputs and acceptance tests](testing/transient-timeline-b09.md#configure-the-model-without-json)

**Étude transitoire** integrates the 1D Euler equations with optional temperature and composition tracking. Pipe storage defaults to [thermal relaxation](science/model/02-pipe.md#thermal-relaxation-storage), giving the adiabatic speed of sound for a rapid maneuver and returning toward the isothermal limit for slow changes. By default, the view and archive also retain all accepted steps. Use **Résultats à conserver** to select regular outputs or the final state alone. Results include absolute pressure and linepack. Duplicate a day to change the withdrawal profile and compare pressures at matching times. The summary also locates extrema at accepted steps between two outputs.

The **Stations sur les pas acceptés** panel distinguishes delivered flow, fuel flow and minima by constraint, including off-grid values. The view computes margins against network bounds only at published outputs. The GasLib-11 acceptance test examines nomination bounds separately. The [ODRÉ workflow](quickstart.md#compare-two-days) illustrates the difference on a fictitious pipe.

The study ZIP package supports hydraulic replay on a clean installation. It specifies the pipe storage law. Older packages that omit the law replay with isothermal storage. [Generate the three demonstration packages](science/validation/demo/README.md)

The **Autonomie d’un réservoir** panel of the transient study computes the first time a limit is reached, the change in inventory and the withdrawal shortfall for a standalone ideal reservoir. The local package lets you review the parameters and run the calculation again. [Assumptions and R05 reference case](science/validation/transient/b07-reservoir.md)

In [Analyse des résultats](testing/transient-analysis-b10.md), select a violation to find its time and asset. Path views, XY curves, the time map and the CSV table use the available detailed outputs.

## Comparing days with compression

[Read the pressure curve on GasLib-40](quickstart.md#reading-example-on-gaslib-40) · [Prepare the files and verify the calculation](testing/etude-b14.md)

In **Étude transitoire → Journées avec compression**, load the verified B14 or B14-BIS campaign file and select one of the three synthetic scenarios on GasLib-11, 40 or 135.

The panel identifies the campaign and displays hourly setpoints. For B14-BIS, it also shows the settings for each study. Check the initial equilibrium diagnostic, status, margins and last available linepack.

Send the ZIP files and original campaign file so that a second engineer can recover the variant from the archived inputs, even after a rejection. After replay, the URL reopens the result on the same server. Attach the `.b14` file again after reloading to recover the variant. [B14 verification and replay guide](testing/etude-b14.md)

With the verified B14 v1 file on GasLib-11, use **Précision renforcée** to try a relative tolerance of 1e-10. The result and its replay show this setting. The benchmark criteria apply to every run. [B14 guide](testing/etude-b14.md)

The **B14-SERVICE** file offers three days on GasLib-11. For the peak case, **Consignes horaires et provenance** also shows the CS02 speed profile. Attach this campaign’s file to recover the day’s settings after ZIP replay. [B14 guide](testing/etude-b14.md)

To compare two days, mark one run as the reference and select the node to monitor in the variant. The [comparison report](testing/etude-b14.md) records the largest difference at common published times.

## Planning tomorrow’s transport

In **Planification → Plan de transport J/J+1**, load a timestamped state and the nominations. A D03 forecast issued before the start of day J can supplement withdrawals. Freeze the reference, then try a renomination or an asset outage. Check that all steps agree up to the cutoff. If an older study does not allow this check, replay the plans before comparing costs.

With a steady-state gas quality solution and declared economic inputs, the C09 difference is available when service to each customer and linepack are comparable. The exported package preserves the variants and revision for replay. [Plan acceptance test](testing/transport-plan-c10.md)

The **Comparer deux plans sur 49 h** panel of the D/D+1 plan reads the GasLib-40 report and its separately supplied fingerprint. It shows the cutoff, verified service, inventories, fuel and the reason cost is unavailable. [Generate the restart report](science/validation/planning/plan49.md#re-read-the-report-in-gazflow)

The D/D+1 plan accepts the state estimated on the D04 benchmark pipe after D07 replay. A converged plan can be archived in the catalog for a decision. [Acceptance test with an estimated state](testing/transport-plan-d08.md)

You can start [transient campaigns](testing/campaigns-b11.md) from the command line through the local server. The SQLite queue retains inputs, blocks and summaries. Recovery after process failure verifies the completed portion by recalculation.

## Investigating a metering discrepancy

In **Étude transitoire**, use **Lire les résultats** to open the
[shift log](quickstart.md#check-a-shift-after-an-interruption). Find the section, the physical start time of the
incident and the time the message arrived. If the balance is unavailable,
check cumulative readings and flow consistency before drawing a conclusion.

| Indication | Interpretation |
|---|---|
| Balance interruption | A term is missing. The balance is inconclusive. |
| Persistent flow discrepancy | Check measurements, particularly errors shared by multiple instruments. |
| Alarm | Check the location and delay since the physical onset of the simulated loss. |

Across the [35 replays](testing/surveillance47/README.md), the twelve losses with no alarm produce a
discrepancy received after 127 s. This discrepancy does not count as a
detection within the 120 s deadline.

If local storage is lost, [restore the log](testing/reprise49/README.md) and check which events
are available after the copy. A full replay requires another source
for more recent inputs.

## Preparing a rupture drill

To [describe an opening](quickstart.md#prepare-a-rupture-drill), choose the route direction and kilometer
marker. For a given local pipe diameter, an opening with 10% of that
diameter represents 1% of the cross-sectional area. Review the exported
sheet on the same network revision. It contains the drill geometry and
does not trigger a hydraulic calculation.

To study the first expansion wave, use the [nitrogen test rig](quickstart.md#track-an-expansion-wave-in-an-isolated-tube).
The comparison with measurements applies only to the experimental tube.
To practice interpreting a reflected pressure wave, work through the
separate [air test rig exercise](science/validation/transient/e06/retours47/exercice.md). Its synthetic signals are
independent of the network drill sheet.

## Investigating a closure or hydrate risk

To compare vessel depressurization with and without heat input,
open **Étude transitoire → Décharge de cuve**. [Export the request and review the result](quickstart.md#compare-two-vessel-blowdowns).
The crossing time depends on the thermal assumptions for the isolated vessel.

To examine the propagation of a closure wave, open **Étude transitoire**,
then **Fermeture sur une conduite isolée**. Load the closure example,
change the threshold if needed and run the calculation. Check the lower
limit, closure time and final linepack separately. This [method of characteristics](science/validation/transient/ondes/suivi/commande.md)
applies to an ideal pipe with gas initially at rest. The network solver is separate.

To identify sections where hydrates may form, open
**Dossiers → Archives d’étude** and load the [20 km profile](science/validation/hydrates-e08/profil.json).
The filter for indeterminate cases distinguishes missing measurements
from experimental discrepancies. [Preparing the profile](science/validation/hydrates-e08/README.md#locate-the-states-on-the-network) requires
local states for methane and pure water. This screening does not
predict a blockage.

## Preparing and editing the network

The **Réseau**, **Faisabilité**, **Planification** and **Dossiers** sections cover GasLib, geospatial and [CSV table imports](architecture/import-tables.md), table re-export, N-1 studies, capacity, calibration against measurements, comparisons, batch studies and archives. Each v2 run publishes its identifier and stamp. Historical JSON archives remain available for review with their version labels.

Before import, GasLib inlet minima declared at 0 bar are presented for a decision. You can export the review linked to the source file. The network revision retains the applied values. [GasLib-39 acceptance test](testing/corpus/README.md#gaslib-39-boundary-zero-diagnosis)

In **Carte et révisions → Éditer**, add assets, split a pipe and compare the draft with [revisions saved on the server](testing/network-editor-b08.md). Two tabs let you work on connections or coordinates.

**Carte et révisions** displays the network and archived results in both Cesium and a schematic.

The schematic opens automatically if geographic coordinates are missing. Network edits check the fingerprint of the open version.

## Finding a study and controlling access

From the nomination result, **Ouvrir dans les archives** takes you directly to the study.

The recent studies list accepts the short reference shown on screen, a fragment or the full identifier.

The JSON field in **Archives d’étude** also displays the independent reader’s declarative summary for the [GasLib-40 comparison with unchanged demand](science/validation/transient/b14/choix40.md).

[Protected mode](testing/access-and-restore-d06.md) requires a personal token at startup. The navigation panel displays the role. In **Archives**, the team can review and approve the exact version of a result. A new database is local and anonymous by default. Restrict access to an isolated environment.

In protected mode, the permissions reported by the server govern calculation, save and approval controls. Preparation pages and results remain viewable. [Roles and access](testing/access-and-restore-d06.md)
