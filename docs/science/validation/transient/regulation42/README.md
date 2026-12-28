# R03 and R05, pressure-controlled valve operation

The [continuous control of the first contact](../regulation46/README.md) now bounds the delays of the mesh and the historical reference below for each maintained peak. It retains both rejections.

**Reducing the flow rate to 3 kg/s enables delivery of 68 kg in test A and 66 kg in reserved test B. Peak maintenance is rejected in both cases.** The valve opening does not immediately compensate for the withdrawal. The wave takes four seconds to reach the tank.

The six calculations from December 21, 2026, satisfy the [numerical criteria](criteres.en.md). However, in each of the six maintenance cases, the last instant fully served on the grid already exceeds the estimated contact time derived from the characteristics. It would therefore be too late to use this as a decision deadline.

## Test A, duration of two seconds

The demand drops from 7 to 3 kg/s at 5 s. The Darcy factor is 0.020. Over 256 cells, the valve command starts at 1.515625 s and full opening is reached at 3.515625 s. The return to 60% begins at 7.546875 s and ends at 9.546875 s. The reflected wave then reverses the flow at the tank connection, reaching −0.779 kg/s on this grid. **The valve opens a second time.** The movement starts at 13.859375 s and ends at 15.859375 s. In the continuous equations, the associated wave cannot reach the tank before the end of the test.

In the reference case with 2,048 cells, the three stages start at 1.498047 s, 7.535156 s, and 13.849609 s. The margin above the minimum at the end of the test is 0.998 kg in the reference case, compared to 1.284 kg in the 256-cell calculation. This result does not guarantee service beyond the sixteen seconds simulated.

| Cells | Step not rejected if maintenance (s) | Contact B07 (s) | Minimum in restart (kg) | End in restart (kg) | Maximum accumulated defect in restart (kg) |
|---:|---:|---:|---:|---:|---:|
| 64 | 5.5 to 5.5625 | 5.554791 | 11 238.527 | 11 240.023 | 2.692 × 10⁻¹⁰ |
| 128 | 5.46875 to 5.5 | 5.470749 | 11 238.496 | 11 239.536 | 4.729 × 10⁻¹⁰ |
| 256 | 5.421875 to 5.4375 | 5.436353 | 11 238.484 | 11 239.284 | 3.838 × 10⁻⁹ |

The first reference contact occurs at 5.412435 s. Even the start of the rejected step on the fine grid is late by 9.44 ms.

## Reserved test B, duration of four seconds

B has been executed after the check of A, with the same error bounds. The Darcy factor is set to 0.030. The load decreases from 7.5 to 3 kg/s at 4 s during the first opening. On 256 cells, the valve starts at 1.3125 s and reaches 100 % at 5.3125 s. The restart state must therefore preserve the intermediate position. The recall begins at 7.609375 s and ends at 11.609375 s. The flow rate toward the tank remains positive, with a minimum of 1.280 kg/s. The second opening starts at 15.421875 s and continues until the end of the test. The three reference orders start at 1.300781 s, 7.601563 s, and 15.386719 s respectively.

| Cells | Step not rejected if maintenance (s) | Contact B07 (s) | Minimum in restart (kg) | End in restart (kg) | Maximum accumulated defect in restart (kg) |
|---:|---:|---:|---:|---:|---:|
| 64 | 4.3125 to 4.375 | 4.339432 | 11 238.565 | 11 244.432 | 9.641 × 10⁻¹⁰ |
| 128 | 4.3125 to 4.34375 | 4.324185 | 11 238.540 | 11 244.242 | 3.274 × 10⁻¹⁰ |
| 256 | 4.3125 to 4.328125 | 4.316661 | 11 238.528 | 11 244.096 | 2.401 × 10⁻⁹ |

The first reference contact occurs at 4.310188 s. The three grids still serve the peak 2.31 ms after this date. At 256 cells, there is a mass deficit of 0.01849 kg on the rejected step. This mass pertains only to that step, whose duration varies with the grid.

