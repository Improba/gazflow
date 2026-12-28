# E06 · Two-branch rupture on a methane network at 51.3 bar

**The three-branch side rejects 44.9 g more than the straight pipe with equal initial inventory.** At 310.60 ms, its flow rate is nevertheless already 0.061 kg/s lower. The cumulative balance retains records of higher flows during the initial discharge phase. This result describes a methane pure search simulation. There is no measured two-branch rupture on this network. The [rejection E06](../README.md) remains active in the solver.

[Modifiable scenario](methane.json) · [Interface and method](methode.md) · [Results and balances](resultats.json) · [Controls](test_ramifie.py) · [Replay](#replay)

## What does the gas from branches contribute?

The [autonomous calculation](simuler.py) combines the properties of real gas and the steel wall of [tube49](../tube49/paroi/README.md), lateral branchings from [branches50](../branches50/methode.md), and two independent lips from [rupture40](../rupture40/methode.md). Methane and steel are initially at 283.15 K. The gas is at rest. All pipes have the same internal diameter of 40.8 mm.

```text
fond G               sortie G    sortie D                          fond D
  |======= L = 61,654 m ===|       |=======+========+========+=======|
                                          |        |        |
                                         L/16     L/16     L/8
    distances depuis la sortie D          L/8      3L/8     5L/8    3L/4
```

The cut is instantaneous, full-section, and sonic at the outlet. The table provides values at 310.598 ms on a mesh of 512 cells per L, with 16 steel layers. The third case retains trunk D without its branches. All pressures are absolute.

| Side | Initial inventory (kg) | Mass outlet (kg) | Final flow rate (kg/s) | Pressure at lip (bar) | Pressure at bottom of trunk (bar) |
|---|---:|---:|---:|---:|---:|
| G right | 3.14408 | 1.53701 | 3.566 | 8.010 | 27.898 |
| Branch flow | 3.14408 | 1.58193 | 3.505 | 7.841 | 26.029 |
| Flow without branches | 2.35806 | 1.45771 | 2.769 | 6.201 | 20.405 |

The three branches supply trunk with net masses of 107.35, 85.50, and 152.58 g. The pressures at their respective bottoms reach 19.26, 24.94, and 27.54 bar. Out of the total **345.43 g** supplied, only **124.22 g** correspond to a rejection surplus relative to the trunk without branches. The remainder, **221.21 g**, is the excess linepack remaining in the trunk. This comparison with an identical trunk also alters the heat exchange surface and the initial inventory. The comparison between G and D keeps these two quantities fixed and modifies the distribution of lengths.

![Difference in flow and mass rejected between the two outlets](courbes.svg)

Over the 121 recorded time steps, the largest cumulative difference in favor of the branched side reaches 54.24 g at 235.54 ms. The flow rate of D has now dropped below that of G. The display timestamps do not identify the exact instant of crossing and do not define a maximum between timestamps.

## Effect of heat and mesh

Both calculations maintain the same friction. Without heat input, the total mass rejected amounts to 3.13293 kg at the final time step. With the steel wall, it is 3.11894 kg, a difference of 14.0 g. Nevertheless, the total flow rate from both outlets increases from 6.958 to 7.071 kg/s at that instant. The net heat received by the gas reaches 145.25 kJ on G and 133.58 kJ on D, with 7.69 kJ in the branches. The first steel layer locally cools down to 9.30 K below its initial temperature. The calculation does not measure the actual minimum surface temperature.

N is the number of cells per L. Absolute averages are computed over the 121 common dates, with all D bottoms having equal weight. Mass deviation is evaluated at termination. The time step and axial cell size decrease simultaneously. The last pair of lines varies only the number of layers for N = 512.

| Wall | Refinement | Lip gap G (Pa) | Lip gap D (Pa) | Bottom gap D (Pa) | Mass G (g) | Mass D (g) |
|---|---|---:|---:|---:|---:|---:|
| Adiabatic | N 128 → 256 | 2 172 | 2 202 | 4 081 | 1.804 | 2.988 |
| Adiabatic | N 256 → 512 | 1 117 | 1 217 | 1 941 | 0.821 | 1.516 |
| Steel, 16 layers | N 128 → 256 | 1 968 | 2 612 | 3 429 | 2.092 | 4.450 |
| Steel, 16 layers | N 256 → 512 | 1 026 | 1 408 | 1 796 | 0.928 | 2.191 |
| Steel | 8 → 16 layers | 214 | 223 | 655 | 0.035 | 0.041 |
| Steel | 16 → 32 layers | 53 | 56 | 167 | 0.008 | 0.010 |

On D with steel, the two finest axial meshes still differ by up to **51.27 kPa** at the bottoms and by 9.43 kPa at the lip. The smallest average deviation does not guarantee local extrema. On the two finest meshes, the D rejection surplus over G decreases from 46.18 to 44.92 g. It remains positive on all three meshes. The maximum CFL remains below 0.411 and the largest normalized residual below 1.64 × 10⁻¹³. Checks are performed on each pipe, mass and energy exchanges at tees, impulses along both axes, and gas plus metal conservation. They do not validate the tee law.

## Which checks use measurements?

**Only the right-hand probe at nitrogen.** The [16 sensors from test 11](../tube49/mesures/README.md) and 51 dates from 181.18 to 310.60 ms are reused, without clock or coefficient adjustment. The 189 pairs after theoretical return follow the ranking of the ideal reference tube49 probe. The uniform mesh differs from the refined mesh near the outlet of [tube49](../tube49/paroi/README.md). The last column refers to a separate calculation without sources at 100 ms, compared to mass by similarity before reflection.

| N | Mean absolute error, 816 drops (bar) | After return, 189 (bar) | Maximum, 816 (bar) | Mass without source minus reference (g) |
|---:|---:|---:|---:|---:|
| 128 | 0.763 | 0.564 | 3.177 | −5.089 |
| 256 | 0.537 | 0.514 | 2.183 | −2.588 |
| 512 | 0.413 | 0.491 | 1.471 | −1.305 |

Derived data from S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang and S. W. Løvseth, [SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Drops are calculated relative to the median of the preceding local interval before opening. Observations are correlated and already known.

For methane, the computed outlet value at steady state is 14.9903 bar and 7.2529 kg/s at the outlet. The deviations from direct quadrature are below 0.004 Pa and 10⁻⁸ kg/s. At the centers of the 8,192 rectangles in the methane table, the maximum relative errors against HEOS remain below 1.37 × 10⁻⁹ for pressure and 6.23 × 10⁻¹⁰ for density. The Prandtl number remains within 0.442% deviation after [domain reduction](complement.en.md). These checks use the same thermodynamic law. No sensor verifies here a methane outlet, a branch flow rate, or heat exchange at the connection.

The network is synthetic. It lacks particularly a two-outlet test with outlet flows, tee geometries, synchronized temperatures, pressures, and known valve opening laws. Natural gas mixtures, phase changes, and jet effects are not covered. No accident prediction parity is established.

## Replay

Since this folder, rapid archival data validation requires only the standard Python 3.11 or 3.12 library.

```sh
python3 -B -m unittest -v test_ramifie.py
```

Full replay in the same numerical environment. Prepare the tables using CPython 3.12, CoolProp 8.1.0, NumPy 2.4.3 under Linux x86-64. Native double-precision temporary tables and E06 sources are controlled by fingerprint. Tests also compare the nitrogen table to tube49. A different environment may produce a different fingerprint. The C++17 executable is built and executed within the backend container. Simulation tests also use a network with twenty staggered nodes and a symmetric cut.

```sh
set -eu
out=$(mktemp -d)
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B tables.py "$out"
cd ../../../../../..
docker compose run --rm --no-deps -T --user "$(id -u):$(id -g)" -v "$out:/out" back sh -ec '
  cd /app/docs/science/validation/transient/e06/ramifie54
  RAMIFIE_TABLES=/out python3 -B -m unittest -v test_ramifie.py
  python3 -B simuler.py methane.json /out > /out/essai.json
  python3 -B courbes.py /out/essai.json > /out/courbes.svg
  python3 -B campagne.py /out > /out/resultats.json
  cmp courbes.svg /out/courbes.svg
  cmp resultats.json /out/resultats.json
'
```

For another geometry, adapt a copy of [methane.json](methane.json) according to the [authorized fields](methode.md#experimental-interface) and transmit it to `simuler.py`. The comparative plot and published campaign are reserved for the reference scenario. The last digits of the balances may depend on the compiler and platform.

[Calculation Plan](protocole.en.md) · [Complementary Benchmark](temoin.md) · [Campaign](campagne.py) · [Verifications](test_ramifie.py)
