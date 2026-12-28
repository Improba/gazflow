# GasLib-582 · Compression and purchases over two days

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**Over 48 hours, a temporary pressure increase saves 150.967 kg of fuel for identical service.** It reduces purchases by 75.48 € at fixed prices. A surcharge of two cents per kg between 3 and 9 a.m. over the two days yields an advantage of 5.62 € for maintaining the profile. The increase requires filling the pipes during peak hours. It shifts 4,055.365 kg of additional purchases to these hours, sufficient to reverse the choice despite lower gas consumption.

## Results of the two maintained profiles over 48 hours

Both calculations accept 1,152 steps without rejection. The 129 outputs, including 24 with positive flow, receive identical deliveries. Among 148,608 flow comparisons between profiles and 6,192 hourly comparisons, the largest deviation is zero. The maximum deviation from the client's requested mass over 48 hours is 4.66 × 10⁻¹⁰ kg. The smallest margin on the nominal pressures is 31,325 Pa at source 28.

| Magnitude over 48 hours | Maintenance | Daily increase |
|---|---:|---:|
| Delivered mass (kg) | 65 907 418.656 | 65 907 418.656 |
| Delivered energy (MWh PCS) | 993 738.601 | 993 738.601 |
| Purchases (kg) | 65 979 764.818 | 65 979 613.851 |
| Fuel (kg) | 72 346.162 | 72 195.195 |
| Drive energy (MWh PCI) | 981.778 | 979.729 |
| Shaft energy (MWh) | 263.116 | 262.406 |
| External balance (kg) | +4.523 × 10⁻⁸ | +8.135 × 10⁻⁸ |
| Energy balance (MWh PCS) | +6.819 × 10⁻¹⁰ | +1.227 × 10⁻⁹ |
| Cost at 0.50 €/kg (€) | 32 989 882.41 | 32 989 806.93 |
| Cost with two morning surcharges (€) | 33 319 781.23 | 33 319 786.86 |
| Cost with second morning surcharge (€) | 33 154 831.82 | 33 154 796.89 |
| Integration and writing of time steps (s) | 178.83 | 186.36 |

Cost discrepancies are computed before account rounding. Times come from successive executions in Docker under a two-CPU quota without affinity. They exclude compilation, initialization, and external control.

| Mass defect, in 10⁻⁸ kg | J1 | J2 only | 48 h |
|---|---:|---:|---:|
| Maintenance, solver | −1.970 | −2.194 | −4.164 |
| Maintenance, differential recalculation | −2.127 | −2.351 | −4.478 |
| Increase, solver | −2.530 | −4.518 | −7.049 |
| Increase, differential recalculation | −2.688 | −4.675 | −7.363 |

By convention, the solver defect and differential recalculation have the opposite sign of the external balance. All three checks pass for both scenarios. At 0, 24, and 48 h, the recalculated global inventory amounts to 34,407,707.096 kg, or 518,792.382 MWh PCS. The largest discrepancy between scenarios per pipe at closure is 2.33 × 10⁻¹⁰ kg. Pre-rounding totals coincide in double precision. The 48-h differential calculation shows reductions of 1.77 × 10⁻⁹ and 7.99 × 10⁻¹⁰ kg, both below the global inventory resolution of 7.45 × 10⁻⁹ kg. Thus, the test does not allow asserting an absolute absence of drainage at this scale.

## Re-evaluate the midnight plan

With a surcharge limited to the second day's morning, the daily increase maintains a 34.93 € advantage over maintenance over 48 h. However, by midnight the first maneuver has already passed. Should it be repeated? The [counter-test](revision.json), defined after the previous run and before the third calculation, assumes the announced surcharge at midnight. It retains the J1 increase and maintains 48 bar throughout J2 (`switch`). The forecast is that maintenance on J2 becomes preferable to the second increase under this tariff. A constant price should lead to the opposite decision.

The third continuous simulation takes 176.16 s for 1,152 time steps without rejection. Up to 27 h inclusive, the 648 time step lines are identical to those of the daily ramp-up plan. The first difference occurs at 27 h 02 min 30 s, during the first step of the second ramp-up. The full schedule is provided to the solver at the start. The test checks the effect of modifying only future controls and verifies the integrity of the past. It neither demonstrates a restart from an estimated state nor a midnight automatic decision.

The [revision report](contre.json) confirms both preferences. With the new tariff, abandoning the second ramp reduces the bill from 33,154,796.89 € to 33,154,794.08 €, a saving of **2.81 €**. The revised plan consumes 75.484 kg more gas, but avoids purchasing 2,027.682 kg during the extended period. At constant price, the second ramp remains preferable at 37.74 €.

