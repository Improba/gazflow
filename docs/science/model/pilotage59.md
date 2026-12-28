# Restore gas inventory via ramps at inlet points

The [GazFlow-study pilot](../../../back/crates/gazflow-study/src/planning/pilotage.rs) sets future setpoints for a transient study. It searches for the requested gas mass across all pipes at instant `duration_s`. The field `target_stock_kg` fixes this mass in kg. Its omission requires recovery of the initial inventory. The [command-line acceptance test](../validation/planning/stock59/README.md) adds a finer time step control to the setting.

## Three different deviations

For a control command $u$, the solver provides the inventory $M_k$ and the net mass $Q_k$ entered during the accepted step $k$, with fuel derived according to the station model. The pilot publishes three quantities in kg.

| Field | Definition | Usage |
|---|---|---|
| `stock_change_kg` | $M_N-M_0$ | Physical variation of inventory over the time horizon |
| `stock_error_kg` | $F(u)=M_N-M_\star$ | Signed deviation from target, with absolute value strictly below `stock_tolerance_kg`, at most 1 kg |
| `max_balance_error_kg` | Largest absolute error across time steps, engine accumulations, and recalculated accumulations | Independent target check, at most `balance_tolerance_kg`, capped at $10^{-7}$ kg |

The [control](../../../back/crates/gazflow-study/src/planning/pilotage/verification.rs) recalculates at each time step $M_k-M_0-\sum_{j=1}^k Q_j$ by summing flow rates with rounding compensation. It also preserves the error from each time step and its signed cumulative maximum. Thus, merely recovering the requested mass is never sufficient to establish mass conservation. The balance calculation reuses the hydraulic quadrature from the engine. It neither validates field measurements nor energy or constituent balances.

## Sensitivities and distribution of the correction

Each control designates an existing point on a linear pressure absolute profile in Pa or injection rate in kg/s at an inlet node. The previous time instant of this profile must reach or exceed the freeze date `frozen_until_s`. Initial states, model, and other setpoints remain fixed. The first integration serves as a benchmark and must already satisfy operational and balance limits.

At each iteration, the [correction calculation](../../../back/crates/gazflow-study/src/planning/pilotage/correction.rs) separately shifts each control $u_i$ in both directions of 0.1 % of its declared range $s_i=u_i^{max}-u_i^{min}$. The setpoint bounds and the network bounds limit the perturbation. The two acceptable responses provide the secant slope $g_i$ in kg/Pa or in kg/(kg/s). At a bound or if a test fails, the current state replaces the missing test and the unavailable direction is blocked. A zero or unavailable slope freezes this control during the iteration. The ratio associates each slope with the tests and retains the rejections.

For an initial program $u^0$, weights $w_i>0$, and a current program $u$, the correction proposes a vector $v$ by minimizing

$$ \frac12\sum_i w_i\left(\frac{v_i-u_i^0}{s_i}\right)^2 \quad\text{sous}\quad F(u)+\sum_i g_i(v_i-u_i)=0, \qquad l_i\leq v_i\leq h_i . $$

The displacement is referenced to the declared tuning capacity. For each value of the multiplier $\lambda$, the command-wise solution is $u_i^0+\lambda g_i s_i^2/w_i$, brought back into $[l_i,h_i]$. The linearized response is non-decreasing in the broad sense. A dichotomy on the multiplier enables saturation of one input and redistribution to others. When zero is inaccessible, the pilot attempts the nearest endpoint.

The linear model is used solely to prepare the test. The full transient determines its acceptability. Only a strict decrease of $|F|$ can replace the current program. In case of failure, the pilot halves the displacement up to eight times. It may also attempt each input individually if the full joint correction fails. It stops as soon as the target is reached, the first blockage occurs, or the fixed budget is exceeded. With $n$ commands, one iteration requires at most $2n$ perturbations, nine joint trials, and $n$ individual trials. The reference, confirmation, and final control rejections are added to this cost. The search is local. It neither guarantees economic optimality nor establishes global infeasibility in case of failure.

## Operating limits and fixed controls

