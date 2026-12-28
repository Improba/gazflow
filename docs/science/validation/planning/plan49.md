# R11 · First restart for 49 hours of GasLib-40

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The reference case restarts the network, isothermic gas, the mesh, assigns the name GasLib at 40%, and uses the two station velocities from the [24-hour GasLib-40 benchmark](../transient/b14/choix40.md). The published fingerprints of the network and GasLib files remain the source reference. The first part of this note fixes the inputs prior to measurement.

| Marker | Europe/Paris time | UTC | Physical time |
|---|---|---|---:|
| Start of J | 25 October 2025, 6 h UTC+02 | 25 October, 04:00Z | 0 s |
| First occurrence of 2 hours | 26 October, 2 h UTC+02 | 26 October, 00:00Z | 72 000 s |
| Second occurrence of 2 hours | 26 October, 2 h UTC+01 | 26 October, 01:00Z | 75 600 s |
| Start of J+1 and cut-off | 26 October, 6 h UTC+01 | 26 October, 05:00Z | 90 000 s |
| End of ramp B | 26 October, 7 h UTC+01 | 26 October, 06:00Z | 93 600 s |
| End of J+1 | 27 October, 6 h UTC+01 | October 27, 05:00Z | 176 400 s |

The 29 withdrawals use the same setpoints in both pipes. For each gas day, the benchmark computes at the hourly nodes `q_base × (1 + 0,01 sin(2π × temps physique dans la journée / durée physique de la journée))`, then linearly interpolates between these nodes. The two expressions provide the base setpoint at the junction. Each local hour of the same name retains its own instant and physical time slot. The imposed injections, the anchor at `source_1` at 60 bar absolute, and the five branches are common. For the entire period, the control operates at 7,000 rpm. B decreases from 7,000 to 6,500 rpm between the cut-off and the next hour and maintains this setpoint until the end.

The benchmark computes a single steady-state initial state, then launches each pipe from this state over the entire timeline. It checks the accepted past until the cut-off, including pressure, operational limits, flow rates at the 588 final time steps of 300 s, the 1,421 hourly mass balances per pipe, the balances, and a final inventory at least equal to the initial inventory. The 24-hour comparison thresholds remain applicable. A missing value or a shutdown results in a rejection of evidence. The fuel is derived from the three 24-hour sensitivity integrations of the benchmark. The figures measure the benchmark, without declaring any preference at 49 hours.

## Report on plan C10 and cost

The date and durations follow the [civil reference case C10](../../../testing/transport-plan-c10.md). This period uses linear profiles and the detailed benchmark's speed controls. The interface C10 nominations are in steps. Their exact translation and the commercial re-naming path on GasLib-40 remain to be verified.

