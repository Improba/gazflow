# R08 · Resume control of C with the hydraulic state of B

**The reference case C remains rejected.** The Rust test has ended normally with an explicit solver rejection. The [grouped reader](group.py) returns code 2 and `group_effect=false`. The SHA-256 fingerprint of the log is `86277c8b7a8c061ecf9691f5bdd663d5ebc43b1a40ce711cd799891e4a5d3dc1`.

## What the rejection identifies

- **Structure.** The only connection of `sink_178` is `controlValve_28`, from `sink_112` to `sink_178`, without derivation. The nomination requires 855,740463203 m³ normal/h. None of the four devices commanded in C is on this branch. The [solver](../../back/crates/gazflow-core/src/steady/mod.rs) has passed the structural construction phase and failed during Newton resolution. The positive delivery nomination excludes here a zero-flow floating zone.
- **Reached state.** The [diagnostic](../../back/crates/gazflow-core/src/steady/isolation.rs) re-examines pressure dependencies on the failed iteration. The [active connection](../../back/crates/gazflow-core/src/assembly/system.rs) no longer links the outlet to the reference and does not fix its pressure. This diagnostic replaces the failure pattern and balance of the initial Newton failure. The log provides neither the faulty iteration, nor its pressures or flow rates, nor the first cause of stagnation. It does not prove any structural impossibility.
- **Limits.** At A and B, the flow rate is direct, 0.197610 kg/s. The upstream and downstream pressures are 9 717 895.78 and 9 567 895.78 Pa absolute. The pressure drop equals exactly the sum of the two losses of 75 000 Pa. The flow rate is between 0 and 15 000 000 m³ normal/h, the upstream valve exceeds its minimum of 1 101 325 Pa and the internal differential is 0 within the range of 0 to 12 MPa. The downstream pressure exceeds the technical ceiling of 2 101 325 Pa by 7 466 570.78 Pa and the nodal ceiling of 4 701 325 Pa by 4 866 570.78 Pa. The published mode is `outside_technical_limits`. These technical bounds do not govern the [control law](../../back/crates/gazflow-core/src/elements/regulator.rs). They are already violated in two converging states.

Without any setpoint or active flow rate bound on this device, the minimum branch compares the normalized flow to the normalized pressure difference, downstream minus upstream plus the two losses. When the normalized flow is strictly less than this difference, the local equation selects the flow and removes its pressure dependence. This mechanism is consistent with the diagnosis. A zero flow at a failed iteration does not follow from this.

## Additional test D

The [test](../../back/crates/gazflow-io/tests/r08_4197_restart.rs) provides the solver with 4,197 nodal pressures, 4,466 flow rates, and 755 internal pressures of B, reloaded from the archived A/B log. The command fingerprint remains that of C, `59ab1729896164e4c7273a02569ab8305f6dae8822568d990b7060fe124b0001`. The imposed flows, controls, tolerances, reference values, and limits remain unchanged. The quality is recalculated. The [Newton strategy](../../back/crates/gazflow-core/src/steady/newton.rs) may attempt pseudo-time integration and then revert to a cold start. The test distinguishes the solution path with or without an available initial guess. It does not isolate the first iteration nor identify any exclusive effect of the initial pressure.

A success in D would indicate that a numerical solution exists for these controls despite C's rejection. The reader imposes the criteria of the [grouped test](group.md), also checks the service and opening loss at start 28, and publishes its margins separately. An existing pressure overstep remains a feasibility failure. A new resolution failure would leave the diagnosis open. Stop after this single test.

## Execution

Open the original A/B log for read-only access under `/evidence/r08.log`. Use the historical references `AB`, `C/c.log`, and `C/c.status`, the external corpus `DAT`, and a new folder `OUT` outside the repository.

```sh
a=scripts/r08-4197
python3 -B "$a/test_restart.py" "$DAT" "$AB" "$C/c.log"
rc=0
docker compose run --rm --no-deps -T -v "$AB:/evidence/r08.log:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_restart d_from_b \
  -- --ignored --exact --nocapture > "$OUT/d.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/d.status"
python3 -B "$a/restart.py" "$DAT" "$AB" "$C/c.log" "$C/c.status" \
  "$OUT/d.log" "$OUT/d.status" > "$OUT/restart.json"
```

Without the two D files, the reader verifies only the reference cases. With them, code 0 requires `restart_effect=true`, code 2 indicates rejection or unverified effect, and code 1 indicates invalid proof. The two verdicts remain separate. Data and attribution are in the [A/B sheet](README.md).

The [isolated three commands test](isolated.md) retains the two rejections from C and D and proceeds from the only validated command of B.
