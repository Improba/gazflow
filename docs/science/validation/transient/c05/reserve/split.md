# C05S · Two computed outputs for comparison of the first 324 steps

See the [measurements from December 17, 2026](mesures-c05s.md) for the verdict on C05S, the balances, and the actual computation conditions.

The [first reserve attempt](README.md) C05R reached 86 400 s with 350 steps rejected and a cumulative mass defect of 9.014 × 10⁻⁹ kg. It remains rejected. Its 322 initial records match those of the policy at 256 beyond duration and memory. Since 81 000 s, the reserve has directly joined 81 300 s, while the reference case at 256 s stopped at 81 150 then 81 225 s. Comparing lines of the same rank thus reveals different states at different time instants.

## Additional experiment

The [protocol C05S](split_protocol.json) has the SHA-256 `7550025ef7ad3a37ca57aeaf96aa3bca279086c61f8a6bbd4504ef710a6b53fb` fingerprint. Test `gaslib4197_split_outputs` starts from steady-state initialization. The reserve policy, limits, gas law, 25 hydraulic profile nodes, maximum time step 300 s, 24 hourly outputs, and tolerances remain unchanged. Two additional accepted states are required and preserved among the detailed outputs, totaling 26 retained states.

The parameter `output_times_s` controls result retention and does not shorten a step. The [daily benchmark](../../../../../../back/crates/gazflow-io/tests/support/day_profile.rs) also adds the two instants to the injection composition schedule with empty tables. In this case, without modification of the acceptance test, [next_break](../../../../../../back/crates/gazflow-core/src/transient/schedule.rs) fixes the interval end and `jumps_at` ignores the empty tables. The [controller](../../../../../../back/crates/gazflow-core/src/transient/step_control.rs) retains base compositions and its step selection and rejection rules. The construction does not subdivide any hydraulic ramp and does not reevaluate its boundary values. The schedule test compares the serialized structure with the original schedule after removing the two only empty tables. No solution state is interpolated.

This addition constrains the calculation schedule. It does not reproduce the rejected attempts at 256 and thus may alter states, including the last digits of residuals. Any difference in a common observation rejects the comparison. Calculation counters, resources, and subsequent states may also differ from C05R.

## Verdict and replay

The [reader](audit_split.py) requires the three original historical logs and the new log C05S in four adjacent folders. Each folder contains `proof.log` and the process code in `status`. The fingerprints of the XML files, protocols, and reference logs are verified. The first reserve must reproduce its rejection at step 323. The 256 reference case must retain its material rejection and the raw data must contain the full daily record.

Steps 323 and 324 must be accepted, detailed, and precisely dated at 81 150 and 81 225 s respectively. The reader reuses all C05R controls, including exact equality of common fields of step 324 except for duration and memory, hydraulic, mass, and constituent balance at 21 locations, inventories, and the actual capacity used on `pipe_1213` after 81 225 s. The 24-hour period is compared to the raw data without interpolation. Equality of recorded observations does not prove equality of complete fields.

From the backend container, first run the two short tests, then perform the separate measurement according to the [resources C05](../README.md#reproduction). Preserve the log and code of this latter test in the new folder `split`.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_4197_reserve gaslib4197_split_outputs -- --ignored --exact --nocapture
```

From the root of the repository, set `DAT` to the corpus and `RESULTS` to the folder containing `raw`, `reduced`, `reserve`, and `split`.

```sh
a=docs/science/validation/transient/c05/reserve
python3 -B -m unittest discover -s "$a"
python3 -B "$a/audit_split.py" "$DAT" "$RESULTS"
```

Code 0 confirms only `split_pass`. Code 1 indicates a rejection or incomplete evidence. No result from C05S retrospectively validates C05R or the 256-policy. The pressure verdict remains independent, and any observed violation excludes feasibility in pressure.
