# GasLib-582, reschedule for midnight with late measurements

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**Historical campaign on `4183e1a`.** This page preserves the rejections and test results of the copies. For the current engine, see the [refinement rule](../newton50/README.md) and the [time-step distinct replay](../replan50/README.md). Do not reapply the historical correction to the current engine.

**On this simulated day, pressure increase saves €37.74 at fixed prices. With a morning surcharge of €0.02/kg, maintaining 48 bar saves €2.81.** To validate both forecasts and actuals against an unexpected demand of 20,212.50 kg on day J2, we tested a [Newton experimental refinement](newton.patch) applied to a copy of the engine. The rejections obtained with the unchanged engine remain published.

The correct decision hides a state error. At midnight, the replay at a pressure diverges from the reference inventory of 1,840 kg. Two pressures and a drawdown bring the deviation down to 10.48 kg in this case and to 65.29 kg in a second trial.

## One demand and two poorly known setpoints

The extended test [replan42](../replan42/README.md) on the public nomination `cold_3104`. Station 5 draws 64 kg/s. Source 28 at 83.9 bar absolute covers the fuel and linepack movements. The same GERG-2008 direct engine simulates the reference and forecasts using natural gas at 288.15 K. A fixed time step of 300 s reuses mesh C12. Both simulations retain one cell per pipe. Errors originate from inputs and estimated states. Additional demand, controls, measurements, and tariffs are fictitious.

**The last exact archive date is 18 h.** Previously, the regulator 21 increases from 48 to 48.25 bar between 3 and 6 h, remains at this level until 9 h, and then returns to 48 bar at noon. The reference scenario adds to `sink_122` a ramp of 0 to 0.25 kg/s between 18 and 21 h, then maintains this surplus until 3 h of J2. The estimator retains its initial designation. At 21 h, its inventory is therefore already uncertain.

From 21 h to midnight, the pressures of regulators 21 and 18 evolve linearly from 48 and 61 bar to 47.9025 and 61.02 bar. The estimator ignores the second variation and adjusts only the first based on the downstream pressure `innode_416`. The readings at 22 h and 23 h arrive at 22 h 30 and 23 h 55, corrupted by noise of +20 and −40 Pa. The midnight reading would arrive at 0 h 05. The [filter](mesures.py) rejects this deviation before transmission. A change in this value does not affect the received data.

## Pressure improves; linepack error worsens.

The pressure re-estimation adjusts a known ramp via least squares and rounds the setpoint to the nearest kilopascal. It obtains 4,790,214 Pa then 4,790,000 Pa. The maximum residual of 126.67 Pa exceeds the 100 Pa threshold of replan42. The exploratory benchmark allows 200 Pa before simulation and retains the historical rejection in its report. By shifting the second reception to midnight plus one second, the Rust program rejects the estimation prior to any output.

At time 21 h, the linepack error is already 297.25 kg. From time 21 h to midnight, the reference simulated linepack **increases by 1 367.26 kg**. The pressure-based model predicts a decrease of 770.35 kg.

| Absolute error at midnight. | Persistence of the nominal state at time 21 h | Persistence of the real simulated state at time 21 h | Pressure re-estimation. |
|---|---:|---:|---:|
| Inventory (kg) | 1 070.01 | 1 367.26 | 1 840.36 |
| Maximum over 567 hidden pressures (Pa) | 9 756.43 | 9 756.43 | 2 171.02 |
| Maximum over 586 inlet flow rates (kg/s) | 0.62684 | 0.39438 | 0.62684 |
| Maximum over 278 outlet flow rates (kg/s) | 0.62684 | 0.39438 | 0.62684 |

The first column preserves the nominal state predicted at 21 h from the archive at 18 h. The second column assumes a backup at 21 h that is not accessible to the estimator. All four accuracy thresholds of replan42 are exceeded. The difference between the inlet flow rate errors of the first and last columns is less than 10⁻¹² kg/s.

## Two pressures and the suction improve the restart

After observing this failure, we established a [complementary protocol](protocole_b.json) before two new rejections of six hours. The first restarts the known reference. The second inverts the disturbances. The requested flow rate at `sink_122` is below the nominal value of 0.15 kg/s at 21 h and 0.25 kg/s at midnight. Both pressures reach 48.065 and 60.9855 bar.

At the same acquisition and reception times, the calculation also receives the downstream pressure `innode_382` and the suction from `sink_122`, with errors of +30 and −20 Pa and +0.005 and −0.003 kg/s, respectively. It retains both pressure adjustments without rounding and requires a maximum residual of 100 Pa. It applies the average of the measured surplus starting at 21 h, after a ramp from 18 h. Thus, it does not detect the additional drop in the second case. The maximum pressure residual is 32 Pa in both cases.

