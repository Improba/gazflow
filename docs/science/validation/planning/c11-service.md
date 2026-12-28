# C11 · Mass service per customer and per time slot

**Review of December 26, 2026.** The case with two opposite initial errors is verified in isothermal storage and in [thermal relaxation](../../model/02-pipe.md#thermal-relaxation-storage). All other cases in this sheet use thermal relaxation.

The [replay of plans](c11.md) imposes constant mass flow rate nominations on each time slot. Boundary control and global balance do not always allow determining the mass received by a customer. The [service control](../../../../back/crates/gazflow-study/src/planning/service.rs) now measures masses by named outlet according to the flow of each stage retained by the solver.

## Two opposite initial errors

The [test](../../../../back/crates/gazflow-study/tests/planning_service.rs) uses two pipes of 1 km and 0.5 m in diameter, a source at 2.1 kg/s, two customers x and y at 1 kg/s, two 60-second time slots, and a perfect gas at 300 K. The initial pressure is 5 MPa absolute. The second pipe is oriented from y to the source and has a negative flow. The profiles provided at time zero give 0.99 kg/s to x and 1.01 kg/s to y. Mass flows at the end of each time step can exactly satisfy both nominations.

The previous calculation used the initial flow with a weight of 1/(2√2) at the first TR-BDF2 step of 10 s. It thus assigned to the first time slot 60 − 0.01 × 10/(2√2) kg for x and 60 + 0.01 × 10/(2√2) kg for y. The errors of 35.355 g canceled out in the global balance.

The [start check](../../model/ruptures57.md) now detects differences at each boundary before integration. The Euler restart applies both commanded flows from the outset. We require **60 kg per client and per minute**, 120 kg per client over the total duration, and 0 € difference between the two identical plans. Both laws achieve this result within tolerances.

The [delivery register negative test](../../../../back/crates/gazflow-study/src/planning/service.rs) injects separately the previous deviations of 35.355 g on the first of six time steps, in both directions. The sum of 120 kg in the first time interval remains exact. The register signals in both cases the failure of individual delivery, which prevents economic comparison. The mass threshold of 10⁻⁶ kg of C11 applies separately to each customer and each time interval. The flow rate threshold at the end of the time step remains at 10⁻⁸ kg/s, and the alignment between schedule and inventory maintains its upper limit of 1 kg.

The favorable reference case starts at 1 kg/s per client and then increases to 0.75 and 1.25 kg/s after the first minute. The two identical scenarios must yield 60 and 60 kg, followed by 45 and 75 kg, with a zero price difference. Another test inserts a connection without an initial flow profile at outlet x. A mass of x cannot then be assigned with this check. The hydraulic result remains usable, without a comparative amount.

## Measurement and decision

The [core](../../../../back/crates/gazflow-core/src/transient/study.rs) measures withdrawals as positive. The implicit Euler step uses the last calculated nodal flow multiplied by the step duration. For TR-BDF2, the [mass quadrature](../../../../back/crates/gazflow-core/src/transient/integrator.rs) coefficients weight the initial flow from the oriented pipe endpoints, the flow at the first stage, and the flow at the end of the step. The last two come from the calculated net injection with its sign reversed. The first uses oriented pipe profiles and verified bypasses. The [bypass test](../../../../back/crates/gazflow-core/tests/transient_exit_bypass.rs) checks both flow directions, both half-steps, restart, and refusal to fill a missing initial value with the demand. The state and its report must agree on station mode, flow at both ports, and zero fuel use. For the initial state, the comparison reproduces the conversion of flow to solver units and back to kg/s. There is no additional agreement threshold.

A component without verifiable history or capable of drawing fuel from outside renders the measurement unknown for the affected customers. This reserve applies to TR-BDF2 steps. The Euler observation directly uses the final nodal flow.

When the adaptive controller holds two half-steps, the [controller](../../../../back/crates/gazflow-core/src/transient/step_control.rs) adds their two mass flows only if both are known. The trial calculation on full steps and rejected steps is never counted in deliveries. The electricity cost and fuel consumption retain their previous integration only over accepted steps.

| Current situation | Result in report C11 |
|---|---|
| An absolute deviation measured exceeds `mass_balance_kg` over a time interval for a customer | Candidate rejected with reason in `reason`, even if deviations cancel each other |
| Missing evidence over a time interval | `measured_kg` is absent in the JSON sense of `null`, explanation in `service_unavailable`, no hydraulic rejection on this single reason |
| Thermal or composition tracking | The mass balance does not qualify the energy service and quality. Comparative amount unavailable |
| No candidate verified for a search | `comparison` equals `null`. Individual reasons and search coverage remain available |
| Absolute difference between two measured masses exceeds `mass_balance_kg`, historical data incomplete or modified, terminal inventory guided below | `savings_eur` equals `null` with `non_comparable_reason` |
| Two valid and comparable references | Reference plan cost is lower than guided plan cost |

The `deliveries` lines provide the customer, start and end times in seconds, as well as nominal and hydraulic masses in kg. They cover completed time intervals, including those in interrupted tests. The historical field `delivered_kg` preserves only the nominal cumulative values after nodal and mass checks. The comparison between two candidates also includes their respective mass flows. Two opposing deviations of 0.75 × 10⁻⁶ kg may each satisfy their respective nominations yet differ by 1.5 × 10⁻⁶ kg. The corresponding unit test simultaneously preserves the totals per customer and per period.

Both search orders continue to retain the cheapest verified candidate among the performed trials. No additional proposal is replayed to enable comparison when these two candidates are not comparable. Past control remains limited to the frozen decisions in the shared schedule and to the fingerprints of accepted states up to the cut-off. Inventory control is global. It does not guarantee identical final pressures at each node or identical residual values by gas origin.

## Scope and resources

Data collection is activated in replay C11. It is disabled by default in `TransientConfig`. It does not alter residuals, solver options, recovery documents, or the HTTP contract. It adds temporary associative tables per output, reads pipe endpoints, performs verified derivations using attempted TR-BDF2 steps, and accumulates by customer. The report retains one line per customer and per completed time slot for each candidate. This additional cost is not measured here. The [recovery C12](c12-prefix.md) retains these masses in memory and explicitly includes them in the integrity control of version 2 prefix. The JSON sample size does not measure this memory. The fingerprints of prior reports and their performance metrics belong to the version tested at the time.

In the limited backend container, since `/app/back`, execute

```bash
cargo test --locked --release -p gazflow-study --lib planning::service -- --test-threads=1
cargo test --locked --release -p gazflow-study --test planning_service --test multi_period_planning -- --test-threads=1 --nocapture
cargo test --locked --release -p gazflow-study --features c12-prefix --test planning_service --test multi_period_planning -- --test-threads=1
```
