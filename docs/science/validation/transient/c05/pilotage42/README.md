# R08 · Anticipated supply control on GasLib-4197 modified

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

On the **modified** network, the controller completes the 24 h with **0 of 325 step endpoints outside the study pressure bounds**. The reference had 212 out of 302. Final linepack is **+2.102 kg** from its initial value, compared with +316 224 kg. The final internal balance is +8.118 × 10⁻⁸ kg. All 38 original pressure caps and the lower bound for regulator 1 remain violated at each of the 325 step endpoints.

| Full day operation | Accepted steps / rejections | Step ends without pressure study | Final internal defect (kg) | Inventory variation at 24 h (kg) | Integration time (s) |
| --- | ---: | ---: | ---: | ---: | ---: |
| [Reference](../echelle40/resultats.json) | 302 / 10 | 212 | +7.514 × 10⁻⁸ | +316 224.429 | 263.06 |
| A · Compensation to the east | 386 / 62 | 178 | +1.417 × 10⁻⁷ | +178 598.847 | 619.66 |
| B · Western supply and piloted pressure | 325 / 20 | 0 | +7.072 × 10⁻⁸ | −46 546.915 | 356.53 |
| Control with correction at 24 h | 325 / 20 | 0 | +8.118 × 10⁻⁸ | +2.102 | 409.59 |

![Comparison of inventories and pressures over the day](comparaison.svg)

[Results of the four calculations](resultats.json) · [Observations from continuous replay](journee.json)

