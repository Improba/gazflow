# C12 · Set the pressure upstream of station 5 to GasLib-582

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**At constant price, the temporary increase to 48.25 bar reduces the simulated cost by 37.74 € over 24 h at a time step of 300 s.** If the gas purchased between 3 h and 9 h costs two cents more per kg, maintaining at 48 bar becomes 2.81 € cheaper. In both cases, the final inventory is the same in each of the 278 pipes. Increases to 48.5 and 49 bar fail the numerical check and remain unclassified. At a time step of 150 s with standard parameters, the balance check also rejects the 48.25 bar increase. A second calculation at the same time step, with a stricter Newton tolerance, passes the balance and recovers the two tariff preferences to the nearest cent.

## Question

The [first trial C12](../../nominations/c12-day582/cout.md) shifted demand between two outlets. Thus, the same customers did not receive the same flow rates at each instant. Here, all withdrawals remain those of `cold_3104`. Station 5 still draws 64 kg/s. The regulator 21 upstream reduces the pressure before this compression. If this expansion is temporarily reduced, the machine has less work to perform. It is also necessary to fill the pipes at suction, then return to the initial setpoint. What cost remains after this recovery?

The [initial protocol](protocole.json) and the [fictional tariff](hypothese.json) precede the first trial. After its rejection, the [complement](variantes.json) sets two smaller increases and performs a sensitivity check. This two-stage search is exploratory.

| Regulator 21 outlet setpoint, absolute bar | 0 h | 3 h | 6 h | 9 h | 12 h | 24 h |
|---|---:|---:|---:|---:|---:|---:|
| Maintenance, `hold` | 48 | 48 | 48 | 48 | 48 | 48 |
| First trial, `raise` | 48 | 48 | 49 | 49 | 48 | 48 |
| Second trial, `half` | 48 | 48 | 48.5 | 48.5 | 48 | 48 |
| Third trial, `quarter` | 48 | 48 | 48.25 | 48.25 | 48 | 48 |

Transitions are linear. The four trajectories start from the [same steady-state calculated](../../nominations/c12-582/README.md) on the public network. The anchor `source_28` at 83.9 bar provides the fuel supplement and the inventory variation. Its flow rate remains free. The configuration, gas, import, model, and limits are those of the [day C12](../../nominations/c12-day582/README.md). The regulator and compressor are part of a circulation loop imposed by the bench controls. The need to maintain this circulation in operation is not established.

## Decision conditions

The [reader](decision582.py) takes control of C12 on the XML and complete logs, with an interpolated regulation setpoint at each instant. The main mesh comprises 288 Euler implicit steps of 300 s. The pressure at the regulator outlet must follow the setpoint within 1 Pa. Station 5 remains in compression on `config_2` and `compressor_1`, with positive energy and fuel, and no limit violation. The three undefined flows in the lossless links 61, 71 and 73 remain fixed at zero and are reported.

* Each pair must share the first three hours of computation, including state and flow rates. The reader aligns each outlet flow with its setpoint and then tracks trajectories within 10⁻⁸ kg/s. It monitors the deviation per outlet and per hour at 10⁻⁶ kg and maintains the C12 limit of 10⁻⁴ kg per outlet over 24 hours. The integrals use the end-of-step value throughout the entire step.
* The inventory of the 278 pipes is recalculated using the XML geometry and transient densities from the solver. The external balance `entrées − livraisons − combustible − variation du stock` must hold within 10⁻⁴ kg, and the cumulative solver defect must be within 10⁻⁷ kg. Each closure must achieve at least its opening in kg and in MWh PCS, before rounding, with a variation of at most 1 kg. The closure inventories of the two plans must agree within 10⁻⁸ relative in mass and energy. The maximum mass deviation per pipe at closure is also reported.
* Gas H is homogeneous, invariant, initially present in all pipes, and common to all inputs. The solver computes for this acceptance test a PCS of 54,28006490 MJ/kg and a PCI of 48,85402561 MJ/kg at 0 °C. Thus, each mass multiplied by the same PCS yields its gross energy. Energy control is dependent on mass control. The input power to the drive uses the PCI. No change in composition or tracking of origins C04 is tested.
* The global account purchases all inputs at 0.50 €/kg and deducts the valued linepack variation at 0.50 €/kg. Fuel is already paid at the inputs. Electricity is valued at 75 €/MWh and its verified consumption is zero. Operating expenses amount to 0 € per plan. The `raise` item in the file applies to each of the three price increases. Prices and loads are hypothetical. An absolute difference equal to or less than two external balance tolerances multiplied by the highest mass price leaves the decision open. This threshold does not measure site uncertainty.

