# Operating points and station report in 45037d4

The [reproduction patch](45037d4.patch) adds two tests and a read-only trace. The trace records the flow rate used during the hydraulic calculation, the calculated pressures, and the residual of each iteration of the external loop.

| Reference case | Hydraulic calculation | Published value |
|---|---|---|
| A-M17, gross flow rate exceeding 250 Nm³/s | 300 Nm³/s | 12 Nm³/s, estimated flow from downstream demand |
| A-M18, outlet with minimum of 65 bar | Network flow rate at retained iteration 1, 1718843038210514 | Initial network setpoint flow rate 1.08 |

A-M17 uses an injected state to isolate the publication function. The [complete network historical replay](../compressor-bypass-582/README.md) also provides a computed example of flow replacement.

For A-M18, the GasLib-11 station catalog associated with `CS01_entry03_N01` is linked to a small test line. At iteration zero, the flow rate is 1.08 and the pressures are 48,3717382654 and 52,2414731191 bar. At the next iteration, the flow rate is 1,1718843038210514 and the pressures are 48,3717382654 and 56,6860769609 bar. The report reproduces the flow rate reaching 1,1718842240041838 and the residual of this second iteration (3,5121537678 × 10⁻⁸). Its field `ratio_setting` nevertheless retains 1.08. The small discrepancy between the achieved flow rate and the actually used setpoint corresponds to two distinct fields. With the decision command disabled on the baseline, the first trial retained the flow rate of 1.08 and did not reproduce this defect.

On a copy of `45037d4`, apply the patch, prepare the GasLib-11 corpus and execute within the backend container:

```sh
GAZFLOW_COMPRESSOR_DECISION_VARIABLES=1 GAZFLOW_COMPRESSOR_OUTER_MAX_ITERS=16 \
  cargo test --release --locked --lib audit_l5c_ -- --nocapture
```

In v2, pressures and inlet flow rates come from the same state as the machine point. The requested setpoint and the active equation have two distinct fields. Tests `machine_candidate_enforces_discharge_setpoint_and_both_nodal_balances` and `drive_power_limit_replaces_unreachable_discharge_setpoint` verify these correspondences and the case of power saturation.

## Derivative of the capped law

A-M13 is replicated on an equivalent horizontal pipe of the historical version. With 50 and 55 bar at the ports and a target rate of 2, the ceiling depends on the downstream pressure. The slope of flow rate versus downstream pressure squared is +0,002243448, computed by centered difference. The slope used by the Jacobian is −0,036838223, in the same historical units of (Nm³/s)/bar². Apply the [patch A-M13](45037d4-m13.patch) to the audited commit and execute `cargo test --release --locked --lib audit_l5c_m13_ -- --nocapture`. The test v2 `active_power_limit_row_differentiates_the_actual_pressure_response` checks the saturated power line against the suction pressure. The control uses a centered difference of 1 Pa and a relative tolerance of 1e-6.
