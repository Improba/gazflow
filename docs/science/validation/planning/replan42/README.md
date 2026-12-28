# GasLib-582 with active compression, restart at midnight

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**A backup at 21 h and three simulated pressures suffice here to recover the midnight inventory.** Pressure decreases from 48 to 47.90 bar absolute between 21 h and 24 h. The inventory drops by 770.345 kg. Preserving the state from 21 h would mask this decrease. Replaying the last three hours reproduces the 72 time steps of J1 to the byte precisely in 13.55 s.

## What is known at the cut-off

The [protocol](protocole.json) adopts the [active benchmark 40](../actif40/README.md) and the public nomination `cold_3104`. Station 5 draws 64 kg/s on `config_2` and burns gas. Source 28 at 83.9 bar covers the fuel and inventory movements. The isothermal model at 288.15 K uses homogeneous Gaz H and one cell per pipe. Controls and prices are fictitious.

The first process stops at 24 h. The setpoint of regulator 21 follows the morning active load increase actif40 up to 21 h. The 288 time steps until noon are identical to those of actif40 at `quarter`. The new milestone at 21 h shortens the constant segment that started at noon. Rounding changes occur at 12 h 02 min 30 s. The frozen reference at midnight is therefore **the new J1 full** of 576 time steps. Its fingerprint is fixed in the [control](controle.py).

The copy of the solver state at 21 h contains pressures, flow rates, pipe profiles, operating modes, and accumulations. It is exact by construction. The estimator receives this copy and three pressure downstream observations at 22, 23, and 24 h from `innode_416`. The [generator](mesures.py) adds respectively +20, −40, and +35 Pa. Acquisition and reception coincide. Any reception occurring after the decision is rejected. The J1 log remains inaccessible to the estimation process.

## A single estimated parameter

The ramp is assumed linear with its start time known. For each observation, we note *x* as the fraction of the three hours elapsed. The estimated pressure variation equals the sum of *x* times the deviations from 48 bar, divided by the sum of *x²*. Rounding to the nearest thousand pascals yields the final setpoint. The three residuals must remain below or equal to 100 Pa in absolute value. The admissible setpoint lies between 47.75 and 48.25 bar.

The regulator remains in its regulation mode. Its downstream pressure directly provides the setpoint. **The last rounded measurement alone would yield the same setpoint here.** The exact reconstruction of the other quantities relies on this known grid and the fact that the simulated truth and the estimate share the same model, mesh, and sampling. This benchmark neither validates a general network estimation, nor the recovery of an uncertain initial state, nor the assimilation of field sensors.

| Absolute error at 24 h | State at 21 h preserved | Estimated replay |
|---|---:|---:|
| Maximum over 567 non-sensor pressures (Pa) | 10 006.595 | 0 |
| Maximum over 586 inlet flow rates (kg/s) | 0.077049 | 0 |
| Maximum over 278 outlet pipe flow rates (kg/s) | 0.077049 | 0 |
| Total inventory (kg) | 770.345 | 0 |

The [report](rapport.json) shows 4,790,009.64 Pa before rounding and a maximum residual of 40 Pa after rounding. A [complementary reference case](temoin.json), added after the first rejection, reuses the same backup and noise, maintaining a constant pressure at 48 bar. The model traverses the 72 steps in 17.64 s and recovers the same persistence errors to table precision. The [seven invalid inputs](refus.py) are rejected prior to any state generation, including a 23 h observation received one second after midnight.

## Two new calculations starting from midnight

Each J2 process relinks the same archive derived from the estimated replay. The steady-state point C12 is used to reverify the network and fixed controls. The transient solver directly receives the `TransientState` from 24 h, together with its accumulated defect. The restart state is dynamic. The control links the fingerprints of the files and output and input states, checks the pipe profiles, and verifies each addition to the defect accumulation, including at the first J2 step.

Both plans bring pressure down to 48 bar at 3 h of J2. The `hold` plan maintains it thereafter. The `quarter` plan repeats the J1 pressure rise to 48.25 bar at 6 h, holds it until 9 h, and returns to 48 bar at noon. The constant tariff is 0.50 €/kg. In the variant announced at midnight, J2 purchases between 3 and 9 h cost 0.02 €/kg more. The ranking applies only to J2, with identical prior history. Fuel is already included in the purchases. Inventory variation is valued at the base price. Maneuver cost is assumed zero and the station does not consume electricity.

**At fixed price, the pressure rise saves 37.74 € on J2. With the surcharge, maintaining pressure saves 2.81 €.** The pressure rise reduces fuel consumption by 75.484 kg, but shifts 2,027.682 kg of additional purchases over the six hours with surcharge. The decisions use amounts before rounding. The effect is small relative to total cost and sensitive to assumptions about maneuvers.

