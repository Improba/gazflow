# GasLib-582, demand peaks and the regulator opens

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**At the 6 h peak, the three choices announced at midnight remain the best among both programs. With the same daily demand but a peak at 9 h, both programs fall outside the required grid.** The second case does not allow validation of an economic choice.

This report preserves the results from the engine of this campaign. The [next control](../bilan52/README.md) replays the four realizations with the same initial states and a compensated sum. It distinguishes mass threshold crossing from rejection due to grid constraints.

## A, the decision withstands the finer grid

The [realization at 150 s](rapport.json) delivers an additional 20,231.25 kg in J2 compared to the 4,028.55 kg forecasted at 300 s. Both programs deliver the same quantities per outlet and per hour. Their inventories at 48 h satisfy mass and energy balances. No mode change appears at common instants with the reference at 300 s.

| Increase between 3 and 9 h | Nominal and minimax choices | Advantage achieved over the other plan |
|---|---|---:|
| 0 €/kg | Increase as yesterday | 37.74 € |
| 0.02 €/kg | Maintenance | 2.81 € |
| 0.018616 €/kg | Maintenance | 0.00566 € |

The largest balance error of the solver reaches **9.794 × 10⁻⁸ kg** on J2 with the price increase. The independent differential calculation yields 9.697 × 10⁻⁸ kg. The margin above the 10⁻⁷ kg threshold remains small.

The ranking remains fragile near the threshold. For A, the switch margin increases from 0,01861565 €/kg in forecast to 0,01861321 €/kg in realization. **A retrospective calculation** at +0.018614 €/kg, within the announced band but distinct from the three tariffs set prior to realization, provides a counterexample. The forecast selects an increase with an advantage of 0.003345 €. The reference prefers maintaining 0.001608 €. The [test](test_preuves.py) checks signs based on purchases and inventory. These deviations exceed the accounting floor of 0.000104 € without ensuring hydraulic precision of this order.

### The error increases at peak.

Over the [288 common dates](suivi.json), the absolute average error of `sink_122` withdrawal is 0.188 kg/s, compared to 0.265 with the last received measurement and 0.281 with the reconstructed previous day. At 6 a.m., the last measurement performs better with an error of 1.003 kg/s compared to 1.25 for the forecast.

| Inventory error J2 (kg) | Forecast average | Average persistence from midnight | Average reconstructed previous day | Forecast maximum |
|---|---:|---:|---:|---:|
| Maintenance | 245.60 | 1 251.41 | 1 093.54 | 1 537.58 |
| Rise | 245.61 | 817.34 | 589.56 | 1 531.39 |

The two forecast maxima occur at 6:10 a.m. With the increase, the fixed inventory at midnight has a slightly smaller maximum error of 1,530.62 kg. The correct economic ranking at the three prices coexists with these state errors.

## B, the late peak forces two mode changes

The [grid log](grille.json) records the first full opening of `controlValve_6` around 8:13:52 a.m. in both realizations. The regulator recovers its setpoint at 11:13:52 a.m. with the increase and five minutes later with maintenance. These are the first dates published in the new modes. The exact physical time of the switch remains unknown.

Each realization ends J2 with **578 accepted steps and two rejected attempts**, instead of 576 steps without rejection. The [step check](../../../../../back/crates/gazflow-core/src/transient/step_control.rs) resumes the interval during a mode change. The logs show no reduction for Newton non-convergence. Increasing the step size to 75 s would be incompatible with the initial inverse Courant floor of 81.901 s on `pipe_275[1]`.

The first delayed time step occurs at 116 031.899 s from the start of J1 instead of 116 100 s. The [strict reader](controle50.py) stops. It misses 34 expected dates for hold and 36 for increase. Both trajectories are recalibrated at 9 a.m., then at noon.

### The balance also fails on real durations.

The [complementary diagnosis](diagnostic.json) retains the rejection. It checks each accepted step on its effective duration. For hold, the deviation from the reference mode is 49 out of 29 common dates; for increase, 28. The three balance controls remain distinct.

