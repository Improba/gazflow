# GazFlow

**Simulate a gas network and check whether it can deliver the requested flows.**
GazFlow `1.0.0-rc` calculates pressures, flow rates and the mass of gas
held in the pipes. You can study a single operating point, track a full
day or compare two compression strategies.

[Get started](#installation-and-verification) · [Features](docs/fonctionnalites.md) · [First study](docs/quickstart.md) · [Choose a study](docs/parcours.md) · [Scientific documentation](docs/science/README.md) · [Results and limitations](docs/science/validation/README.md)

[Transient storage](#transient-pipe-storage) · [Comparison with SIMONE](#comparison-with-simone) · [Runtime](#runtime-for-one-simulated-day) · [Command line](#running-calculations-without-a-browser)

The application interface is in French. The guides quote its labels so you can find the corresponding controls. English translations of checksum-protected evidence and historical French documents link to their original files.

## Scope

GazFlow supports **offline studies** of intact pipelines carrying single-phase
gas at subsonic speeds. The simulation does not establish suitability for
real-time operation or safety decisions. To interpret a margin, check the
pressure reference, how much demand was actually met and the remaining
linepack at the end of the day.

### Transient pipe storage

Transient simulations use a single default storage law with no need to enable
an option. This has been the default since 24 December 2026 and has applied
to coupled thermal simulations since 25 December. Gas temperature changes
with compression or expansion, adiabatically during a rapid maneuver, then
relaxes toward the wall temperature over a calculated heat transfer
timescale. For a DN500 pipe at 70 bar, this takes roughly a minute with
flow and several minutes at rest. A sudden closure therefore propagates at
the adiabatic speed of sound, which for methane is 20% higher than the
isothermal speed at 40 bar and 32% higher at 100 bar. The pressure surge
follows `ρ c Δv`. A ramp lasting several hours stays within 0.03% of the
isothermal calculation. With thermal coupling, the same relaxation follows
the heat transfer in the study’s thermal model. The `isothermal` and
`isentropic` laws remain available in `model_options.pipe_storage` outside
coupled thermal simulations. The result stamp identifies the law used.

Only the radial model in coupled thermal simulations accounts for the steel
wall’s heat capacity. In other models, the wall stays at the reference
temperature. Over timescales from a minute to an hour, this removes roughly
a third of the temperature difference that real gas would retain. Free
convection in stationary gas is known only to within a factor of two.
[Equations, tests and cost](docs/science/model/02-pipe.md#thermal-relaxation-storage) · [Model limitations](docs/science/limitations.md)

Most transient network results cited here predate this change and used
isothermal storage. Each report identifies the law or includes a dated
note. Standalone studies (vessel, nitrogen tube, reservoir) have their
own thermal assumptions.

## Installation and verification

With Docker and Docker Compose installed, run the following commands at the
repository root to download the small public network and start local services.

```bash
./scripts/fetch_gaslib.sh GasLib-11
./scripts/dev.sh
```

Open [GazFlow locally](http://localhost:9000). The [quick start guide](docs/quickstart.md) covers inputs,
protected access and shutdown. The API listens at
`http://localhost:3001/api/v2`. Use the [health check](http://localhost:3001/api/health)
to verify that the server is running.

### Desktop installation without Docker

The [desktop application](deployment/README.md#desktop-application) installs the same engine, including IPOPT,
and the same interface on Linux and Windows. The same document covers
[server deployment](deployment/README.md#web-server) and setting the [thread count](deployment/README.md#thread-count).

## Studies and user interface

### Which study should I choose?

| Question | Workflow | What to examine |
|---|---|---|
| What happens if an asset is unavailable? | [N-1 outages and capacity](docs/parcours.md#checking-a-delivery) | Exits served, binding limits and cases with no verified solution |
| When is pressure lowest? | [A day with compression](docs/quickstart.md#check-a-day-with-compression) | Node pressure curve, time of the minimum and time step |
| Which plan should I choose for tomorrow? | [Transport planning for today and tomorrow (D/D+1)](docs/quickstart.md#prepare-and-compare-two-days-of-transport) | Demand served, starting state, final linepack and cost difference at comparable service and linepack levels |
| When does a wave reach a sensor? | [Isolated nitrogen tube](docs/quickstart.md#track-an-expansion-wave-in-an-isolated-tube) | Direct arrival, echo, pressure drop and discrepancy with the experiment |
| When does the vessel reach a given pressure? | [Vessel blowdown](docs/quickstart.md#compare-two-vessel-blowdowns) | Sensitivity to cooling and mass discharged |
| Where should I place an incident for a drill? | [Route preparation](docs/quickstart.md#prepare-a-rupture-drill) | Direction, kilometer marker, diameter and network revision, without simulating an accident |
| Does a suspicious flow rate indicate a loss? | [Shift review after an interruption](docs/quickstart.md#check-a-shift-after-an-interruption) | Section, balance availability, receipt time and type of signal |
| How can I keep a study reproducible? | [Import, revisions and archives](docs/quickstart.md#6-import-edit-and-archive) | Network revision, assumptions, controls and run identifier |

### Which pressure was entered?

A minimum of **0 bar gauge** corresponds to **101 325 Pa absolute** at a
reference atmospheric pressure of 101 325 Pa. On [GasLib-39](docs/science/validation/nominations/gaslib39/README.md), the
engineer must interpret zero at six inlets. To pass on the decision,
include `inlet_pressure_review.json` alongside the CSV files in the ZIP
archive under [Tables CSV](docs/architecture/import-tables.md#transferring-reviewed-minimum-pressures). When you reopen the network, the interface
shows the original value and the limit in absolute Pa for each asset.

### Can the network deliver the planned flows?

A **nomination** specifies the quantities of gas to inject and withdraw,
with constraints at points on the network. In **Étude de réseau**, select
**GasLib-11**, then **Charger le jour** and **Vérifier la nomination**.

[View the form and network](docs/assets/nomination-gaslib11.png)

**Which constraint is closest to binding?** In the daytime case, the
pressure at `exit02` is **8.00709 bar** above the network minimum of
40 bar absolute. Next, select **Charger la pointe** and repeat the check.
Both stations switch from bypass to active operation.

![At peak demand on GasLib-11, calculated flows meet demand. The smallest nomination margin is at exit01.](docs/assets/marges-nomination.png)

At peak demand, the pressure at `exit01` is **0.27679 bar** above the
minimum required by the nomination. Against the network minimum for exits,
the margin is **2.46157 bar** at both `exit02` and `exit03`. These margins
answer different questions. The table shows signed flow, absolute pressure
and both types of limits at each point. The CSV includes all points,
units and the network revision.

If the search finds no verified operating point, **Faisabilité indéterminée**
means the question remains open. **Infaisabilité démontrée** identifies
an incompatible balance or an isolated exit. Expand the explanation to
check the values the engine used.

[Reproduce both runs and interpret the margins](docs/quickstart.md#4-validate-a-nomination) · [Scientific assumptions](docs/science/validation/nominations/README.md#gaslib-11-demonstrations-in-the-interface)

**Can the network meet the published GasLib-4197 limits?** The
[new sector settings](docs/science/validation/transient/c05/secteurs54/README.md) reduce **steady-state violations from 39 to 0**
for nominations 1590 and 2476. After [closing three assets with no flow](docs/science/validation/transient/c05/isolement55/README.md),
both 24 h runs meet the pressure and flow limits at step ends and restore
their linepack. The limits also hold with [one quarter of the time step](docs/science/validation/transient/c05/pas55/README.md).
The discrepancy due to the time step decreases with each refinement
[outside sections isolated by a valve](docs/science/validation/transient/c05/composition56/README.md). The solver computes flows and
gas composition together, with checks against [exact solutions](docs/science/validation/transient/couplage56/README.md).
Demand is still synthetic, with no comparison against measurements or SIMONE.

[Planning with operating mode changes](docs/science/validation/planning/regimes54/README.md) compares schedules at common
time points. One balance error exceeded the 100 µg threshold.
[Carrying each step’s residual into the next](docs/science/validation/planning/report55/README.md) reduces the error from
103.74 to 0.85 µg under the same threshold. Both schedules can now be
ranked, with the same result on the 100 and 90 s grids.
The full-day simulation confirms a [decision revisited at 6 am](docs/science/validation/planning/matin55/README.md) after
demand shifted to a later time, both with thermal relaxation and with
isothermal storage. The decision holds [when the state at 6 am is estimated](docs/science/validation/planning/estime56/README.md).
The linepack difference between the two continuations at midnight accounts
for at most a tenth of the decision margin. Prices and demand remain fictional.

**Can I keep yesterday’s settings?** On the [modified 4 197-node network](docs/science/validation/transient/c05/nomination50/README.md),
all three new nominations converge when flows change in stages. They
initially violate **6, 2 and 19 study limits**, respectively. For the
closest case, lowering the pressure at source 11 by 0.15 bar removes
all six initial violations. The 39 limits modified to build this benchmark
remain distinct from the published data.

The [mixture check](docs/science/validation/transient/c05/melange50/README.md) now solves 16 operating points out of 16, up from 10.
When a loop has a single feed and no internal injection, its composition
can be determined even if the inflow is too small to distinguish from
recirculation by numerical addition. Of these 16 points, 15 initially meet
the study limits. The last has six pressures below their limits.

Over the 24 h of nomination 1590, the enhanced calculation meets the
mass balance threshold in **194 s** on two cores, but the network still
releases **2.45 tonnes**. Correcting the midnight setpoint restores
linepack to within 1 kg in a [new 185 s run](docs/science/validation/transient/c05/nomination50/README.md#accuracy-and-inventory-reconstruction).
The [replay with compensated summation](docs/science/validation/planning/bilan52/README.md) takes **196 s** and reproduces
linepack and pressures at all 324 step ends. This historical benchmark
retains 39 modified limits. Timings exclude preparation and the setpoint
search. The chart shows the initial schedule before the final correction.

![Exit pressures and linepack change on the modified 4197 network](docs/science/validation/transient/c05/nomination50/pression.svg)

### Running calculations without a browser

For **Stationnaire**, enter the reference pressure, flow rates and
station controls. For **Nomination**, choose the demand to check.
With a compatible local catalog, open **Calcul en ligne de commande**
and download `calcul.json`.

The [steady-state form](docs/quickstart.md#calculate-a-steady-state) accepts explicit storage and coupling options
for transient simulations. To recover the settings of an older study,
use its [replay package](docs/contracts/study-v1/README.md#reading-earlier-versions).

From `back/`, with the binary installed and the same network data,
run a study without starting the server.

```bash
gazflow-back run calcul.json > resultat.json
```

[Try the Docker examples, build the engine and interpret exit codes](docs/quickstart.md#run-calculations-from-the-command-line).
The `run` command covers steady-state simulations, nominations with IPOPT
and batch transient runs. For an [isolated vessel](docs/quickstart.md#compare-two-vessel-blowdowns), use
`gazflow-back vessel cuve.json`. For the [nitrogen tube](docs/science/validation/transient/e06/tube49/README.md), use
`gazflow-back tube tube.json`. To [resume a shift review](docs/quickstart.md#check-a-shift-after-an-interruption), use
`replay-shift` with its SQLite log.
Protected studies and database revisions require the server.

To [restore linepack automatically at the end of the planning horizon](docs/quickstart.md#restore-linepack-using-source-setpoints),
run `gazflow-back stock case.json > stock.json` with the
[standalone two-source file](docs/science/validation/planning/stock59/case.json). The command adjusts the permitted ramps
and then replays the setpoints at a finer time step. The target is the
initial linepack or a selected mass in kg. Check `accepted` before reusing
the schedule, especially after revising demand.

To check whether a limit holds as the time step, temperature and storage
law change, run the [offline pressure margin audit](docs/science/validation/planning/fiabilite57/README.md). The report keeps
rejected scenarios and identifies the two cases that define the envelope.

### Pressure is back to normal. Was there a violation?

In **Étude transitoire**, read **Pression et stock en fin de pas**.
The summary reports the first observed violation, the smallest margin
and the nodes covered, even if you retain only the final state.
A negative margin means the calculation went outside the bounds at
the indicated node.

![A final state within limits can conceal low pressure and a dip in linepack during the run.](docs/assets/pression-fin-pas.png)

[Reproduce the check on GasLib-11](docs/quickstart.md#run-calculations-from-the-command-line)
· [Understand what readings can miss](docs/science/model/07-numerics.md#pressure-and-linepack-at-end-of-time-step)

### Can I reuse the same setpoints tomorrow?

In **Étude transitoire**, check linepack and pressure change for each
24 h period. In this example, the first day ends with almost exactly
the starting mass. With the same injections, the second day draws
**345.5 tonnes** from the network.

![On the second day, linepack falls by 345.5 tonnes and pressure drops by 123 400 Pa at sink_95](docs/assets/stock-48h.png)

To test what happens next, the [seven days on GasLib-135](docs/science/validation/transient/b13/pointes/campagne/stock/pilotage/README.md) run without
resetting pressures. Adjusting injections daily reduces the final deficit
from **1 719 tonnes to less than 350 kg**. The gas distribution has changed,
so you still need to check available pressure at each delivery point.

**Can I repeat the schedule the following week?** The [fourteen-day run](docs/science/validation/transient/b13/pointes/campagne/stock/quinzaine.md)
already shows a deficit of 724 tonnes by the end of day eight.
Extrapolating the trend from the last three settings keeps linepack within
the target band for the forecast profile. A peak of 10.1% instead of 10%
on day eight is enough to take it outside the band. Recalculating injections
from the following day reduces the deficit from 26.1 tonnes to 247 kg
in one day on the main grid. The summary retains the day-eight violation.

In **Lire les résultats**, enter a linepack tolerance of 2 619 kg for
this study. The table shows when linepack first left the band and when
it was observed back inside, even if the two weeks appear on separate pages.
[Reproduce the review with the CLI](docs/quickstart.md#check-the-next-days-linepack)

![Fourteen days of linepack, deviation on day 8 and recovery on day 9](docs/assets/stock-336h.png)

### How much gas remains at midnight?

On [GasLib-582 with compression](docs/science/validation/planning/replan49/README.md), the last measurement arrives at
0:05. A decision at midnight must therefore rely on earlier data.
In the first scenario, adjusting a single regulator’s pressure improves
the estimates of unobserved pressures but increases the linepack error
from **1 070 to 1 840 kg**.

Using two pressures and the withdrawal rate without rounding setpoints
reduces the error to **10.5 kg**. In a second scenario with the disturbances
reversed, the error falls from **742 to 65.3 kg**. These two simulations
are insufficient to establish accuracy on a real network.

**Which schedule costs less tomorrow?** The result depends on the tariff
and when demand peaks. On the first simulated day, raising the setpoint
saves **€37.74** at a fixed price. With a surcharge of €0.02/kg from
3 am to 9 am, holding the setpoint saves **€2.81**. The calculation
compares two schedules at fictional prices.

[Newton refinement](docs/science/validation/planning/newton50/README.md) makes it possible to check the balances for both
plans with a requested continuity tolerance close to machine precision.
The defaults remain unchanged. The [next-day check](docs/science/validation/planning/replan50/README.md) separates the
forecast calculation, using 300 s steps, from the simulated outcomes,
with a target step of 150 s. On the first profile, all three tariffs
tested in advance yield the same choice as the forecast. Moving the peak
from 6 am to 9 am without changing the mass requested on the continuous
curve causes regulator 6 to change mode. [Compensated flow summation](docs/science/validation/planning/bilan52/README.md)
brings the balance error for the unchanged setpoint below the benchmark’s
100 µg threshold. The 578 accepted steps still do not match the 576
expected time points. **The benchmark recommends neither plan for this
second profile.**

### Did an alert arrive in time?

In **Transitoire**, use **Lire les résultats** to open the JSON report
from `gazflow-back replay-shift`. The table distinguishes the section to
inspect, the message delay and whether the plan was valid at receipt.
Reliable message delivery guarantees neither detection nor correct diagnosis.

With the [new meter readings](docs/testing/surveillance45/README.md), the table shows whether cumulative
readings corroborate flow rates or a check is impossible. A discrepancy
may originate in the measurement chain.

[See the three minutes of disagreement between flow and meter readings](docs/assets/index-compteurs.png)

**When is a balance missing?** In the same view, open **Voir les
interruptions par tronçon**. Across [six metering failures](docs/testing/surveillance46/README.md), the gaps
cover all twelve missed losses. They also cover six of the 78 minutes
with no loss. A gap calls for a measurement check. It does not locate a leak.

![Duration and timing of interruptions on each section](docs/assets/disponibilite-bilans.png)

**What should I check during an interruption?** Across [35 replays](docs/testing/surveillance47/README.md),
the alarm locates 58 of 70 simulated losses. The remaining 12 now trigger
a metering discrepancy for review, received after 127 s. The verdict
remains indeterminate on the section with no balance. A bias common to
all instruments also produced two false discrepancies in a supplementary test.

![Metering discrepancy and unavailable meter reading on a section with no alarm](docs/assets/ecart-comptage.png)

**If the log storage is lost**, the [backup](docs/testing/reprise49/README.md) contains the first 24
actions. Transferring the next 38 before the failure also lets the
[standby](docs/testing/reprise50/README.md) recover all **30 receipts** exactly, in order and without
duplicates. The benchmark uses a full simulated request and several
containers on one host. The fourth alert is still missing after recovery.
If [transfer stops partway through](docs/testing/reprise50/interruption.md), the standby rejects fragments
without an end marker. Three of the four simulated interruptions require
access to the primary to complete the transfer.

[Replay the seven original scenarios](docs/testing/surveillance42/README.md) · [Understand the mass balance](docs/science/model/12-offline-estimation.md#verify-a-delivery-with-a-buffer-volume)

**If the primary is lost permanently**, [incremental recovery](docs/testing/reprise54/README.md)
retrieves the 24 confirmed actions on a separate volume. The next two,
copied without confirmation, are replayed. At the end of the scenario,
all 30 receipts appear exactly once. The test uses a single host and a
series known in advance. It still needs to be repeated between two
independent sites receiving live data.

### Can pressure measurements replace two missing flow rates?

On a [simulated meshed network](docs/science/validation/estimation54/README.md), the new estimator recovers two
injections simultaneously at **8 of the 12 time points** previously
rejected. The mean error across the 16 recovered values is 0.020 kg/s.
The four remaining rejections flag a late, suspect, averaged or
contradictory pressure reading. This Rust library option requires a usable
pressure gauge at the reference node and at each affected node.

### What if measurements arrive late?

**The reference command remains unchanged.** Two tests on separate
periods in 2023 checked **204 288 individual forecasts** in total. Over the
first period, recalibration reduces the error in 13 of 14 cases with
interruptions. It meets all criteria in 11 of 28 cases, compared with
14 for the previous method.

<details>
<summary>Compare methods, periods and errors at peak demand</summary>

The [experimental command-line fallback](docs/testing/prevoir45.md) forecasts demand for the
coming hour. In January and February 2022 it meets the criteria in
12 of 28 cases, compared with 7 for the previous fallback. Among the
14 cases with interruptions, it meets them only twice, compared with four
times previously. The standard forecast command remains unchanged.

![Forecast error during 84 hours of missing measurements](docs/assets/prevision-index.svg)

**How does the fallback perform over a different period?** On the
[March and April 2022 holdout](docs/testing/prevoir46.md), each of the three methods passes only
one of the 28 cases. During outages, the new method reduces mean absolute
error in eight of fourteen cases compared with its predecessor. It widens
its intervals in thirteen cases. This holdout confirms the need to check
peaks separately.

From [January to March 2023](docs/testing/prevoir47.md), recalibration using 24 h of received
measurements reduces error during interruptions in 13 of 14 cases.
It meets all criteria in 11 of 28 cases, compared with 14 for its
predecessor on the same data. The [second test](docs/testing/prevoir47b.md) triggers recalibration
based on the observed delay in receipt. From October to December 2023,
only four of 28 cases pass all checks under this rule. During interruptions,
it improves on Prévoir 46 in 1 of 14 cases. In 16 cases there are too
few peak observations to draw a conclusion.

</details>

### How long can the reservoir supply 7.5 kg/s?

In a [simulated vessel test](docs/science/validation/transient/regulation46/README.md), the reserve reaches its minimum between
4.308989 and 4.309231 s. The last grid point showing service, 4.3125 s,
is already past that threshold. You can study the planned fallback at
4 s. The calculated margin assumes an instantaneous reduction in
withdrawal with no measurement delay.

In [both tests after flow reduction](docs/science/validation/transient/regulation47/README.md), service holds throughout the
16 simulated seconds. The engine with 256 cells places the second valve
opening up to 42.3 ms too late.

**What if the fallback is late?** In [case A](docs/science/validation/transient/regulation49/README.md), a 400 ms delay in
reducing withdrawal still leaves gas at 16 s. Yet the vessel reaches
its minimum between 16.148 and 16.174 s. The valve opens a second time
too late to guarantee service.

### How much does temperature affect blowdown?

In **Étude transitoire → Décharge de cuve**, run the 50 L air example.
Pressure reaches 1.5 bar absolute in **19.83 s** without heat input and
in **24.17 s** at constant temperature. Move the slider to 21 s to see
the difference. [Replay the file with the CLI](docs/quickstart.md#compare-two-vessel-blowdowns) · [Equations and measurements](docs/science/validation/transient/e06/cuve/etude/README.md).

Select **Ajouter l’échange thermique fini** and enter **20 W/K**.
The wall stays at 298.15 K. The gas cools and then warms up.
It reaches the target in **24.37 s**, slightly later than in the isothermal
case. The first two curves therefore do not guarantee bounds.
[Compare with 96 readings from two other vessels](docs/science/validation/transient/e06/cuve/echange53/README.md).

![50 L blowdown under three thermal assumptions, with a reading at 21 seconds](docs/assets/cuve-echange.png)

Another effect matters in a network. One gas parcel may be in contact
with several wall cells. GazFlow [computes these exchanges together](docs/science/validation/transient/paroi53/README.md).
Between two symmetric walls at 290 and 310 K, the parcel stays at 300 K
regardless of the direction used to describe the pipe.

### When does the wave return to the break?

In **Étude transitoire → Onde de détente en tube isolé**, load the
SINTEF sensors, then select **Calculer la détente**. The model assumes
ideal nitrogen initially at rest in a straight tube with both ends
closed. An instantaneous cut creates two outlets. Calculation stops
when the wave first returns to either outlet, at **310.60 ms** in this example.

![Four sensors from the nitrogen test with calculated and measured pressure drops at the final instant](docs/assets/tube-azote.png)

By then, the calculated pressure at sensor PT215 has dropped by
**35.56 bar**. The measured drop is **20.13 bar**. This discrepancy
limits the ideal model to propagation studies. The calculation does
not apply to a rupture on the network in the form.

The **Acier** row gives **20.82 bar** at PT215, from a
[separate real-nitrogen calculation](docs/science/validation/transient/e06/tube49/paroi/README.md). Over the 189 points after the
theoretical return to the sensor, the mean absolute error is 10.13 bar
with the ideal model, 2.63 bar with real nitrogen and friction, and
**0.46 bar** after adding heat exchange with the steel. These precomputed
results cover a single test.

[Compare all 16 sensors offline and export to CSV](docs/science/validation/transient/e06/tube49/mesures/README.md#open-the-offline-report) · [Reproduce the study](docs/quickstart.md#track-an-expansion-wave-in-an-isolated-tube) · [Equations and mass balance](docs/science/validation/transient/e06/tube49/README.md) · [Results at all 16 sensors](docs/science/validation/transient/e06/tube49/mesures/README.md)

### What can I prepare for a rupture drill?

The [drill sheet](docs/quickstart.md#prepare-a-rupture-drill) locates the incident along an oriented route. It
records the opening and back pressure without creating a hydraulic
scenario. [Wave returns on five air test rigs](docs/science/validation/transient/e06/retours47/README.md) still show discrepancies
in period and amplitude. The engine rejects pipeline rupture simulations.

On a [twenty-branch compressed-air test rig](docs/science/validation/transient/e06/branches50/README.md), the independent calculation
places **13 of 24 crossings** within the chart reading uncertainty.
The other 11 are too early. At the smallest opening, the 17% drop reaches
the last branch at 8.29 s in the calculation, compared with about 9.32 s
in the record. With [a different assumption for the outlet area](docs/science/validation/transient/e06/branches51/README.md),
the delay increases to 9.87 s and only 12 of the 24 delays fall within
the uncertainty. Reverting to the original area with [flow-dependent heat transfer](docs/science/validation/transient/e06/branches53/README.md)
gives a delay of 11.08 s. All 24 crossings are too late.
This law remains confined to the research benchmark.

![Drill sheet with route direction, opening position and local diameter](docs/assets/exercice-rupture.png)

[Worked exercise on pressure echoes](docs/science/validation/transient/e06/retours47/exercice.md) · [Measurement discrepancies and range of validity](docs/science/validation/transient/e06/README.md)

### How do branches affect a rupture?

The [51.3 bar research benchmark](docs/science/validation/transient/e06/ramifie54/README.md) compares the two sides of a methane
pipeline rupture with equal initial linepack. By 310.6 milliseconds,
the side with three branch connections has released **44.9 g more** than
the straight tube, even though its flow rate is lower at that instant.
The result still needs comparison with a high-pressure branched test.
The network engine continues to reject accident simulations.

![Flow and mass released at each exposed end for a straight tube and a side with three branch connections](docs/science/validation/transient/e06/ramifie54/courbes.svg)

### Can the model predict hydrates in a mixture?

The [experimental methane and CO₂ model](docs/science/validation/hydrates-e08/melanges54/README.md) reduces some dissociation
pressure errors but increases them for two series. The tool therefore
continues to report hydrate risk for these mixtures as **indeterminate**.

## Comparison with SIMONE

As of 22 December 2026, the [register of 23 use cases](docs/plans/plan-implementation-simone.md#register-of-23-use-cases) lists
**22 reproducible workflows across 23 use cases**. A workflow may cover
only a benchmark and end in rejection. R21 remains open for accidents
on branched networks. All 54 work packages have an initial implementation,
six of them partial. This count measures coverage of the reference cases.
**None of the four use case families has passed the acceptance tests for replacing SIMONE.**
For example, the model detects a valve closure, but downstream pressure
can become insufficient.

| Use case family | Workflows with a reproducible reference case | Example limitation |
|---|---:|---|
| F1 · Study transport over 24 h | 6 of 6 | [Insufficient downstream pressure after closure](docs/science/validation/transient/r03-web/reproduction.md) |
| F2 · Plan and size the network | 5 of 5 | [Ranking sensitive to tariff, fictional prices](docs/science/validation/planning/report55/README.md) |
| F3 · Monitor and forecast | 4 of 4 | [12 of 70 losses without an alarm](docs/testing/surveillance47/README.md) |
| F4 · Study specific phenomena | 7 of 8 | [Rupture on a branched network outside scope](docs/science/validation/transient/e06/README.md) |

The [work plan using public data](docs/plans/parite-donnees-publiques.md) links the 23 use cases to their
evidence and outstanding checks. [Additional tests](docs/plans/essais-reprise.md) revisit the
[six engineering decisions](docs/plans/six-chantiers.md) with new failures, controls and measurements.

## Runtime for one simulated day

### Results from 27 December 2026

On [GasLib-135 with Newton Auto](docs/science/model/newton60.md#comparison-as-of-december-27-2026), all 80 measured pairs reproduce
the reference trajectories and balances. Median time savings range
from **13.27 to 14.81%** depending on the storage law and error estimator.
With thermal relaxation and the step-doubling estimator, the median
falls from 13.900 to 12.062 s. The 2 s target remains unmet.
Auto is the default for eligible TR-BDF2 stages with fixed gas composition
and a GERG table. Mixture transport still uses the reference method.

On [GasLib-4197, nomination 1590](docs/science/validation/transient/c05/pilotage60/README.md#cross-check-without-new-correction), the controller adjusts the final
pressure at one source. With the same setpoint and 120 refined pipes,
one day takes **1 169 s at a maximum step of 75 s** and **1 556 s at
37.5 s**. The corresponding linepack deficits are 0.042 and 0.809 kg.
These individual timings exclude the setpoint search. They exceed the
target of 300 s per day.

The [controller with a restart at hour 23](docs/science/validation/transient/c05/reprise62/README.md) reproduces the eight days
of the uniform-class configuration. Running the two cold-start checks
concurrently reduces the observed total time to **37 min 38 s** with
the revised transport model. At the finer time step, the final deficit
is 0.760 kg. [Automatic pipe selection](docs/science/validation/transient/c05/calcul66/README.md) is evaluated separately on
nominations 1590 and 2476. The maximum difference from hourly pressures
with fine classes is 2.16 Pa across these two tests.

The [validation matrix](docs/science/validation/README.md#work-packages-61-to-66) details the assumptions, thresholds and
limitations of these numerical comparisons.

### Timings before Newton Auto

| Network and scenario | Median runtime | Timing scope |
|---|---:|---|
| [GasLib-135, 10% peak and refill](docs/science/validation/transient/b13/pointes/campagne/stock/grilles.md) | 6.48 s | Command with an isothermal GERG table, 29 stations in bypass and shorter steps after slope changes |
| [GasLib-582, two next-day schedules](docs/science/validation/planning/cache42/README.md) | 6.66 s and 6.20 s | Integration of each plan with caching, excluding preparation |
| [GasLib-4197, 39 modified limits](docs/science/validation/transient/c05/stabilite46/README.md) | 144.51 s with two threads and 140.95 s with four | Benchmark command with the initial guess already prepared, including reads and writes |

Note dated 25 December 2026. These timings used isothermal pipe storage.
The three rows above have not been timed again. With thermal relaxation,
now the default law, the GasLib-135 D14 day takes 12.2 s instead of
8.1 s on the same machine, a factor of 1.5 ([measured cost](docs/science/model/02-pipe.md#thermal-relaxation-storage)).
On the 4 197-node network (direct equation of state, no table), a day
with 300 s steps took 295 s with relaxation versus 304 s with isothermal
storage in a single run on 25 December 2026. No overhead was measured.

In the four historical GasLib-4197 tests with 39 modified limits, each
day finishes in under five minutes. All 325 observations agree.
The 38 original pressure ceilings and the regulator’s minimum flow
remain violated. The timings exclude both setpoint search and
preparation of the initial guess.

The [54 comparisons at revision `1c341f2`](docs/science/validation/benchmarks/performances-22-decembre.md) meet the 20% increase
threshold then in force against `410eb55`. Across the twelve GasLib
steady-state runs, the maximum increase is 2.3%. These tests do not
measure speed relative to SIMONE.
CI now measures the base and head revisions in four alternating rounds.
It blocks a pull request if a benchmark’s median increase exceeds 25%,
with increases over 10% in at least three of four rounds and a median
absolute difference above 10 ns, or if the geometric mean of the median ratios across all
benchmarks exceeds 1.10. On `main`, CI reports without blocking
([rule and reproduction](docs/testing/README.md#scientific-validation-and-performance)).

[Detailed results by campaign](docs/science/validation/benchmarks/performances-22-decembre.md#simulated-days) · [Comparison with SIMONE curves](docs/science/validation/transient/osiadacz_triangle/simone.md)

<details>
<summary>Historical timings from 20 and 21 December 2026</summary>

On 21 December, the [Courant control comparison](docs/science/validation/benchmarks/d14-full-networks/courant.md) on **GasLib-135**
gives a **median of 10.369 s** for a quiet day, compared with 10.276 s
for the previous version under the same conditions. Time savings over
the day remain uncertain. None of the twenty runs of the new engine
meets the internal target of 2 s. All 29 stations are forced into bypass.
Speed relative to SIMONE remains unknown.

The two measurements from 20 December below cover different scopes.

| 24 h case | Median runtime | What the measurement covers |
|---|---:|---|
| GasLib-135, demand up 0.01% at noon | 9.858 s | Simulation only, two threads, maximum step 300 s, five runs |
| Three-pipe triangle | 30.287 ms | Full process, one thread, 180 s step, twenty runs |

[Measurements, conditions and limitations](docs/science/validation/benchmarks/d14-full-networks/bilan-20-decembre.md)
· [Comparison with SIMONE curves](docs/science/validation/transient/osiadacz_triangle/simone.md)

</details>

**Is one output per hour enough?** For a [1% demand peak](docs/science/validation/transient/b13/pointes/README.md), simulated
linepack at 21 h 38 min 45 s falls **139.64 kg below the lower of the
two hourly readings**. To verify a linepack margin, also examine the
times between readings.

![Simulated linepack between hours 21 and 22 on GasLib-135, sampled every 75 seconds.](docs/assets/stock-horaire.svg)

[Paired comparison of reuse](docs/science/validation/benchmarks/d14-full-networks/reemploi.md) · [Public comparisons](docs/science/validation/benchmarks/reperes-publics.md) · [Model limitations](docs/science/limitations.md)

**Which time step should I choose?** For the [10% peak](docs/science/validation/transient/b13/pointes/raffinement.md), with the
requested minimum reduced to 15 s, step doubling meets the hourly
criteria with a cap of 30 minutes. At one hour, the linepack difference
reaches **11.61 kg** against a 10 kg limit relative to the 37.5 s run.
The mesh also affects linepack. These results apply to the tested
scenario with all 29 stations in bypass.

## Documentation

- [Features and usage modes](docs/fonctionnalites.md) and [data and model sources](docs/sources.md)
- [Scientific documentation](docs/science/README.md) and [validation matrix](docs/science/validation/README.md)
- [Study guide](docs/parcours.md) and [illustration sources](docs/assets/README.md)
- [Architecture and REST API](docs/architecture/api-v2.md) and [OpenAPI contract](docs/contracts/openapi-v2.yaml)
- [Geospatial import](docs/architecture/cartographic-import.md) and [CSV tables](docs/architecture/import-tables.md)
- [Core v2 plan](docs/plans/plan-noyau-v2.md) and [core 0.2.x archives](docs/archive/v1/README.en.md)

<details>
<summary>Development and full verification</summary>

The Rust workspace contains `gazflow-core` for calculations, `gazflow-io` for formats, `gazflow-study` for preparing and running studies and `gazflow-server` for the Axum API. The interface uses Vue, Quasar and Cesium. Run Cargo and npm commands in the containers. Performance measurements, including cases over budget, are part of validation. [Test procedures](docs/testing/README.md) · [Numerics and performance](docs/science/model/07-numerics.md)

The server image installs IPOPT and enables `nlp-ipopt` for NoVa, capacity and N-1.

```bash
./scripts/fetch-import-corpus.sh
./scripts/fetch_test_corpus.sh
./scripts/ci.sh
./scripts/validation.sh validation
```

</details>

## License

The code is released under the [GazFlow Public License v1.0](LICENSE). Noncommercial use by individuals and academia is free. Any business or organization must obtain a commercial license. [Licenses and terms](LICENSING.md) · [Commercial license](COMMERCIAL-LICENSE.md)
