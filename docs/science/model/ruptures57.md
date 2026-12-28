# S1. Command jumps and operating mode changes

This document concerns an intact pipeline. References are analytical integrals, balances, and numerical tests constructed. They cover neither pipeline rupture nor instrumented network measurements.

## Why did the balance close with 84.85 kg missing?

A pipe of 1 000 m in length and diameter 1 m contains a perfect gas at rest at 3 MPa and 300 K. Storage is isothermal, with `R = 500 J/(kg K)`. Starting from zero, the imposed flow rate at the inlet is 2 kg/s, and the outlet is closed. The [benchmark](../../../back/crates/gazflow-core/tests/transient_discontinuities.rs) requires `2 × 120 = 240 kg` of inventory increase by 120 s. It separately compares the prescribed integral, the hydraulic quadrature, the masses of the half-volumes recalculated from states, and, with transport, the parcel inventories. The absolute threshold for this benchmark is 10⁻⁷ kg.

The first weight of [TR-BDF2](../../../back/crates/gazflow-core/src/transient/integrator.rs) is `w₀ = √2/4`. The primitive `step_tr_bdf2` receives the recorded flow rate and the two stage conditions. With an initial flow rate of 0 and two stages at 2 kg/s, it integrates `120 × (0 × w₀ + 2 × (1 − w₀)) = 155,147186258 kg`. The deficit of 84,852813742 kg originates from the left trace used in the first term. The continuity residual compares the inventory to this same sum. It can therefore be very small despite the error on the setpoint.

This reference case shows a selection error of the first scheme in a study that imposes a step at `0+`. A standalone call to the primitive without indicating a discontinuity does not allow deducing the right trace at `0+`. For a direct call, use Euler at the rupture, then transmit the accepted state to TR-BDF2. The negative test preserves the raw call. A ramp from 0 to 2 kg/s over 120 s would yield 120 kg and alter the experiment.

## Calendar convention and restart procedure

