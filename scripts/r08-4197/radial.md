# R08 · Twelve terminal sectors regulated simultaneously

**G is a steady-state calculation assumption.** The public designation `hot_2476` fixes the flow rates. None of the twelve regulators retained has a published local setpoint in the XML. The pressure values proposed below are derived from network bounds, without post-measurement adjustment. The [reference case A/B](README.md) provides the same total gas, the same nomination, the same losses, and the same reference to `source_11`. All other controls remain those of B.

## Selection rule before calculation

The [reader](radial.py) sequentially removes each of the 103 regulators without internal derivation. It retains all other connections, even those with zero flow. Among the 78 departures, one alternative path remains between the branches. Of the remaining 25, four downstream sections contain a source, four others include a device or a connection other than a pipe, two contain a loop, and three provide no net positive withdrawal in a tree without injection.

The remaining twelve sectors are disjoint, including upstream branches. They cover 111 downstream nodes and 99 pipes. The 36 outlets total 11,518.677 m³ normal/h, of which six outlets have zero flow. Departure 28 directly feeds its outlet. The absence of a downstream pipe is accepted. The eight potentially floating zones of the A/B control remain separately verified.

For each tree, the lower bound is the maximum of the downstream node minima. The upper bound is the minimum of the downstream node ceilings, pipe ceilings, and the downstream regulator branch. The midpoint maximizes the smallest margin under the simplified assumption of uniform pressure. It corresponds to the regulator branch setpoint. The full calculation must still verify the actual pressures obtained in each parcel. The upstream boundary and internal differential are first controlled using the upstream measured value in B, then using the calculated values in G.

| Start | Outputs | Common interval (absolute Pa) | Setpoint (Pa abs) | Overflows in B, nodes, and pipes |
| --- | ---: | ---: | ---: | ---: |
| 17 | 1 | 451 325 to 501 325 | 476 325 | 1 |
| 27 | 2 | 901 325 to 1 601 325 | 1 251 325 | 2 |
| 28 | 1 | 301 325 to 2 101 325 | 1 201 325 | 1 |
| 47 | 3 | 105 325 to 301 325 | 203 325 | 5 |
| 62 | 1 | 201 325 to 351 325 | 276 325 | 3 |
| 64 | 1 | 701 325 to 901 325 | 801 325 | 3 |
| 67 | 11 | 501 325 to 801 325 | 651 325 | 42 |
| 82 | 7 | 1 201 325 to 1 601 325 | 1 401 325 | 9 |
| 113 | 4 | 501 325 to 1 101 325 | 801 325 | 13 |
| 115 | 3 | 301 325 to 481 325 | 391 325 | 6 |
| 116 | 1 | 131 325 to 152 325 | 141 825 | 0 |
| 120 | 1 | 201 325 to 401 325 | 301 325 | 5 |

The rule retrieves the settings from B, E62, and [F120](scaled.md). It modifies the definition of tests 28 and 64, previously excluded. At test 28, the regulator branch ceiling is lower than that of `sink_178`. The midpoint of the sole outlet interval would have exceeded the technical limit. At test 64, the same calculation would have placed the control exactly at the device ceiling.

The [test Rust](../../back/crates/gazflow-io/tests/r08_4197_radial.rs) keeps 116 in service at 141 825 Pa. For the eleven other departures, the initial guess preserves the pressure ratios from B by repositioning the valve to its setpoint, as done for F120. The benchmark traverses the pipes in both directions and adjusts 107 nodal pressures and five internal pressures. All initial flows remain those from B. The reader reconstructs these values from the XML cuts and verifies the SHA-256 of the complete initial guess, `504198496c543462b6ff43216c417bc655272f5a11460c7ea28534ff48a22492`.

## Criteria and limits