| Error at midnight | First case | Inverted disturbance |
|---|---:|---:|
| Inventory with nominal persistence of 21 h (kg) | 1 070.01 | 742.20 |
| Inventory with enriched restart (kg) | **10.48** | **65.29** |
| Maximum over 566 hidden pressures, persistence (Pa) | 9 756.43 | 6 504.27 |
| Maximum over the same pressures, enriched restart (Pa) | **36.02** | **110.39** |
| Maximum over inlet flow rates, enriched restart (kg/s) | 0.00118 | 0.04903 |
| Maximum over outlet flow rates of pipes, enriched restart (kg/s) | 0.00118 | 0.04720 |

The [two restarts](rapport_b.json) pass the J1 balances. They improve the inventory and pressure compared to the nominal persistence and to their own reconstructed state at 21 h. They remain above the replan42 accuracy thresholds. The addition of sensors and removal of rounding are tested together. These two cases do not allow isolating their individual contributions.

## Decision of J2

Within a pair, the plans share the same state at midnight and bring both pressures to 48 and 61 bar at 3 a.m. Thereafter, `hold` maintains these values. `quarter` repeats the previous day's morning rise only on regulator 21. Both forecasts preserve the public withdrawals. The [ranking](choix.py) opens only the two forecast journals. During each complete campaign, its fingerprint is recorded before the two realizations. D and F reuse previously calculated realizations. Each starts from the same simulated reference state at midnight, inaccessible to the estimation process. In this reference, the surplus reaches 1.25 kg/s at 6 a.m., drops to 0.25 kg/s at 9 a.m., and vanishes at noon, by linear interpolation. The scenarios are written in advance in the [protocol](protocole.json) and the benchmark. This separation of inputs verifies the causality of the calculation, without constituting a blind trial.

The cost of J2 values purchases and inventory variation at 0.50 €/kg. Only purchases between times 3 and 9 h may incur a possible surcharge. At equal service, the cost difference excluding surcharge equals the fuel cost multiplied by 0.50, up to balance discrepancy. This identity is used. The [check](controle.py) recalculates the amounts from purchases and inventory. Maneuvering costs are zero.

Regret is the excess cost relative to the best of the two plans. For each announced surcharge, a band of ±0.002 €/kg is also examined, bounded by zero. The cost difference being linear, its minimum and maximum are attained at the endpoints. The minimax rule selects the plan whose worst regret is smallest. A plan dominates if its cost is below both endpoints, beyond numerical tolerance. This calculation concerns price uncertainty only.

## Three rejections with unchanged solver

The two realizations deliver 32,973,921.828 kg in J2. The supplement of 20,212.50 kg is computed by Euler at the end of each step, amounting to 37.50 kg less than the continuous integral of the ramp. Over 48 hours, both integrals amount to 24,300 kg. The flow rate differences between plans are zero at each step and at each hour within each pair. The nominally minimal pressure margin amounts to 31,325 Pa at source 28.

| Solver failure signature at 48 h (kg) | Planned maintenance | Planned increase | Realized maintenance | Increase achieved |
|---|---:|---:|---:|---:|
| [First attempt](rapport.json) | **2.378 × 10⁻⁷** | **1.375 × 10⁻⁷** | **1.092 × 10⁻⁷** | 8.784 × 10⁻⁸ |
| [C, Newton tightened](rapport_c.json) | **2.099 × 10⁻⁷** | 9.149 × 10⁻⁸ | 8.124 × 10⁻⁸ | 6.165 × 10⁻⁸ |
| [D, enriched estimation](rapport_d.json) | **1.368 × 10⁻⁷** | 9.598 × 10⁻⁸ | Restart of C | Restart of C |

Exceedances of 10⁻⁷ kg are in bold. The intended convergence also fails for J2 alone, with 1.616 × 10⁻⁷ kg in the first two calculations and 1.092 × 10⁻⁷ kg in D. The sums of defects per time step and independent differential balances confirm the rejections. The contribution of the two external balance defects of J2 to the cost deviation realized in the first trial is bounded by 6.37 × 10⁻⁸ €. This bound does not cover the hydraulic error.

C performs seven calculations. The two tolerances of 10⁻¹² are reduced to 2 × 10⁻¹³ for the relative residual and 10⁻¹⁴ for continuity. Both realizations become acceptable. The increase consumes 75.484 kg less fuel. The predictive decision remains rejected.

### Why the defect persists

The [independent decimal calculation](diagnostic.json) separates on J2 the cells (+1.613 × 10⁻⁷ kg) and nodes (−1.229 × 10⁻⁹ kg). The difference between the solver's cumulative value and the sum of its step-by-step defects is only 5.36 × 10⁻²³ kg in absolute value. The pipe `pipe_1` alone contributes +8.928 × 10⁻⁸ kg. Over 144 afternoons steps, 143 solver defects are positive.

During the last 36 steps, no published pipe density varies. At the final step, `pipe_1` maintains an inlet flow of −2.300 × 10⁻¹² kg/s with zero outlet flow. Divided by the [continuity scale](../../../../../back/crates/gazflow-core/src/transient/pipe.rs) of 24,633 kg/s, the residual is 9.34 × 10⁻¹⁷, below the tolerance of 10⁻¹⁴. It remains within the rounding margin of 4.38 × 10⁻¹¹ kg/s that the [solver check](../../../../../back/crates/gazflow-core/src/assembly/system.rs) subtracts before verifying the reported residual against dynamic terms. Local acceptable and similarly signed deviations thus accumulate over time.