Cost C09 remains `unavailable` in the dossier. The origin of the delivered gas and the final inventory are not tracked. The optimization framework C11 awaits imposed mass boundaries. On the benchmark, the [purchases account](#purchases-at-the-three-inputs) accepts an imposed pressure supply. It associates each physical input with a fictitious price and measures expenditure over the horizon, without allocating value to customers.

## Execution in the acceptance test

Install the GasLib files already required by `transient_day_active`. From the Rust workspace, within the repository validation environment, keep the three complete outputs in a new directory and use the same revision for each invocation. `PROOFS` designates this directory.

```bash
cargo test --locked --release -p gazflow-io --test transient_day_active pair40:: -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active \
  pair40::plan49::export_inputs -- --exact --nocapture --test-threads=1 > "$PROOFS/entrees.log" 2>&1
for passage in premier second; do
  rc=0
  cargo test --locked --release -p gazflow-io --test transient_day_active \
    pair40::plan49::run_plan49 -- --ignored --exact --nocapture --test-threads=1 \
    > "$PROOFS/$passage.log" 2>&1 || rc=$?
  test "$rc" = 0 || test "$rc" = 101 || exit "$rc"
  grep -q 'PLAN49-RUN {' "$PROOFS/$passage.log" || exit 1
done
```

Starting from the root of the depot, re-read the previous inputs and the two logs. `B14_V1` refers to the intact file of B14 v1 instructions. The reader checks its bytes, compares boundaries and withdrawals against the nominal value of 40, reconstructs fuel integrations, checks client service, and preserves a reproduced reason. Codes 0, 1, and 2 distinguish a proof of this scope, a reproduced rejection, and inconsistent pieces.

```bash
python3 -B scripts/plan49/verifier.py --b14 "$B14_V1" \
  "$PROOFS/entrees.log" "$PROOFS/premier.log" "$PROOFS/second.log"
python3 -B -m unittest discover -s scripts/plan49 -v
```

## December 2026 result

The two independent executions agree on the measured content. The first reader accepted the exact grid written in decimal numbers but failed when indexing the list of instructions. Re-reading the same logs uses the step rank after full grid validation. A half-second offset remains rejected.

| Measurement | A | B |
|---|---:|---:|
| Physical hours | 49 | 49 |
| End of steps | 588 | 588 |
| Controlled hourly deliveries | 1 421 | 1 421 |
| Controlled flows | 17 052 | 17 052 |
| Fuel, trapezoidal (kg) | 25 388.75 | 24 495.89 |
| Final inventory (kg) | 22 406 531.52 | 22 406 704.99 |

The 300 time steps prior to the cut at J+1 are common. The fuel difference A minus B ranges from 891.27 to 894.44 kg according to the three integral calculations. The 892.86 kg discrepancy estimated by the trapezoidal rule is an approximation on this synthetic profile. The final inventory of B is higher by 173.48 kg than that of A. These figures justify no economic ranking.

SHA-256 fingerprints of the files used during this reading, including headers and campaign-specific execution times.

- Inputs `49df1320af2af61308d019649edff18372d265edcabb8ea2c331e49f78e64d31`
- First pass `8df1cfec8e996fe57712b541048845687dfb6c5a34975e2b87ff285c6795cf44`
- Second pass `a52c8fe6a8d641de9c10f4571cde8c78010b280d26b2f259b65e68172321c3f5`

## Purchases at the three inputs

The [reader](../../../../scripts/plan49/achats.py) reperforms the two runs from the benchmark and the same reference B14. All three tests must have succeeded. The [fictional rule](../../../../scripts/plan49/tarif-synthetique.json) is common to both trajectories. Its SHA-256 fingerprint is `a50599b8455a069ac58d18d9c5d01cea2246b277946efedabf5b09922ca9aa45`. The table fixes the scenario before instrumented replay.

| Day | Duration | source_1 (€/kg) | source_2 (€/kg) | source_3 (€/kg) | Electricity (€/MWh) | Operation (€) |
|---|---:|---:|---:|---:|---:|---:|
| J | 25 h | 0.43 | 0.40 | 0.47 | 75 | 0 |
| J+1 | 24 h | 0.50 | 0.44 | 0.46 | 80 | 0 |

1. The [benchmark](../../../../back/crates/gazflow-io/tests/support/plan49.rs) records the net injections calculated at the start and at the end of each of the 588 time steps. The first entry directly feeds into `pipe_1`. At each of the 589 time instances, the reader checks agreement with the upstream flow rate and with a pressure of 6 MPa absolute, within 1 Pa. The injections from the two other sources must follow consignes B14. Flow tolerances are set at 10⁻⁸ kg/s. A negative injection at any observed time instance blocks the count.
2. At `source_3`, the injection must match the inflow from station 4. The difference between its two ports must recover the fuel, and the electrical drive must be zero. The fuel reduces the transmitted mass. Its purchase is already accounted for at the inlet. The five branch stations have zero consumption, controlled by the benchmark.
3. The reader checks the UTC schedule, tariff boundaries, and the network. The histories of purchases, fuel, and inventory must match up to 90,000 s inclusive, in addition to service, initial state, and prefix controls. Each physical hour contains twelve 300 s time steps. The two local occurrences at 2 h remain separated. The tariff changes at the boundary between two time steps.
4. The trapezoidal rules use the flow rates at the boundaries of each time step, for purchases and fuel. Deliveries remain integrated by the engine within the hydraulic stages. At each hour and over the 49 hours, the absolute value of `achats − livraisons − combustible − variation du stock` must remain at most equal to **1 kg**. This external convergence threshold is inherited from the [reference case C11](c11.md). It is added to the solver and inventory balance checks at each time step.
5. For each source and each hour, the account multiplies the purchased mass by the daily price. It adds common charges once per day. To quantify a drop with B, the final inventory of B must reach at least that of A. The maximum expenditure of B across the three integration rules (left rectangles, right rectangles, trapezoids) must remain strictly below the minimum expenditure of A. This sensitivity does not bound fluctuations between observations. The account ignores the closing inventory value and neither guarantees delivery quality nor economic optimality.

Starting from the root of the depot, after the two above-described passes, initiate the following control.

```bash
python3 -B scripts/plan49/achats.py --b14 "$B14_V1" \
  --tarif scripts/plan49/tarif-synthetique.json \
  "$PROOFS/entrees.log" "$PROOFS/premier.log" "$PROOFS/second.log" > "$PROOFS/achats.json"
```

Code 0 indicates an estimated decrease in this scenario. Code 1 leaves the discrepancy unavailable. Code 2 signals a failed check or invalid components. Keep the logs, the scale, and the report `gazflow-plan49-purchases/v1` together. Fingerprints identify files re-read. They do not certify their operational origin.

### Instrumented replay from December 20, 2026

On historical logs, the reader returns code 1. It is missing 589 readings per trajectory. Deliveries plus fuel and inventory variation, reduced by the two imposed injections, yield 11,194,331.954 kg for A and 11,193,612.575 kg for B. This difference-based calculation does not allow verification of anchor flows nor their distribution between the two tariffs.

The two new passes agree. After removing the `supply_samples` field, the proof data recover those from the first campaign. Observed flows of `source_1` range from 62.108 to 64.753 kg/s. Each trajectory delivers 33,464,550 kg.

| Measurement | A | B |
|---|---:|---:|
| Purchase at source_1 (kg) | 11 194 332.192 | 11 193 612.813 |
| Purchase at source_2 (kg) | 11 154 850 | 11 154 850 |
| Purchase at source_3 (kg) | 11 154 850 | 11 154 850 |
| Maximum absolute discrepancy of external balance over one hour (kg) | 0.11537 | 0.11537 |
| Discrepancy of external balance over 49 hours (kg) | +0.23794 | +0.23768 |
| Expense J, trapezoidal method (€) | 7 410 262.17 | 7 410 262.17 |
| Expense J+1, trapezoidal method (€) | 7 655 249.51 | 7 654 889.82 |
| Total expense before daily rounding (€) | 15 065 511.67 | 15 065 151.98 |

With B, a fuel reduction of 892.856 kg and a final inventory increase of 173.477 kg results in an estimated purchase reduction of 719.379 kg. This reduction applies exclusively to J+1 at `source_1`. At 0.50 €/kg, the expense is estimated to decrease by **359.69 €**. The direct decimal calculation on raw flow pairs recovers 359,689438626 € to within 10⁻⁸ €. The nine combinations of the three integrations for A and B yield discrepancies ranging from 242.47 to 476.91 €. This comparison applies only to the benchmark assumptions.

SHA-256 fingerprints of the instrumented replay

- Inputs `04f5dfa5859b9b73debdf1a474d68092b2be42b01e33b5b3e163d6190e21b914`
- First pass `3111498ce819198ffda9f6a14e09ee7d0cbed9dc79809c1cac354a7c1b62494c`
- Second pass `380521f65473e225b85f333f530a9ed17561ce6a69623b0fdfbb5d676732d42f`
- Purchase report `a8cfd9d074f896ce7ae3dd81313a0da9da368209d996f6dd087d49ebf021962e`

## Re-read the report in GazFlow

From the three logs, generate a new file in the study folder. The reader creates this file when the two passes agree and controls pass. It then displays its SHA-256 on standard error output. Transmit the file and communicate this fingerprint separately. Keep the logs and the reference case B14 v1 for detailed re-reading.

```bash
python3 -B scripts/plan49/verifier.py --b14 "$B14_V1" --export-plan "$PROOFS/rapport-49h.json" \
  "$PROOFS/entrees.log" "$PROOFS/premier.log" "$PROOFS/second.log"
```

In **Transport Plan J/J+1**, open **Compare Two Plans over 49 h**, attach the report, enter the fingerprint, and click on **Read Report 49 h**. The comparison shows civil days, inventories, the three fuel estimations, the controlled service, and the reason for the unavailable cost. The report reading occurs locally. The SHA-256 check aligns the received bytes with the communicated fingerprint. The emitter identity matching and validation are subject to human review.

Test full reading on a reception front. Provide the script with the file and the SHA-256 displayed by the reader. In protected mode, the scenario uses the user's token via `GAZFLOW_PLAN49_TOKEN`.

```bash
GAZFLOW_PLAN49_PROOF="$PROOFS/rapport-49h.json" GAZFLOW_PLAN49_SHA256="$REPORT_SHA256" \
  node scripts/test-plan49-browser.cjs
```