- Require mass balances and full delivery of the nomination according to the [A/B criteria](README.md#criteria-set-prior-to-testing). Independently check each outlet of the twelve sectors with a relative volume error of 10⁻¹². A null nomination must remain null.
- Verify the direction and mass flow rate of each pipe by summing the withdrawals beyond its cut. The unique path accounts for dead branches and negative flows according to the XML direction. The allowed deviation is that of the benchmark continuity. For volume-normal limits, check the signed nominal sum and the observed flow converted to each outlet's normal volumetric density within the same sector and with positive flow.
- Require twelve active regulators in direct flow, within 1 Pa of their valve setpoints. The internal expansion must be positive. Preserve the two losses of 50 000 Pa from node 115, 100 000 Pa from node 116, and 75 000 Pa from the other ten devices. No tolerance is allowed on technical limits, nodal pressures, or pipe upper bounds, including internal points.
- Correct **the 28 nodes and 62 pipes** outside B's limits in these sectors. Verify their identifiers and reject any new pressure overstep elsewhere. The preservation of all floating references from B is mandatory. The check re-examines the eight zones, particularly cuts 83 and 81 of the `innode_3139` island.
- Retain the rejections of tests [C, D](restart.md), [E17 and E120](isolated.md). Test E17 restored `sink_616` without new oversteps but reduced the closure margin of node 83 to zero, eliminating a floating reference. An improvement on other sectors does not compensate for this deviation if it reappears in G. The reader also publishes the margins and flows of each tree when convergence is achieved.

A success pertains only to this steady-state condition, these twelve sectors, and these criteria. It neither validates the remaining components, nor the pressures still outside limits, nor a full day of delivery. A solver failure does not suffice to conclude that the nomination is impossible.

## Reproduction

Use the external corpus `DAT`, the journal A/B `AB`, the historical measurement folders `C`, `D`, `E`, `F` containing the original journals and status files, and a new folder `OUT` outside the depot. The trace of E is re-read from the archive. The resolution G uses the kernel without the diagnostic probe.

```sh
a=scripts/r08-4197
python3 -B "$a/test_radial.py" "$DAT" "$AB" "$C" "$D" "$E" "$F"
python3 -B "$a/radial.py" "$DAT" "$AB" "$C" "$D" "$E" "$F" > "$OUT/preflight.json"
rc=0
docker compose run --rm --no-deps -T -v "$AB:/evidence/r08.log:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_radial g_radial_sectors \
  -- --ignored --exact --nocapture > "$OUT/g.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/g.status"
python3 -B "$a/radial.py" "$DAT" "$AB" "$C" "$D" "$E" "$F" "$OUT" > "$OUT/radial.json"
```

Without a G folder, only the pre-check is performed. With G, code 0 requires `radial_effect=true`, code 2 indicates a rejection or an unsatisfied criterion, and code 1 indicates an invalid proof. The sources and attribution of GasLib are listed in the [A/B sheet](README.md).

## Measurement G of December 18, 2026

**The twelve sectors simultaneously satisfy the local criterion.** The fixed reader prior to the measurement returns `radial_effect=true`. The comparison with B exactly recovers the expected 28 nodes and 62 pipes, with no additional disappearance or appearance of overloads. The 36 outputs total 11,518.677 m³ normal/h delivered. The six zero nominations remain zero.

| Steady-state measurement | B | G |
| --- | ---: | ---: |
| Nodes outside limits | 697 | 669 |
| Pipes outside limits | 2 029 | 1 967 |
| Floating references | 7 | 7 |
| Pressure of sink_178 (absolute Pa) | 9 567 895.78 | 1 201 325.00 |
| Downstream margin of regulator 28 (Pa) | −7 466 570.78 | +900 000.00 |

The twelve regulators are active in direct mode. Only the eleven newly added regulators change mode. The maximum deviation from setpoint is below 10⁻⁹ Pa in recorded values. The outputs `sink_349`, `sink_926`, and `sink_970` reach respectively 276,212.21, 141,841.05, and 300,337.38 Pa absolute. The minimal nodal margin of the perimeter amounts to 10,483.95 Pa on `sink_926`. Regulator 28 delivers 855,740463203 m³ normal/h to `sink_178`. Its internal expansion reaches 8,366,570.78 Pa, and the two losses of 75,000 Pa are preserved.

At time step 17, `sink_616` is restored to 476 290.86 Pa absolute. Regulators 83 and 81 remain closed with zero flow and closure margins of 14 177.17 Pa and 130 671.02 Pa, respectively. The reference value for `innode_3139` remains at 9 631 099.84 Pa. The seven identification tags and floating-point reference values match those in B. E17 is rejected in its own test, where regulator 83 had reached zero margin. The path difference and simultaneous controls do not allow attributing the maintenance of this reference to a specific adjustment.

After 26 iterations of acceptable quality, the maximum nodal defect is 5.56 × 10⁻¹³ kg/s, with an admitted limit of 4.155 × 10⁻¹⁰ kg/s. The maximum defect between a pipe or regulator flow and the signed sum of the twelve sector withdrawals is 4.55 × 10⁻¹⁵ kg/s. Across the entire network, the maximum deviation from the nominal value is 4.16 × 10⁻¹² kg/s.

**The network remains outside limits.** The largest nodal overshoot reaches 8.938 MPa on `sink_461`, and that on pipelines reaches 3.104 MPa on `pipe_3227`. The twelve trees do not exhaust either the meshed sectors or those including other devices or injections. The study remains steady state, and the controls remain as hypotheses.

- Journal G of SHA-256 `fba547a10c9aaf6aaeb2dc453c5398e7b1fabff60c744b48f3513efcb92e3c7b`.
- Control G of SHA-256 `d1533a520681eaf3dbd145e8fa710af1799d5f105a52ff8b11d4356d0272a81e`.
- Reader `radial.py` of SHA-256 `49eab4d7ef54efb598f66fdcc4ff175463741fce9ba767b2b1784407ab3bf584`.

The [replay of the closed sectors and the following eight zones](sectors.md) resumes journal G without modifying the initial twelve controls.
