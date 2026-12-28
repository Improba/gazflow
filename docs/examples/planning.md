# Planning with pressure and linepack constraints

[Documentation](../README.md) · [Choose a study](../parcours.md) · [Step-by-step guide](../quickstart.md)

Linepack is the mass of gas stored in the network. A plan that delivers today’s demand can leave too little gas for tomorrow. Check the lowest pressure during the run, then compare the inventory at both ends of the planning horizon.

## Pressure is back to normal. Was there a violation?

In **Étude transitoire**, read **Pression et stock en fin de pas**.
The summary reports the first observed violation, the smallest margin
and the nodes covered, even if you retain only the final state.
A negative margin means the calculation went outside the bounds at
the indicated node.

![A final state within limits can conceal low pressure and a dip in linepack during the run.](../assets/pression-fin-pas.png)

[Reproduce the check on GasLib-11](../quickstart.md#run-calculations-from-the-command-line)
· [Understand what readings can miss](../science/model/07-numerics.md#pressure-and-linepack-at-end-of-time-step)

## Can I reuse the same setpoints tomorrow?

In **Étude transitoire**, check linepack and pressure change for each
24 h period. In this example, the first day ends with almost exactly
the starting mass. With the same injections, the second day draws
**345.5 tonnes** from the network.

![On the second day, linepack falls by 345.5 tonnes and pressure drops by 123 400 Pa at sink_95](../assets/stock-48h.png)

To test what happens next, the [seven days on GasLib-135](../science/validation/transient/b13/pointes/campagne/stock/pilotage/README.md) run without
resetting pressures. Adjusting injections daily reduces the final deficit
from **1 719 tonnes to less than 350 kg**. The gas distribution has changed,
so you still need to check available pressure at each delivery point.

**Can I repeat the schedule the following week?** The [fourteen-day run](../science/validation/transient/b13/pointes/campagne/stock/quinzaine.md)
already shows a deficit of 724 tonnes by the end of day eight.
Extrapolating the trend from the last three settings keeps linepack within
the target band for the forecast profile. A peak of 10.1% instead of 10%
on day eight is enough to take it outside the band. Recalculating injections
from the following day reduces the deficit from 26.1 tonnes to 247 kg
in one day on the main grid. The summary retains the day-eight violation.

In **Lire les résultats**, enter a linepack tolerance of 2 619 kg for
this study. The table shows when linepack first left the band and when
it was observed back inside, even if the two weeks appear on separate pages.
[Reproduce the review with the CLI](../quickstart.md#check-the-next-days-linepack)

![Fourteen days of linepack, deviation on day 8 and recovery on day 9](../assets/stock-336h.png)

## How much gas remains at midnight?

On [GasLib-582 with compression](../science/validation/planning/replan49/README.md), the last measurement arrives at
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

[Newton refinement](../science/validation/planning/newton50/README.md) makes it possible to check the balances for both
plans with a requested continuity tolerance close to machine precision.
The defaults remain unchanged. The [next-day check](../science/validation/planning/replan50/README.md) separates the
forecast calculation, using 300 s steps, from the simulated outcomes,
with a target step of 150 s. On the first profile, all three tariffs
tested in advance yield the same choice as the forecast. Moving the peak
from 6 am to 9 am without changing the mass requested on the continuous
curve causes regulator 6 to change mode. [Compensated flow summation](../science/validation/planning/bilan52/README.md)
brings the balance error for the unchanged setpoint below the benchmark’s
100 µg threshold. The 578 accepted steps still do not match the 576
expected time points. **The benchmark recommends neither plan for this
second profile.**

## Does the choice still hold after demand shifts?

[Planning with operating mode changes](../science/validation/planning/regimes54/README.md) compares schedules at common
time points. One balance error exceeded the 100 µg threshold.
[Carrying each step’s residual into the next](../science/validation/planning/report55/README.md) reduces the error from
103.74 to 0.85 µg under the same threshold. Both schedules can now be
ranked, with the same result on the 100 and 90 s grids.
The full-day simulation confirms a [decision revisited at 6 am](../science/validation/planning/matin55/README.md) after
demand shifted to a later time, both with thermal relaxation and with
isothermal storage. The decision holds [when the state at 6 am is estimated](../science/validation/planning/estime56/README.md).
The linepack difference between the two continuations at midnight accounts
for at most a tenth of the decision margin. Prices and demand remain fictional.

See [time step and output frequency](../performance.md#sampling-and-time-step) for a case where hourly readings miss a linepack minimum.
