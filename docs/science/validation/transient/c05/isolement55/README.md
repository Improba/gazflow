# GasLib-4197 days without reverse flows

In the [sector-based tuning](../secteurs54/README.md), regulators 2 and 13 and station 8 transport no gas at startup. They remain open nonetheless. During the day, inventory exchanges across them occasionally occur in reverse direction.

**Note dated 25 December 2026.** These days were simulated with isothermal pipe storage before [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage) became the default law and have not been recomputed. A single measurement on nomination 2476 at 300 s with the default coupling from [composition56](../composition56/README.md) gives an inventory dip of −163 620 kg with relaxation versus −164 439 kg with isothermal storage, a final inventory change from the starting level of −1 161 kg versus −2.5 kg, 316 steps versus 324, and no limit violations. The controls for that day had been tuned with isothermal storage.

We close these two regulators and shut down this station. Regulator 2 then isolates a five-node pocket with no customers or sources. The initial pressure is preserved at node innode_1, which injects no gas. The [preparation](isoler.py) rejects this closure if any of the three components transports gas. **No bound or criterion changes.**

## Results per time step

The initial state remains unchanged within 58 Pa, without exceeding the 23,284 controlled bounds. The [check](controler.py) then re-reads each end of time step from continuous 24-hour days.

| Nomination | Step | Pressures outside limits | Flows outside limits | Inventory variation | Maximum balance | Duration |
|---|---:|---:|---:|---:|---:|---:|
| 1590 | 320 | 0 | 0 | −6.0 mg | 6.4 µg | 226 s |
| 2476 | 317 | 0 | 0 | −5.1 mg | 9.9 µg | 233 s |

Both days satisfy the benchmark criteria: published bounds, inventory returned to less than 1 kg, and duration under five minutes. The [results](resultats.json) also provide hourly records.

The inventory is restored based on the last pressure setpoint from programs [1590](1590act.json) and [2476](2476act.json). A first day run initially yielded +5 245 kg and +6 931 kg. The setpoint was corrected and the entire day was then replayed. The durations refer only to this replay, performed with four processors and four threads on a shared machine. These durations exclude the setpoint search and are not directly comparable to the durations obtained on two cores in the previous report.

## What these days do not prove

- The bounds are controlled at the time step level, between two time steps. They also hold for [time steps of 150 and 75 s](../pas55/README.md), without time convergence having been established.
- The demand is synthetic. No field measurements and no SIMONE calculations serve as a comparison basis.
- The availability of source 11, which restores the inventory, is not established.
- The controls still differ from the initial CDF choice in 79 groups out of 413, down from 81 before closure. Full compliance remains open.
- Two hot nominations do not represent the entire dataset. Closure is valid only if these facilities are unused during the day.

## Reproduce

First follow the preparation of [sector54](../secteurs54/README.md), which writes its states to /out/cas. Within the same container:

```sh
d=/app/docs/science/validation/transient/c05/isolement55
b="$PWD/target/release/examples/echelle40"
mkdir -p /out/isole
python3 -B "$d/isoler.py" /out/cas /out/isole
for n in 1590 2476; do
  s="nomination_hot_$n.scn"; i="/out/isole/i$n"
  "$b" --nomination "$s" "$i.json" "$i-seed.json" "$i-res.json"
  "$b" --nomination "$s" "$i.json" "$i-seed.json" "/out/isole/jour$n.json" - jour-strict "$d/${n}act.json"
done
python3 -B "$d/controler.py" /archive /out/cas /out/isole /out/isole
```
