# Does pressure margin withstand mesh refinement and scenario variations?

[Plan S6](../../../../plans/calcul-validation-26.md) · [Offline Program](../../../../../scripts/fiabilite57/decision.py) · [Built Tests](../../../../../scripts/fiabilite57/test_decision.py)

The question concerns a bound **at a node, at the end of each accepted time step**, during the entire transient calculation. The program retains rejected cases. Continuity compliance, initial state, other nodes, equipment operating limits, and installation safety are outside the verdict.

## Read the margin

For a lower bound, take the smallest published absolute pressure, then subtract the threshold. For an upper bound, subtract the largest pressure from the threshold. The unit is Pa. A negative result indicates a breach. The ratio provides the time of the first extreme on each grid.

The [plan](plan.json) defines the thermodynamic closure temperatures and storage laws. The program computes all combinations. The first entry in each list defines the nominal case. Each combination retains its own margin and its own numerical deviations. The effect of temperature is read at nominal law, and that of storage at nominal temperature. The envelope also accounts for interactions observed in other combinations.

On three progressively decreasing time steps with constant mesh size, the extremes $p_1,p_2,p_3$ are recorded. $e_t=|p_3-p_2|$ is retained if successive differences maintain their sign and decrease in absolute value. A final deviation up to $10^{-5}$ Pa is tolerated for rounding. Three optional maximum mesh sizes provide the same $e_x$ at the finest time step. Thus, three or five calculations per combination are required. With only one mesh size, `space_checked=false` and spatial sensitivity remain unknown. The prescribed mesh sizes do not prove that each pipe actually changes in number of cells. For pipe-level diagnosis, see [local kernel refinement](../../../model/adaptation57.md).

For each combination $i$, the fine mesh margin $m_i$ is extended on both sides of $e_{t,i}+e_{x,i}+u$. The term $u$ is a pre-defined measurement tolerance in Pa. The envelope spans from the minimum of all lower bounds to the maximum of all upper bounds. The fields `lower_case` and `upper_case` identify the responsible combinations. The last deviations measure observed sensitivities. They do not mathematically bound the error and may be small if all meshes miss the same front. No probability or independence of contributions is assumed.

| Decision | Reading |
|---|---|
| `satisfied` | The lower bound of the envelope reaches or exceeds zero. |
| `violated` | The upper bound remains strictly negative. |
| `uncertain` | The decision depends on the conditions or the precision. |
| `insufficient` | At least one check has failed. The available results remain inspectable. |

The test is built starting from 42.51, 42.35, then 42.31 bar for a minimum required pressure of 42 bar. With another scenario shifted by −0.35 bar and a measurement tolerance of zero, the margin ranges from −0.08 to +0.35 bar. The nominal case alone yields +0.31 bar. The decision is uncertain.

## Reproduce on GasLib-11

Starting from `back/`, with the [engine and local corpus](../../../../quickstart.md#run-calculations-from-the-command-line) available, launch the calculations in series. The option `--engine` accepts the binary path. The input `study` is relative to the plan file. The command modifies no study file.

```bash
python3 -B ../scripts/fiabilite57/decision.py \
  ../docs/science/validation/planning/fiabilite57/plan.json > marge.json
python3 -B -m unittest discover -s ../scripts/fiabilite57
```

The [test](study.json) extends the [transient case](../../../../testing/calcul-transient.json) of 60 s to 900 s. The pressure front does not reach the outlet within the initial 60 s. The signal drops from 40.2 to 39.9 bar at 300 s, returns to 40.2 bar at 600 s, and maintains this value until the end. Two stations are in bypass. The geometry is that of GasLib-11. The loadings are constructed. The threshold and measurement tolerance are exercise assumptions. The plan lists replace temperatures, storage, upper flow step limits, and initial mesh sizes. The engine publishes all step ends. Detailed logs record each input fingerprint, engine version, mesh, and extreme date. A successful result produces code 0, an invalid plan produces code 2, and insufficient coverage produces code 3. Always read `decision` before using the margin.

The dates of `output_times_s` remain mandatory hydraulic stop events in mode `all_steps`. The audit verifies that each requested positive date is published. The initial instant remains outside the extrema. The fingerprints of the boundary conditions must be identical at fixed temperature and mesh, including across storage laws. The control also rejects an inconsistent schedule or network, units other than absolute Pa, an incomplete trajectory, and time steps reduced by the solver.

For the same physical configuration, triggers must occur in the same order and must have a common intersection in their corresponding intervals. Delayed actions preserve their order, simultaneity, and position before, at, or after the horizon. An unresolved crossing, a closure by inversion (`below_suction` or `bypass_closed`), or a change in active equation at a station renders the comparison insufficient. Monitoring remains discrete. A sign change between two observations with a return before the next may escape control. A single law, mesh, or temperature does not quantify any uncertainty along this axis.

## Examine a local refinement of the kernel

The [second command](../../../../../scripts/fiabilite57/raffinement.py) reads a serialized Rust campaign. It compares the pressure at the requested node, at exact common dates, and contrasts this change against the maximum of the network published by S5. It preserves the stop pattern, alerts on events, and the minima of all trajectories. An exhausted budget or fewer than three grids yields code 3. The command delivers no compliance verdict. The local mesh and temporal ceiling change together, so this discrepancy cannot be added to separate spatial and temporal contributions.

In the test container, since `back/`, select a new export path. The test refuses to overwrite an existing file.

```bash
GAZFLOW_REFINEMENT_AUDIT=/tmp/s5.json cargo test --locked --profile validation \
  -p gazflow-core --test transient_adaptation57 ramp_selects_one_pipe
python3 -B ../scripts/fiabilite57/raffinement.py /tmp/s5.json d min 2999000
```

On the [control ramp](rampe.json), the two meshes yield a minimal margin of −537.21 and −540.93 Pa at 8 s. The 12 common dates reveal up to 227.35 Pa deviation at node `d`. The test budget is exhausted. The proximity of the two minima is insufficient to validate the trajectory.

## Results from December 26 on GasLib-11

The [complete report](decision.json) contains 30 calculations performed with the CLI of revision `9293b12c`. Keeping the termination at 900 s changes the request fingerprint compared to an empty date list. In this case, this date coincides with the horizon and all extrema are reproduced. The 30 cases reach 900 s. At 288.15 K, the isothermal minima for time steps of 30, 15, and 7.5 s are 4,013,924.35, 4,013,831.22, and 4,013,852.61 Pa, respectively. The last two differences have opposite signs. The same phenomenon occurs at 283.15 K and 293.15 K. The full plan therefore returns `insufficient` and code 3.

The [reduced plan based on relaxation](relaxation.json) shows what can be concluded at fixed model. Restarting the command with this second file yields the [report of 15 calculations](decision-relaxation.json). The temporal and spatial deviations at 288.15 K are 83.76 Pa and 0.39 Pa, respectively. The nominal margin is +13,372.31 Pa. Including the three temperatures, the last two deviations for each case, and the 1,000 Pa chosen for measurement, the margin ranges from +12,231.05 to +14,501.59 Pa. The temperatures of 293.15 K and 283.15 K respectively determine the upper and lower bounds. The decision `satisfied` for this subset does not resolve the rejection of the full plan.