## Revise the forecast after a better restart

The [variant D](rapport_d.json) recalculates the midnight state using enriched observations from B and tolerances from C. Both new forecasts maintain the estimated surplus of 0.251 kg/s until 3 h, then bring it down to zero at 6 h. They predict an additional 4,028.55 kg in J2. The demand error decreases from 20,212.50 to 16,183.95 kg. The forecasted linepack of 1,059.54 kg approaches the actual value of 1,070.01 kg. In contrast, the single-pressure forecast predicted a recovery of 770.35 kg.

The two realizations are those of C, already known. This retrospective comparison measures the sensitivity of the forecast and ranking to the estimator change. It adds no independent realization. For each tariff, the provisional choice remains that of C.

## E, a Newton correction reserved for the test copy

The [experimental correction](newton.patch) allows refinement already available for implicit passive steps near machine precision. Here it applies to steps involving active components and to the exact pair of tolerances from C. It reuses the computed direction when Newton is about to stop. The corrected state must preserve positive pressures, remain converged after reassembly, and improve the solver criterion. All other Newton exit paths remain unchanged. No defect is subtracted from the results.

The [first step](hold.json) replayed the two midnight states and the forecasted maintenance. Over 48 h, its defect decreases from +2.099 × 10⁻⁷ to −2.059 × 10⁻⁸ kg. The independent check recovers −2.365 × 10⁻⁸ kg. The modes of the 23 regulators and the station coincide at each step with those of C. The station setpoint residual is controlled separately. The differential-calculated inventory change is −1.39 × 10⁻⁹ kg, invisible in the published total.

The [complete replay E](rapport_e.json) satisfies service, inventory, and balance thresholds. Over the seven journals, the 1,512 steps show no mode change compared to C. At 48 h, the largest absolute defect reaches 3.524 × 10⁻⁸ kg for the solver and 3.290 × 10⁻⁸ kg for the differential balance. This success does not eliminate the midnight inventory estimation error.

| Realized tariff | Midnight choice | Regret of this choice | Regret upon repeating the previous day | Regret of the maintenance decision |
|---|---|---:|---:|---:|
| 0.50 €/kg | Rise | 0 € | 0 € | 37.74 € |
| 0.52 €/kg between 3 and 9 h, 0.50 €/kg elsewhere | Maintenance | 0 € | 2.81 € | 0 € |

The nominal and minimax choices coincide. Their null regrets pertain to both announced tariffs. Within the range of 0.018 to 0.022 €/kg, maintaining would result in a worse regret of 1.25 €, while increasing would result in a regret of 6.86 €. The best choice therefore changes within this band.

The E forecasts took 82.13 and 82.69 s in series, compared to 69.45 and 70.50 s in parallel for C. The E realizations took 73.17 and 70.40 s in parallel, compared to 89.17 and 78.55 s for C. These are unique integration and writing measurements on a shared post, with a quota of two CPUs per container. They do not allow attributing an overhead or acceleration to the correction.

## F, enriched estimation and Newton correction

The [variant F](rapport_f.json) reuses the E forecasts on the corrected copy of E. The inventory error at midnight is 10.48 kg and the hidden pressure error is 36.02 Pa. The maximum sensor residual is 32 Pa. The demand error on J2 remains at 16,183.95 kg. The forecasts take 75.04 and 71.87 s in parallel. No mode divergence appears. The largest forecast error at 48 h is 3.651 × 10⁻⁸ kg for the solver and 3.444 × 10⁻⁸ kg for the differential balance.

**Both decisions are retained and the checks pass.** F reuses the E realizations, already available at the time of the choice recording. The classification process reads only the F forecasts. This result shows that the classification remains robust to this update of inputs in the known scenario. Another demand profile or a mesh change remains to be tested on J2.

## Control perimeter

The [C12](../../nominations/c12-day582/audit_day.py) reader checks network and station limits, nominated pressures, nodal balances and balances for all 278 pipes. Only the flow setpoint for `sink_122` is adjusted on an in-memory copy of the nomination. Each plan must supply all 129 outlets at its scenario setpoints to within 10⁻⁸ kg/s per step. Differences between plans must remain below 10⁻⁶ kg per outlet per hour. The external balance is checked to 10⁻⁴ kg and the three cumulative defects to 10⁻⁷ kg for day 1, day 2 and the full 48 h. By 48 h, inventory in terms of both mass and gross calorific energy must return to at least its initial level to the precision of the published total, within the C12 band of 1 kg. The relative difference between plans is limited to 10⁻⁸. No recovery at midnight is required. The differential calculation remains published to show differences below the resolution of the total.

Tests remain limited to two plans and synthetic perturbations, without field validation or quantitative comparison with SIMONE. The correction is not activated in the product.

[Replay](reproduction.md) · [Bench tests](test_controle.py) · [Report checks](test_rapports.py)
