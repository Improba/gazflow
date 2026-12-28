# R08 · Three isolated starts and a local restart of E120

**E62 alone satisfies the criteria of the [isolated test](isolated.md).** E17 corrects the target output, but modifies all floating references. E120 reproduces the rejection observed in C and D. No global feasibility is established.

These steady-state measurements on `hot_2476` preserve the control of B at the initial time step 116. The log of the three cases has SHA-256 `2a7c53c716bb3015c4c62f73cb1404fe2dbde633ce160ca9a4a22beb8a2dbd44`. All pressures are absolute.

| Observation | E17 | E62 | E120 |
| --- | ---: | ---: | ---: |
| Valve setpoint (Pa) | 476 325 | 276 325 | 301 325 |
| Outlet pressure (Pa) | 476 290.86 | 276 212.21 | unavailable |
| Outlet margin (Pa) | +24 965.86 | +74 887.21 | unavailable |
| Outlet service (m³ normal/h) | 102.929104267 | 102.847313281 | unavailable |
| Nodes outside limits | 696 | 696 | unavailable |
| Pipes outside limits | 2 029 | 2 027 | unavailable |
| Floating references | 6 | 7 | unavailable |

## E17 and E62, two branches close in geometry

Both outlets are one meter below the downstream valve. Two 150 mm diameter pipes cover 1.661 km to `sink_616` for E17 and 1.766 km to `sink_349` for E62. The flow in `pipe_656` is opposite to the XML direction. The outlet pressure deviates from the valve pressure by −34.14 Pa and −112.79 Pa, respectively. All four pipes have the same roughness of 0.1 mm. Service pressures and flow rates differ.

Both states satisfy service and balance conditions. The largest nodal deviation remains below 5.59 × 10⁻¹³ kg/s for a threshold of 4.155 × 10⁻¹⁰ kg/s. No new pressure overstep appears compared to B. E62 corrects `sink_349`, `pipe_1268`, and `pipe_1269`, whose pipes are capped at 70 bar. Only regulator 62 changes mode. E17 corrects `sink_616`. Its pipes were already below their 200 bar ceiling.

The rejection of E17 stems from the island between regulators 83 and 81. Pipe `pipe_2099` connects `innode_3141` at 112 m altitude to `innode_3139` at 147 m over a distance of 2.859 km. The boundary flows and internal flow are zero in the three states B, E17, and E62. Closure margins are calculated as downstream minus upstream pressure difference plus the sum of the two losses, i.e., 150,000 Pa added.

| Status | Margin at inlet of 83 (Pa) | Margin at outlet of 81 (Pa) | Floating reference on innode_3139 |
| --- | ---: | ---: | --- |
| B | 14 177.17 | 130 671.02 | yes |
| E17 | 0.00 | 144 794.84 | no |
| E62 | 144 115.03 | 1 222.53 | yes |

In E17, the upstream pressure of 83 remains at 9 799 021.47 Pa and the downstream reaches 9 649 021.47 Pa. The flow rate is zero and the margin is exactly zero in the recorded values. The projection then preserves the pressure link. The mode transitions from `automatic_closed` to `closing_boundary.wide_open`. The pressure of `innode_3139` drops from 9 631 099.84 to 9 616 976.02 Pa. The removal of this reference is consistent with the regulator law, but excludes success at the predefined criterion. It demonstrates no additional mass transfer.

## E120: the pressure link at 28 remains broken

The three cold starts are identical at the beginning of 28. Each valve bridge reads 10,101,325 Pa. The flow rate of 0,197591990 kg/s balances the resolved suction at this instant of the first iteration of quality. The projection argument is −0,0128481. The derivative of the minimum does not link the pressures. This initial observation is therefore also present in both convergent cases.

| Initial state at 28 | Newton iteration | Upstream pressure (Pa) | Downstream pressure (Pa) | Pressure link |
| --- | ---: | ---: | ---: | --- |
| First step of E17 | 41 | 9 718 444.95 | 9 568 444.95 | yes |
| First step of E62 | 45 | 9 718 444.95 | 9 568 444.95 | yes |
| First step of E120 | 3 | 10 100 551.29 | 10 096 343.34 | no |
| Final failure of E120 | 51 | 10 100 551.29 | 10 096 343.34 | no |

E17 and E62 restore a pressure difference of 150,000 Pa. After quality convergence, `sink_178` receives 855,740463203 m³ normal/h in both cases. Their overflows and those of the downstream valve remain those of [B](restart.md).

E120 stagnates after three iterations. The continuation in pseudo-time fails due to an iteration limit. The two observations from 28 show the same positive flow rate, a local continuity defect of zero, and a deviation of 145,792.05 Pa from the open law. The projection argument remains negative at −0,0124316. The isolation diagnosis of `sink_178` concerns the derivative of this law on the rejected iteration. It does not indicate an interrupted flow.

