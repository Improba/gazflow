# GasLib-4197: check limits with shorter time steps

**The two days of [isolation55](../isolement55/README.md) do not exceed any limit with time steps two and four times shorter. Time convergence is not established: the grid difference decreases for nomination 1590 and increases for nomination 2476.**

These days were controlled at step ends, spaced at most 300 s apart. The [criterion](critere.txt), written before calculations, is re-executed at 150 and 75 s with the same starts, controls, and bounds.

| Nomination | Maximum time step | Step | Pressures or flows outside limits | Inventory variation | Duration |
|---|---:|---:|---:|---:|---:|
| 1590 | 300 s | 320 | 0 | 0.00 kg | 273 s |
| 1590 | 150 s | 604 | 0 | −19.99 kg | 405 s |
| 1590 | 75 s | 1 182 | 0 | −26.86 kg | 570 s |
| 2476 | 300 s | 317 | 0 | 0.00 kg | 279 s |
| 2476 | 150 s | 619 | 0 | +1.54 kg | 434 s |
| 2476 | 75 s | 1 202 | 0 | +1.20 kg | 605 s |

Four nodes remain exactly at their maximum pressure across all grids. Elsewhere, the smallest pressure margin is 10 484 Pa.

**Note dated 25 December 2026.** These days were simulated with isothermal pipe storage before [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage) became the default law and have not been recomputed. A single measurement on nomination 2476 at 300 s with the default coupling from [composition56](../composition56/README.md) gives an inventory dip of −163 620 kg with relaxation versus −164 439 kg with isothermal storage, a final inventory change from the starting level of −1 161 kg versus −2.5 kg, 316 steps versus 324, and no limit violations. The controls for that day had been tuned with isothermal storage.

## Grid difference

Largest pressure deviation at 24-hour round, across all nodes:

| Nomination | Between 300 and 150 s | Between 150 and 75 s | Convergence criterion |
|---|---:|---:|---|
| 1590 | 210 Pa | 135 Pa | passes |
| 2476 | 102 Pa | 149 Pa | **Fails** |

These deviations are about fifty times smaller than the margin of 10 484 Pa. They do not, however, follow a regular decreasing trend. Study [composition56](../composition56/README.md) identifies two causes: a one-step delay in the gas composition and isolated sections that retain the pressure at the moment of closure.

The final inventory moves from 27 kg to at most 33 400 tonnes. The last setpoint had been adjusted to 300 s and was not corrected here. The criterion of 1 kg from the original day thus depends on the time step. Below 300 s, the duration exceeds five minutes, with six simultaneous calculations.

## A first rejection due to the parcel limit

With the original limit of 256 gas parcels per pipe, the four fine days stop around 20 h at 150 s and before 4 h at 75 s. No limit is exceeded prior to the stop. Shorter time steps generate more parcels, and the solver rejects the fusion of gases that are too different.

The second series raises the limit to 1 024 parcels on the three grids, without changing the fusion rule. At 300 s, its time steps are identical to those under the 256-parcel limit. Memory increases from approximately 356 to 384 Mio between the coarsest and finest grid. A user who reduces their time step must therefore increase this limit.

At 300 s, the modified engine, adjusted by the [mass defect report](../../../planning/report55/README.md), reproduces exactly the isolation55 time steps. This report is not active here, since gas composition is tracked.

## Reproduce

In a disposable copy, apply [pas.patch](pas.patch) to example `echelle40` and compile it. Then, re-enter the previously prepared inputs for [isolation55](../isolement55/README.md#reproduce).

```sh
d=/app/docs/science/validation/transient/c05
export PARCELLES=1024
mkdir -p /out/pas
for n in 1590 2476; do for h in 300 150 75; do
  PAS_MAX=$h "$b" --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" "/out/pas/j$n-$h.json" - jour-strict "$d/isolement55/${n}act.json"
done; done
python3 -B "$d/pas55/controler.py" /out/isole /out/pas /out/isole
```

The check causes the code to return status 1, due to the criterion failing. The [results](resultats.json) combine both series.

## Limits

- A shorter time step reduces the unobserved interval. It does not prove the absence of any overstep at all times.
- The spatial mesh remains that of the original study.
- The demand is synthetic and no measurement or SIMONE output serves as a comparison.
