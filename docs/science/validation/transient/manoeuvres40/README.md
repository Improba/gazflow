# R03 and R05, autonomy after a five-second peak

**A peak of 7 kg/s sustained until 6 s is rejected on all three grids. Reducing it to 3 kg/s at 5 s allows serving the 68 kg demand over 16 s.** In both cases, the regulator reaches its 5 kg/s limit. The demand reduction at the tank arrives too late at the regulator to avoid the bump. It takes four seconds for the wave to propagate back up the pipe.

The [protocol](criteres.en.md) defines the scenario, thresholds, and a reference based on characteristics before the calculation of the three grids. Its SHA-256 fingerprint is `1249e87a113b0dbd3716704011436e2ca11869dce272ec76cedf4156430dbec9`.

## Results from December 21, 2026

| Cells | Time step (s) | Last served instant at 7 kg/s (s) | End of rejected step (s) | Contact B07 (s) | Bump occurrence in both scenarios (s) | Pressure recovery after reduction (s) |
|---:|---:|---:|---:|---:|---:|---:|
| 64 | 0.0625 | 5.5625 | 5.625 | 5.588275 | 5.1875 | 13.75 |
| 128 | 0.03125 | 5.5625 | 5.59375 | 5.566796 | 5.1875 | 13.78125 |
| 256 | 0.015625 | 5.546875 | 5.5625 | 5.555993 | 5.171875 | 13.78125 |

All three grids pass the criteria. **Even the lower bound of the curve is late** compared to the exact 5.545177 s limit. On 256 cells, contact B07 detects a delay of 10.8 ms and the end of the rejected step a delay of 17.3 ms. Using the last served instant by the solver as a guarantee of autonomy would here lead to exceeding the limit. The expected pressure recovery time, at 13.74992 s, does not systematically improve with mesh refinement.

| Cells | Tank inventory at 16 s (kg) | Maximum inventory deviation from characteristics (kg) | Maximum defect in the cumulative global balance during restart (kg) |
|---:|---:|---:|---:|
| 64 | 11 249.2629768 | 0.4387404 | 3.362 × 10⁻¹⁰ |
| 128 | 11 249.2555446 | 0.2361429 | 3.497 × 10⁻¹⁰ |
| 256 | 11 249.2751860 | 0.1246880 | 2.666 × 10⁻⁹ |

The maximum inventory deviation along the trajectory after the reduction decision decreases with mesh refinement. It reaches a maximum of 49.9 Pa on the fine grid. The inventory at 16 s remains below its initial value, as in the reference case.

## Connection and reading of timestamps

The [Rust test](../../../../../back/crates/gazflow-core/tests/manoeuvres40.rs) couples the transient network and the B07 tank. At each step, it proposes the inlet flow to the tank, simulates its inventory, and solves the network with the corresponding final pressure. The measured outlet flow on the network feeds into the next test. Only a solution satisfying both balances and the demand advances the service clock. At 5 s, the calculation preserves the complete state and attempts both decisions, restarting from the same profile in the pipe.

The rejection interval extends from the last served step to the end of the first unserved step. In this final step, B07 also provides a date assuming constant implicit connection flow. The tank is then at its minimum, with gas still present. This internal date is not a network solution on a shortened step. The discretized interval does not guarantee the enclosure of the continuous solution. Switches are dated at the first accepted state in the new mode.

## Replay and limits

In the validation container, since `back`, under the [computation budget](../../../../testing/cpu-budget.md) of the project, execute `cargo test --locked --profile validation -p gazflow-core --test manoeuvres40 -- --include-ignored --nocapture`. The standard test covers both decisions at 64 cells. The extended test replays the three grids with error decay control.

This synthetic tankless network with no friction verifies a wave reflection and an ideal regulator with instantaneous action on a serial network. The tank is connected by the test to the public functions of the core. No new catalog element or HTTP path is delivered. The maneuver corresponds to a voluntary return to the base demand, without following a mechanical closure, an actuator law, or prolonged saturation. The 16 s test neither validates a day of operation nor a real site.
