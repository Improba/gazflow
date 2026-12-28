# Pipe and time step refinement

The Rust [transient::adaptation](../../../back/crates/gazflow-core/src/transient/adaptation.rs) module enables replaying a study from its initial steady-state condition. It is used directly with `RefinementStudy::run`. The study service preserves its mesh choice and historical options. The [benchmark S5](../../../back/crates/gazflow-core/tests/transient_adaptation57.rs) provides a complete example with ideal gas and imposed schedule.

## Decision rule

The first mesh divides each pipe according to `max_cell_length_m`, with one cell per pipe if no maximum length is specified. The physical topology and identifiers remain unchanged. Each mesh preserves cells of equal length within a pipe. Resolution may vary from one pipe to another.

For each pipe, the calculation evaluates four maxima on the initial state and at the ends of all accepted time steps.

- The absolute pressure difference between the two ends of a cell measures spatial variation.
- The absolute pressure and flow rate differences at the same point between two consecutive dates measure temporal variations.
- The largest jump in molar fraction between adjacent lots, considering all constituents together, signals a material front.

Each difference is divided by the positive scaling factor provided in `RefinementPolicy` for the corresponding quantity-pressure in Pa, flow rate in kg/s, or molar fraction. The score is the maximum of these ratios. An imposed pressure change, a requested flow rate, or a hydraulic setpoint command results in at least one adjacent pipe achieving a score. The control also considers left boundaries, conditional actions triggered in the horizon, and regime transition intervals at stations.

A score equal to or greater than one indicates a pipe to be refined. The number of cells doubles with decreasing score, then by identical identifier, up to a limit of `max_cells` across the entire network. A pipe whose momentum model is already nearly steady-state retains its single cell. When only such pipes are designated, the time step can still be reduced. A persistent front and a permanent pressure drop may continue to designate a pipe at each cell. Thus, the indicators provide no error bound.

## Feasibility and evidence are preserved.

After each selection, the time step ceiling is halved. The campaign solves the steady state again with the same network and laws. A jump to 0 is imposed: the steady state from the left and the control from the right at the first step. A divergence between the configured dynamic friction and that of the model is rejected. The boundary fingerprint includes the mesh, the schedule, the gas parameters, and hydraulic closures. The campaign reconstructs pressures, masses, and possible historical records of lots or temperature from this solution. It does not transfer any quantity between two meshes. Two discretized steady states can have different initial inventories. The balance check is applied separately to each trajectory. External restart states and the reuse of a simulation prefix are excluded.

The calculation uses the [Courant inverse floor from the solver](07-numerics.md) on the new initial state. For a regular time step, its value equals the largest `Δx/(2 Λ)` among inertial cells, divided by the implicit stage fraction. This fraction is 1 for Euler, approximately 0.293 for TR-BDF2, and half in adaptive mode. The preliminary diagnosis searches over each imposed duration interval D for a distribution of `ceil(D / plafond)` equal time steps. Each step must strictly exceed the floor and reach the configured minimum. If the first interval is rejected, the limiting cell and the candidate grid are recorded in `TimeFloor`.

This projection fixes the properties at the start and assumes the ordinary method. It may be cautious during an Euler restart. It neither guarantees feasibility at subsequent states nor ensures tolerance precision. The controller then checks the actual stages, step growth, and events. Command and acceptance changes, as well as deadlines, must be met exactly. The requested output dates must already belong to this schedule.

The serializable campaign preserves the meshes, their initial states, all accepted steps from full runs, and the termination reason. Budgets limit mesh size per mesh, accepted steps per run, and total runs, including the initial one. Rejection or budget exhaustion reasons do not constitute convergence. The comparison between two consecutive runs provides, at exactly common accepted dates after the start, the maximum pressure deviations at nodes, flow rate deviations at both ends of each pipe, and total inventory deviations. Intervals of unresolved events remain attached to each series. No interpolation brings the series closer.

## Reproducible acceptance test

From the root of the deposit, the [Docker launcher](../../testing/cpu-budget.md) applies the CPU quota of the campaign.

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked --profile validation -p gazflow-core --test transient_adaptation57 -- --test-threads=1 --nocapture
```

Two horizontal pipes 4 000 and 500 m long share a source at 3 MPa absolute. The diameter is 0.8 m. The isothermal ideal gas is at 300 K with R = 500 J/(kg K). The implicit Euler calculation neglects friction and convection. The short branch remains at rest. On the longer branch, demand rises from 0 to 2 kg/s in 8 s and then stays constant until 24 s.

The uniform reference mesh of 125 m uses a time step of 0.25 s. Absolute deviations are maximized at twelve dates between 2 and 24 s, spaced every 2 s. This numerical comparison uses the same equations and the same solver.

A second proof uses the characteristics of linear equations. At the source with imposed pressure, the reflection doubles the variation of flow rate of the first incident wave. Before the next return, at three propagation times, the inlet flow rate is therefore `2 q_d(t − L/c)`, with zero demand before departure and `c = √(RT)`. The flow reaches 2 kg/s at `L/c + 4 s`. The rise from 10 to 90 % lasts 6.4 s, the plateau is at 4 kg, kg/s. For this continuous signal alone, the test interpolates linearly between the first crossings and accepted steps. The overshoot is measured on samples, without extrapolation.

### Ramp results

On the twelve common dates, deviations from the uniform reference case decrease across the three quantities.

| Mesh (cells of the stressed pipe + idle branch) | Time step upper bound | Outlet pressure | Inlet flow rate | Total inventory |
|---|---:|---:|---:|---:|
| Start, 4 + 1 | 2 s | 553.25 Pa | 0.5404 kg/s | 3.868 kg |
| Local recalculation, 8 + 1 | 1 s | 325.90 Pa | 0.3033 kg/s | 1.892 kg |
| Difference between these two meshes | | 227.35 Pa | 0.3165 kg/s | 1.976 kg |

The analytical comparison below measures the maximum at each series date. A negative deviation at the 50% date indicates an advance. The overshoot beyond the plateau is zero at all observed points on the four meshes.

| Stressed cells | Step | Maximum inlet flow rate deviation | Date deviation at 50% | Rise duration from 10 to 90 % |
|---:|---:|---:|---:|---:|
| 4 | 2 s | 0.781050 kg/s | −0.430198 s | 90% not reached |
| 8 | 2 s | 0.795407 kg/s | −0.281377 s | 90% not reached |
| 8 | 1 s | 0.543981 kg/s | −0.166962 s | 10.216 s |
| 32 | 0.25 s | 0.299167 kg/s | −0.006919 s | 7.401 s |

With a time step of 2 s unchanged, doubling the number of cells slightly increases the maximum inlet flow deviation. At 8 cells, reducing the time step to 1 s reduces this deviation and allows achieving the 90% crossing. The rise duration remains longer than the 6.4 s of the analytical solution, even on the uniform reference case. The phase error reduction therefore does not suffice to establish front accuracy.

### Counter-tests and limits

The benchmark covers the maintenance of the initial jump from 0 to 2 kg/s, the rejection of inconsistent models, the absence of marking at rest, mesh and time step budgets, the rejection of an incompatible restart, a static branch that blocks the shorter step, and the preservation of the quasi-steady-equation of state on an 80 m pipe. The quality acceptance test, including friction and gas constant dependent on mixture composition, transitions from pure methane to 5 mol% hydrogen within 8 seconds. It verifies front detection and mass and matter quantity residuals for each constituent at every time step across both grids.

These constructed cases do not cover conservative transfer between grids during computation nor thermal or instrumented network validation.
