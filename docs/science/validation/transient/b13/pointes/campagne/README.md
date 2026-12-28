# GasLib-135, doubling the time step to 1,800 s on four peaks

The TR-BDF2 doubling with a 1,800 s ceiling and a minimum required step of 15 s meets the B13 hourly criteria for peak loads at 0.01%, 1%, 5%, and 10%. At 10%, the median simulation duration is 8.243 s, and the maximum inventory deviation reaches 8.442 kg at noon, against a 10 kg threshold.

On a calm day at 0.01%, the usual configuration with a 300 s time step and a minimum requested of 60 s yields a median of 9.599 s. Two out of three measurements are below 10 s, while the third reaches 10.065 s. At 1,800 s and 15 s, the same day reduces the median to 1.665 s. The maximum inventory deviation from 75 s decreases from 0.000201 to 0.009992 kg.

[Measurements, diagnostics and fingerprints](mesures.json) · [Launch protocol](plan.json) · [Reproduction](reproduction.md)

[Complete local calculation with and without table](cli.md) · [Minimum inventory between hours](../minima.md)

## Numerical check

The suction profiles from the published nomination follow a linear ramp from 0 h to noon, then descend back to their initial value at midnight. The simulations preserve the 29 forced branch stations, 141 pipes, 3,533 cells, and the maximum cell length constraint of 2 km. Closure uses methane at 288.15 K and the GERG table from benchmark D14, on the `13c2553` engine recompiled with Rust 1.88.0.

The maxima compare the 135 absolute nodal pressures, 170 signed flow rates, and total inventory over the 24-hour round, from 1 h to 24 h, without interpolation. The eight simulations with fixed time steps reach 24 h using 576 steps at 150 s and 1,152 steps at 75 s, without rejection. The 24-hour balance threshold is 1 g in absolute value. The pair at 150/75 s must also remain within the quarter of trajectory thresholds, i.e., 25 Pa, 0.0025 kg/s, and 2.5 kg. [Criteria B13](../../README.md)

| Peak | Pressure (Pa) | Flow rate (kg/s) | Inventory (kg) | Largest absolute balance (g) |
|---:|---:|---:|---:|---:|
| 0.01 % | 0.000289 | 0.000000070 | 0.000201 | 0.02230 |
| 1 % | 0.029123 | 0.000006833 | 0.020883 | 0.01201 |
| 5 % | 0.150012 | 0.000031796 | 0.102485 | 0.00746 |
| 10 % | 0.310030 | 0.000058645 | 0.200605 | 0.00039 |

The adaptive step is compared to the fixed 75 s step with thresholds of 100 Pa, 0.01 kg/s, and 10 kg. The signed balance at 24 h measures the conservation defect of each trajectory. The 20 adaptive runs, including warm-up, satisfy the criteria.

| Peak | Time step ceiling / minimum requested (s) | Accepted / rejected steps | Pressure (Pa) | Flow rate (kg/s) | Inventory (kg) | Signed balance (g) |
|---:|---:|---:|---:|---:|---:|---:|
| 0.01 % | 1 800 / 15 | 48 / 0 | 0.014345 | 0.000000518 | 0.009992 | +0.00397 |
| 1 % | 1 800 / 15 | 61 / 2 | 0.624061 | 0.000023138 | 0.819123 | +0.01774 |
| 5 % | 1 800 / 15 | 79 / 7 | 1.005661 | 0.000050864 | 2.564864 | +0.01609 |
| 10 % | 1 800 / 15 | 90 / 18 | 1.318770 | 0.000085844 | 8.441646 | +0.01270 |
| 0.01 % | 300 / 60 | 288 / 0 | 0.000289 | 0.000000070 | 0.000201 | +0.01142 |

At 5%, the largest accepted step is 1,642.671 s. At 10%, the steps range from 38.747 to 1,800 s. The inventory deviation at noon is 1.558 kg above the 10% peak threshold. Both references agree on this grid and mesh. A temporal order measurement requires several successive refinements. The [refinement control](../raffinement.md) shows the effect of closer readings and mesh changes.

## Durations after warm-up

A heating passage and three time-stepped passages by adaptive configuration, in series on a shared node, with a Docker quota of two CPUs without affinity and two Rayon threads. The simulation time spans `simulate`. The process includes initialization, export, and calculation of fingerprints. Trajectories, final state, and counters are consistent across passages of the same configuration.

| Peak | Time step ceiling / minimum requested (s) | Median simulation time (s) | Simulation range (s) | Under 2 s | Median process duration (s) |
|---:|---:|---:|---:|---:|---:|
| 0.01 % | 1 800 / 15 | 1.665 | 1.627 to 1.665 | 3/3 | 1.987 |
| 1 % | 1 800 / 15 | 4.076 | 4.023 to 5.402 | 0/3 | 4.519 |
| 5 % | 1 800 / 15 | 4.715 | 4.679 to 4.739 | 0/3 | 5.167 |
| 10 % | 1 800 / 15 | 8.243 | 7.376 to 8.759 | 0/3 | 8.877 |
| 0.01 % | 300 / 60 | 9.599 | 9.593 to 10.065 | 0/3 | 12.013 |

The historical target of 2 s remains a timing reference. The 12 measured passages at 1,800 s take 10 s on this node. The durations describe this benchmark and this load. The benchmark records the cumulative mass balance in the solver state. The synthesis of nodal limits `node_pressure_limits` belongs to the study path, and its cost is measured via CLI or API.

The record preserves both values and the time of each maximum, balance defects, all attempts and their fingerprints. The check re-reads exports at each accepted step, whose hierarchy is listed in the guide. [Complete record](mesures.json) · [Check B13](controle.py)
