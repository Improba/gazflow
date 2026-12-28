# R08 · A single steady-state extension with four outlets

**Three additional outlets justify a common test.** The pre-selection uses the GasLib-4197 XML files and the detailed fields from the [reference A/B](README.md) on `hot_2476`. State B regulates `controlValve_116`. It corrected one outlet and three pipes without any new pressure overstep, leaving 697 nodes and 2,029 pipes outside limits. The pre-selection shows no effect on the other three outlets.

## Selection before computation

The [reader](group.py) removes one regulator at a time, without disconnecting other connections, even those with zero flow. Among 120 regulators, 103 have no internal derivation. For 78 of these 103, another path remains between the flanges. Among the remaining 25 cuts, the downstream side contains a source in four cases. Without a downstream source, two cases have no outlet, eleven have multiple outlets, and eight have exactly one outlet.

To reproduce the selection of B, a pipe tree with positive withdrawal is retained, without any downstream device. The proposed setpoint is the exact midpoint of the outlet bounds, applied at the downstream branch. The signed flows on the unique path, dead branches with zero flow, and outlet nodes are verified. It is also checked that this pressure, taken as a common reference for the sole preselection, falls within the downstream node ranges and remains below the pipe upper limits. The internally calculated pressure drop, based on the observed upstream pressure at B and fixed losses, must remain admissible, strictly positive, and the downstream branch must maintain a margin below the device's upper limit.

| Regulator | Output | Nomination (m³ normal/h) | Outlet range (Pa abs) | Setpoint (Pa abs) | Regulator flow, min to max (m³ normal/h) |
| --- | --- | ---: | ---: | ---: | ---: |
| `controlValve_116` | `sink_926` | 102.770033711 | 131 325 to 152 325 | 141 825 | −1 to 15 000 000 |
| `controlValve_17` | `sink_616` | 102.929104267 | 451 325 to 501 325 | 476 325 | −1 to 15 000 000 |
| `controlValve_62` | `sink_349` | 102.847313281 | 201 325 to 351 325 | 276 325 | −1 to 15 000 000 |
| `controlValve_120` | `sink_970` | 296.470226985 | 201 325 to 401 325 | 301 325 | −1 to 10 000 |

The XML volumes are expressed in thousands of m³ normal/h. The four withdrawals and their associated pipes accept values ranging from −15,000,000 to 15,000,000 m³ normal/h. The sign is negative on `pipe_656` and `pipe_3449` in the XML direction, and zero on `pipe_1166`. The sectors, including upstream branches, are disjoint. Their upstream networks remain shared.

The three new regulators each have two fixed losses of 75,000 Pa. With the upstream pressure measured at B, their internal pressure drops relative to the proposed setpoints would be respectively 9.088, 8.939, and 9.129 MPa, within the 0 to 12 MPa range. B leaves these three outlets above their upper limits and six pipes out of bounds-two on departure 62 and four on departure 120. Departure 17 has no pipe out of bounds. The outlet pressure may deviate from the setpoint due to topography and losses. The upstream pressures must also be remeasured.

Four additional outlets with single supply remain outside this test.

| Start | Reason |
| --- | --- |
| 28, `sink_178` | Direct outlet to the branch. The midpoint of 2,501,325 Pa exceeds the upper limit of 2,101,325 Pa. |
| 59, `sink_344` | Zero withdrawal and floating reference zone at B. |
| 64, `sink_352` | The midpoint of 901,325 Pa exactly coincides with the XML upper limit of the device. The preselection compares XML decimals to distinguish this equality from binary rounding. No additional tolerance is added to measurements. |
| 119, `sink_967` | An additional valve, `valve_140`, is part of the branch. |

## Experiment and termination criterion

A single state C starts cold from the same case. The [benchmark](../../back/crates/gazflow-io/tests/r08_4197_group.rs) reconstructs B, records its fingerprint before addition, and sets three additional setpoints. The model, the reference to `source_11`, the naming, the losses, and the thresholds remain those of [A/B](README.md#criteria-set-prior-to-testing). The controls are computational assumptions.

The grouped effect requires simultaneously four active flow regulators in direct flow, four setpoints constrained to within 1 Pa, a positive internal expansion, a service level of 10⁻¹² relative by volume at each outlet, and all local margins non-negative. This includes signed flow limits, nodes, valves, and internal pipe pressures. The full network balance and service remain mandatory. The eight zones with potentially zero flow are re-examined. Any change in the floating references or a new pressure node or pipe exceedance relative to B invalidates the grouped verdict.

Stop after C, even in case of rejection. The reader preserves solver failures and observed discrepancies. The other devices and overall feasibility remain to be studied. No conclusion is drawn regarding a day, a field setting, or any other outlet.

## Reproduction

Use the external corpus `DAT`, the complete A/B log `AB` from SHA-256 `a786d8a7265d48e47744b56d8c45486d8b36cb8d97f146fa9f5009e02acd3295`, and a new folder `OUT` outside the repository. The reader verifies the A/B log and the corpus. A new A/B launch does not replace this archived reference case. From the root of the repository, run the light checks before launching C alone.

```sh
a=scripts/r08-4197
python3 -B "$a/test_group.py" "$DAT" "$AB"
python3 -B "$a/group.py" "$DAT" "$AB" > "$OUT/screen.json"
rc=0
docker compose run --rm --no-deps -T back cargo test --locked --release \
  -p gazflow-io --test r08_4197_group c_group -- --ignored --exact --nocapture \
  > "$OUT/c.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/c.status"
python3 -B "$a/group.py" "$DAT" "$AB" "$OUT/c.log" "$OUT/c.status" > "$OUT/group.json"
```

Without journal C, the reader returns only the pre-selection. With journal and status, code 0 requires `group_effect=true`, code 2 signals a rejection or an unsatisfied criterion, and code 1 indicates an invalid proof. The two historical commands and their reader remain distinct from C. Data, detailed measurements, and journals remain outside the repository. Sources and attribution of GasLib are provided in the [A/B entry](README.md).

The [rejection of C and the reference case D](restart.md) distinguishes branch selection, solver failure at the reached point, and technical limits at departure 28.
