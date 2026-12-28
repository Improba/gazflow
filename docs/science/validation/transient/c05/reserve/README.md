# C05 · Shared reserve after rejection at 256

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The [journal with 256 parcels per pipe](../README.md#rejection-at-256-parcels-on-december-17-2026) shows that local constraint saturation occurs with only 8,635 parcels distributed across 3,537 pipes, averaging 2.44 per pipe. The following test aims to exceed this point with a limited reserve. It retains raw reference cases and reduces the engine, global gas, schedule, mesh, tolerances, fusion rule, and hourly retention.

The [protocol](protocol.json) carries the SHA-256 `41f962378c741a5b6a2fc7f5e310e5c7f9e001b8d1aa12241a818824d9c4a2b7` fingerprint, fixed prior to this test. The [new test](../../../../../../back/crates/gazflow-io/tests/transient_day_4197_reserve.rs) has its own target Cargo. The three thresholds have distinct scopes.

1. The engine allows a maximum of **384 parcels per pipe**, including during transport sub-steps. Fusion classes remain anchored at zero with a width of 0.01. The same admission control applies to each input. An impossible insertion fails without truncating the queue or imposing a different average class.
2. At each accepted state, the benchmark accumulates positive overruns of 256 across all pipes. The shared budget is **128**, equivalent to an additional half-history buffer for the network. For example, 300 and 340 together occupy the entire reserve. The pair 384 and 257 is rejected. The histogram and pipe identifiers are published prior to control.
3. The benchmark also rejects an accepted state exceeding **10,611 parcels**, equivalent to three per pipe on average. This bound leaves a margin of approximately 23% compared to the last inventory at 256. It applies even when no pipe uses the reserve.

The two aggregated criteria pertain to accepted samples. A provisional allocation during a sub-step and copies of retained states remain outside their scope. The local bound remains applicable during transport. The memory peak of the process and that of the container are measured separately. This experiment does not modify any default behavior and does not guarantee coverage of a longer horizon.

## Check

The [Python reader](audit_reserve.py) verifies the fingerprints of the XML files, the policy, and the reference observations. Over the 324 time steps up to 81,225 s, it requires exact equality of all comparable fields with the reference at 256 off-execution and memory. The reference log includes, among others, the linepack, residuals, number of parcels, pressure extrema, and the fingerprints of node-sense pairs. The identity of these observations does not establish full field equality. The normalized fingerprint enables reusing a recalculated reference case whose execution time and memory peak differ. The fingerprint of the entire original log is also verified and reported by `original_control`.

The test success requires actual use of the reserve on `pipe_1213`, the 24 hourly outputs, successful process execution, and a cumulative hydraulic defect final value no greater than 10⁻⁷ kg in absolute value. The continuity of transport linepacks is verified step-by-step for mass and each of the 21 pseudo-components locations. Per time step and per day, the deviation between linepack variation and injections minus withdrawals and fuel must remain less than or equal to 10⁻¹⁰ times the maximum of the initial and final linepacks and the sum of positive exchanges. The transport linepack must also reach the hydraulic linepack at a relative difference of 10⁻¹⁰ at each time step. The reader uses quantities from the solver. It does not re-run the simulation or recalculate the composition.

The `reserve_pass` field pertains exclusively to this new test. The previous criterion C05 retains its two reference cases and its rejection threshold of 256. Comparison with the raw data is limited to common detailed hours, without interpolation. Pressure violations are published independently. A single violation is sufficient to exclude feasibility in pressure. The absence of violations in samples does not guarantee operational feasibility.

## Reproduction

Apply the [resource protocol C05](../README.md#reproduction), using the same corpus and constraints. From the backend container, launch the budget test followed by the day-long simulation in a new container with the target already compiled. Preserve the aggregated flows stored in `proof.log` and the process return code in `status` for each folder.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve shared_capacity_does_not_grant_each_pipe_a_second_budget -- --exact
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve gaslib4197_shared_reserve -- --ignored --exact --nocapture
```

From the repository root, replace `evidence` with the directory containing the three measurement folders. The last argument is optional during raw execution.

```sh
a=docs/science/validation/transient/c05/reserve
evidence=/evidence
python3 -B -m unittest discover -s "$a"
python3 -B "$a/audit_reserve.py" back/dat "$evidence/reserve" "$evidence/reduced" --raw "$evidence/raw"
```

The [additional reference C05S](split.md) retains the rejection of this first reserve and enforces two additional computed outputs to compare the 324 observations of the reference against 256.