The 129 outputs maintain their deliveries at each time step. The revised plan consumes 72,270.679 kg of fuel over 48 h, corresponding to 980.754 MWh PCI at the training input. The solver defect reaches +3.399 × 10⁻⁹ kg for J2 only and −2.191 × 10⁻⁸ kg over 48 h. The differential recalculation over 48 h yields −2.505 × 10⁻⁸ kg. The global inventory variation remains zero at the precision of totals, and the maximum deviation per pipe over 48 h is 2.91 × 10⁻¹¹ kg between the two plans.

## Computation domain

The 48-hour [protocol](protocole.json) extends the strict 24-hour [replay](../decision38/README.md#a-new-calculation-at-150-s). The three plans start from the same steady-state state computed on the public nomination `cold_3104`. Station 5 draws 64 kg/s on `config_2` with the compressor `compressor_1` driven by gas. The source 28 pressure is fixed at 83.9 bar absolute. Its free flow covers the station's consumption and inventory variation. The requested outlet flows remain identical throughout the 48 hours.

* Plan `hold` maintains the regulator 21 outlet at 48 bar absolute.
* Plan `quarter` ramps linearly from 48 to 48.25 bar between 3 and 6 h, holds the setpoint until 9 h, then returns to 48 bar at 12 h. The same maneuver repeats the next day.

Each scenario is a single transient simulation using Euler implicit method with fixed time steps of 150 s. The [benchmark correction](continu.patch) adds the five subsequent time steps and extends the horizon to 172,800 s. At midnight, the second day inherits pressures, flow rates, densities, and the accumulated error from the first day. The reader verifies the exact equality of each accumulated value between the previous accumulation and the step error in double precision. Even a reset below the balance threshold fails this check. The first 576 time steps must also reproduce the prior scenario's log file to the byte level.

## Common checks applied to R04, R09, and R11

The [reader](campagne.py) reuses the [hydraulic control C12](../../nominations/c12-day582/audit_day.py), the [comparison thresholds and counters](../decision38/decision582.py), and the [inventory differential calculation](../decision38/oracle582.py). Newton and continuity tolerances are set to 10⁻¹². XML files and initial conditions are validated before journal processing.

* At each time step, verify the regulator setpoint at 1 Pa, the regulation mode, pressure limits, compression station status, suction flow rate, velocity, shaft work, and consumed energy. The three undefined flows in the lossless links 61, 71, and 73 remain zero and are reported.
* For each outlet, compare the flow rate from the program to that from the other scenario with an accuracy of 10⁻⁸ kg/s. Limit the difference between scenarios to 10⁻⁶ kg per outlet and per hour. Verify the delivered mass to within 10⁻⁴ kg per outlet and for their total sum, over each day and over 48 hours. The report provides the totals for each active outlet and the maximum deviations across all outlets.
* Recalculate the inventory for the 278 pipes based on XML dimensions and engine densities. On days J1, J2, and for the cumulative total, require that the closing inventory be at least equal to the opening inventory in kg and in MWh PCS, with a variation of no more than 1 kg, and equivalent closures between scenarios to within 10⁻⁸ relative. The external balance-purchases minus deliveries, fuel, and inventory variation-must hold to within 10⁻⁴ kg.
* Over the three periods, check the solver error accumulation variation at 10⁻⁷ kg, the precise sum of step defects, and the difference between the inventory variation and the recalculated net flows. This last check first subtracts densities at each pipe's ends, using decimal arithmetic with 75 digits. It depends on the same engine states.
* Perform energy balances using the constant PCS of Gaz H, 54,28006490 MJ/kg. Independently compare the integral of the input power from fuel drive multiplied by its PCI of 48,85402561 MJ/kg. The energy thresholds correspond to 10⁻⁴ kg converted using the relevant calorific value. Mechanical work is measured at the shaft.
* Classify plans only after validation of all periods. Each end-of-step value applies to the 150 s preceding it. The 48 hourly slots of each plan detail purchases, gas consumption, deliveries, energies, and final inventory. Purchases already include fuel. Accounts use the [fictitious tariff](../decision38/hypothese.json) of 0.50 €/kg, reduced by the value of inventory variation at this price. No additional maneuvering costs are assumed. Electric consumption is zero. The [fictitious surcharge](../decision38/sensibilite.json) of 0.02 €/kg applies to purchases whose final step occurs after 3 h and no later than 9 h on the concerned days. External balance tolerance remains open up to two tolerances valued at the maximum price.

## Scope

The network is public. The circulation loop, setpoints, and prices are study assumptions. Line `fuel_at_base_price_eur` values fuel at the base price for informational purposes. The model does not link each kg burned to a specific purchase hour. The isothermal model at 288.15 K uses one cell per pipe and homogeneous Gaz H. PCS balances depend directly on verified masses. The test does not cover mixtures, optimization, or justification of this circulation in operation. Remaining to be tested are: starting from an estimated state, variable or unexpected demand, station reconfiguration, and comparison against an independent map. This benchmark does not measure a deviation from SIMONE.

[Reproduction and counter-tests](reproduction.md) · [Complete report](rapport.json)