## Results at 300 s intervals

The [receivable pair report](quarter300.json) details the two accounts, the balances, and the journal fingerprints. The four calculations have reached 24 hours. The solver's final defect excludes the two highest setpoints, even though the simulated fuel is lower in those cases.

| Peak pressure in bar absolute | Solver final defect (kg) | Fuel (kg) | Computation duration (s) | Memory peak (Kio) | Verdict |
|---:|---:|---:|---:|---:|---|
| 48 | +3.812 × 10⁻⁸ | 36 173.081 | 44.55 | 14 752 | Reference |
| 49 | +1.454 × 10⁻⁷ | 35 874.020 | 42.82 | 14 756 | Rejection |
| 48.5 | +1.309 × 10⁻⁷ | 36 022.600 | 39.50 | 14 896 | Rejection |
| 48.25 | +9.014 × 10⁻⁸ | 36 097.598 | 40.10 | 14 892 | Receivable |

Durations cover integration and writing of steps, excluding startup, compilation, and audit. Simulations were executed sequentially in Docker with a two-CPU quota without affinity. The SHA-256 fingerprints of the only step lines from the two rejections are as follows.

* 49 bar, `6aa3c51136c147c9fc62189c5a5ca58f4687081ac599133cb82148f128c048c8`.
* 48,5 bar, `a35b5aa101c4cf05101d4e35feff49e0e2fe3a53b38022bf9b81b44d773e6306`.

On the two receivable trajectories, the 129 outputs include 24 clients with positive flow and one isolated output with zero flow. The 37,152 flow comparisons and 3,096 hourly comparisons show no deviation. The minimal margin on nominal pressures is 31,325 Pa at `source_28` in both cases. At 9 a.m., the increase added 2,084.535 kg to the initial inventory. This temporary accumulation disappears before the end of the calculation.

| Quantity over 24 h | Maintenance | Increase to 48.25 bar |
|---|---:|---:|
| Delivered mass (kg) | 32 953 709.328 | 32 953 709.328 |
| Delivered energy (MWh PCS) | 496 869.300 | 496 869.300 |
| Initial and final inventory within 0.001 kg (kg) | 34 407 707.096 | 34 407 707.096 |
| Initial and final inventory (MWh PCS) | 518 792.382 | 518 792.382 |
| Work at the tree (MWh) | 131.558 | 131.203 |
| Training consumption (MWh PCI) | 490.889 | 489.865 |
| Purchases (kg) | 32 989 882.409 | 32 989 806.926 |
| Net expenditure at constant prices (€) | 16 494 941.20 | 16 494 903.46 |

The inventory variation is +3.73 × 10⁻⁸ kg in both cases. The closure correction therefore amounts to approximately 1.86 × 10⁻⁸ € per plan. The reduction in purchases of 75.484 kg results from the decrease in fuel. At constant prices, additional costs exceeding 37.74 € on the maneuver would be sufficient to reverse the preference.

### Sensitivity to price during the ramp-up and plateau phase

After the measurements, the [second fictitious scenario](sensibilite.json) adds 0.02 €/kg to all injections between 3 h and 9 h. It covers 72 time steps ending after 3 h and at most by 9 h. Purchases increase from 8 247 470.602 to 8 249 498.023 kg. The pressure rise then requires **2 027.421 kg of additional purchases during peak hours**, despite the minimal daily total. The balancing tariff surcharge is 37.74175 / 2 027.42056, amounting to approximately 0.018616 €/kg. At two cents, the differential cost of 40.55 € exceeds fuel savings and the cost outweighs the benefits. These prices represent no observed market.