These four metrics and the performance replay precede the correction of the linepack summation. To recover the exact initial values of the final control, use revision `0f47d54`. The section [Published Inventory](#inventory-published) provides the checks to perform on the current version.

## Computation domain

We restart from the [scale point 40](../echelle40/README.md) on 4,197 nodes, 4,466 links, and 4,292 cells, with designation `hot_2476`. The C05 suction profile remains unchanged, modulated by ±10% with linear interpolation between hourly values. The 32 injection outlets retain their flow rates. The gas, initial conditions, regulators, and stations remain unchanged. The solver still uses TR-BDF2 with time steps of up to 300 s and a reduction to 256 parcels per pipe.

The only new commands are deviations from initial supply values for sources 1, 2, 7, and 10 in kg/s and the initial pressure of source 11 in Pa. The four flow rates are initially 33.5993, 31.4761, 4.5944, and 0 kg/s. The initial pressure of source 11 is 56.01325 bar absolute. The source flow rate results from calculation. Each command file contains 24 hourly lines from 1 to 24 h. The deviations are zero at 0 h and are linearly interpolated between scheduled points. These experimental profiles change the input nominations.

## Original limits and thresholds

The [limits manifest](../echelle40/bornes.json) remains unchanged. Initially, 38 pressure ceilings published and the minimum flow rate of regulator 1 are violated. The observed decisions and directions deviate from the first CDF choice in 85 groups out of 413. The strict case is excluded for this nomination. The control of [cuts and nominations](../echelle40/README.md#strict-data-reading) remains applicable.

The transient verdict reuses the [reader C05](../echelle40/audit.py). The calculation must reach 86,400 s and the 24 hourly milestones, with a final internal balance defect of absolute value no greater than 10⁻⁷ kg. Pressure control uses a tolerance of 1 Pa on nodal bounds and pipe ceiling values at each accepted time step end. The physical inventory variation is tracked separately, without modifying the balance criterion. For the signed flow rate of regulator 1, the comparison tolerance is 10⁻⁸ kg/s.

## Search for setpoints

The [first trial](commandes-a.json) distributes the expected variation of withdrawals, from a peak of 41.546 kg/s at initial density, proportionally to the three imposed positive flows. The pressure of source 11 remains fixed. The maximum inventory deficit decreases from 556.249 t to 267.125 t. However, two zones have opposing demands. At 7 a.m., pressure exceeds the study ceiling by approximately 0.491 bar at `sink_677` and drops below the minimum of 0.339 bar at `sink_309`. The final internal balance of +1.4174 × 10⁻⁷ kg also exceeds the tolerance. This setting is rejected.

The [second trial](commandes-b.json) targets the western zone by activating source 10, initially inactive. Source 11 is used to suppress afternoon pressure rises. Sources 1, 2, and 7 maintain their initial flows. The [pre-selection calculation](prevoir.py) employs three responses around the initial point, at the withdrawal profile and at two unitary hourly impulses on sources 10 and 11. It locks the operating modes of the components, distributes the storage of each pipe equally between its ends, approximates the pressure loss slope with an exponent of 1.96, and increases the gas mass capacity by 12% at 50 bar with a pressure-proportional correction. The coefficients are research assumptions.

The linear program penalizes the amplitude and second-order differences of the controls. It targets a margin of 0.20 bar after three hours on eleven outputs near a limit and anticipates a deficit of 20 t at the due date on this simplified model. The proposed western supply is then increased by 14 % to account for discrepancies between the simplified calculation and the A-test around the minimum pressure. The pressure setpoint is raised by 5 200, 10 400 and 15 600 Pa at the last three due dates to reduce the anticipated deficit. The hydraulic audit thresholds remain unchanged. This preselection neither demonstrates optimality nor feasibility.

The flow rate of source 10 reaches 23.318 kg/s at 6 h and then returns to zero at 14 h. Its activation and the hourly setpoints for source 11 assume availabilities that are not established for these facilities. The results describe a study scenario adjusted on a known day. During this campaign, regulatory decisions, initial guesses, and adjusted limits had not been tested on a reserved nomination. The [subsequent control on three nominations](../nomination50/README.md) shows that each transfer requires a new feasibility check.

## Inventory regulation at 24 h

Test B ends within the study bounds, with a final deficit of 46.547 t. To adjust the last setpoint, the accepted state at 23 h is restarted five times. The pressure variation of source 11 at 24 h is sought to cancel the difference between the calculated inventory and the initial value of 34,323,546.344569 kg. The first trial raises the setpoint by 10,000 Pa. The secant method then uses the two most recent inventory deviations. The search stops when the deviation is less than 10⁻⁴ kg or after six trials. It also terminates if a rejection, zero slope, or proposed correction exceeding 3 bar in absolute value is encountered. These criteria serve solely to select a control action.

The five restarts last a total of 128.99 s. The last one proposes an increase of +34,640.587679 Pa relative to the terminal setpoint B. The [selected record](commandes.json) exactly preserves the first 23 setpoints and the flow rates of B. The terminal pressure at source 11 reaches 55.956916 bar absolute. The initial pressure and compositions are not imposed at arrival. Therefore, restoring the total mass does not guarantee a cyclic operating regime.

## Continuous replay and residual deviations

The replay continuously recovers exactly the 312 observations of B up to 23 h. It ends **2.102076 kg** above the initial inventory, corresponding to 6.12 × 10⁻⁸ of the initial inventory. The last isolated restart estimated a deficit of 0.000006 kg. This difference is likely attributable to time step sizes. The replay restarts with a proposed step of 300 s, without a prior duration. The [time step controller](../../../../../../back/crates/gazflow-core/src/transient/step_control.rs) of the replay retains the previous duration of 114.891 s and caps growth at a factor of two. The next step from 23 h indeed lasts 229.782 s. The last hour contains 13 accepted steps. The contribution of each restart effect has not been isolated. The 2.102 kg measured over the full day is valid.

The inventory decreases from 169.965 t at 38,100 s and exceeds the initial inventory by 13.834 t at 67,448.15 s. The flow rate of regulator 1 remains between −0.027112 and −0.020804 kg/s, within the study limits and below its published minimum of zero. The outlet pressure at 309 drops to approximately 50.284 bar absolute, reaching a minimum of 50.01325 bar. Outlet 677 reaches 52.9962 bar, approaching the study ceiling of 53 bar. These controls apply to accepted time steps. They do not cover intermediate states, all flow rate limits, or individual transient operations.

The largest internal balance defect per step amounts to 8.37 × 10⁻⁹ kg. Reconstruction based on the published inventory, initial inventory, and cumulative exchanges yields a final discrepancy of **−1.360 × 10⁻⁷ kg**. It exceeds 10⁻⁷ kg in absolute value at 77 end-of-step instances, with a peak of 2.199 × 10⁻⁷ kg at 28,200 s. As for the reference case, the comparison at threshold C05 focuses on the final cumulative internal balance. The reconstruction of published values surpasses this threshold even at the end-of-step point.

The [sum of step defects](../../../../../../back/crates/gazflow-core/src/transient/study.rs) uses the mass variations computed at each step and the exchanges from the same step. The compensated sum of the 325 published defects yields +8,117542266 × 10⁻⁸ kg. The second method subtracts two inventories of approximately 34.3 million kg and accumulates the exchanges. At this scale, two consecutive binary values in double precision are spaced by approximately 7.45 × 10⁻⁹ kg. The final recomposed defect represents about 18 of these intervals. Thus, it cannot be explained solely by the final rounding of a value. The compensated summation of the three totals does not recover the information lost during their computation. The trace confirms the internal criterion but does not allow independent verification of mass conservation at 10⁻⁷ kg using only the totals.

The replay performs 670 implicit stages. The maximum resident memory usage of the process reaches 349,996 Kio, measured on Linux by `VmHWM`. The timing values are isolated measurements under a shared CPU quota, excluding compilation, steady-state operation, and tuning. Load variability precludes interpreting time deviations as an intrinsic cost of control commands.

## Calculation reproduction

Start from the [steady-state replay](../echelle40/README.md#reproduction) and preserve variables `DAT`, `OUT` and the file `$OUT/amorce-intermediaire.json`. From the root of the repository, launch the tests within the backend container under quota. The published commands are sufficient for replay. The permanent operation command file and bounds remain those of the reference case.

```sh
docker compose run --rm --no-deps -T -v "$OUT:/preuve" back bash -c '
  set -eu
  cargo test --locked -p gazflow-io --example echelle40
  cargo clippy --locked -p gazflow-io --example echelle40 --no-deps -- -D warnings
  cargo build --locked --release -p gazflow-io --example echelle40
  bin=target/release/examples/echelle40
  c=/app/docs/science/validation/transient/c05
  ref=$c/echelle40
  for variant in "-a" "-b" ""; do
    options=()
    if [ "$variant" = "-b" ]; then options=(ajuster); fi
    "$bin" "$ref/commandes.json" /preuve/amorce-intermediaire.json \
      "/preuve/pilotage$variant.json" "$ref/bornes.json" jour \
      "$c/pilotage42/commandes$variant.json" "${options[@]}"
  done
'
```

The command with no argument after `jour` remains that of the reference. The option `ajuster` adds to the full calculation output the tests from the last hour. None of these tests replaces the continuous trajectory of the file. To read the outputs and verify the graph, launch the following commands.

```sh
p=docs/science/validation/transient/c05/pilotage42
for variant in "-a" "-b" ""; do
  python3 -B "$p/bilan.py" --stock-compense "$DAT" "$OUT/pilotage$variant.json" \
    "$p/commandes$variant.json" > "$OUT/bilan$variant.json"
done
python3 -B "$p/bilan.py" --stock-compense "$DAT" "$OUT/pilotage.json" "$p/commandes.json" --verdict
python3 -B -m unittest discover -s "$p" -v
python3 -B "$p/figure.py" > "$OUT/comparaison.svg"
cmp "$p/comparaison.svg" "$OUT/comparaison.svg"
```

With `--verdict`, the code 2 issues a rejection for coverage, internal balance, or study pressure. The verdict does not address the exact inventory return nor compliance with original data. The [published observations](journee.json) include all end-of-step observations from operation but omit the auxiliary list of the fifteen closest margins.

To reconstruct the selection B as well, the optional script uses NumPy 2.4.3 and SciPy 1.17.1. We have recovered the 24 commands from the checklist starting from the steady-state replay. SciPy passes the thread limitation option to the HiGHS solver, issuing a warning.

```sh
OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 python3 -B "$p/prevoir.py" \
  "$DAT" "$OUT/rejeu.json" > "$OUT/proposition.json"
```

## Second measurement of the day

After the [reuse of the mixture factorization](../lu42/README.md), the same operation was replayed without modifying the commands, the requested steps, the bounds, or the compilation profile. The integration time goes from **409.59 s to 356.91 s**. Its duration decreases by 12.9 % for this pair. The maximum resident memory indicated by the process goes from 341.8 to 341.4 Mio. These two consecutive executions on a shared computer are insufficient to attribute the duration variation solely to optimization.

The 325 observations and the steady-state result remain identical after JSON reading, including the rankings of pressures closest to the limits. The comparison covers all outputs of the example. It does not provide access to each intermediate Newton state. The [comparator](comparer_jour.py) sorts the keys, neutralizes the two durations and the peak memory, compares the results, and then verifies the fingerprint of the [control replay](rejeu-lu.json). To control the output of revision `0f47d54` on the same environment, launch from the root directory

```sh
python3 -B "$p/comparer_jour.py" "$OUT/pilotage.json"
```

## Inventory published

Can a reader verify conservation from the exported values alone? On the final control, it now detects a defect below 10⁻⁷ kg at each of the **325 step ends**. The 39 original limit violations are preserved. This result pertains to mass balance in a simulation.

![Differences before and after correction of inventory sums](stocks.svg)

| Mass balance in kg | Old sum | Compensated sum |
| --- | ---: | ---: |
| External defect at 24 h | −1.360 × 10⁻⁷ | +8.011 × 10⁻⁸ |
| Absolute maximum over step ends | 2.199 × 10⁻⁷ | 8.500 × 10⁻⁸ |
| Step ends above 10⁻⁷ kg | 77 | 0 |
| Internal defect at 24 h | +8.118 × 10⁻⁸ | +8.118 × 10⁻⁸ |

Small addition errors had accumulated in the two sums of 4,292 masses. The engine now applies [compensated summation](../../../../model/07-numerics.md) at the start and at each step. The [check](stocks.py) converts binary numbers read from JSON into exact fractions. It subtracts the initial inventory from the instantaneous inventory and then subtracts the cumulative net mass input. The check focuses on the arithmetic of delivered values. The flows originate from the same engine. There is neither independent physical measurement nor a change in threshold C05.

The [control file](stocks.json) specifies the 326 inventories, inclusive of the starting point. The comparator replaces these inventories with their previous values and requires recovering the historical fingerprint of all other outputs after neutralizing the two time durations and memory. It then verifies the fingerprint of the corrected replay. Recorded pressures, flow rates, and internal balances are consistent. The 24-hour run took 252.94 s in this isolated execution on two CPUs shared among nodes. The variation compared to previous timings does not allow measuring the cost of summation.

On the current version, execute the replay commands with `--stock-compense` as indicated above. Without this option, the reader demands the historical starting value. A difference of just one bit invalidates the starting control in the selected version. Complete the daily control using the following commands.

```sh
python3 -B "$p/stocks.py" "$OUT/pilotage.json"
python3 -B "$p/figure_stocks.py" > "$OUT/stocks.svg"
cmp "$p/stocks.svg" "$OUT/stocks.svg"
```
