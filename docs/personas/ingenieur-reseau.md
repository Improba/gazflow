# Gas transmission network study engineer persona

**Name** Camille Reynaud
**Role** Network study engineer at a gas transmission system operator
**Date** December 2026 for the study workflow and both demonstrations, July 2026 for the Camille test (§9).
**Purpose** Ground GazFlow UX/UI decisions in a real professional use case, nomination validation (NoVa).

---

## 1. Background

- **Age** 38, with 12 years at the company, including 8 in network studies.
- **Education** Energy and fluid engineering, specializing in gas.
- **Employer** A national transmission system operator (TSO). She covers one network region.
- **Location** Engineering headquarters, private office with two monitors, away from the field.

## 2. Daily responsibilities

Camille **checks shippers’ nominations** against the capacity of the transmission network.

- Receive day-ahead nominations (entry/exit quantities by boundary point, with PIR entries and PRA/PRE exits).
- Check **physical feasibility** by verifying that delivery pressures ≥ contractual lower bounds and pipeline capacities are respected.
- **Certify or reject** a nomination and document the reasons.
- Prepare the **N-1 analysis** to determine whether the nomination remains feasible if a critical asset fails (compressor, pipeline).
- Produce a **certification report** to accompany her decision.

## 3. Goals and priorities

1. **Fast verdict.** She wants a yes or no answer within seconds to the question “Is this nomination feasible?”
2. **Actionable explanation.** If the answer is no, she needs to know which delivery points fall short, by how much and why (compressor at its limit, path with no pressure source, closed valve).
3. **Negotiating position.** She needs the maximum feasible flow per sink to negotiate a reduced nomination with the shipper.
4. **Traceability.** She needs an export ready to attach to the certification file.
5. **Throughput.** She handles many nominations a day and needs the tool to save time.

## 4. Concepts she works with

- **Nomination** covers entry/exit quantities in Nm³/h or Nm³/s at each boundary point.
- **Contractual pressure bounds** include minimum pressure at PRA/PRE delivery points and maximum allowable pressure.
- **PIR / PRA / PRE** refer to interconnection, connection and delivery points.
- **N-1 contingency** means losing a critical asset (compressor, pipeline, source).
- **Capacity** is the maximum flow a section or point can carry under pressure constraints.
- **Linepack** is gas stored in the pipelines (for transient studies).
- **SCADA calibration** adjusts the model to field measurements.

## 5. Details she does not need (solver terminology to avoid)

- Newton residuals, iterations, Jacobians, continuation stages.
- “Free / verify / optimize” modes in solver terminology.
- A list of all 582 nodal pressures in the output.
- Components listed as “equipment_states” without a link to her diagnosis.

## 6. Technical skills

- Comfortable with network GIS tools, spreadsheets, PIPESIM/Synergi/Myriam (depending on the operator), P&ID diagrams and `.scn` / GasLib files.
- Has no development role and does not read benchmark JSON or open a terminal.
- Reads technical English and prefers French for her work interface.

## 7. Working environment

- **Setup** Office, two monitors, recent Chrome/Edge browser.
- **Frequency** Daily, several sessions per day, 15-40 min per session.
- **Interruptions** Frequent calls from shippers and field operators. She must be able to resume a session exactly where she left off.
- **Data** Medium to large networks (up to ~600 nodes, such as GasLib-582).

## 8. Study workflow in v2

### Checking a transport request

A French commercial nomination specifies a quantity in kWh at 25 °C per point and direction for the gas day, from 6 am to 6 am the following day. In GazFlow, Camille examines a **hydraulic state**. Before converting a daily quantity into a flow rate, she checks the time profile, calorific value, reference conditions and direction of exchange. The application does not schedule commercial quantities.