- The sample at a rupture ends the interval with the left value. The right command governs the next interval. A ramp may coincide with a jump. Its endpoint is the left limit, followed by the start of the new step.
- In [the calendar](../../../back/crates/gazflow-core/src/transient/schedule.rs), the first entry of `with_left_limits` provides the prior law at zero. [Study preparation](../../../back/crates/gazflow-study/src/schedule.rs) stores the base before any profile overload. An injection omitted at a free node is zero. A study whose first profile differs from the base may therefore have a different fingerprint of the boundary conditions.
- For the injected composition and temperature, the steady state uses base values. An overload at 0 s that modifies one of these values triggers an Euler restart. The initial hydraulic control converts injections into normal volume using the right composition. An empty table of overloads at a later date restores the base values.
- Without explicit declaration, the [start control](../../../back/crates/gazflow-core/src/transient/study/initial.rs) also checks the nodal balance at flow boundary interfaces in contact with pipes, after contraction of lossless connections. It treats each group separately based on its inlet, outlet, or mass flow setpoint. Groups with imposed pressure have free flow. Tolerance and normalization follow those of Newtonian continuity. Internal imbalances within a pipe are insufficient to declare a jump. For a group connected only to components whose history may be incomplete, the left boundary must be explicitly declared.
- A steady-state calculation performed with a less strict tolerance may also trigger this restart, even with continuous setpoints. On the four [GasLib-4197 to 300 departures](../validation/transient/c05/relaxation57/README.md#separate-diagnosis-of-the-first-step-and-c4-rejections), the initial relative continuity is close to 3.94 × 10⁻¹³ for a transient requirement of 10⁻¹⁴. The Euler restart is numerical. It does not allow deducing a physical maneuver at zero.
- A discontinuity resets the factorizations and the derivative of the estimator. The [controller](../../../back/crates/gazflow-core/src/transient/step_control.rs) restarts in implicit Euler. Only the flow rate of the new stage contributes to the mass of the step. Previous densities, inventory, and state accumulations are preserved. Once the restart is complete, the TR-BDF2 stages use the reconstructed history. The controller itself remains discontinuous.

Controls cover start-ups with fixed and adaptive time steps, inversion from +2 to −2 kg/s after serialization, continuation with the same setpoint, two boundary jumps with zero sum, and the end of a ramp followed by a level of opposite sign. A restart using only hydraulic state and a new schedule verifies mass exchanges. It does not restore the controller's history nor the conditional actions still pending.

The [change composition reference case](../../../back/crates/gazflow-core/tests/transient_discontinuities.rs) imposes an injection of 2 m³/s at normal conditions through outlet `b`. The steady state is methane pure. The molar fraction of H₂ reaches 5 % at 0 s and returns to zero at 8 s. Despite the constant imposed volume, the expected mass at each step is `2 p_N M(x) Δt / (R T_N)` kg, calculated using the entering mixture molar mass and the universal gas constant. The test compares this integral to the hydraulic quadrature at the port and to the mass injected into parcels within 10⁻⁷ kg accuracy. It also checks the amount of H₂ injected and the residue of each constituent within 10⁻⁷ mol accuracy. The [replay](adaptation57.md) reconstructs the steady state on two then four cells, with time step upper bounds of 8 s and then 4 s. The reference case computes this integral directly without calling the solver's conversion function. It verifies the conversion chronology and matter conservation in the perfect gas model.

## Delay and isolation

On the same geometry, a valve connects the pipe to a prescribed pressure `3 000 000 + 500 t` in Pa. A strict threshold of 3,037,500 Pa has an exact boundary at 75 s. A delay of 60 s starts from the accepted detection. The test requires a bounding interval of the crossing with a maximum width of 4 s when the minimum width is 2 s. When the time step is blocked at 60 s, the actual interval is [60, 120] s, the detection occurs at 120 s, and the action is triggered at 180 s. The status `unresolved` and reason `time_tolerance` remain mandatory.

The valve flow rate remains that of the previous law at the action instant, then drops to zero. Once both ends are closed, the test checks at each time step the linepack and the spatial average pressure `M R T / V`, within an error of 10⁻⁴ Pa. Internal waves may persist. This identity applies to an isothermal ideal gas with constant cross-section. A point pressure, actual expansion, or maintaining a node with zero volume require other reference cases.

## Pressure preserved at the regulator closure threshold

The [reference case without storage](../../../back/crates/gazflow-core/tests/regulation_contract.rs) verifies the integrity and reopening of a pocket downstream of a regulator without any back-suction. The [temporal reference case](../../../back/crates/gazflow-core/tests/transient_discontinuities.rs) increases the inlet pressure at 500 Pa/s from 3 MPa and decreases the outlet setpoint at 500 Pa/s from 3.075 MPa. No fixed date is imposed for their intersection. A parallel pipe is connected to the inlet at a prescribed pressure. It does not contribute to the pocket volume.

Without losses or withdrawal, the regulator flow rate is zero. The linepack pressure follows the maximum reached since the start, defined as the minimum of the upstream pressure and the setpoint. This envelope amounts to `3 037 500 − 500 |t − 75|` Pa. The exact maximum reaches 3 037 500 Pa at 75 s, after which the linepack maintains this pressure. A stage observing the envelope at 15 s below the peak misses 7 500 Pa.

The symmetric test places the linepack upstream and imposes a downstream pressure that decreases at a rate of 500 Pa/s from an initial value of 3.075 MPa. The upstream setpoint increases at a rate of 500 Pa/s from an initial value of 3 MPa. The minimum reached by the maximum of these two laws gives this time the conserved pressure. The envelope amounts to `3 037 500 + 500 |t − 75|` Pa. Both configurations have the same exact isolation pressure and sampling errors of opposite signs. The reference case compares at each time step the calculated pressure to the extreme sampled value. It separately measures the final deviation from the continuous extreme.

The [stress reading](../../../back/crates/gazflow-core/src/transient/mode_change.rs) associates at the closure boundary both the pressure branch and the closure. Transitioning from this boundary to closure alone does not count as a mode change. Transitioning directly from a single pressure branch to closure does count and may trigger a re-execution of the Euler step. The intervals of the stations below do not cover these regulators.

On both orientations, implicit Euler and TR-BDF2 imposed yield the same deviations at 240 s, rounded to the nearest pascal. The sign is that of the exact pressure minus the computed pressure.

| Time step (s) | Downstream deviation (Pa) | Upstream deviation (Pa) | Rejections by computation |
|---:|---:|---:|---:|
| 60 | 7 500 | −7 500 | 0 |
| 30 | 7 500 | −7 500 | 1 |
| 15 | 0 | 0 | 0 |

At 30 s, the step crossing 75 s is replayed in Euler, without being able to reduce its duration. The two retained times, 60 and 90 s, are each 15 s below the peak. The TR-BDF2 stage at 77.574 s of the rejected test does not belong to the accepted trajectory. At 15 s, the peak lies within the grid and the absolute deviation remains below 2 × 10⁻⁹ Pa. The plateau of the first two grids and the alignment of the third provide no general convergence order.

This analytical case isolates a possible mechanism for error persistence. In [GasLib-4197](../validation/transient/c05/composition56/README.md), the pressure followed around `controlValve_78` is upstream and the network is coupled. Test cases without storage provide no quantitative correction for this network.

### Start of a stage with composition correction

For a pocket with no storage or mass transfer, the pressure history comes from the start of the hydraulic stage. For Euler and trapezoidal schemes, it is the accepted state at the beginning of the time step. For BDF2, it is the intermediate state computed by the trapezoidal method. The cell pressure history retains its two states. A composition correction reuses the provisional solution as a Newton iteration initial guess and maintains the same pressure reference throughout all corrections within a stage.

The [unit benchmark](../../../back/crates/gazflow-core/src/transient/study/tests.rs) places the pocket upstream of a pressure regulator, without a setpoint, with two fixed pressure losses of 1 bar. At zero flow, the absolute upstream pressure is `min(p_début, p_aval + 200 000 Pa)`. Starting from 55 bar, a downstream pressure of 54 bar leaves 55 bar in the pocket. A downstream pressure of 52 bar reduces it to 54 bar. If the trapezoidal scheme reaches this pressure before a downstream rise, BDF2 preserves the 54 bar from the trapezoidal state.

At zero flow and zero pressure margin, the derivative of the projection law can link the two pressures. A state with zero residual can then follow the downstream rise without any gas entering. At the end of each stage, the [boundary check](../../../back/crates/gazflow-core/src/assembly/system.rs) searches for an upstream pressure increase or a downstream pressure decrease at a valve or regulator on its closure boundary. The normalized flow must be strictly smaller in absolute value or equal to the continuity tolerance. The mode and pressure deviation use the study's relative tolerance.

The [solver](../../../back/crates/gazflow-core/src/steady/newton.rs) rechecks connectivity by temporarily removing pressure dependencies from these contacts. A freed pocket must have no storage, no pressure reference, and no mass transfer. If its pressure deviates from the initial stage state projection, this projection provides a new initial guess. A single restart solves the original equations within the remaining iteration budget. A second inconsistency rejects the stage. The rule for counting switches remains unchanged. The [replay on GasLib-4197](../validation/transient/c05/convergence58/README.md) separately verifies what can be observed on the coupled network.

## Station closure

The [inversion rule](04-station-control.md#closure-on-pressure-inversion-in-transient-mode) reads the pressures at the end of the trial. When this trial requests modifying the entire set of stopped stations, the controller first attempts a shorter interval using the previous set. Each attempt starts from the last accepted state. The reduction aims at halving the time step while preserving the minimum study scope, maintaining Courant's inverse criterion and allowing progression to the next imposed date. It stops when no strictly earlier end is valid, after a floor correction on the candidate state, or if the step originates from a previously declared discontinuity. The consistency check after changing the set is limited to two changes for the same due date. If the end of the trial changes again, the provisional choice is abandoned.

The Rust series and interruption diagnostics provide `station_switch_intervals`, including the station name, two accepted dates, and the boolean `logic_stopped`. A false value indicates lifting of the logical closure. A new setpoint may also remove the station from this rule. Since a steady state, initialization includes all stations marked `below_suction`. The first removal of this marker may correspond to a shutdown subsequently handled by the local rule alone. To conclude a reopening, verify the operating mode and actual flow rates at both ports. Abandoned trials produce no record. The interval measures the numerical decision resolution. It does not guarantee the presence of a physical root nor the absence of a shorter excursion between observations.

The [Case C10](../../../back/crates/gazflow-core/tests/transient_station_closure.rs) uses thermal relaxation, a mesh of 250 m, and a 60 s ceiling. It checks the direction of both switches, zero flow under closure, setpoint recovery, and pressures at both ports across all accepted states. The quasi-steady threshold provides a consistency reference. Inventory and inertia delay the transient response.

The piston has an adiabatic efficiency of 0.8 and its electric motor has an efficiency of 1. At each accepted state, the control computes power from ports with `e = 2/7` and `P = ṁ R T max(0, (p_b/p_a)^e − 1) / (0,8 e)`. It checks mechanical and electrical powers at 1 W, fuel consumption at zero, and equality of flows upstream and downstream at 10⁻⁹ kg/s. On Euler swing steps, the exchange is also recalculated using boundary flows multiplied by the step duration. The [case C9](../../../back/crates/gazflow-core/tests/transient_station.rs) separately covers a positive fuel draw in steady state operation.

The complementary criterion of 10⁻⁷ kg applies to the absolute value of the balance defect per step and cumulatively at each date. During ramp-up, the relative Newton continuity at 10⁻¹² is insufficient to maintain the cumul across both calendars. The tightened control modifies only this tolerance in transient mode, to 10⁻¹³. The steady state, storage law, and step limits are identical. This control remains distinct from the consistency check between the defect reconstructed by difference of two inventories and that published by the motor.

| Continuity tolerance | Minimum (s) | Maximum per step (kg) | Maximum cumulative (kg) | Maximum on Euler restarts (kg) | Criterion of 10⁻⁷ kg |
|---:|---:|---:|---:|---:|---|
| 10⁻¹² | 60 | 4.087 × 10⁻⁸ | 3.738 × 10⁻⁷ | 5.043 × 10⁻¹⁰ | Failure on cumul |
| 10⁻¹² | 1 | 4.087 × 10⁻⁸ | 3.830 × 10⁻⁷ | 5.019 × 10⁻¹¹ | Failure on cumul |
| 10⁻¹³ | 60 | 2.452 × 10⁻⁹ | 6.711 × 10⁻⁹ | 1.201 × 10⁻¹⁰ | Passed |
| 10⁻¹³ | 1 | 2.448 × 10⁻⁹ | 5.707 × 10⁻⁹ | 1.606 × 10⁻¹¹ | Passed |

It is necessary to distinguish between the success of the swing test and the balance qualification. The tests verify the threshold per step across the four calculations and require its adherence in cumul across the two tightened calculations. The journal preserves the verdict `passes_1e-7=false` from both current calculations. The most significant defect does not occur on Euler swing steps. Reducing the minimum step duration alone does not correct the cumul. Both tolerances yield the same swing intervals in this case.

| Minimum study duration (s) | Closure (s) | Reopening (s) | Step width (s) |
|---:|---:|---:|---:|
| 60 | from 2,400 to 2,460 | from 6,000 to 6,060 | 60 |
| 1 | from 2,424.375 to 2,425.375 | from 6,005.792 to 6,006.792 | 1 |

These time intervals connect two accepted states of the reference case C10 with identical ceiling values. The quasi-steady-state markers are 2 276.5 s and 6 000 s. The deviation from these intervals includes the pipe dynamics. Therefore, the reported widths do not bound the error relative to a physical measurement.

### Reading from the CLI.

To identify changes from CLI results, preserve `output_mode = all_steps`, verify that `accepted_steps` contains `accepted_step_count` states and that the horizon is fully covered. Read `compressor_stations[id].active_equation` at two successive dates `time_s`. A transition to `below_suction` signals a shutdown. The [local law](../../../back/crates/gazflow-core/src/elements/station/law.rs) may also provide this equation if the setpoint or maximum discharge pressure drops below suction. To attribute it to the [external loop](../../../back/crates/gazflow-core/src/steady/station_modes.rs), verify that the open station is in service and controlled by suction, inlet flow rate, or speed, and exclude local shutdown. A first switch also requires the initial mode. In case of ambiguity, retain the observed mode change and leave its cause undetermined. Filtered outputs or missing reports leave coverage incomplete. Conditional events preserve their own intervals within `conditional_monitoring.unresolved_intervals`.

### Test scope.

Continuous transitions between setpoint and active limit retain their [treatment in Newton](10-organes-pilotes.md#42-restart-after-a-mode-change). The Euler restart does not estimate the local error of the first discontinuity step. Rejections on C1, rejection budgets on C4 and C5, and the trade-off between overshoot and spreading on short pipes remain distinct counter-examples. See the [diagnosis of C1 and fronts](../validation/transient/b14/regularite.md) and the [coupled tests B14](../validation/transient/b14/manoeuvres.md). The replay of the [counterexample B13](../validation/transient/b13/README.md#switching-results-as-of-17-december-2026) on abrupt closure reproduces the five trajectories through duplication. The maximum relative overshoot is 0.0022 in fixed steps and 0.0176 in adaptive steps. With the on-board crude estimator, the first adaptive trial yields no usable series among the 64 test intervals. Each calculation terminates at 2,012771749 s with a normalized local error of 14.477923 on the smallest allowable step, 0,073462253 s. Changing the final date does not resolve this rejection.

A first variant waited for the time step to reach its lower bound before checking the interval by doubling. It reduced the overshoot to 0.0123 but required 40 steps instead of 30 for the reference case. It fails the 5% budget and is rejected. The [selected variant](07-numerics.md#on-board-estimator-option-error_estimator-embedded) checks the interval immediately upon embedded rejection after restart. On meshes of 120 and 60 cells, 30 and 20 accepted steps are obtained, including four Euler steps after closure in each case. It requires respectively 15 and 3 additional checks per doubling. With the same number of accepted steps, the computational load is therefore different. The overshoots are 0.0176 and 0.0065, and the normalized total variations are 1.0472 and 1.0196. The same thresholds of 0.018 and 1.05 apply. These two adaptive trajectories have a relative tolerance of 10 to isolate the front shape. They qualify no pressure at the operating tolerance level.

A series of synchronized measurements on an instrumented network remains necessary to assess the physical dating error.

## Reproduction

Starting from the deposit root, with sequential tests of the [computation budget](../../testing/cpu-budget.md).

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core \
  --test transient_discontinuities --test transient_station_closure \
  --test transient_events --test transient_restart --test transient_filling_exact \
  --test transient_exit_bypass --test transient_r03_isolation \
  -- --nocapture --test-threads=1
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core \
  --lib transient::schedule -- --test-threads=1
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-study \
  --lib initial_profile_preserves -- --test-threads=1
```

The closure B13 is now also included in regular tests. The following command specifically verifies the embedded estimator.

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core \
  --test transient_restart b13_estimators_euler_restart \
  -- --nocapture --test-threads=1
```
