# When moving from analytical expansion to numerical computation?

## Question fixed prior to the calculation

The [reference solution](ideal.md) shows that the boundary error at startup depends only on the cell size relative to the blade width. With a fixed number of crossings, the relay occurs earlier and earlier as the mesh is refined, but the relative resolution of the blade at that instant changes little.

Separate exploratory test distinct from the nitrogen protocol. Historical defects and a preliminary 5 ms calculation on 512 cells in perfect gas with relay after 32 crossings are known. No result from this series is used to modify the main protocol.

Compare on N = 256, 512, 1 024 and 2 048 cells the immediate start, the relay after 32 crossings, and a relay after ⌈√N⌉ crossings of the first cell, each time at the first admissible integer step. The initial width is L(1/(4N) + 3/(4N²)). In the last case, the duration of the initialisation tends to zero as N⁻¹ᐟ², while the number of cells resolved in the range increases. The two initialisations coincide at 1 024 cells, providing an identity check.

Keep perfect gas with γ = 1.4, rest at 5.13 MPa and 283.15 K, geometry, CFL of 0.45, and 171 ms benchmark without friction. Compare to the sonic pressure p★ = p₀(5/6)⁷. Record the absolute maximum deviation on the **only states accepted after the relay**, including the relay state, up to the last state included, and separately for predictors. Repeat the first comparison starting at 10 ms for the three variants, excluding prescribed states. Verify strict decrease of the maximum with refinement, evolution of late errors, and balance of each conserved quantity. Publish each variant even in the absence of error reduction. No physical acceptance threshold is defined.

## Results

The duration is given in milliseconds and errors in pascals. A line with zero crossings describes the immediate start. The two initialisations at 1 024 cells yield the same values, verified prior to publication and displayed only once.

<!-- chiffres:ideal -->
| Cells | Cell transits | Handover (ms) | Accepted maximum (Pa) | Predictor maximum (Pa) | Accepted maximum from 10 ms (Pa) |
|---:|---:|---:|---:|---:|---:|
| 256 | 0 | 0.000 | 42641.43 | 42847.44 | 712.50 |
| 256 | 32 | 5.713 | 411.62 | 414.89 | 385.04 |
| 256 | 16 | 2.877 | 1333.87 | 1337.09 | 604.90 |
| 512 | 0 | 0.000 | 42813.03 | 43009.85 | 273.49 |
| 512 | 32 | 2.840 | 365.95 | 367.37 | 186.41 |
| 512 | 23 | 2.046 | 680.20 | 685.55 | 172.61 |
| 1024 | 0 | 0.000 | 42897.37 | 43089.44 | 76.26 |
| 1024 | 32 | 1.416 | 343.94 | 345.47 | 72.42 |
| 2048 | 0 | 0.000 | 42939.29 | 43128.90 | 22.62 |
| 2048 | 32 | 0.707 | 335.74 | 338.33 | 29.13 |
| 2048 | 46 | 1.014 | 180.90 | 182.51 | 33.10 |
<!-- fin:ideal -->

Without an initial guess, the maximum over accepted states remains above 42 kPa. After 32 sweeps, it decreases on these four grids, but the gain at the last doubling is limited to approximately 8 Pa. With the square root rule, it drops from 1 334 to 181 Pa. This trend across four grids does not demonstrate asymptotic convergence.

Starting at 10 ms, the three maxima decrease strictly with spatial step size. On the fine grid, immediate startup is the most accurate, with 22.62 Pa compared to 29.13 and 33.10 Pa. No calculation exceeds 1.3 × 10⁻¹³ in relative balance residual. The [real gas transfer](raffinement-heos.md) adds verification of passage times.

## Reproduction

In the [benchmark environment](README.md#perimeter-and-replay), compare the [ratio](raffinement-ideal.json) to a new execution.

```sh
python3 -B raffinement_ideal.py > ideal-rejoue.json
cmp raffinement-ideal.json ideal-rejoue.json
```
