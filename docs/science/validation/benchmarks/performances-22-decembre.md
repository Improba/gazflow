# Performance and scope of tests conducted on December 22, 2026

[Homepage](../../../../README.md) · [Scientific Method](../../README.md#measuring-performance) · [Simulated Days](#simulated-days) · [Business Decisions](#business-decisions)

To estimate the duration of a study, select a case of the same size, same physics, and same simulation duration. To detect a regression, compare the same calculation across two versions. A fast day may still violate a pressure constraint or deplete the inventory.

## Check of revision `1c341f2`

The [GitHub verification #152](https://github.com/Improba/gazflow/actions/runs/50926949022) compares revisions `410eb55` and `1c341f2` on the same machine. The three publication tasks succeeded on the first run. Validation, Docker, and performance measurements were executed. The two conditional tasks-night and pipe modification-were skipped on this publication.

| Series | Measurements | Higher median increase |
|---|---:|---:|
| GasLib-135 | 4 | +2.3 % |
| GasLib-582 | 4 | +1.3 % |
| GasLib-4197 | 4 | +1.0 % |
| Other calculations, including gas properties and empty systems | 42 | +17.6 % |

**54 comparisons out of 54 within a +20% limit.** The compressibility calculation `gerg_local_thermal_binary/compressibility` shows the largest increase, from 63 to 74 ns after rounding. The maximum GasLib relates to `GasLib-135/gerg_pressure_table_cold`. A single campaign does not allow assigning a duration deviation to a specific modification.

[Published measurements in CSV format](criterion-152.csv) · [Benchmark journal](https://github.com/Improba/gazflow/actions/runs/50926949022/job/157209342115) · [Reproduction conditions](../../../testing/README.md#scientific-validation-and-performance)

The two time columns in the CSV reproduce the median values of Criterion rounded to the nanosecond in the journal. The [comparator](../../../../scripts/compare-bench.py) computes the percentage before rounding and displays it to one decimal place. The threshold applies to each candidate/reference ratio before rounding. The file retains the displayed values and does not contain raw samples.

The [twelve GasLib measurements](../../../../back/crates/gazflow-io/benches/steady_gaslib.rs) chronometer a steady-state resolution with GERG direct or tabulated. For each network, case `cold` starts without a prior solution, and case `warm` uses a neighboring solution under perturbed conditions. The [measurement script](../../../../scripts/bench-ci.sh) sets four Rayon threads for this benchmark. The daily durations below originate from other tests.

## Simulated days

### GasLib-135 and GasLib-582

On **GasLib-135**, the quiet run with a table takes **3.40 s**. The [initial campaign with a table](../transient/b13/pointes/campagne/cli.md) gives medians of **4.88 s, 8.18 s, 10.34 s and 13.60 s** for increases of 0.01 %, 1 %, 5 % and 10 %. The target of 5 to 10 s therefore depends on the scenario. These times include initialization and writing the result. Across the 24 common hours, the two modes differ by less than 0.004 Pa in pressure and 0.16 kg in linepack.

The **direct mode** automatically reuses GERG states that are strictly identical. The [seven control results](../transient/b13/pointes/campagne/cli.md#check-the-direct-mode-with-exact-cache) remain identical to their reference from the same mode, except for the calculation identifier. The calm-day run in direct mode takes a median of 30.68 s. The transition to +10% takes 147 s compared to 129 s previously. These two latter times are isolated.

On the [582-node benchmark with compression](../planning/cache42/README.md), the two programs of the next day require a median integration time of 6.66 s and 6.20 s with caching. The maximum observed is 9.06 s. The timer excludes preparation overhead. Pressure repetition is particularly strong in this scenario.

![Measured times over three repetitions of the two 582 programs](../planning/cache42/temps.svg)

### GasLib-4197 and mass conservation

The [4,197-node network](../transient/c05/pilotage42/README.md) uses a different gas law. The same controlled scenario requires 409.59 s followed by 356.91 s after reusing mixture factorization, over two isolated runs.

**Can the inventory be verified from exported results?** On these 4,197 nodes, the recalculated mass defect exceeds 10⁻⁷ kg at step 77 using the old sum. The [compensated sum](../transient/c05/pilotage42/README.md#inventory-published) brings this value down to **zero for 325 cases**. Recorded pressures and flows remain identical. A single isolated run then takes 252.94 s. The network retains 39 modified limits. On the [582](../planning/cache42/README.md#effect-of-inventory-summation), midnight archives remain identical and the maximum inventory deviation is below 3 × 10⁻⁸ kg.

**What gain on a full day?** On the modified 4,197-node network, the [ordered gas column traversal](../transient/c05/colonnes45/README.md#pilot-day) reduces the computation time from **252.09 to 186.34 s** and from **267.78 to 153.08 s** when reversing the test order. The four outputs agree except for time and memory usage. These historical timings cover the integration process.

**Does the control take five minutes on a large network?** Yes, on this [day of 4 197 nodes](../transient/c05/stabilite46/README.md). The benchmark control duration is median **144.51 s with two threads** and **140.95 s with four threads**, with a maximum of 144.97 s across four runs. These durations include reading, initialization from a prepared initial guess, and writing. The 325 observations remain unchanged. The 39 limits of the original network must always be modified. The last transport optimization shortens the fixed-flow tests but extends both comparisons on the day of 1.06 and 8.35 %.

### GasLib-135, recharge and pressure limits

At a reference pressure of 60 bar abs, the network exceeds the `source_3` bound. At 53 bar abs, the [four variants](../transient/b13/pointes/campagne/consigne.md) reach up to 24 hours without any observed nodal overstep. The highest peak draws 2,619 tonnes from the initial inventory. The [four grids with recharge](../transient/b13/pointes/campagne/stock/grilles.md) verify the restitution on this day. A uniform time step of 600 s respects hourly thresholds but misses a flow rate variation at 18:10. With shorter time steps after each slope change, the full calculation takes **6.48 s in median** and passes all checks at the 156 calculated dates. The [replay over seven days](../transient/b13/pointes/campagne/stock/grilles.md#a-continuous-week) takes **37.25 s** per passage. These results assume the isothermal GERG table and 29 branch stations. They exclude the search for setpoints and measure no speed ratio with SIMONE.

On [GasLib-582 with compression](../planning/actif40/README.md), each 48-hour calculation requires between 176 and 187 s for integration and writing, excluding initialization and audit. This partial measurement is insufficient to verify the full control delay.

![Recharge reduces inventory deficit but also reduces available margin under maximum pressure](../../../assets/stock-semaine.svg)

### Adaptive calculation precision and duration

On the benchmark computer, measurements isolate the simulation from the rest of the process.

For a calm day on **GasLib-135**, a simulation target of **5 to 10 s or less** is set. At 300 s per time step, the final series yields **9.60 s in median**, with three out of four runs at 10.065 s. The benchmark process takes 12.01 s in median. A 2 s reference remains an optimization target.

By allowing up to 1,800 s between two time steps with adaptive control, the following durations are obtained on the same network. The 29 stations remain in forced derivation. Each pipe summarizes three passes after heating on two shared conductors.

| Demand increase at noon | Median simulation | Benchmark process | Maximum inventory deviation during common hours |
|---|---:|---:|---:|
| 0.01 % | 1.67 s | 1.99 s | 0.010 kg |
| 1 % | 4.08 s | 4.52 s | 0.819 kg |
| 5 % | 4.72 s | 5.17 s | 2.565 kg |
| 10 % | 8.24 s | 8.88 s | 8.442 kg |

**Why check between hours?** At 10%, the difference between the minimum inventory values observed across all time steps of the fast and full simulations reaches 182 kg. This difference includes sampling dates. To determine an inventory margin, control the trough with a finer time step or a targeted output. [Protocol, durations and errors](../transient/b13/pointes/campagne/README.md) · [Minimum control](../transient/b13/pointes/minima.md).

The [connected reference case of 4,197 nodes](../transient/replication/interconnexion.md) independently verifies a synthetic network without friction. It does not predict the GasLib-4197 runtime.

## Business decisions

- **Select a setpoint.** On [GasLib-582 for 48 h](../planning/actif40/README.md), a temporary pressure increase saves 151 kg of fuel at equal service. Paying 0.02 €/kg more on the two mornings is sufficient to make it more expensive.
- **Interpret an alarm.** On [four simulated losses](../../../testing/surveillance40.md), the backup recipient receives two alarms within the specified time. With [backup inventories](../../../testing/surveillance42/README.md), three out of four losses are localized. A common bias in instruments can still mimic a leak. The [independent indices](../../../testing/surveillance45/README.md) eliminate 16 minutes of false alarms in eight complementary tests. In six failure scenarios, the twelve losses trigger no alarm. The [complementary control](../../../testing/surveillance47/README.md) signals a deviation after 127 s for each. A shared bias can produce this same signal outside of actual loss.
- **Reduce a peak.** On the [regulation benchmark](../transient/manoeuvres40/README.md), a reduction to 5 s enables serving the revised demand. The regulator reaches its limit after the reduction, while the wave reaches it.

### Verify original constraints

The [load ramp-up test](../transient/replication/README.md) now passes 48 out of 48 times. It reproduces up to 2,112 iterations of the same independent small network. On a large interconnected network, a local control command can modify pressures at a distance. On the [4,197-node public network](../transient/c05/echelle40/README.md), the initial starting point exceeds 39 original boundaries. During the first day with modified limits, two nodes drop below the minimum pressure at 4:25. The [adjustment of sources 10 and 11](../transient/c05/pilotage42/README.md) maintains pressures within these limits over the 325 final time steps and reduces the final linepack deviation from +316 tonnes to +2.10 kg. The 39 original boundary deviations remain. The [balance reconstructed from totals](../transient/c05/pilotage42/README.md) now respects the 10⁻⁷ kg threshold at each of the 325 final time steps.

Prior to this control, the modified scenario reached 24 hours in **263 s** of integration on two CPUs. Over 302 final time steps, 114 show subpressures, followed by 98 showing overpressures. The linepack ends 316 t above the opening level. Thus, conforming initial pressures and a good mass balance are insufficient to guarantee service throughout the day.

![Evolution of linepack and number of nodes outside pressure bounds on the modified 4,197 network](../transient/c05/echelle40/journee.svg)

### Check the robustness of forecasts

On [five synthetic series](../../../testing/observation-prevision-r12.md), the conflict detection among sensors reduces the maximum pressure error from 377 to 141 Pa. On the atypical day of the forecast test, the method of this benchmark misses 24 values. An [experimental correction](../../../testing/forecast-d03/variation-odre.md) covers 21 of these, but it worsens the peak error in 9 out of 10 comparisons against public data. The [usage-specific deviations](../../../plans/ecarts-simone.md) clarify the operational consequences of these results.

### Rapid transients and discharges

GazFlow computes the discharge of an isolated tank. The [two air experiments](../transient/e06/cuve/README.md) illustrate the role of heat exchanges. On a [frictionless tube](../transient/e06/detente/amorcage/raffinement-heos.md), increasing the initial pressure degrades certain passage times. On an [nitrogen tube with steel wall](../transient/e06/detente/thermique40/README.md), the mean absolute error over 42 time steps decreases from 0.994 to 0.352 ms. The [two-valve rupture prototype](../transient/e06/rupture40/README.md) remains without measurements on the branched network. The solver rejects these scenarios. On [two pneumatic benches](../transient/e06/ondes45/moteur/README.md), the measured amplitude after two periods is 51 to 56% of its initial value. The simplified isothermal model with friction conserves 69 to 101% on the finest mesh. These low-amplitude tests leave open the question of rupture at high pressure.

An independent [acoustic calculation](../transient/e06/ondes46/README.md) accounting for viscosity and thermal exchanges yields **49 to 58 %**. The period remains too short, and the choice of cycles influences the result. This exploratory calculation pertains to two small air networks with low disturbances.

![Amplitude conserved after two periods, measurements and models](../transient/e06/ondes46/amortissement.svg)

### Establishing the feasibility of a nomination

On the [published nominations](../nominations/README.md), GasLib-40 provides a verified solution. The search remains without a verified point on GasLib-135 and GasLib-582 `mild_618`. This leaves their feasibility open. The [scientific dossier](../../README.md) details the equations, comparisons with measurements, and the [deviations from SIMONE's published curves](../../README.md#comparisons-with-simone).

## History of performance checks

**Performance check of December 20, 2026.** On the [GitHub verification #135](https://github.com/Improba/gazflow/actions/runs/50678457844), Docker tests and validation cases pass. The performance check fails on one of 54 comparisons in each attempt. The operation exceeding the 20% threshold changes between the two runs, with identical calculation sources. The [next verification, #136](https://github.com/Improba/gazflow/actions/runs/50687717130/job/156407552038), passes all 54 comparisons on the same solver. The maximum increase is 2.7%.

<details> <summary> What gains have been measured between versions of GazFlow? </summary>

![On GasLib-135, the median drops from 11.026 to 9.766 seconds and the 95th percentile from 11.487 to 10.072 seconds. The internal target is 2 seconds.](../../../assets/temps-gaslib135.svg)

On GasLib-135, during the first campaign, reusing pipe calculations reduces the median duration from **11.026 to 9.766 s** for 24 h simulated, representing a decrease of **11.4%** at identical outputs. None of the 20 trials in the new version falls below 2 s. All 29 stations are under forced derivation. The graph compares **two versions of GazFlow**. A timing measurement of SIMONE under the same conditions is missing to enable a direct speed comparison.

During a [second campaign](../benchmarks/d14-full-networks/residus-compacts-mesures.md), the solver avoids rewriting derivatives during Newton step search. On the same day, the median duration drops from **10.666 to 10.134 s**. The new solver is faster in 15 out of 20 pairs. The shared node load varies between campaigns. Comparisons between versions should be made within each campaign.

</details>
