# Is another reference pressure sufficient to maintain the bounds of 135?

[Next step: restore the inventory to 24 h, then over seven days](stock/README.md)

On **GasLib-135**, the four ramps at 53 bar absolute on `source_1` reach 24 hours without any nodal pressure overshoot observed at the end of each time step. The smallest margin remains close to **0.248 bar**. However, the 10% peak load consumes nonetheless **2,619 tonnes of linepack**. This day does not demonstrate a repeatable service with constant inventory, nor an optimal solution, nor a controllable setting applicable to an operational network.

[Initial study at 60 bar](cli.md) · [Data for the eight variants](consigne.json) · [Independent recalculation and node-level check](consigne.py)

## Assumptions and checks

The test is exploratory. The [first campaign](README.md) retains its results. On the CLI, the initial pressure of 60 bar absolute chosen as reference leads to approximately 85.30 bar absolute at `source_3` at the initial state, above the 81.01325 bar absolute of the network. We then try 52 and then 53 bar absolute at `source_1`, both at initialization and across the three profile points. The 104 prescribed flows, the ramps, the 29 forced branch stations, the hourly shutdowns, the GERG table, the 3,533 cells, and the adaptive control at 1,800/15 s are preserved. The inlet flow rate is free. Each variant starts from its own steady-state condition. Initial inventories thus vary with the setpoint.

The detailed output retains the end of each time step. For each node other than `source_1`, the reader sums the upstream flows from outgoing structures and subtracts the downstream flows from incoming structures. It compares the resulting flow to linear profiles or to zero at internal nodes. The maximum observed deviation remains below 8 × 10⁻¹⁴ kg/s across the eight trajectories, including the computed portion of the interrupted case. It also recalculates the two margins at each node and retrieves the solver's minimum to within 10⁻⁶ Pa. This constitutes an independent check of the solver's output.

| Reference pressure (bar absolute) | Rise | Final time instant | Accepted steps | Worst nodal margin (bar) | Inventory variation at final instant (t) |
|---:|---:|---:|---:|---:|---:|
| 52 | 0.01 % | 24 h | 131 | +0.8680 | −2.615 |
| 52 | 1 % | 24 h | 131 | +0.8680 | −261.614 |
| 52 | 5 % | 24 h | 137 | +0.8680 | −1 311.173 |
| 52 | 10 % | **12 h, shutdown** | 72 | +0.8680 | −1 516.480 |
| 53 | 0.01 % | 24 h | 48 | +0.2484 | −2.604 |
| 53 | 1 % | 24 h | 60 | +0.2485 | −260.520 |
| 53 | 5 % | 24 h | 67 | +0.2485 | −1 305.766 |
| 53 | 10 % | 24 h | 95 | +0.2484 | −2 619.046 |

At 52 bar and 10%, the solver rejects restart after noon. The normalized local error reaches 9.825 for a threshold of 1, with a minimum required duration of 15 s. The rejection remains visible. A positive margin over the previous 72 steps does not provide insight into the remaining 12 hours. The variation of inventory must not be confused with the mass conservation residual, which reports the discrepancy after accounting for exchanges.

The verification does not address the capacity of active stations, limits of all components, continuous extrema, inventory reconstruction the next day, or the physical validity of field assumptions.

## Reproduce the variants

From the container of the [CLI protocol](cli.md#reproduce-on-a-local-installation), place the network file `net135.json` into the `out` directory of the series. The program retains outputs and accepts a shutdown declared by the engine. To reload previous calculations, omit the last argument.

```sh
python3 -B "$support/consigne.py" "$out" target/release/gazflow-back > "$out/consigne.json"
```

## Time control at 53 bar and 10%

The optimized CLI records all steps. After a warm-up, the three runs take 9.685 s, 10.188 s, and 11.392 s, for a median of **10.188 s**. The responses match outside of identifiers. The 10 s threshold is exceeded in two out of three cases. The execution times of these variants do not allow attributing a gain to pressure change. The post is shared and the adaptive grid changes.

[Log and fingerprints](raffinement53.json) · [Verification program](raffiner53.py)

| Calculation to be compared against a fixed step of 75 s | Accepted steps | Pressure (Pa) | Upstream flow rate (kg/s) | Downstream flow rate (kg/s) | Inventory (kg) | Difference of inventory minima (kg) |
|---|---:|---:|---:|---:|---:|---:|
| Fixed at 150 s | 576 | 0.3435 | 0.00004555 | 0.00004555 | 0.1813 | +2.06 |
| Adaptive 1 800/15 s | 95 | 1.7604 | 0.00006555 | 0.00006591 | 4.5210 | +104.53 |

The maximum absolute errors over the common 24-hour periods meet criteria B13. The three signed balances remain below 0.012 g in absolute value. The minimum pressure margin remains above 24,844 Pa across all three grids. The last column separately compares minima at the specific dates of each calculation, including the 1,152 steps of the reference. The discrepancy of 104.53 kg therefore calls for a check near the low point.

The [date selector](../minima.md) applied to the complete local result yields 78 846 s. This instant is added to `output_times_s` without modifying the profiles. The [targeted replay](creux53.json) achieves its minimum at this instant, compared to 78 825 s at fixed 75 s. The difference changes from +104.53 kg to **−1.59 kg**, for an additional 9.885 s during this test. The 95 end-of-step replays maintain a positive pressure margin. This check is a separate calculation, counted independently within the study duration.

After creating the variants, launch the [targeted control program](creux53.py) following the refinement program. The first call records the trajectories; the second compares them. The input files must remain unchanged.

```sh
python3 -B "$support/raffiner53.py" "$out" target/release/gazflow-back
python3 -B "$support/raffiner53.py" "$out" > "$out/raffinement53.json"
python3 -B "$support/creux53.py" "$out" target/release/gazflow-back > "$out/creux53.json"
```