| Result on J2 | Maintenance | Rise |
|---|---:|---:|
| Delivered mass (kg) | 32 953 709.328 | 32 953 709.328 |
| Delivery (MWh PCS) | 496 869.300 | 496 869.300 |
| Purchases (kg) | 32 990 660.234 | 32 990 584.750 |
| Fuel (kg) | 36 180.561 | 36 105.077 |
| Drive energy (MWh PCI) | 490.991 | 489.966 |
| Work at the tree (MWh) | 131.593 | 131.238 |
| Net cost at fixed price (€) | 16 494 944.94 | 16 494 907.20 |
| Net cost with surcharge (€) | 16 659 895.61 | 16 659 898.43 |
| External balance (kg) | +1.468 × 10⁻⁸ | +3.764 × 10⁻⁸ |
| Cumulative solver defect on J2 (kg) | −8.898 × 10⁻⁹ | −3.514 × 10⁻⁸ |
| Integration and writing of time steps (s) | 129.08 | 159.22 |

Both journals coincide on the first 72 J2 steps. Each restart accepts 576 steps of 150 s without rejection. The 129 outputs, including 24 with positive flow, show identical flow rates at each step and identical masses at each hour. The lowest nominal pressure margin is 31,325 Pa at source 28. Durations refer to a single sequential execution in Docker under two CPU quota without affinity, excluding compilation, initialization, backup writing, and external control. Together, the estimated replay and the two J2 calculations total 301.85 s. If the 60 s expiry of D08 applied to this sequence, the state would need to be updated before any approval.

## Conservation checks

The [reader C12](../../nominations/c12-day582/audit_day.py) checks at each time step the XML limits, nominal pressures, flow rates, station operation, nodal masses, and the balance of each pipe. The three undetermined circulations of the lossless links 61, 71, and 73 remain zero. The service tolerance is 10⁻⁸ kg/s per outlet per time step and 10⁻⁶ kg per outlet per hour between plans. The difference per outlet and overall is capped at 10⁻⁴ kg on J1, J2, and over the 48-hour period.

Unlike actif40, the cut occurs during an operational maneuver. The [protocol](protocole.json) requires restitution of the initial inventory at 48 hours in both mass and PCS energy, within a band of 1 kg, with a relative difference between plans no greater than 10⁻⁸. The deficit at midnight is carried into the balance and must be reconstructed during J2. This test therefore does not satisfy a daily restitution obligation at 24 hours. For each day and the cumulative total, the check requires an external balance accurate to within 10⁻⁴ kg and three defects accurate to within 10⁻⁷ kg, according to the [differential calculation](../decision38/oracle582.py) of actif40. The constant PCS links the mass and energy balances. The input power of the drive is also matched to the fuel at PCI.

The inventory decreases from 34,407,707.096 kg to 34,406,936.751 kg at midnight, corresponding to a drop of 11.615 MWh PCS. Both plans restore the 770.345 kg during J2. The inventories at 48 hours match the initial state with the precision of the totals. The differential calculation still detects a drop below 2 × 10⁻⁹ kg in each case, below the double-precision total resolution. The largest difference between the final inventories in each pipe is 2.33 × 10⁻¹⁰ kg. Over the 48-hour period, the largest absolute external balance reaches 6.87 × 10⁻⁸ kg, the largest solver defect is 6.56 × 10⁻⁸ kg, and the largest differential defect is 6.87 × 10⁻⁸ kg.

## Cost bound and scope

At terminal price equal to the base price, the mass balance eliminates the variation of the net cost inventory. Purchases billed at the base tariff cover at least the deliveries after correction of the inventory, within delivery and balance tolerance. An optimistic bound assumes zero fuel consumption and no variable purchases from source 28 during the six hours of the majorated period. Fixed positive injections from other sources remain subject to majoration, after deduction of their flow tolerance. This bound ignores hydraulic constraints that might render it infeasible. It establishes no optimum.

| J2 Tariff | Lower bound (€) | Best cost minus lower bound (€) |
|---|---:|---:|
| Constant | 16 476 854.66 | 18 052.54 |
| Majorated morning | 16 538 500.01 | 121 395.61 |

The domain covers a simulated decision on two programs with price revision. Demand remains unchanged. It remains to test a late-accepted measure after recalibration, an ongoing J2 decision, a station reconfiguration, and role-based approval. There is no numerical comparison available in SIMONE.

[Reproduction](reproduction.md) · [Complete Report](rapport.json) · [Reference Case](temoin.json)
