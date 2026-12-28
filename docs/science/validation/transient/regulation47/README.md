# R05: Does the tank ensure service after peak reduction?

**Yes, over the sixteen seconds of the benchmark.** With the return to 3 kg/s at 5 s for A and at 4 s for B, the continuous equations allow delivering respectively 68 and 66 kg. The linepack margin remains above 471 g for A and above 515 g for B, including between calculation instants. The [peak maintenance](../regulation46/README.md) is rejected in both cases.

The reflection of the reverse signal can return to the tank as early as 13 s for A and 12 s for B. The second opening, however, cannot contribute to these deliveries. Its wave arrives no earlier than 17.845911 s for A and 19.379575 s for B. These bounds use the continuous orders computed here, without imposing those from the [Rust benchmark](../regulation42/README.md).

## Controls and service

The intervals below come from a grid with 40 subdivisions per second in characteristic coordinate. Masses are expressed above the 11 238 kg threshold. Flow is positive toward the tank.

| Quantity | A, peak of 7 kg/s | B, peak of 7.5 kg/s |
|---|---:|---:|
| First order (s) | 1.497257 to 1.497461 | 1.300249 to 1.300416 |
| Recall (s) | 7.533535 to 7.534401 | 7.600033 to 7.601185 |
| Second opening (s) | 13.845911 to 13.849004 | 15.379575 to 15.387196 |
| Minimum margin (kg) | 0.471892 to 0.473394 | 0.515078 to 0.516214 |
| Margin at 16 s (kg) | 0.986294 to 0.999713 | 5.935102 to 5.949474 |
| Minimum flow at connection (kg/s) | −0.832325 to −0.800435 | 1.150170 to 1.176399 |

In A, the flow reverses. The tank must both serve demand and return gas to the pipe. These two outputs remain below 10 kg/s. In B, the flow remains strictly positive. The second cycle ends between 15.845911 and 15.849004 s in A. In B, it is still ongoing at 16 s. Its nominal duration is four seconds, a subsequent setpoint could interrupt it.

## Deviations from the continuous model

The published value is subtracted from the continuous value [published](../regulation42/README.md). Euler times at 256 cells are exact multiples of 1/64 s. For historical characteristics and inventories, calculations include half-units of the last displayed digit.

| Order | Euler 256 A (ms) | Euler 256 B (ms) | Characteristics 2 048 A (ms) | Characteristics 2 048 B (ms) |
|---|---:|---:|---:|---:|
| Opening | 18.164 to 18.368 | 12.084 to 12.251 | 0.586 to 0.791 | 0.365 to 0.533 |
| Recall | 12.474 to 13.340 | 8.190 to 9.342 | 0.754 to 1.621 | 0.378 to 1.530 |
| Second opening | 10.371 to 13.464 | 34.679 to 42.300 | 0.605 to 3.699 | −0.477 to 7.145 |

In B, the sign of the deviation from the historical reference remains undetermined for the second opening. The six Euler orders are late. These deviations accumulate both hydraulic discretization effects and sampled control effects.

| Final inventory deviation | A (g) | B (g) |
|---|---:|---:|
| Euler 64 | 1 022.787 to 1 037.206 | 482.026 to 497.398 |
| Euler 128 | 535.787 to 550.206 | 292.026 to 307.398 |
| Euler 256 | 283.787 to 298.206 | 146.026 to 161.398 |
| Characteristics 2 048 | −2.213 to 12.206 | Final value missing from the historical table |

The three Euler grids overestimate the final inventory in both tests. The sign of the deviation from the reference historical data in A remains undetermined.

At 256 cells, the published minimum flow rate is −0.779 kg/s in A and 1.280 kg in B. With a rounding of half a gram per second, the minimum cell value exceeds the continuous minimum by 20.935 to 53.825 g/s in A and by 103.101 to 130.330 g/s in B. The cell recovers the flow direction in both cases, but underestimates the intensity of the return flow into the pipe in A.

## Scope and reproduction

The [protocol](criteres.en.md) was established prior to the calculations, based on two tests whose historical results were known. The two grids overlap for the three orders, the minimal margin, the final margin, and the minimum flow. The width of the enclosure for the second opening decreases from 13.042 to 3.093 ms in A and from 33.444 to 7.621 ms in B. The [proof](preuve.md) details integration errors, node checks, and the frictionless analytical reference case.

Without friction, all three orders and the 320 mass loss values from the analytical solution of B are included within intervals at 20 subdivisions. For A without friction, this same grid fails to guarantee delivery on the inventory criterion. This rejection indicates that the control interval touches the limit. Alone, it does not prove any physical breach.

The conclusion applies to the synthetic isothermal pipe with convection disabled, the ideal tank, constant Darcy friction and the linear actuator travel of the benchmark. Threshold detection and fallback are instantaneous. Sensor and communication delays, uncertainty in the physical data and operation beyond 16 s fall outside the scope of the test. The check covers the benchmark equations and reuses its published outputs. It uses the engine's existing integrator and control logic.

From the root, within the [CPU budget](../../../../testing/cpu-budget.md), using Python 3.11 or later with its standard library, execute one of these verification commands. The tests reproduce the complete report, including reference cases and rejections.

~~~sh
d=docs/science/validation/transient/regulation47
python3 -B "$d/service.py" | cmp - "$d/resultats.json"
python3 -B -m unittest discover -s "$d" -v
~~~

The [results](resultats.json) are rounded up in microseconds, milligrams, and milligrams per second. Order tables follow chronological order, while Euler inventory tables follow increasing resolution. The field `end_stroke_us` specifies the nominal due date of the second run if it continues. The field `first_possible_effect_us` adds travel time to the order, without modeling the subsequent service.
