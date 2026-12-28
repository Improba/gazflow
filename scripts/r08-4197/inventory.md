# R08 · 110 kV sector autonomy by linepack discharge

Even with a favorable initial inventory, **2,843 out of 2,859** nominations fail at least one of the two local controls over 24 hours. The remaining 16, all belonging to the `cold` family, remain undecided. They are already excluded for a steady-state start or a cycle that reconstructs the local inventory via the [nominations control](nominations.md).

This calculation assigns an independent initial state under allowable pressure. It strictly enforces the [derivation readings](structural.md) and imposed closures throughout the day. It measures what inventory depletion alone could best provide to the four 110-kV outputs.

| 24-hour reference case | Nominations |
|---|---:|
| Output 178 isolated, no inventory, and insufficient 110 inventory | 1 040 |
| Output 178 isolated, no inventory, only evidence | 1 795 |
| Insufficient 110 inventory, zero demand at output 178 | 8 |
| Neither of the two reference cases | 16 |

The 28 isolates a single node with no pipe. Any withdrawal is impossible from the first instant. The 110 isolates 26 pipes. The extractable inventory is increased by **538,995 m³ normal** under the following assumptions. For the 1,048 nominations exceeding this threshold, the smallest 24-hour demand reaches 859,803.99 m³ normal (`mild_1472`). At constant flow, the autonomy of these cases remains below 15.046 hours. The highest demand among the other cases reaches only 104,382.14 m³ normal over 24 hours (rounded up). Case `hot_2476` requires 24,213.5352 m³ normal in the 110 sector. The 28 is sufficient to exclude its full delivery.

## Assumptions and calculation

* Homogeneous gas mixture with constant composition, arbitrary molar blend of the eleven source gases, isothermal at 281.15 K. No local injection, no pressure reference supplying gas. This case does not reproduce the transport of variable mixtures from the C05 benchmark.
* The [global model](../../back/crates/gazflow-core/src/quality/global.rs) computes pseudo-critical pressure and temperature and molar volume V by average molar composition. For each source gas, V is the molar mass divided by the published normal volumetric density.
* With p in bar absolute, T in K and R in J/(mol·K), the [Papay model](../../back/crates/gazflow-core/src/gas/eos/reduced.rs) gives the ratio of volumetric masses in pipe and normal conditions `10⁵ p V / (R T Z)`. We write `Z = 1 - a p + b p²`, `a = 3,52 × 10^(-0,9813 T/Tc) / Pc` and `b = 0,274 × 10^(-0,8157 T/Tc) / Pc²`. The upper bound uses the maxima of V and a and the minimum of b. The lower bound inverts these choices. The extrema are taken independently over the source intervals, which broadens the accessible range. The reader verifies `max(a)² < 4 min(b)` to ensure Z is positive and `max(b) p² < 1` up to 200 bar to ensure the growth of p/Z.
* The 6,125.2133 m³ geometric volume is distributed over 27 cells of maximum length 2 km, with the [motor inventory](../../back/crates/gazflow-core/src/transient/pipe.rs) calculated using the average densities at the two faces. A node is limited by its bounds and the smallest ceiling of the incident pipes. Each internal face respects the ceiling of its pipe. For the lower bound, zero is allowed as an interior limit. The maxima and minima are not necessarily achievable simultaneously.
* We subtract the initial ceiling of 544,433.588 m³ normal from the final floor of 5,439.545 m³ normal (values displayed to the millimeter). We round the untruncated difference to the next integer. The maximum time at constant flow equals this bound divided by the sum of the nominal flows in m³ normal/h. For the [C05 profile](../../back/crates/gazflow-io/tests/support/day_profile.rs), the linear modulation between hourly points averages zero over 24 hours. The daily volume test remains therefore unchanged. Times at constant flow do not provide the time of rupture of the modulated profile.

## Reproduction

With the [complete corpus and its manifest](nominations.md#reproduction), execute from the root of the repository the following commands.

```sh
python3 -B scripts/r08-4197/test_inventory.py "$DAT"
python3 -B scripts/r08-4197/inventory.py "$DAT" > "$OUT/inventory.json"
```

The [reader](inventory.py) publishes the 16 undecided identifiers and the cases bracketing the threshold. The [tests](test_inventory.py) particularly check the eleven pure gases, monotonicity, and the effect of a lowered ceiling. No temporal integration nor global pressure verification is performed. Attribution and license GasLib in the [A/B sheet](README.md).