The largest normalized residual is 0.341894 on `controlValve_108[1]`, with a relative mass imbalance of 8.326 × 10⁻¹³. This equation is far from the commanded initial condition. A width-first traversal of the undirected XML graph, including all links, contains at least 53 links from the upstream branch of node 120 to node 108 and 73 links until node 28. Node 108 is closed at zero flow in B, E17, and E62. The trace of E120 does not provide its pressures. Neither the largest residual nor the first detected island identifies the root cause of the blockage alone.

## F120: modify only the hydraulic initial guess

The [test](../../back/crates/gazflow-io/tests/r08_4197_scaled.rs) restarts the initial condition 116 from B and condition 120 from E120, with the same command fingerprint `12cddb95b6814396903261bda9df38e15d9cc9d4bc626cc6ff28099fbedd12f7`. It provides the solver with hydraulic values from B, using five adjusted initial pressures. No modification is made to the control settings, model, data, initial flows, limits, or tolerances.

Node 120 feeds a single tree of four pipes totaling 2.450 km in length. Each pipe has only one cell. At B, the downstream branch pressure is 9,430,073.68 Pa, which is approximately 31 times the setpoint. Changing only this downstream pressure would create a sudden jump of over 9 MPa at the first pipe. The pressure ratios from B to this single tree are preserved, and the initial guess for the branch pressure is set to the setpoint. For each downstream pressure, the calculation is performed using `301325 × (p_B / p_B[innode_3211])`.

| Node | Altitude (m) | Proposed pressure to the solver (Pa) |
| --- | ---: | ---: |
| innode_3211 | 85 | 301 325.00 |
| innode_3030 | 83 | 301 381.93 |
| innode_3032 | 83 | 301 381.73 |
| innode_3031 | 96 | 301 011.62 |
| sink_970 | 96 | 301 011.42 |

This approximation preserves the sign of small variations of B along the terrain. It does not model losses at low pressure. The solution must again satisfy the complete equations, including signed flows and mixing. The [reader](scaled.py) independently reconstructs the 4 197 pressures, 4 466 flows, and 755 internal pressures from the initial guess. It compares the SHA-256 of binary numbers on 64 bits in little-endian order, sorted first lexicographically then by cell order. The expected value is `a20a944695f87050317d23a9fde8101300c34346d2f8feff9be2b0a22560f36a`.

The criterion remains that of E120. A success would indicate that these commands allow a numerical solution along this path. The input from B and the adjustment of the five initial pressures would remain indistinguishable. Newton’s method could also return to a cold initial guess. A rejection would not prove physical impossibility. The test ends after a single attempt F120.

## Reproduction

Use the external corpus `DAT`, the same reference cases `AB`, `C`, `D` and the instrumented log folder `E`. Store outputs in a new folder `OUT` outside the deposit. Mount the A/B log to the same path as for D.

```sh
a=scripts/r08-4197
python3 -B "$a/test_scaled.py" "$DAT" "$AB" "$C" "$D" "$E"
rc=0
docker compose run --rm --no-deps -T -v "$AB:/evidence/r08.log:ro" back \
  cargo test --locked --release -p gazflow-io --test r08_4197_scaled f120_local_guess \
  -- --ignored --exact --nocapture > "$OUT/f.log" 2>&1 || rc=$?
printf '%s\n' "$rc" > "$OUT/f.status"
python3 -B "$a/scaled.py" "$DAT" "$AB" "$C" "$D" "$E" "$OUT" > "$OUT/scaled.json"
```

Without `OUT`, the reader checks the history and reconstructs the initial guess. With `OUT`, code 0 requires `scaled_effect=true`, code 2 indicates a rejection or an undefined effect, and code 1 indicates an invalid proof. Historical observations and verdicts remain unchanged. Sources and attribution are detailed in the [A/B sheet](README.md).

## Measurement of F120 and local effect limit

The [reader](scaled.py) confirms `scaled_effect=true` on the SHA-256 log `d4a1bbbcbf1d43b0b022854a83f9de14ee03bf5b7f4de36c98bdc7cb3bdcaf5f`. The received initial guess has the expected fingerprint. The E120 command remains unchanged and the cold rejection is archived. The result establishes the existence of a numerical solution on this route. The test does not separate the effects of B values from their local adaptation.

After 26 iterations of quality, the 120 valve reaches 301 325 Pa absolute and `sink_970` reaches 300 337.38 Pa absolute, with a margin of 99 012.38 Pa. The delivered flow rate is 296,470226985 m³ normal/h. The largest nodal balance error is 5.56 × 10⁻¹³ kg/s, against an allowed value of 4.155 × 10⁻¹⁰ kg/s. The reference to `source_11` and the seven floating references are preserved. Only the 120 node changes mode relative to B. The output and the four inlet pipes of node 120 fall within their limits, with no additional overlimitation appearing.

There remain **696 nodes and 2,025 pipes outside limits**. Node 28 still delivers 855,740463203 m³ normal/h with a downstream pressure of 9,567,895.78 Pa absolute. The valve and `sink_178` still exceed their respective upper limits by 7,466,570.78 and 4,866,570.78 Pa. The [reference case G](radial.md) simultaneously handles the terminal sectors in the tree and also checks node 28.