| Mass defect on J2 (kg) | Maintenance | Rise |
|---|---:|---:|
| Solver accumulation | **1.00727 × 10⁻⁷** | 9.95180 × 10⁻⁸ |
| Sum of defects at step | **1.00727 × 10⁻⁷** | 9.95180 × 10⁻⁸ |
| Independent differential balance | 9.97024 × 10⁻⁸ | 9.84732 × 10⁻⁸ |

The first two values of hold exceed the 10⁻⁷ kg threshold. The balance over 48 h remains below the threshold for both programs. The different clocks prevent the simultaneous step comparison required by the protocol. With flow rates at step end distributed proportionally to their overlap with each hour, the delivery deviation per outlet and per hour peaks at 1.16 × 10⁻¹⁰ kg. Daily differences are zero. Each program delivers an additional 20 228.987 kg. The unequal durations alter the quadrature relative to A.

On the 271 common dates between hold and its forecast, the inventory error reaches 8 480.78 kg at 9:30 a.m. On the 270 common dates between increase and its forecast, it reaches 8 394.66 kg at the same time. At 9 a.m., the demand error reaches 5.25 kg/s.

As a retrospective diagnosis, the net cost difference between hold and increase amounts to +37.63 € at fixed prices, −2.99 € with a surcharge of 0.02 €/kg, and −0.1766 € with a surcharge of 0.018616 €/kg. The signs follow the three forecast choices. **No gain or regret is validated for B.**

## A change in reference shifts the error to midnight.

The [report A](rapport.json) recovers the 49F measurements to the byte. Measured pressures are those of the operational regulators and the drawdown follows its setpoint. The F forecasts have thus been reused. Refined, the reference inventory at midnight is reduced by 7.69 kg. It alone explains the transition from an absolute error of 10.48 kg to 2.78 kg. The estimator quality has not changed.

| Error at midnight | Inventory (kg) | Maximum hidden pressure (Pa) | Maximum inlet flow rate (kg/s) | Maximum outlet flow rate (kg/s) |
|---|---:|---:|---:|---:|
| Nominal persistence of 21 h | 1 062.32 | 9 756.43 | 0.62897 | 0.62887 |
| Estimated state persistence at 21 h | 1 360.76 | 9 756.43 | 0.39460 | 0.39460 |
| Enriched restart, reference at 150 s | 2.78 | 36.02 | 0.00330 | 0.00324 |
| Same restart, reference at 300 s | 10.48 | 36.02 | 0.00118 | 0.00118 |

The maxima refer to absolute errors of 566 unmeasured pressures, 586 inlet flow rates, and 278 outlet flow rates in pipes. The restart remains better than both persistences for inventory and pressure. Four accuracy limits of 42 are exceeded.

## The integrated solver reproduces the benchmarks at 300 s

The examples of [E](../replan49/rapport_e.json) and [F](../replan49/rapport_f.json) respectively recover the inputs of C and D. The integrated solver uses the tolerances from these tests, with 2 × 10⁻¹³ on the relative residual and 10⁻¹⁴ on continuity. The [manifest](provenance.json) distinguishes the executed source from the experimental correction of 49. Benchmarks C and D remain the references for the operating modes.

The [journal comparison](comparaison.json) recovers the **2,160 time steps** of the ten distinct simulations of E and F to the byte. The choices, measurements, and archives are identical. The reports coincide outside of duration. The largest absolute error of the solver at 48 h remains 3.651 × 10⁻⁸ kg. Comparison with tests C and D reveals no change in operating mode. This identity applies to these trajectories and these options.

## Two-grid experience

The [campaign 49](../replan49/README.md) used the same time mesh to generate simulated measurements and to forecast J2. Here, branches start from the same archive at 18 h. The reference shifts to **150 s** and the forecasts remain at **300 s**. Both maintain one cell per pipe, with Gaz H at 288.15 K and GERG-2008 direct. This refinement changes the temporal discretization, without providing an independent physical model.

On the designation `cold_3104`, regulator 21 drops from 48 to 47.9025 bar absolute between 21 h and midnight, while regulator 18 increases from 61 to 61.02 bar. The excess demand at `sink_122` reaches 0.25 kg/s at 21 h after a three-hour ramp. The calculation at midnight receives both pressures and the withdrawal data from 22 h and 23 h, corrupted at 22 h 30 and 23 h 55. The midnight measurement arrives at 0 h 05. The [filter](mesures50.py) removes this discrepancy.

