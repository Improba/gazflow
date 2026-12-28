# GasLib-4197, remove gas composition lag

**The gap between meshes, which did not decrease regularly in [step55](../pas55/README.md), stemmed primarily from a one-step delay in gas composition.** Flow rates and composition are now solved together, and this is the default setting. The mean squared gap decreases at each refinement on both days. Convergence is not yet declared across the entire network: isolated sections remain blocked by a valve.

## Two causes

**Delayed composition.** The hydraulic solver reads the composition from the previous time step. When the solver shortens a time step to land on a round hour, this delay changes and pressures shift by a few tens of pascals, before returning to their original values. The [default coupling](../../../../model/06a-transient-quality-coupling.md#predict-composition) predicts the composition at each stage, then corrects it using the resolved flows.

**Isolated segments.** When `controlValve_78` closes, the upstream pressure remains that of the closure instant, known to a time step accuracy. This deviation does not disappear afterward. It reaches 69 Pa at 55 bar.

## Result

Mean quadratic pressure deviation over 24-hour round hours, excluding fixed nodes, approximately 3% of values:

| Nomination | Coupling | 300 and 150 s | 150 and 75 s | 75 and 37.5 s |
|---|---|---:|---:|---:|
| 1590 | old | 3.47 Pa | 2.95 Pa | rejection |
| 1590 | default | 1.64 Pa | 0.40 Pa | 0.13 Pa |
| 2476 | old | 5.60 Pa | 4.85 Pa | rejection |
| 2476 | default | 0.90 Pa | 0.45 Pa | 0.13 Pa |

Largest deviation with default coupling:

| Nomination | Nodes | 300 and 150 s | 150 and 75 s | 75 and 37.5 s |
|---|---|---:|---:|---:|
| 1590 | without fixed nodes | 31 Pa | 11 Pa | 4 Pa |
| 1590 | all | 69 Pa | 11 Pa | 4 Pa |
| 2476 | without fixed nodes | 16 Pa | 12 Pa | 8 Pa |
| 2476 | all | 16 Pa | 25 Pa | 8 Pa |

## What the criterion yields

The [criterion](critere.txt) was written before the first calculations with prediction. A first version, without correction loop, was published in December 22 as an option. The calculations above are those of the final version released in December 23, assessed using the same criterion.

| Condition | Result |
|---|---|
| No limit exceeded on the four meshes, balances maintained | passes |
| Smaller quadratic deviation than with the old coupling, for each pair of meshes | **Not evaluable** on pair 75 and 37.5 s |
| This deviation decreases with each refinement | passes |
| Step55 criterion: the largest deviation over all nodes decreases | passes for 1590, **fails** for 2476 |

At 37.5 s, the old coupling rejects both days. The 1590 stops at 22 h 12, at the ceiling of 1 024 parcels in a pipe. The 2476 stops at 18 h 59 min 43 s, due to an inadmissible step before 19 h. On the common hours before these rejections, a post-hoc complement is defined; the default coupling yields a smaller difference for each pair.

In isolated segments, the uncertainty linked to the time step remains in the range of a few tens of pascals. The smallest non-zero margin observed in step55 is 10,484 Pa.

The control settings for these days were configured using the old coupling. The final inventory therefore deviates by 5.3 kg (1590) and 2.5 kg (2476) at 300 s from the initial value, instead of less than 1 kg over 33 million kg.

**Note dated 25 December 2026.** These days were simulated with isothermal pipe storage before [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage) became the default law and have not been recomputed. A single measurement on nomination 2476 at 300 s with the default coupling from [composition56](../composition56/README.md) gives an inventory dip of −163 620 kg with relaxation versus −164 439 kg with isothermal storage, a final inventory change from the starting level of −1 161 kg versus −2.5 kg, 316 steps versus 324, and no limit violations. The controls for that day had been tuned with isothermal storage.

## What this costs

On day 2476 at 300 s, with one calculation at a time and three cores, the duration increases from 188 s to 483 s, i.e., **2.6 times longer**, with a coupling pass. Memory increases from 360 to 366 Mio. In exchange, at 300 s, the default coupling is already closer to its fine grids than the old coupling was to its own.

## Reproduce

Apply to example `echelle40` a disposable copy of [pas.patch](../pas55/pas.patch), then [composition.patch](composition.patch). The inputs are those of [pas55](../pas55/README.md#reproduce).

```sh
d=/app/docs/science/validation/transient/c05
export PARCELLES=1024
for n in 1590 2476; do for h in 300 150 75 37.5; do
  PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/ancien/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
  PREDIRE=1 PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/predit/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
done; done
python3 -B "$d/composition56/controler.py" /out/isole /out/ancien /out/predit
```

The check renders the code status 1 due to an unevaluatable condition. The [results](resultats.json) contain the sixteen calculations, including rejections. Their durations were recorded with multiple parallel runs.

## Limits

- Comparing grids against each other measures the error due to time step. Errors from mesh, model, and data are not included. The coupling itself is controlled by [exact solutions](../../couplage56/README.md).
- These days are isothermal.
- The demand is synthetic. No comparison is made to SIMONE or to measurements.
