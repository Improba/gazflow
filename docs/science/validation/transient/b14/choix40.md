# GasLib-40, two commands at station 4 with unchanged demand

The [two-day test](../../../../../back/crates/gazflow-io/tests/support/pair40.rs) asks whether station 4 can reduce speed after noon while maintaining service and gas inventory in the pipes. The decision is based on two synthetic settings of the [nominal case B14](journee.md). It assigns no price to gas and establishes no optimum.

## Choice made prior to calculation

| Physical instant | Pipe A | Pipe B |
|---|---:|---:|
| From 0 to 43,200 s inclusive | 7,000 tr/min | 7,000 tr/min |
| From 43,200 to 46,800 s | 7,000 tr/min | Linear ramp from 7,000 to 6,500 tr/min |
| From 46,800 to 86,400 s | 7,000 tr/min | 6,500 tr/min |

The steady-state references of [B14 sieve](../../../../../back/crates/gazflow-io/tests/support/b14_calibration.rs) outside outage at 60 bar absolute, indices 16 and 15, have accepted these two velocities at base demand levels of −1%, +1%, and +3%. At the base point, the incoming flow minus the outgoing flow from the station amounts to approximately 0.143929 and 0.133376 kg/s, respectively. The mechanical power is approximately 1.498 and 1.582 MW. Thus, the fuel flow and mechanical power vary in opposite directions on these two references. The fuel flow is retained as the indicator. These time-independent points are insufficient to establish the admissibility of the ramp and the day.

The benchmark restarts the full import of 40 nodes and 45 arcs, nominal conditions, isothermal closure, mesh, and B14 solver. A single steady-state solution provides a common initial state. The program reuses this state in read-only mode for two simulations from scratch. It preserves the three nominal feedings, including the imposed pressure of 6 MPa absolute at source_1. The five other stations are in derivation. The speed control applies to compressor_4 in config_1. The 25 hourly nodes of both calendars can differ only by this control. Both calendars use the same linear interpolation of demands and the physical limits of B14.

## Comparison rules

1. **Past and admissibility.** The benchmark checks the balance, 24-hour coverage, margins, balance, and B14 inventory. TR-BDF2 is configured with a time step of up to 300 s. Reductions and restarts are recorded. The prefix ends at noon inclusive. It must contain at least 144 accepted steps and be identical in number and fingerprint. Each step feeds the SHA-256 with the timestamp, the accepted state, and the station reports according to the B14 trajectory convention. The effective speed must follow the setpoint within the machine's normalized tolerance of 11,600 × 10⁻⁸ tr/min. The benchmark requires active compression on setpoint and zero fuel flow for the five derivations.
2. **Service.** Each outlet from sink_1 through sink_29 undergoes 24 checks, giving 696 mass values per day. For an hour with a linear profile, the requested mass is 1 800 times the sum of the two positive withdrawal rates at the endpoints, in kg. The measurement sums the `exit_mass_kg` fields over the accepted steps in the interval, following the [C11 service quadrature](../../planning/c11-service.md). The difference from demand and the difference between the two measurements are each limited to 10⁻⁶ kg per customer per hour. Each run publishes the step-end times in `accepted_times_s`, excluding the start at zero, and each customer's flows in the same order in `withdrawal_kg_s`. Positive withdrawal is the negative of the calculated net injection. A missing measurement is `null`. The comparison requires the same 288 timestamps from 300 to 86 400 s at 300 s intervals, with no resampling. For each of the 8 352 customer-time pairs, all absolute differences between A and its setpoint, between B and its setpoint, and directly between A and B must be at most 10⁻⁸ kg/s. Offsetting differences across customers or timestamps cannot replace individual checks.
3. **Derivations.** The outputs sink_3, sink_11, sink_19, and sink_25 respectively affect stations 6, 2, 3, and 1. The first term of TR-BDF2 requires proof of an open derivation mode, of signed flow rates at both ports, and of the absence of fuel. This proof comes from the initial equilibrium check and from the accepted time steps. In case of missing proof, the hourly mass is zero according to JSON `null`, and all classifications are rejected. A commanded flow never replaces a measurement.
4. **Inventory.** Each final mass in the pipes must be at least equal to the common initial inventory recalculated by integrating densities. The pipe that consumes the least must also leave at least as much inventory as the other at midnight. Comparisons are made on numerical values before rounding, without any drainage tolerance.
5. **Combustible.** The `fuel_samples_s_kg_s` pairs provide the time in seconds and the flow rate in kg/s at the start and at the end of each accepted time step. From the same history, the left and right rectangles sum the duration of the step multiplied by the initial or final flow rate of the step, respectively. The trapezoids take the average of these two sums. The three resulting values in kg are stored in `fuel_kg` in this order. It must be strictly ensured that the maximum flow in one pipe is below the minimum flow in the other. Overlap, including at a boundary, leaves the ranking open. This sensitivity test to integration does not provide any guaranteed bound on continuous consumption nor any independent on-site measurement.
6. **Rejeu.** On the first pass, `preferred` is transferred to `null`. A second process must recover the same complete object `evidence`, including prefixes, trajectories, hourly masses, inventories, fuel, margins, and diagnostics. Internal state fingerprints are recorded in the logs, without serializing all these states for external analysis. A rejection reproduced remains a rejection.