This comparison covers two manually adjustable settings within a prescribed loop, with one cell per pipe. Pressures and constraints are verified at observed steps. It notably lacks valuation of upstream usage, observed maneuvering costs, and justification of the imposed circulation. The test provides neither C09 cost per customer, nor an optimum, nor an operational setpoint. The 24-hour comparison does not replace a re-nomination test over two days C10.

## What does the 150 s step show?

The [replay at 150 s](quarter150.json) yields a gross fuel discrepancy of 75.483530 kg, compared to 75.483505 kg at 300 s. Deliveries coincide and terminal inventories remain identical pipe by pipe. The maintenance ends with a defect of −3.622 × 10⁻⁸ kg. The increase reaches +1.016111 × 10⁻⁷ kg, or 1.61% above the threshold. The reader retains the **rejection at 150 s** and leaves costs unavailable for this pair, despite the physical result proximity.

### Balance diagnosis

The [second calculation](oracle582.py) reuses the binary numbers from the same logs, with decimal arithmetic to 75 digits and XML geometry. It computes the final and initial density differences at each port before multiplying by half the volume. This avoids directly subtracting two inventory values close to 34 million kg. Let ΔS denote this variation, Q the integral of inlet minus outlet flow rates across all pipes, and E the net injection amounts minus fuel consumption. All three quantities are in kg. The [result](oracle150.json) separates the two contributions to the deficiency ΔS − E.

| Deficiency on the 48.25 bar variant | kg |
|---|---:|
| Precise sum of published step errors (`math.fsum`) | +1.01611116 × 10⁻⁷ |
| Cells, ΔS − Q | +1.00483636 × 10⁻⁷ |
| Nodes, Q − E | −4.44984172 × 10⁻¹⁰ |
| Total recalculated, ΔS − E | +1.00038651 × 10⁻⁷ |

The difference between the published and recalculated net flows is approximately 1.57 × 10⁻⁹ kg. The precise summation of step errors alone modifies the result by less than 10⁻²¹ kg. Even after recomputing boundaries, the deficiency remains slightly above 10⁻⁷ kg. Cells dominate the residual. The diagnostic uses the same pressures, flow rates, and densities as the solver and does not allow isolation of all causes of this discrepancy.

### A new calculation at 150 s

The [new replay](quarterstrict.json) tightens only the transient solver's relative tolerance, from 10⁻⁸ to 10⁻¹² for both trajectories. The balance threshold remains fixed at 10⁻⁷ kg. Both calculations cover 576 time steps. They recover the same 129 outlet services at every instant and a fuel difference of 75.483529 kg. For the maintenance and increase phases, the integrations take respectively 103.23 and 95.23 s.

| Check at 150 s | Maintenance | Increase to 48.25 bar |
|---|---:|---:|
| Solver final defect (kg) | −1.96965 × 10⁻⁸ | −2.53048 × 10⁻⁸ |
| [Independent deficiency](oraclestrict.json) (kg) | −2.12690 × 10⁻⁸ | −2.68772 × 10⁻⁸ |
| Variation of global inventory C12 (kg) | 0 | 0 |
| Sum of conductive variations derived from densities (kg) | −7.98 × 10⁻¹⁰ | −1.77 × 10⁻⁹ |

At this scale, two consecutive globally representable inventory values in double precision are spaced by 7.45 × 10⁻⁹ kg. The pre-established check on totals before rounding yields mass and energy equality. The differential diagnosis detects two minor drops, below this resolution and below the balance deficiencies. It would therefore be excessive to guarantee absolute no drainage at this precision. Each drop would amount to less than 10⁻⁹ € at the benchmark cost.

This replay yields a benefit of 37.741764 € under constant tariff and 2.811885 € under maintained tariff with surcharge. It confirms the direction of the choice for both scenarios. The time step and tolerance have both changed between the two acceptable pairs. This convergence does not demonstrate a convergence order.

## Reproduction

