# GasLib-582, review the program at 6 h after a demand delay

**At 6 h, a client delays its peak to 9 h. Recalculated on December 25, 2026, with default storage ([thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage)), the selected program, "shift", remains the best of the three once the demand is fulfilled, across all tariffs.** Keeping the previous day's program would have cost 18.96 € more. The inventory difference between midnight runs is at most 0.39 €, less than 10.4% of the smallest decision margin. Prices and demand are fictitious.

For reference, the calculation published on December 23, 2026, under isothermal storage made the same choice; it still passes the new check, with the same amounts ([lowest](#for-reference-the-isothermal-calculation)).

## The situation

The program from the previous day maintains 48.25 bar at regulator 21. Client `sink_122` announces at 6 h a surplus of 5.25 kg/s at 9 h. The past is fixed and three future scenarios are compared until midnight. They deliver identical flow rates to the 129 outlets.

| Follow-up | Pressure at regulator 21 |
|---|---|
| Keep | 48.25 bar until 9 a.m., return to 48 bar at noon |
| Return | Immediate drop, 48 bar from 9 a.m. |
| Delay | 48.25 bar until noon, returns to 48 bar at 15 h |

The selection only reads forecasts based on demand announced at 100 s intervals. Its fingerprint was recorded before execution began, which uses a 90 s time step and a peak of 5.50 kg/s, unknown to the selection. The [criterion](critere.txt) was written prior to any calculation. Point 5, the closure of the inventory, was amended on December 25, 2026: an initial relaxation calculation failed in all three programs. The selection was then recalculated on the same logs, using already known executions; thus, this result is not a blind forecast.

## Result

Cost increase of each sequence relative to the best option, in euros, and closure margin (E, M, defined below):

| Surcharge between 3 and 9 a.m. | Keep | Return | Delay | E | M | E/M | Selection at 6 a.m. |
|---|---:|---:|---:|---:|---:|---:|---|
| 0 €/kg, planned | 18.96 | 37.77 | 0 | 0.40 | 18.81 | 0.021 | Delay |
| 0 €/kg, realized | 18.96 | 37.77 | 0 | 0.39 | 18.81 | 0.021 | Confirmed |
| 0.02 €/kg, planned | 18.96 | 3.86 | 0 | 0.40 | 3.86 | 0.104 | Delay |
| 0.02 €/kg, realized | 18.96 | 3.99 | 0 | 0.39 | 3.99 | 0.099 | Confirmed |
| 0.018616 €/kg, planned | 18.96 | 6.21 | 0 | 0.40 | 6.21 | 0.065 | Delay |
| 0.018616 €/kg, realized | 18.96 | 6.33 | 0 | 0.39 | 6.33 | 0.062 | Confirmed |

The difference stems from the station's fuel. A higher pressure during peak demand saves 37.93 kg compared to "keeping" (38 kg in isothermal conditions). With the surcharge, "return" buys less before 9 a.m. and approaches the solution; in relaxation, it approaches less than in isothermal mode (3.99 € instead of 2.67 € at 0.02 €/kg): it purchases 1,689 kg less than "shift" during the surcharge, instead of 1,755 kg. At 0.02 €/kg, "shift" is not guaranteed within the ±0.002 €/kg band, yet it remains the minimax choice.

## Inventory closure

**Against nominal inventory.** In relaxation, the gas maintains a temperature deviation `θ` of the order of 10⁻⁴ K at midnight. On a total mass of 34,407,707 kg, it suffices to place the inventory `S` between 2.0 and 2.9 kg below the nominal steady-state inventory. The criterion thus applies to `S0`, the inventory the network holds at final pressures after the gas returns to wall temperature: the same sum per cell as `S`, using the isothermal volumetric density `ρ(p, T_réf)` that the example writes at each pipe node, under the same equation of state and same gas as the calculation. In isothermal storage, `S0 = S`; the controller verifies it bit by bit.

Tolerance comes from pressure resolution. Newton stops when the correction of each pressure, normalized by the largest imposed pressure `p_ref = 83,9 bar`, is below `relative_tolerance` ([`converged`, `step_norm`](../../../../../back/crates/gazflow-core/src/steady/newton.rs), [`pressure_ref`](../../../../../back/crates/gazflow-core/src/assembly/system/prepare.rs)): `|δp| ≤ relative_tolerance × p_ref`, i.e. 1.68·10⁻⁶ Pa for the transient (2·10⁻¹³) and 0.0839 Pa for the archived steady state (10⁻⁸). The calculation also writes `(∂ρ/∂p)_T` at each point, thus `dS0/dp = Σ V (ρ′_a + ρ′_b)/2` = 6.229 kg/Pa and a tolerance of 6.229 × (0.0839 + 1.68·10⁻⁶) = 0.5226 kg. The steady-state term dominates: it is a loose bound, since in isothermal conditions final pressures recover those of the steady state to within 4·10⁻⁹ Pa. The residual measured, ranging from −0.03 to −0.06 kg, comes from final pressures: `Σ V ρ′ (p − p_nominal)/2` reestablishes it at 6·10⁻⁹ kg accuracy in the six calculations. For "keeping", the weighted average deviation amounts to −0.0085 Pa, with the largest deviation at −0.050 Pa. These pressures are still in relaxation: at midnight, `S` varies by +1.4·10⁻⁴ kg/s and `S0` by +3.7·10⁻⁶ kg/s.

**Between programs.** Two command sequences do not reach the same state at midnight. Their inventory deviation is a physical and economic magnitude, not a numerical identity. For each tariff, the closure criterion `E` is the largest deviation of `S` between two accepted programs, valued at the gas reference price, 0.50 €/kg: the highest valuation among the pricing tiers of the [decision38 tariff scale](../decision38/hypothese.json) (purchase and terminal inventory), and the cost of this entry. The margin `M` is the smallest cost difference between two consecutive programs in the ranking. The ranking is declared only if `E < M`; otherwise, the tariff is "undecidable at closure". The cost `0,5 €/kg × (achats − variation de stock)` already values `S`: `E` serves only as a safeguard, and no cost is corrected. No program serves as a reference.

The check compares the same tariffs and the same storage law in forecast and actual realization. If a selected program is rejected at realization, its regret is unavailable (`null`) and the choice remains unconfirmed. If closure prevents separating the accepted programs, their cost deviation remains visible. Even a zero deviation does not confirm any choice.

Realizations at 90-second intervals, inventory deviations from nominal of 34,407,707.096 kg:

| | Keep | Return | Delay |
|---|---:|---:|---:|
| `S` − nominal | −2.761 kg | −2.879 kg | −2.089 kg |
| `S0` − nominal (tolerance 0.5226 kg) | −0.0532 kg | −0.0580 kg | −0.0298 kg |
| Thermal deviation `S − S0` | −2.708 kg | −2.821 kg | −2.059 kg |
| Station fuel | 27 070.35 kg | 27 107.97 kg | 27 032.43 kg |

The largest discrepancy of `S` between "delay" and "return" is 0.790 kg in realization (0.805 kg expected), corresponding to `E` = 0.39 € (0.40 €). The discrepancy of `S0` between programs, published for information, reaches 28 g.

| Check | Result |
|---|---|
| Restart of the original sequence from 6 h | 437 identical steps to the byte precision |
| Bounds, controls, and services at each step | Conformant, six calculations |
| Mass balance from 6 h to midnight | Maximum deviation of 1.07 µg, threshold of 100 µg |
| Final `S0` value compared to nominal inventory | Conformant, six calculations |
| Closure issue within margin | Three tariffs, forecast and realization |
| Storage law | Thermal relaxation, verified on day 1, at 6 h state, and across six calculations |

In each calculation, `controlValve_6` opens and then resumes its setpoint. In realization, restart occurs at 40,590 s for "keep" (40,680 s in isothermal case) and at 40,950 s for the other two cases. The [results](resultats.json) provide all dates and magnitudes by program.

## For reference, the isothermal calculation

Published on 23 December 2026 ([results](resultats-isotherme-2026-12-23.json)): "delay" selected at all tariffs and confirmed, final inventory equal to nominal within one bit. Realized overcosts of "keep" 18.97 €; "return" 37.77 €, 2.67 € and 5.10 €, resulting in an increase of 0, 0.02 and 0.018616 €/kg between 3 h and 9 h; 38 kg of fuel saved. Replayed on 25 December 2026 by the new controller on isothermal logs that reproduce these figures to 1.6·10⁻⁷, accepted without change: `S0 = S`, `E = 0`, same amounts. These logs do not include `dS0/dp`: exact equality is then required and achieved. The same benchmark with `PIPE_STORAGE=isothermal` written as `ρ(p, T_réf)` equal to the stored volumetric mass within one bit, reproduces the same choice.

Since December 26, the restart control reconstructs the schedule of the [original program](../regimes54/README.md) and checks both logs until their declared end. It compares line by line the 437 missing steps after 6 h. A snippet containing only the last step could previously have passed the comparison. The [controller tests](test_matin.py) cover this case for logs constructed. The numbers above remain those from the campaigns of December 23 and 25.

## Reproduce

Starting from the examples `replan49e` and `replan54` generated according to the procedures of [replan50](../replan50/reproduction.md) and [regimes54](../regimes54/README.md#reproduce), within the same disposable copy, on the kernel version containing this folder. [`amont55.patch`](amont55.patch) recomputes day 1, the true state and the estimated state at midnight using the default law; [`replan55.patch`](replan55.patch) writes `ρ(p, T_réf)` and `(∂ρ/∂p)_T` at each pipe point. The two compare the archived steady-state fingerprint without keys `pipe_storage` and `composition_coupling`, which it does not carry; the controller checks the storage law on each log.

```sh
src=back/crates/gazflow-io/examples; d=docs/science/validation/planning/matin55
patch --batch --fuzz=0 -s -o - "$src/replan49e.rs" < "$d/amont55.patch" > "$src/amont55.rs"
patch --batch --fuzz=0 -s -o - "$src/replan54.rs" < "$d/replan55.patch" > "$src/replan55.rs"
```

Within the container, starting from `back/`, with two Rayon threads: `/steady` for the steady-state C12, `/w` for a new folder containing `amont/day1`, `amont/truth`, `amont/estimate`, `m/prev` and `m/real`.

```sh
a=target/release/examples/amont55; b=target/release/examples/replan55
d=/app/docs/science/validation/planning
$a /steady day1 /w/amont/day1/h18.json > /w/amont/day1/day1.jsonl
$a /steady truth /w/amont/day1/h18.json /w/amont/truth/actual.json > /w/amont/truth/truth.jsonl
python3 -B $d/replan49/mesures.py /w/amont/truth/truth.jsonl > /w/amont/estimate/mesures.json
$a /steady estimate /w/amont/day1/h18.json /w/amont/estimate/mesures.json /w/amont/estimate/h24.json > /w/amont/estimate/estimate.jsonl
export GRID=100 DEMANDE=annoncee
$b /steady actual_quarter /w/amont/truth/actual.json /w/m/h30.json > /w/m/continu.jsonl
$b /steady original /w/m/h30.json > /w/m/original.jsonl
for n in garder retour decaler; do $b /steady $n /w/m/h30.json > /w/m/prev/$n.jsonl; done
python3 -B $d/matin55/controler.py choisir /w/m /w/amont/day1/day1.jsonl /steady dat > /w/m/choix.json
sha256sum /w/m/choix.json
export GRID=90 DEMANDE=realisee
for n in garder retour decaler; do $b /steady $n /w/m/h30.json > /w/m/real/$n.jsonl; done
python3 -B $d/matin55/controler.py realiser /w/m /w/amont/day1/day1.jsonl /steady dat
```

Fingerprints of published computations: steady-state `832c7887…`, `day1.jsonl`, `e4a35093…`; true state at midnight `actual.json`, `c8cb168b…`; state at 6 h `h30.json`, `22fa70a8…`; choice `8ddc629b…`. With `PIPE_STORAGE=isothermal`, the two examples replay the isothermal reference case.

## Limits

- Three sequences are compared. Nothing proves that a fourth would not perform better.
- At midnight, relaxation is not complete. The closure criterion values the inventory deviation at the price of gas; a longer comparison has not been attempted.
- The scheduling sheets [decision38](../decision38/README.md), [actif40](../actif40/README.md), [replan42](../replan42/README.md), [replan49](../replan49/README.md), [replan50](../replan50/README.md), [regimes54](../regimes54/README.md), [report55](../report55/README.md) and [c12-day582](../../nominations/c12-day582/README.md) still require closure inventories equal (`check_stock` at 10⁻⁸ relative, or a terminal deviation of 1 kg), computed in isothermal storage. Recomputed during relaxation, they will have to meet the same criterion.
- The state at 6 h is assumed to be known exactly. The choice is restarted from an [estimated state](../estime56/README.md).
- Forecast and realization share the same physical model. The realized demand deviates from the announcement by only 0.25 kg/s at peak.
- One nomination, one active station. No comparison is made with SIMONE or operational data.
