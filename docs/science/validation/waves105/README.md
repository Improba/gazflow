# Which grid changes resolve the pressure dip?

[Protocol and criteria](protocol.md) frozen at `bf81aa0b` ·
[Two reserved graphs](reserved.jsonl) ·
[Rust replay](../../../../back/crates/gazflow-core/src/transient/study/tests/waves.rs) ·
[Independent audit](audit.py)

**Only 8 of 28 cases pass the finest grid. Strict transfer fails.**
Jointly halving the time step and cell cap twice reduces maximum pressure,
port flow and inventory errors on all 26 historical cases. The new
networks fail the exact fixed-pressure check on all ten runs. The
diagnostic below explains why the apparent reduction on those networks
cannot count as a successful reserved evaluation. No defaults change.

## Measurements against analytical delays

All 140 trajectories complete. The [screen](../dispersion82/README.md)
rejects all 56 attempts to halve the step on the original coarse meshes.
The largest absolute step and signed cumulative mass defects are
1.84 × 10⁻¹² and 6.79 × 10⁻¹² kg or less. All nodal checks pass.
The runs use 140 numerical factorizations in total. These are software
and conservation checks. The following limits instead assess the
response against [independent characteristic delays](../holdout69/acoustics.py)
on the 32 Hz clock. There are no field measurements.

Each maximum below covers the 24 generated cases plus fork and bridge.
The 556 signals comprise 534 generated signals and 22 from the two
additional cases. Excess is the maximum excursion outside the exact
range, divided by the signal's own maximum absolute departure from rest.

| Arm | Pressure (Pa) | Port flow (kg/s) | Inventory (g) | Excess | Failed signals / 556 | Failed inventories / 26 | Strict passes / 26 |
|---|---:|---:|---:|---:|---:|---:|---:|
| A | 940 | 0.452 | 61.45 | 9.07% | 353 | 26 | 0 |
| B | 1,527 | 0.829 | 127.12 | 23.47% | 463 | 26 | 0 |
| C | 670 | 0.309 | 23.04 | 6.93% | 281 | 25 | 0 |
| D | 838 | 0.359 | 43.12 | 8.04% | 310 | 26 | 0 |
| E | 412 | 0.191 | 9.20 | 3.92% | 251 | 18 | 8 |

The eight E passes are the three rings, three ladders and parallel
cases 0 and 2, all with swing loading. No pulse passes. Fork and bridge
pass all 22 pressure and port flow tests on E, yet their inventory
errors reach 5.72 and 5.21 g. Observing only at 8 Hz would also pass
ladder-0-swing and ring-0-swing on C and parallel-1-swing on E. The
last inventory error grows from 0.808 to 1.047 g on the denser clock.

**Refining space alone** increases the pressure error in 51 of the 52
A to B and C to D comparisons. On ring-0-pulse it drops from 186.74
to 179.16 Pa from C to D, a counterexample to universal deterioration.
Port and inventory errors rise in all 52. With the mesh held fixed,
B to C and D to E reduce all three errors in every case. The same
holds for the joint A to C and C to E refinements. These are comparisons
of case maxima, without any guarantee at a particular sensor.

### Would a low setting trip?

At n4 on `tree-0-pulse`, the reference minimum at 7 s is 29.95247 bar
absolute. The sampled low setting could be missed anywhere strictly
between this minimum and the numerical minimum. The interval narrows
from 9.40 to 4.12 mbar over the two joint halvings. The remaining gap
is 8.7% of the 47.53 mbar reference drop, at 15.85 times the aggregate
cell-steps. No operating limit or measurement uncertainty is supplied.

| Arm | Minimum (bar absolute) | Time (s) | Disputed interval width (mbar) |
|---|---:|---:|---:|
| A | 29.96187 | 7 | 9.40 |
| B | 29.96504 | 7.125 | 12.57 |
| C | 29.95917 | 7 | 6.70 |
| D | 29.96085 | 7 | 8.38 |
| E | 29.95659 | 7 | 4.12 |

### Reserved evaluation failed

On twin and wheel, **28 of 2,415 imposed pressure observations** differ
from 3 MPa by one floating-point spacing, 4.66 × 10⁻¹⁰ Pa. Every arm
fails. Each discrepancy is reproduced exactly by the
[linear command interpolation](../../../../back/crates/gazflow-core/src/transient/schedule.rs)
of equal endpoints with a non-dyadic weight. For instance, wheel at 7 s
uses weight 1/7. This repeats [97](../holdout97/constant-boundaries.md).
The discrepancy has no apparent physical significance at the pressure
scale of these continuous ramps. There is no inference about switching
or a proposed change to command interpolation.

The original scorer rejects these traces. For diagnosis only, the
[audit](audit.py) records each mismatch and restores imposed values
in a scoring copy. The scored free pressures, port flows, inventories
and raw traces are unchanged. This cannot reproduce a new hydraulic
solve. Neither reserved graph passes the inventory check even in this
diagnostic. Both show smaller maxima with joint refinement.

| Graph | Arm | Pressure (Pa) | Port flow (kg/s) | Inventory (g) | Failed signals |
|---|---|---:|---:|---:|---:|
| Twin | A | 715 | 0.290 | 44.51 | 8/9 |
| Twin | C | 317 | 0.154 | 15.17 | 1/9 |
| Twin | E | 200 | 0.095 | 6.26 | 0/9 |
| Wheel | A | 679 | 0.287 | 27.54 | 27/27 |
| Wheel | C | 352 | 0.143 | 8.97 | 27/27 |
| Wheel | E | 185 | 0.082 | 3.47 | 19/27 |