## Execution

After installing corpus B14 within the backend container limited by `/app/back`, execute the five short checks. They cover command identity outside expected variation, missing or compensated masses, two individually tolerated but incompatible deviations, an insufficient inventory, overlap of ranges, a different prefix, and a missing, differing, or duplicated replay log. For flow rates, the counter-test adds 0.75 × 10⁻⁸ kg/s to A and subtracts it from B at the same instant. Each flow rate then satisfies its setpoint, but the deviation of 1.5 × 10⁻⁸ kg/s prevents classification. The check also rejects a missing measurement and a truncated time series.

```sh
cargo test --release --locked -p gazflow-io --test transient_day_active pair40:: -- --test-threads=1
```

Launch the ignored benchmark in two separate processes. Preserve the complete output of each process under a different name, even if one test is rejected. The second process receives the first log for read-only access under `/proofs/first.log`.

```sh
cargo test --release --locked -p gazflow-io --test transient_day_active pair40::compare_days -- --ignored --exact --nocapture --test-threads=1
GAZFLOW_PAIR40_FIRST_LOG=/proofs/first.log cargo test --release --locked -p gazflow-io --test transient_day_active pair40::compare_days -- --ignored --exact --nocapture --test-threads=1
```

The `B14-PAIR40` line contains the JSON object. `replay` equals `pending` on the first pass and then `matched` or `invalid`. Read the reasons in `reason`, `replay_error` and the fields in `failures` of the two pipes. A final inventory or a daily fuel record that is missing is never zero. Classification limited to these two pipes requires both a consistent replay and all the above checks.

## Control outside the engine

The [independent reader](../../../../../scripts/choix40/controle.py) reconstructs the hourly demands and the 8,352 flow rates at the end of each time step from the [nominal setpoint file](interface.md). It requires both complete logs and the initial file, whose fingerprint it knows. It recomputes the three fuel integrals and checks the linepack balance, rejections, and trajectory fingerprints. It does not recompute the hydraulic solution. Starting from the root of the repository, execute

```sh
python3 -B scripts/choix40/controle.py premier.log second.log --nominal journees.b14 > choix.json
```

Output code 0 indicates a preference for this pair. Code 1 indicates that the comparison is inconclusive. Code 2 signals missing or inconsistent pieces. A single JSON summary is insufficient to reproduce this verification.

On the benchmark of December 17, 2026, the first 144 time steps coincide, and the 696 hourly mass flows have a maximum deviation of 1.10 × 10⁻¹¹ kg after ceiling rounding. The 8,352 flow rates compared between A and B are identical. The trapezoidal integral yields 12,435.13 kg of fuel for A and 11,998.17 kg for B. The final linepack of B is 162.53 kg higher than that of A. The fuel difference varies between 435.38 kg and 438.55 kg across the three integrations. These results are valid only for this pair, with the reference profile and the synthetic model.