## Maximum absolute deviations from the fine reference

The first three quantities cover the entire trajectory with reduction. The dates include all stages, end points, and the contact on the holding branch.

| Test | Computation | Tank (kg) | Connection flow rate (kg/s) | Pressure after valve (Pa) | Dates (s) |
|---|---|---:|---:|---:|---:|
| A | Characteristics of 1 024 | 0.00462 | 0.00467 | 6.35 | 0.00195 |
| A | Euler 64 | 1.02528 | 0.64947 | 1 118.63 | 0.14236 |
| A | Euler 128 | 0.53807 | 0.47153 | 726.09 | 0.05831 |
| A | Euler 256 | 0.28594 | 0.31684 | 460.05 | 0.02392 |
| B | Characteristics of 1 024 | 0.01031 | 0.00667 | 14.41 | 0.00391 |
| B | Euler 64 | 0.48705 | 0.48622 | 980.86 | 0.17578 |
| B | Euler 128 | 0.29690 | 0.37829 | 729.08 | 0.08203 |
| B | Euler 256 | 0.15079 | 0.27482 | 529.49 | 0.03516 |

The transition from 1 024 to 2 048 cells shifts the contact from 5.413783 s to 5.412435 s for A and from 4.311269 s to 4.310188 s for B. Both references thus place the first contact before the start of the six rejected steps. This agreement does not bound the error on the continuous solution.

## Calculations and checks

The [protocol](criteres.en.md) was defined prior to the two scenario calculations. Its SHA-256 fingerprint is `65581c6066ca720362f6975b740ba54de61537c29f2569b75d93955e49f269e1`. The [Rust benchmark](../../../../../back/crates/gazflow-core/tests/regulation42.rs) uses the Cv valve, the transient network, and the B07 tank from the core. The two-threshold control and model coupling belong to the benchmark. A run here corresponds to the path from 60% to 100% or the reverse path. Pressure measurement is transmitted with no delay. The two thresholds correspond to 11,245 and 11,247 kg.

A time step without a tip control first ensures equilibrium with friction. At each service step, the position setpoint is computed once. The benchmark iterates over the inlet flow rate of the tank and its final pressure, using the same Cv. Transitioning from a pipe to a tank is an injection. In reverse, returning flow to a pipe is added to the suction demand and then subtracted from the delivered mass. Comparing the gain of the two inventories against the source input minus delivery eliminates this internal exchange.

At the decision date, the tip maintenance test progresses on a copy of the last complete state. A rejected step neither modifies the credited service nor the inventory nor the position. The B07 contact date assumes constant inlet flow rate found in the step. The rejection curve describes the tested mesh, without guarantee of enclosing the continuous solution. Returning to 3 kg/s starts from the decision state on a new solver, without reusing factors from the rejected branch.

## Reference

The characteristic-based calculation uses the same physical equations. It computes the control as a number of course steps from the tank mass. It neither calls the network solver, nor the valve, nor B07. Let Z = c/A = 1 600 Pa/(kg/s). The two invariants q ± p/Z are transported across a cell along with the Darcy term from the starting point. For an invariant received w⁻ at the head, the pressure after the valve is Z (5u − w⁻). At the other end, the flow rate is w⁺ − M/4. The implicit tank balance directly yields following mass M_next = [M_previous + Δt (w⁺ − demand)] / (1 + Δt/ 4). Interpolation between two masses provides the reference contact date.

## Replay and range

In the validation container under `back`, within the [project budget](../../../../testing/cpu-budget.md), execute `cargo test --locked --profile validation -p gazflow-core --test regulation42 -- --include-ignored --nocapture --test-threads=1`. The standard test uses A over 64 cells with a reduced reference of 512 cells. The extended campaign employs both references and the three meshes from the protocol.

This synthetic benchmark of sixteen seconds neither validates an actuator at a site nor a variable friction law. The Cv varies linearly with position and the flow remains critical. Thermal effects, sensor dynamics, and communication delays are absent. It adds no control to the HTTP service nor to the interface.