All 30 directed crossings at n1 have unique brackets containing the
exact time. None is unresolved. The 10 fronts pass the midpoint and
width screens. This local result does not cover later reflections.
Signed errors below refer to 1.625 s and a 400 ms width. Positive
values mean late or wider. Each bracket still spans a complete step.

| Arm | Bracket (ms) | Midpoint error, twin / wheel (ms) | Width error, twin / wheel (ms) |
|---|---:|---:|---:|
| A | 125 | +0.691 / +0.691 | +22.253 / +22.253 |
| B | 125 | +10.672 / +10.672 | +31.356 / +31.347 |
| C | 62.5 | −0.244 / −0.244 | −3.594 / −3.594 |
| D | 62.5 | −5.213 / −5.213 | −2.277 / −2.277 |
| E | 31.25 | −0.029 / −0.029 | −3.957 / −3.957 |

## Planning a fixed step study

For the **lossless linear regime** here, start from the physical feature
and the available budget. Specify the shortest relevant ramp, important
frequencies, forcing knots, pressure margin and timing tolerance before
reviewing results. For a trial step Δt use a global cell cap
0.99 × (2 − √2) c Δt. Screen the actual partitions, dates, frequencies,
cell and step budgets with [82](../dispersion82/README.md#using-the-screen).
The 1% clearance is a trial choice for constant speed. Changes of speed,
convection and adaptive subdivisions require different checks. Keep
the production safeguards.

For a pipe of length L and cap H, use ceil(L/H) cells. Over duration T,
estimate work as the sum of those counts times T/Δt. Budget roughly
four times as much for each joint halving of H and Δt, before rounding.
Use the calculation to decide which comparisons fit. For short pipes
verify the realized counts, since a smaller cap can leave a partition
unchanged. Never force a smaller step on a mesh refused by the screen.

The [free mode calculation](../dispersion82/README.md#why-the-scores-change)
helps distinguish time and space effects **before** replay. For the mode
with largest sampled error rate on each case, convert angular lag rate
to time lag T × lag/(2πf) and decay rate to fractional amplitude loss
1 − exp(−T × decay). For these inputs the limiting frequency is 2 Hz.
The table gives ranges over the 28 cases for ten seconds of propagation.
It describes a free mode in a uniform pipe. A reflected ramp has many
frequencies and propagation intervals.

| Arm | Step (ms) | Cap (m) | Cell-steps, 28 cases | Phase lag (ms) | Amplitude loss |
|---|---:|---:|---:|---:|---:|
| A | 125 | 28.996 | 265,680 | 281 to 418 | 77.2% to 79.1% |
| B | 125 | 14.498 | 530,400 | 705 to 737 | 72.6% to 73.1% |
| C | 62.5 | 14.498 | 1,060,800 | 78 to 116 | 19.1% to 19.4% |
| D | 62.5 | 7.249 | 2,105,920 | 198 | 18.6% |
| E | 31.25 | 7.249 | 4,211,840 | 20 | 2.74% |

Use A, C and E for joint refinement. B and D separate a space change
at the old step from a time change at the new mesh. Compare pressure
minima, flows and inventory at common dates and retain the interval
bracketing each crossing. A numerical difference comparable to a
decision margin calls for more resolution or independent evidence.
Between-grid differences alone cannot bound the true error.

## What output interpolation alone can rule out

An additional analytical control uses only the reference history.
It leaves the registered 32 Hz and 8 Hz comparisons intact. On an
interval of length Δt define D as the absolute difference between the
exact midpoint inventory and the mean of the two exact end inventories.
For **any** linear reconstruction, even with biased endpoints, the
midpoint of the reconstructed line is the mean of its endpoints.
Subtracting the exact values gives

    D ≤ |midpoint error| + (|left error| + |right error|)/2.

Thus the maximum error across those three samples is at least D/2.
With exact endpoints it is D. All forcing knots and pipe travel times
here align at 8 Hz. Between consecutive ticks the exact net boundary
flow Q is linear and inventory integrates Q, so D = |dQ/dt| Δt²/8.
The [audit](audit.py) obtains D directly from the delay history.

| Output to reconstruct at 32 Hz | Worst D | Cases over 1 g with exact endpoints | Cases forced over 1 g for any endpoints |
|---|---:|---:|---:|
| 8 Hz | 19.568 g | 28/28 | 28/28 |
| 16 Hz | 4.892 g | 23/28 | 12/28 |

For an inventory tolerance ε, a necessary condition on a linear segment
with constant flow slope is |dQ/dt| Δt² ≤ 16 ε when the midpoint is
scored. For exact endpoints the corresponding limit is 8 ε. A finer
spatial mesh cannot remove this constraint. The E comparison only
observes endpoints. Its own midpoints lie outside the registered clock.
The same reasoning would give a worst D of 1.223 g with exact 32 Hz
endpoints observed at 64 Hz. This extrapolation concerns the reference
curvature alone. No numerical 64 Hz run is implied.

## Reproduction

From the repository root with the backend Docker image available,
follow the [CPU budget](../../../testing/cpu-budget.md).

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation -p gazflow-core --lib refine_implicit_waves -- --ignored --nocapture --test-threads=1 > /tmp/waves105.log
python3 -B docs/science/validation/waves105/test_audit.py
python3 -B docs/science/validation/waves105/audit.py /tmp/waves105.log
```

Append `--json` to the last command to retain every case, failed
signal identifier, crossing bracket and refusal. Read `strict_pass`
first. Where `fixed_pressure_failures` is nonempty, `primary` and
`secondary` are diagnostic only. The audit checks
the Rust dispersion rates with a complex logarithm, the realized
partitions and the accepted calendars. Expect status 1 for the retained
failures. Malformed logs raise an exception.
