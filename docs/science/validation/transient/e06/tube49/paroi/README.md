# How do friction and steel affect the pressures after reflection?

On the **189 sensor-pair and date after the theoretical ideal return**, the mean absolute error decrease goes from **11.089 bar** in real nitrogen without friction to **2.625 bar** with friction, then to **0.464 bar** when adding steel interactions. The calculation remains a standalone benchmark. The [CLI of the ideal tube](../mesures/README.md) retains its assumptions and its error of 10.129 bar on the same sensor pairs.

At PT215, 49.970 m from the lip, the ideal calculation predicts a pressure drop of 35.56 bar at 310.60 ms, measured as 20.13 bar. The three HEOS calculations successively yield 36.25, 23.90, and 20.82 bar. Changing the only gas law therefore does not resolve the discrepancy. The HEOS comparison without source against the ideal reference includes also the change in numerical method.

[Sensor errors](../mesures/README.md#influence-of-the-number-of-points-per-sensor) · [Results and balances](resultats.json) · [Comparison plan](protocole.en.md) · [Measurements](../mesures/README.md)

## One half, three variants

The [analytical reference](../README.md) consists of two identical halves. The campaign below simulates only the test 11 from SINTEF, 61.654 m long and with an internal diameter of 40.8 mm. The left lip opens instantaneously under a backpressure of 1 bar absolute, while the right end remains closed. The initially at-rest nitrogen is at 51.3 bar absolute and 283.15 K. The [protocol](protocole.en.md) sets the calculation without adjustment to the deviations within this window.

The three variants solve the [conservative Euler equations](../../detente/paroi_reelle/README.md) using the same real nitrogen HEOS law. This precaution allows comparing wall changes under identical gas laws.

1. `libre` retains a frictionless and adiabatic wall.
2. `rugueux` adds Darcy friction with the Haaland law in turbulent regime. An equivalent roughness of 0.25 µm is assumed. The braking converts the lost kinetic energy into internal energy.
3. `acier` retains this friction and reuses the [thermal wall40](../../detente/thermique40/README.md). The Colburn convection with recovery temperature applies for Re > 10 000. The flow toward the gas cools the first 3.75 mm layer of steel. Radial conduction conserves energy between layers, the external face is insulated.

The [script](simuler.py) checks the fingerprints of historical sources. In a temporary copy, it replaces the reflection duration bound with that of the study and restarts the two thermal source half-steps 40. The mirror flow at the base was already part of the solver. The Rusanov fluxes, minmod slopes, two-stage Heun, local isentropic integration up to sonic outlet, and radial stability control remain unchanged. The mesh is refined at the outlet. The time step decreases with the spatial step. Pressure evaluation is linear between centers and then between successive instants.

## Measurements and scope

The [sealed observations](../mesures/mesures.json) are the drops relative to the preceding local median before opening, over 16 channels and 51 dates from 181.18 to 310.60 ms. The [extraction rules](../mesures/protocole.en.md) specify the median within ±100 µs and translations of ±1 ms. The data come from [Munkejord et al., SINTEF, test 11](https://doi.org/10.5281/zenodo.3928227), under license [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

The [analysis](analyse.py) defines the signed deviation as the calculated drop from 51.3 bar minus the measured drop. A positive deviation indicates an overestimated drop. The 816 pairs have equal weight. To compare the same subset across the three calculations, we retain the 189 pairs where the reflected front of the **ideal reference case** reached the sensor. These include 51 dates at PT216 versus one date each at the channels PT201 to PT205. The physical return in real gas may differ from this reference. The common window does not pre-judge the subsequent operating regime.

## Agreement and disagreement at sensors

Results at 2,048 cells, with 32 layers for the metal. All columns are in bar. EAM denotes the mean absolute error. The peak is the signed deviation whose absolute value is maximal.

| Variant HEOS | EAM on 816 | Bias on 816 | Peak on 816 | EAM on 189 | Bias on 189 | Peak on 189 |
|---|---:|---:|---:|---:|---:|---:|
| Without friction | 6.273 | +4.836 | +16.117 | 11.089 | +10.956 | +16.117 |
| Friction | 1.516 | +1.516 | +3.770 | 2.625 | +2.625 | +3.770 |
| Friction and steel | 0.332 | −0.011 | −0.834 | 0.464 | +0.421 | +0.738 |

Friction reduces 777 absolute errors out of 816. Interactions with steel further reduce 671 errors and increase 145 errors compared to friction alone. Among the 189 pairs after ideal return, each addition improves 187 and degrades two. A bias of +0.421 bar reveals a persistent overestimation of the drop in this subset. The largest deviation with steel reaches +0.738 bar at PT214 at the final time step.

Among the 51 dates per sensor, thermal transfer degrades three means close to the outlet. At PT201, PT202, and PT204, the mean absolute error increases respectively from 0.271 to 0.468, from 0.096 to 0.702, and from 0.431 to 0.476 bar. The largest deviation in the entire set with steel occurs at PT202 from the very first time step.

| Measurement translation | EAM over 189 without friction (bar) | Friction (bar) | Friction and steel (bar) |
|---|---:|---:|---:|
| −1 ms | 11.181 | 2.715 | 0.553 |
| 0 ms | 11.089 | 2.625 | 0.464 |
| +1 ms | 11.000 | 2.539 | 0.394 |

The ranking persists for these two translations. They reveal sensitivity to clock. Observations are correlated and originate from the same test as the previous comparisons. Agreement on pressures neither validates leakage flow rates, nor temperatures, nor heat transfer laws. It does not qualify a network incident.

## Refinement and conservation

The errors below compare drops **between grids** over 816 pairs, without using measurements. Each pair indicates the mean of absolute errors and their maximum in bar.

| Refined variable | Variant | First doubling | Second doubling |
|---|---|---:|---:|
| Cells, 512 → 1 024 → 2 048 | Without friction | 0.01753 / 0.16686 | 0.00715 / 0.05968 |
| Cells, 512 → 1 024 → 2 048 | Friction | 0.01121 / 0.13945 | 0.00247 / 0.05117 |
| Cells, 512 → 1 024 → 2 048 | Steel, 32 layers | 0.01142 / 0.12661 | 0.00252 / 0.05392 |
| Layers, 8 → 16 → 32 | Steel, 2 048 cells | 0.00241 / 0.02128 | 0.00061 / 0.00557 |

Errors decrease across these four series. Axial refinement includes temporal refinement. The last radial doubling still changes the maximum internal layer cooling from 6.79 to 7.20 K. Grid-to-grid errors do not bound the model error.

Each calculation starts with 4.97265 kg in the experimental pipe. The ratio vectors are ordered as mass (kg), momentum (kg·m/s, positive toward the bottom), and energy (J). The gas residual equals `final − initial − boundary − wall`. The term `boundary` integrates outlet flow minus bottom flow, with the local axis sign. The term `wall` integrates wall braking and heating.

| At 2 048 cells | Mass evacuated (kg) | Wall impulse (N·s) | Exported energy (kJ) | Received heat (kJ) |
|---|---:|---:|---:|---:|
| Without friction | 2.87537 | 0 | 668.653 | 0 |
| Friction | 2.04797 | 618.325 | 490.318 | 0 |
| Steel, 32 layers | 2.03967 | 603.518 | 543.837 | 101.186 |

Among the eleven calculations, the maximum residual reported with respect to the corresponding component of `boundary` remains below 9 × 10⁻¹⁴. For steel, the energy variations of the metallic crowns are summed separately. The gas and metal balance defect remains below 5 × 10⁻⁸ J. The maximum CFL remains below 0.392 and the minimum sound pressure exceeds 8.32 bar absolute. These checks pertain to the discrete calculation.

## Recheck the precomputed drops

At the root of [resultats.json](resultats.json), `steel_drops_bar` associates to each PT201 to PT216 sensor a series of 51 pressure drops calculated in bar, with friction and steel at 2 048 cells and 32 layers. The values are rounded to nine decimals to allow numerical replay. This writing precision does not describe a physical uncertainty.

The element with index j, from 0 to 50 inclusive, corresponds to rank i = 70 + j and to time instant i × `horizon_s` / 120 of the ideal reference. For example, `steel_drops_bar.PT215[50]` gives approximately 20.82 bar at 310.60 ms. Time shifts of ±1 ms concern only measurements. A test recalculates from these series and sealed measurements the means, biases, and peaks published for the 816 and 189 couples across the three translations, as well as per sensor at the nominal origin.

## Reproduce

Since this directory, using Python 3.12, CoolProp 8.1.0, NumPy and g++ C++17. The [quick tests](test_paroi.py) require only Python's standard library and previously recorded results. The full simulation uses at most two concurrent Euler calculation processes.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_paroi.py
out=$(mktemp -d)
python3 -B tables.py > "$out/tables.bin"
python3 -B simuler.py "$out/tables.bin" > "$out/simulation.json"
python3 -B analyse.py "$out/simulation.json" > "$out/resultats.json"
cmp resultats.json "$out/resultats.json"
```

The [table preparation](tables.py) uses the historical HEOS grid of 64 × 128 rectangles. Native double-precision binary tables must be produced and read on compatible architectures. Byte-by-byte checking assumes the same numerical environment. The last digits, especially residuals, may vary with the platform.