Two simulations return to nominal pressures at 3 h, then `hold` maintains 48 bar at regulator 21 and `quarter` repeats the previous day's run. The latter reaches 48.25 bar at 6 h, holds steady until 9 h, then returns to 48 bar at noon. Both forecasts extend the estimated surplus until 3 h, then gradually cancel it starting at 6 h. Station 5 draws 64 kg/s. Source 28 at 83.9 bar covers fuel demand and linepack movements.

### Two demand requests with the same integral

The two demand profiles were fixed prior to the realizations. The [first](protocole.json) isolates the mesh change with respect to 49. The [second](protocole_b.json) transfers 5 kg/s from the setpoint at 6 h to that at 9 h. Between the points, the withdrawal varies linearly.

| Surplus at `sink_122` (kg/s) | Midnight | 3 h | 6 h | 9 h | Noon | 24 h |
|---|---:|---:|---:|---:|---:|---:|
| Common forecast | 0.251 | 0.251 | 0 | 0 | 0 | 0 |
| A, peak at 6 h | 0.25 | 0.25 | 1.25 | 0.25 | 0 | 0 |
| B, peak at 9 h | 0.25 | 0.25 | −3.75 | 5.25 | 0 | 0 |

The continuous integral of the supplement of J2 amounts to 20,250 kg in both runs. The balances use the flow rate at the end of the Euler implicit time step. For affine ramps with constant time steps, the quadrature difference equals half the time step multiplied by the difference between the last and first flow rates. For reference demands with constant steps, this yields −18.75 kg at 150 s and −37.50 kg at 300 s. Comparing the integrated surpluses by each solver thus includes a temporal convention difference.

### Midnight choice

The [ranking](choix50.py) only reads the two forecasts. The fictitious base price is 0.50 €/kg for purchases and linepack. Only purchases between 3 h and 9 h may incur additional surcharges. At equal service, the cost difference excluding surcharges is that of the fuel valued at the base price, up to balance discrepancy. The [check](controle50.py) independently verifies the deviation on purchases and linepack. Operating costs are zero.

The third tariff adopts the projected threshold of 49F, rounded to the millionth of an euro per kilogram. This is a targeted sensitivity test. For each increment, the minimax calculation also compares the worst regrets within the ±0.002 €/kg band, capped at zero. Regret is defined as the overcost relative to the best performance among the two programs. The two realizations of each scenario share the simulated real state at midnight. Forecasts use the estimated state. Profiles are known to the benchmark designer and are not accessible to the classification process.

### Checks and limits

Each log is read on its native grid. The C12 reader checks the active network, the station, all 278 pipes and all 129 outlets. Every integral accounts for the time-step change at 18 h. Each delivery setpoint must be met within 10⁻⁸ kg/s, and the hourly difference between plans at each outlet must stay within 10⁻⁶ kg. Over J1, J2 and 48 h, the external balance is limited to 10⁻⁴ kg. The solver's cumulative balance defect, the sum of the step defects, and the independent defect calculated from density changes are each limited to 10⁻⁷ kg in absolute value. At 48 h, the initial linepack must still be restored in mass and gross-calorific-value energy, at the resolution of the reported total, within the 1 kg band and with a maximum relative difference of 10⁻⁸ between plans.

For A, the [tracking](suivi50.py) compares the inventory, hidden pressures, flow rates, and withdrawal against the 288 common end-of-step points of J2. It also compares the fixed midnight state, the previous day reconstructed using only information available at midnight, and for withdrawal, the last received reading. The maximum pressure is taken over 566 nodes at each instant. Comparisons at these times do not cover extrema between two observations.

These tests remain synthetic, covering one nomination and two commands. They neither measure the relative error against field data, nor the optimality of a general plan, nor the deviation from SIMONE.

[Reproduction](reproduction.md) · [Provenance](provenance.json) · [Benchmark Tests](test_scenarios.py) · [Results Tests](test_preuves.py)