When a colleague sends the [GasLib-39 tables](../architecture/import-tables.md#transferring-reviewed-minimum-pressures), Camille loads the CSV
files and their JSON attachment. She checks the six minima, their unit
and the reference atmospheric pressure in the receipt and then in the
revisions. To justify an assumption, she requests the original decision
and the topology corresponding to the displayed fingerprint. Nominations
are sent separately.

Camille compares requested and calculated flows point by point. At peak demand on GasLib-11, she records a nomination margin of **0.27679 bar** at `exit01`. She distinguishes this requirement from network limits and checks points with no bounds. She exports the CSV table with the network revision and run identifier. On a large network, she can search for a point by name.

For a fixed-control study, she switches to **Stationnaire**, selects the pressure, adds the flows and chooses the station controls. With the local catalog, she shares the parameters via [Calcul en ligne de commande](../quickstart.md#run-calculations-from-the-command-line). A protected study stays within the server’s archiving and validation workflow.

If she reuses the [explicit options](../quickstart.md#calculate-a-steady-state) from a day, Camille checks the
storage law and composition coupling in the transient result stamp.
Two identical steady states can lead to different trajectories.

After a control change, Camille uses [a local time window](../architecture/refinement71.md)
and compares the same instants with and without refinement. If flow reverses,
she checks whether the pipes selected from the steady state still carry the
composition front.

Camille checks [**Résolution du calcul**](../testing/transient83.md) in both
summaries. If the pressure minimum at a node falls below the curve,
she notes the time and requests a more detailed replay of the manoeuvre.

Before choosing a variant, Camille compares the number of bounded nodes with the total number of network nodes, then checks coverage of the time horizon. In **Étude transitoire**, she runs the [calculation file](../testing/calcul-transient.json) with the [local engine](../quickstart.md#run-calculations-from-the-command-line) and opens the result with **Lire les résultats**. She records the first violation, the worst margin and the time of minimum linepack. If details are missing, she keeps the original file and reruns the study with more outputs around the dip. A final pressure within limits is insufficient to draw a conclusion about the day.

To explore several variants at fixed temperature and composition, Camille can enable **Table GERG isotherme**. She checks the provenance of the result and compares the margins that determine her choice with those from a direct run. She keeps both configurations with the same network revision.

If the search remains inconclusive, Camille records the controls tested and the reasons for rejection before changing an assumption. If the balance is impossible, she checks the deficit and the points involved. She can retrieve the original diagnostic in the study details. The archives preserve the distinction between the two verdicts.

### Planning the next day

Retain hourly states, open the result and compare 24 h periods under
**Quel stock reste-t-il le lendemain ?**. Linepack can fall on the
second day even if it returns to its initial mass on the first evening.
Find the node with the largest pressure change and check its bound,
flows and station controls. Replay without resetting the network.
For a gas day with an offset, use the study dates and check the times
of setpoint changes.
For a review spanning several days, enter the study’s linepack tolerance
in kg. Record the first deviation and first return observed at the 24 h
checkpoints. Page through the weeks to identify days without readings.
A return to the band does not erase any day with a deficit.

[Worked example](../quickstart.md#check-the-next-days-linepack)

### Preparing a training instruction

Camille chooses the network in the form, then the direction along the route.
A [rupture drill](../quickstart.md#prepare-a-rupture-drill) can span several adjacent pipes. She checks the section
identifier and the unit of the hole diameter with the instructor. The local
sheet issues no network commands. Vessel blowdown curves and metering alerts
do not predict the consequences of this exercise.

### Distinguishing front passage from a pressure reading

On the [nitrogen test rig](../quickstart.md#track-an-expansion-wave-in-an-isolated-tube), Camille checks which side of the break
is under study and the distances to the sensors. She compares measured
and calculated drops at a common time.
In the [standalone report](../science/validation/transient/e06/tube49/mesures/README.md#open-the-offline-report), she switches from PT215 to PT206 to check
whether the benefit of modeling the steel wall extends to all sensors.
She records the number of points after reflection before interpreting
a mean discrepancy. She identifies sensors the wave cannot reach within
the time window. She keeps this ideal-tube calculation separate from
the network sheet and rules out any inference about on-site response time.

### Distinguishing a vessel from a pipeline

Camille opens [Décharge de cuve](../quickstart.md#compare-two-vessel-blowdowns). She confirms absolute pressures and
effective area, compares crossing times and sends the input JSON and report.
If she knows the wall’s total thermal conductance, she enters it in W/K
and checks whether she can assume a constant wall temperature equal to
the initial gas temperature. Otherwise, she treats the third curve as a
sensitivity test and records the chosen value. In the 20 W/K example,
the gas reaches the target later than in both reference cases. She
discards this result if the study depends on wave propagation through
multiple branches or a pipeline rupture.

### Studying a closure and sharing results

Camille first checks a closure on an isolated horizontal pipe.
She loads the closure example and finds the first reading below the
limit on the curve. She compares it with the valve closure time. She
exports the study, lowers the threshold and checks for changes in the
delay, minimum pressure and linepack. She then uses the network solver
to study a facility with several assets. The two methods’ results stay separate.

When Camille narrows the window, the page still uses the full available width. The upper-left button reopens navigation and the button on the right opens the study files.

Camille attaches the comparison report for the node that drives her decision. She checks the time of the maximum difference and how many time points are actually comparable.

On the protected server, Camille signs in with her editing token. After the run, she selects **Ouvrir dans les archives** and shares the study URL or its **Identifiant complet**. Her colleague, who has validation rights, reviews the report and limitations in **Archives**, records the fingerprint and approves that version. Camille can then retrieve the decision, its author and the log number. A file imported on its own cannot receive this approval.

Camille opens **Faisabilité → Étude de réseau** on the original installed GasLib-11 network, selects **G20, méthane pur** with a factor of 1, chooses the daytime or peak nomination and starts the search. The result distinguishes a verified operating point, structural proof of infeasibility and a search with no verified point. The demonstrations cover a daytime nomination with stations in bypass and a peak that requires compression. Camille can read the decisions and diagnostics under **Configurations examinées**. In **Carte et révisions**, a network without coordinates opens in **Schéma**. Camille selects a node to read the pressure from the verified replay and checks the asset modes under **Résultats**.

Results carry an identifier and model stamp. Camille can send the link to a colleague or download the JSON or ZIP. She records the minimum pressure margin, the exit concerned and the number of exits checked. She distinguishes network bounds from nomination minima. She then opens **Capacité par sortie** or **Indisponibilités N-1** on the same network and checks the parameters for the additional study. In **Archives d’étude**, she finds the result by network or identifier before sending the package. In **Étude transitoire**, Camille can retain all accepted steps or enter **24** in **Résultats à conserver** to examine a day hour by hour. If the run stops, the last accepted step may be later than the last displayed result.

To estimate how long a standalone inventory will last, Camille opens **Autonomie d’un réservoir**. She prepares the demand phases and inventory limits for the ideal model, then records when a limit is first reached and the withdrawal shortfall. She sends the local package to her colleague, who reopens the parameters and runs the calculation again. The study remains standalone.

When reopening the nomination from the archives, Camille selects **Simuler une journée**. She checks the network revision and enters the setpoints and then the day’s schedule.

On the acceptance test pipe, Camille opens **Paramètres physiques et numériques** to specify the gas, temperature, mesh cells and time step bounds. She applies the settings, then checks the step count and published run parameters before comparing two resolutions. Specialized options remain accessible in the model JSON. [Input example](../testing/transient-timeline-b09.md#configure-the-model-without-json)

Before accepting a 10% increase, Camille opens **Capacité par sortie** on this network, checks the nomination, selects the exit and enters 1.10. She records the largest verified fraction and any trials that remained inconclusive. To assess the loss of a station, she selects **Indisponibilités N-1** and specifies whether controls may be readjusted.

In **Plan de transport J/J+1**, Camille checks the timestamp of her initial state and loads the nominations. She imports a D03 forecast issued before day J for withdrawals without nominations, then freezes the setpoints before the cutoff. For a renomination or outage, she checks agreement at every step up to the cutoff, final linepack and any limits encountered. With a steady-state reconstruction of gas quality, she enters prices, monitored withdrawals and charges for each variant. When a C09 difference is unavailable, she reads the reason, such as deferred delivery to a customer or reduced energy in the final linepack on a gross calorific value (PCS) basis. After a change, she replays the plan before comparing the new results. She can share run references and retrieve queue results from the exported package. [D/D+1 plan acceptance test](../testing/transport-plan-c10.md)

Camille examines outputs directly in the plan and exports the package before switching screens. Her colleague finds the study in the archives by network name. The map shows her the last output actually published.

On GasLib-40, Camille receives the 49 h restart report and its fingerprint via a separate channel. In **Comparer deux plans sur 49 h**, she finds the repeated hour, the common cutoff and the service checks for each pipe. She compares closing linepack and fuel estimates. The reason for the missing cost accompanies the result she sends. [Review the GasLib-40 report](../science/validation/planning/plan49.md#re-read-the-report-in-gazflow)

To compare the two station controls on GasLib-40, Camille opens the review file in **Archives d’étude**. She checks coverage of hourly masses and end-of-step flows, then examines the fuel ranges alongside the final linepack of both pipes. To verify the origin of the values, she cross-checks the fingerprints of the setpoints and both logs using the independent reader.

For the R23 diagnostic, Camille opens the JSON profile in **Archives d’étude**. She filters sections where hydrates are possible and then those that remain indeterminate. For each, she records the pipe name, distances, available measurements and any reason given. She keeps the original file to document the offline study. [Reading an R23 profile](../testing/hydrates-e08-profile.md)

On the D08 acceptance test pipe, Camille uses the estimated state at the start of day J derived from normalized D07 observations. She checks data freshness at decision time and the nomination version, then archives her selection so the reviewer can open the corresponding result. [Acceptance test with an estimated state](../testing/transport-plan-d08.md)

In **Carte et révisions → Éditer**, Camille places a branch and checks for isolated components before connecting the new asset. She undoes a pipe split, checks the differences and saves the revision. She can reopen the initial network from another browser connected to the same server. She checks the simulation boundary conditions separately.

Camille can retrieve CSV tables for an imported network. She checks the assumptions in the receipt and distinguishes actual flow at a machine’s suction inlet from flow under normal conditions at the network boundaries.

For a GasLib topology with a declared minimum inlet pressure of 0 bar, Camille identifies the asset and its nodes. She records a decision based on the agreed source and keeps the review with the topology. She can reuse the review for other nominations on the same network.

On a protected server, Camille can prepare a draft and examine its diagnostics with the Lecture role. She finds revisions on the map and result archives in the study files. The Validation role includes nomination validation and approval controls.

Camille uses the generic envelope for a preliminary study. She bases decisions about machines and fuel on documented detailed configurations.

On a network with compression, Camille checks delivered flow and fuel flow under **Stations sur les pas acceptés**. For a constraint that becomes active between outputs, she records the configuration, subject, time and number of steps in violation. She checks coverage before drawing conclusions.

To resume a B14 or B14-BIS day, Camille checks the network, loads the benchmark file in **Journées avec compression** and records the campaign and its fingerprint. For a B14-BIS case, she checks the settings, hourly network pressure setpoints and controlled variable at each active station. She compares these controls with the modes actually observed. She distinguishes the initial equilibrium calculated by the engine from convergence at the horizon and checks the last known linepack. If a scenario is rejected, she records the reason and keeps its identifier with the other results. Her colleague receives the ZIP, the original setpoint file and the benchmark report. She replays the run, has GazFlow check that the inputs match and recovers the label and reason even without a published state. She can reopen the result at its URL on the same server and attach the setpoint file again to recover the variant label. [B14 restart guide](../testing/etude-b14.md)

On GasLib-11 with the verified B14 v1 file, Camille can enable **Précision renforcée** before running the variant. She records the relative tolerance of 1e-10 with the label and verdict. Her colleague recovers the setting by attaching the original file after ZIP replay.

For the **B14-SERVICE** peak, Camille records the scheduled speed of CS02 in **Consignes horaires et provenance**. She checks whether the station summary in the result confirms tracking of the setpoint at all accepted steps. Her colleague recovers this setpoint after replay with the ZIP and corresponding campaign file.

Camille selects a negative margin, finds the node at that time on the time map and checks the value in the exported table. For a station, she distinguishes the trajectory of published points from limits reached at other accepted steps. She includes both summaries in the comparison report.

On a day with a clock change, Camille checks the time zone, selects both offsets if an hour repeats and reviews the physical times of the maneuvers. She compares the prescribed mass with the actual length of the day and keeps the UTC origin in the package.

To isolate the effect of the withdrawal profile, Camille marks the day as the reference, duplicates it and smooths the transitions. She examines input differences, places the cursor at a common time and records the node and time of the maximum before reduction. She retains the output grid, checks that the two revisions are identical and distinguishes margins against network bounds at published outputs from GasLib-11 nomination margins retained in the acceptance report. To enable reproduction, she uses the study ZIP package and keeps the original JSON result as a reference.

The result provides evidence for the comparative study. The operator remains responsible for assessing contractual conditions and operational data. [Rules for interpreting verdicts](../science/model/08-nova.md) · [Getting started](../quickstart.md)

### Resuming interrupted monitoring

If storage is lost, Camille asks the shift lead to [restore the verified copy](../testing/reprise49/README.md).
She identifies the last restored receipt and pending acknowledgments before
reviewing the inputs still available for replay.

Camille opens the [partial and final reports](../testing/surveillance42/README.md) in **Transitoire**.
Before concluding that a new loss has occurred, she cross-checks consecutive
minutes, the indicated section and signs of drift. She checks whether the
proposal was still valid when her colleague received it. The number of
pending acknowledgments indicates transmission status. An indeterminate
minute provides no evidence that there was no loss.

For a [shift with cumulative meter readings](../testing/surveillance45/README.md), Camille checks which point
contradicts the flow rates and which minutes could not be checked. She
distinguishes a meter reading error from data loss on the section. She
traces the source of the measurements before treating two matching signals
as independent confirmation.

Camille expands **Voir les interruptions par tronçon**. She finds the longest
period without a balance, then compares its UTC closing times with those of
the shift. She distinguishes an unusable balance, a late receipt and a cycle
still awaiting a receipt. For handover, she can attach the [diagnostic for
both sections](../testing/surveillance46/README.md) to the original file.

If [flow discrepancies persist](../testing/surveillance47/README.md), she cross-checks the two minutes of
measurements and inventories at the three closing times. She checks whether
the meters share a source before opening an investigation. The section
identifier guides the instrument check.

## 9. Success criterion (the Camille test)

> “I load a transport nomination and read the verdict. If the calculation is unresolved, I can see that on the map and in the panel. When the full-load calculation converges and shows a shortfall, I can check the delivery point margin, run the capacity study, revalidate a reduced nomination, then run N-1 and export the study package.”
>
> **“All without ever opening a JSON file, scrolling through a list of 582 pressures or reading the word ‘residual’.”**
>
> The **meeting demo** (GasLib-11, daytime / peak) is the short workflow for a group presentation. The workflow above describes the transport study, whose outcome depends on the calculation and scenario.

## 10. Representative quotation

> “The tool puts the calculation engine on display and leaves my job out of the picture. It feels like a front end bolted onto a solver. Where’s the tool for a network engineer? I want it to tell me what I need to decide, beyond what the solver calculated.”

---

## Reference

- UX audit and persona/designer dialogue, session transcript (July 2026)
- Consolidated NoVa 582 diagnosis, [historical diagnosis (Phase VII-bis)](../archive/v1/diagnostics/gaslib-582-compressor-diagnosis.en.md)

### Reading a v2 nomination study

For a feasible nomination, compare the requested and delivered flow columns at each boundary, including the fixed-pressure boundary. Withdrawals have a negative sign in kg/s. For a capacity study, record the best verified fraction and the first fraction proven infeasible. A local search without a feasible witness leaves uncertainty between trials. In an N-1 study, the mode indicates whether operations must keep the current settings or may search for new ones. [Definitions and tolerances](../science/model/08-nova.md)
