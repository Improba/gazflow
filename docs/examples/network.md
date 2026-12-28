# Delivery and pressure limits

[Documentation](../README.md) · [Choose a study](../parcours.md) · [Step-by-step guide](../quickstart.md)

Start with GasLib-11 to distinguish a delivery commitment from a network limit. The larger examples show why converging to a solution is only the first check.

## Which pressure was entered?

A minimum of **0 bar gauge** corresponds to **101 325 Pa absolute** at a
reference atmospheric pressure of 101 325 Pa. On [GasLib-39](../science/validation/nominations/gaslib39/README.md), the
engineer must interpret zero at six inlets. To pass on the decision,
include `inlet_pressure_review.json` alongside the CSV files in the ZIP
archive under [Tables CSV](../architecture/import-tables.md#transferring-reviewed-minimum-pressures). When you reopen the network, the interface
shows the original value and the limit in absolute Pa for each asset.

## Can the network deliver the planned flows?

A **nomination** specifies the quantities of gas to inject and withdraw,
with constraints at points on the network. In **Étude de réseau**, select
**GasLib-11**, then **Charger le jour**. Check **G20, méthane pur**,
a withdrawal factor of **1** and **Respecter les débits nominés** before
selecting **Vérifier la nomination**.

[View the form and network](../assets/nomination-gaslib11.png)

**Which constraint is closest to binding?** In the daytime case, the
pressure at `exit02` is **8.00709 bar** above the network minimum of
40 bar absolute. Next, select **Charger la pointe** and repeat the check.
Both stations switch from bypass to active operation.

![At peak demand on GasLib-11, calculated flows meet demand. The smallest nomination margin is at exit01.](../assets/marges-nomination.png)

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

[Reproduce both runs and interpret the margins](../quickstart.md#4-validate-a-nomination) · [Scientific assumptions](../science/validation/nominations/README.md#gaslib-11-demonstrations-in-the-interface)

## Can the network meet the published GasLib-4197 limits?

The [revised sector settings](../science/validation/transient/c05/secteurs54/README.md) reduce **steady-state violations from 39 to 0**
for nominations 1590 and 2476. After [closing three assets with no flow](../science/validation/transient/c05/isolement55/README.md),
both 24 h runs meet the pressure and flow limits at step ends and restore
their linepack. The limits also hold with [one quarter of the time step](../science/validation/transient/c05/pas55/README.md).
The discrepancy due to the time step decreases with each refinement
[outside sections isolated by a valve](../science/validation/transient/c05/composition56/README.md). The solver computes flows and
gas composition together, with checks against [exact solutions](../science/validation/transient/couplage56/README.md).
Demand is still synthetic, with no comparison against measurements or SIMONE.

## Can I keep yesterday’s settings?

On the [modified 4 197-node network](../science/validation/transient/c05/nomination50/README.md),
all three new nominations converge when flows change in stages. They
initially violate **6, 2 and 19 study limits**, respectively. For the
closest case, lowering the pressure at source 11 by 0.15 bar removes
all six initial violations. The 39 limits modified to build this benchmark
remain distinct from the published data.

The [mixture check](../science/validation/transient/c05/melange50/README.md) now solves 16 operating points out of 16, up from 10.
When a loop has a single feed and no internal injection, its composition
can be determined even if the inflow is too small to distinguish from
recirculation by numerical addition. Of these 16 points, 15 initially meet
the study limits. The last has six pressures below their limits.

Over the 24 h of nomination 1590, the enhanced calculation meets the
mass balance threshold in **194 s** on two cores, but the network still
releases **2.45 tonnes**. Correcting the midnight setpoint restores
linepack to within 1 kg in a [new 185 s run](../science/validation/transient/c05/nomination50/README.md#accuracy-and-inventory-reconstruction).
The [replay with compensated summation](../science/validation/planning/bilan52/README.md) takes **196 s** and reproduces
linepack and pressures at all 324 step ends. This historical benchmark
retains 39 modified limits. Timings exclude preparation and the setpoint
search. The chart shows the initial schedule before the final correction.

![Exit pressures and linepack change on the modified 4197 network](../science/validation/transient/c05/nomination50/pression.svg)

## Running calculations without a browser

For **Stationnaire**, enter the reference pressure, flow rates and
station controls. For **Nomination**, choose the demand to check.
With a compatible local catalog, open **Calcul en ligne de commande**
and download `calcul.json`.

The [steady-state form](../quickstart.md#calculate-a-steady-state) accepts explicit storage and coupling options
for transient simulations. To recover the settings of an older study,
use its [replay package](../contracts/study-v1/README.md#reading-earlier-versions).

From `back/`, with the binary installed and the same network data,
run a study without starting the server.

```bash
gazflow-back run calcul.json > resultat.json
```

[Try the Docker examples, build the engine and interpret exit codes](../quickstart.md#run-calculations-from-the-command-line).
The `run` command covers steady-state simulations, nominations with IPOPT
and batch transient runs. For an [isolated vessel](../quickstart.md#compare-two-vessel-blowdowns), use
`gazflow-back vessel cuve.json`. For the [nitrogen tube](../science/validation/transient/e06/tube49/README.md), use
`gazflow-back tube tube.json`. To [resume a shift review](../quickstart.md#check-a-shift-after-an-interruption), use
`replay-shift` with its SQLite log.
Protected studies and database revisions require the server.

To [restore linepack automatically at the end of the planning horizon](../quickstart.md#restore-linepack-using-source-setpoints),
run `gazflow-back stock case.json > stock.json` with the
[standalone two-source file](../science/validation/planning/stock59/case.json). The command adjusts the permitted ramps
and then replays the setpoints at a finer time step. The target is the
initial linepack or a selected mass in kg. Check `accepted` before reusing
the schedule, especially after revising demand.

To check whether a limit holds as the time step, temperature and storage
law change, run the [offline pressure margin audit](../science/validation/planning/fiabilite57/README.md). The report keeps
rejected scenarios and identifies the two cases that define the envelope.