Use the [public data and the steady-state log C12](../../nominations/c12-582/README.md#reproduction-and-origin). Starting from a disposable working copy at the repository root, generate a distinct example from program C12. The [correction](decision38.patch) adds the regulator command and calorific values to the benchmark. The reference C12 program remains unaltered.

```sh
lot=docs/science/validation/planning/decision38
examples=back/crates/gazflow-io/examples
test ! -e "$examples/decision38.rs" || exit 1
patch -s -o - "$examples/c12_day_582.rs" < "$lot/decision38.patch" > "$examples/decision38.rs"
sha256sum "$examples/decision38.rs"
python3 -B -m unittest discover -s "$lot" -v
```

The SHA-256 fingerprint of the obtained program is `43121c2cc715bf7c0bd69d19280e5b640c6192cf49a291fadac922252c07639f`. In the backend container limited to two CPU cores, since `/app/back`, place the steady-state log in a new directory mounted on `/evidence`.

```sh
set -eu
cargo build --locked --release -p gazflow-io --example decision38
for test_case in hold raise half quarter; do
  target/release/examples/decision38 /evidence/c12-582.jsonl "$test_case" \
    > "/evidence/$test_case.jsonl"
done
```

From the repository root, replace `evidence` with its host path. Code 0 delivers a decision under the provided assumptions. Code 1 preserves rejection or indecision. Code 2 signals unexploitable components. The XML files, logs, and binary remain outside the repository.

```sh
evidence=/evidence
for v in raise half quarter; do
  rc=0
  python3 -B "$lot/decision582.py" "$evidence/c12-582.jsonl" back/dat \
    "$evidence/hold.jsonl" "$evidence/$v.jsonl" "$v" \
    --tariff "$lot/hypothese.json" --premium "$lot/sensibilite.json" > "$evidence/${v}300.json" || rc=$?
  test "$rc" -le 1 || exit "$rc"
done
```

For the sensitivity test, replay the maintained and first acceptable folding variant within the same container at a time step of 300 s.

```sh
for test_case in hold quarter; do
  target/release/examples/decision38 /evidence/c12-582.jsonl "$test_case" 150 \
    > "/evidence/${test_case}150.jsonl"
done
```

Then, on the host, re-run the check with 576 expected steps.

```sh
python3 -B "$lot/decision582.py" "$evidence/c12-582.jsonl" back/dat \
  "$evidence/hold150.jsonl" "$evidence/quarter150.jsonl" quarter --step 150 \
  --tariff "$lot/hypothese.json" --premium "$lot/sensibilite.json" > "$evidence/quarter150.json"
```

The first campaign for maintained and increased operation at 49 bar used the program prior to the addition of folding variants and with a 150 s time step. The provided program includes these commands. Protocol fingerprints and calendar checks distinguish the tests. Compare the fingerprints of individual steps during replay, durations, memory usage, and the steady-state log may vary.

To recalculate the fault decomposition from the locally generated report, using the same log set and controlled XML files, launch from the repository root.

```sh
python3 -B "$lot/oracle582.py" "$evidence/quarter150.json" back/dat \
  "$evidence/hold150.jsonl" "$evidence/quarter150.jsonl"
```

### Replay with the Newton tolerance tightened.

The [third protocol](newton.json) preserves the start, the two commands, and the decision thresholds. Only the transient Newton relative tolerance changes from 10⁻⁸ to 10⁻¹². The continuity tolerance remains at 10⁻¹². In the disposable copy, generate the second example from the first.

```sh
test ! -e "$examples/decision38_strict.rs" || exit 1
patch -s -o - "$examples/decision38.rs" < "$lot/newton.patch" > "$examples/decision38_strict.rs"
```

In the container from `/app/back`, use the same data.

```sh
cargo build --locked --release -p gazflow-io --example decision38_strict
for test_case in hold quarter; do
  target/release/examples/decision38_strict /evidence/c12-582.jsonl "$test_case" 150 \
    > "/evidence/${test_case}strict.jsonl"
done
```

On the host, the reader options distinguish this check from the previous one.

```sh
python3 -B "$lot/decision582.py" "$evidence/c12-582.jsonl" back/dat \
  "$evidence/holdstrict.jsonl" "$evidence/quarterstrict.jsonl" quarter --step 150 --strict \
  --tariff "$lot/hypothese.json" --premium "$lot/sensibilite.json" > "$evidence/quarterstrict.json"
python3 -B "$lot/oracle582.py" "$evidence/quarterstrict.json" back/dat \
  "$evidence/holdstrict.jsonl" "$evidence/quarterstrict.jsonl"
```