Control applies to the initial state and to **each accepted step end**, even if the study only publishes selected instants. It compares nodal pressures and node injections. It checks inlet flows to facilities and flow at each pipe point. It also enforces the pipe pressure ceiling at all points and the valve differential limit at the absolute value of the pressure difference, even for a closed valve. The engine signals violations of technical limits of regulators and station envelopes. Such violations-such as a faulty check valve or regulator, an interrupted integration, or an unresolved conditional event-exclude the test.

Additional station limits concern total mechanical power at shafts and, if requested, fuel in kg/s. The pilot uses the sum of driving powers or a simplified compression point for power. An active simplified model does not allow verification of a fuel limit. A departure based on provided profiles enables reconstruction of a node flow from the extremities of the pipes serving it. If such data are missing for a bounded flow or if the network includes a station or a regulator, a steady-state start is required to verify the initial operating state of components. Excursions between controlled instants remain possible.

The freezing date must belong to the accepted grid or be zero. The past fingerprint includes the initial state, serialized samples, diagnostics, and balances up to and including this date. It must match the fingerprint of the reference case with unchanged grid. The pilot serializes and re-reads the retained program, replays it **from the beginning**, and compares the fingerprint of the entire trajectory and the test report. The field `verified` designates only this confirmation on the control grid. A finer local control retains the effective mesh and the setpoints. The report provides the largest acceptable time step on the study and on the part subsequent to the freeze (`max_step_after_freeze_s`). These two measures allow detecting a limited reduction limited to the already executed past. A finer time step rejection preserves the proposal for diagnostics and prevents concluding to its acceptance on both grids.

The compilation option `c12-prefix` enables restart of probes and corrections within the [restricted domain of C12](../../../back/crates/gazflow-core/src/transient/prefix.rs). The kernel verifies three nodes and three connections, 180 steps of calculation, an ideal gas without transport, six fixed steps of 10 s in TR-BDF2 up to 60 s, without Euler restart or rejection. A local session starts at the first probe. It is linked to the calculation inputs and limited to 16 passes. The observations from the six steps are reinserted in order. An ineligibility, an interruption, or a different prefix fingerprint disables restart and triggers a new attempt from the origin. `prefix_reused_steps` and `prefix_fallbacks` allow distinguishing these situations. The reference case with two pipes reuses no state.

## Reschedule a request

The function `replan` takes the previous program and its revised copy. It allows only future flow changes at outlet nodes. A ramp starting before the freeze date is excluded. The point dates, input setpoints, events, grid, and initial state of the original program must remain identical. The function replays the old program under the request and on the provided network, verifies the past fingerprint, then recomputes sensitivities around the previous setpoints. A further fine-grid control remains necessary. This procedure does not recalibrate the state against measurements and does not search for a solution from a trajectory already outside operational limits.

## Nature of the proofs

The [integration tests](../../../back/crates/gazflow-study/tests/pilotage.rs) compare sensitivities and a saturation distribution against the analytical integral of ramp profiles on the [synthetic network](../validation/planning/stock59/case.json). Over the last 120 seconds, increasing the final setpoint by 1 kg/s adds 60 kg. To charge an additional 120 kg beyond the initial inventory with a final demand of 3 kg/s, the inputs must reach a total of 5 kg/s. Weighting factors of 1 and 3 would yield 3.25 and 1.75 kg/s. The 3 kg/s ceiling imposes 3 and 2 kg/s, then 3 and 2.25 kg/s after raising the demand to 3.25 kg/s. This example verifies mass sharing and mass balance.

The gas engine station control compares power against the isentropic expression of an ideal gas at a fixed efficiency and compares fuel against the prime mover curve. Other controls rely on internal replay or step analysis. These tests do not measure industrial source availability nor accuracy on an instrumented network.

In the backend container, since `/app/back`, the following commands verify the current mode and experimental restart.

```bash
cargo test --locked -p gazflow-study --test pilotage --test multi_period_planning
cargo test --locked -p gazflow-study --lib planning::pilotage
cargo test --locked -p gazflow-study --features c12-prefix --test pilotage --test multi_period_planning
```
