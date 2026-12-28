# R21 · The pressure dip at the start of sonic expansion

For nitrogen HEOS without friction at 5.13 MPa, the historical scheme produces at the outlet face a minimum lower by approximately 42 kPa than the sonic pressure of the exact solution. Doubling and then quadrupling the number of cells advances the minimum in time without reducing its amplitude. Starting with a centered wave reduces the error to approximately 0.36 kPa, but this residual error varies little between 512 and 2 048 cells. Some pressure drop transitions at low levels degrade. Thus, the test does not justify retaining this initial guess as a correction. [Protocol](protocole.en.md) · [Method](methode.md)

The [variable-duration complement](raffinement-heos.md) tests a longer initialization in terms of cells on fine grids. The maximum error on accepted states decreases. The 2 bar drop remains less well dated. The [analytical derivative of the first step](ideal.md) explains why an immediate start may yield an unrealistically low pressure despite an exact balance.

## Minimum pressure at the sonic face

The reference sonic pressure obtained by quadrature is 1,397,151.479 Pa in HEOS and 1,398,757.401 Pa in Peng-Robinson (PR). The reference is constant before reflection. Each minimum is searched on both Heun stages of the actually computed trajectory. The initialization prescribes the sonic pressure during the interval preceding the relay. All observed minima with initialization occur after the relay.

| Law | Cells | Relay (ms) | Historical minimum (MPa) | Deviation from exact solution (kPa) | Date (ms) | Minimum with initial guess (MPa) | Deviation from exact solution (kPa) | Date (ms) |
|:---|---:|---:|---:|---:|---:|---:|---:|---:|
| HEOS | 512 | 2.762 | 1.355183 | −41.969 | 0.174 | 1.396784 | −0.368 | 3.032 |
| HEOS | 1 024 | 1.377 | 1.355106 | −42.046 | 0.087 | 1.396790 | −0.362 | 1.512 |
| HEOS | 2 048 | 0.687 | 1.355068 | −42.084 | 0.043 | 1.396793 | −0.359 | 0.755 |
| PR | 1 024 | 1.388 | 1.356938 | −41.819 | 0.087 | 1.398399 | −0.358 | 1.524 |

On the three HEOS grids, the time of the minimum relative to the traversal time of the first cell is approximately 2.02 in the historical scheme and 35.32 with initial guess. The relay occurs around 32 in these units. The proximity of the three residual minima is compatible with a fixed-resolution relay in these units. The deficit strictly decreases from 368 to 362, then to 359 Pa. There is thus a convergence on these three grids in the literal sense of the protocol. This small decrease does not demonstrate convergence toward zero. The non-degradation control of passage times fails. From the same relay time, the maximum deficit at the start of the historical scheme decreases from 1.372 to 1.303 kPa from coarse to fine grid. From 10 ms, it drops from 231 to 22 Pa. After initial guess, the maximum deficits beyond 10 ms are 171, 65, and 28 Pa. On the fine grid, the deficit after 10 ms thus increases by approximately 5 Pa. [Face record](resultats.json)

## Errors at physical times and passage points

The reference is obtained via Simpson's quadrature of 1/(ρc) in pressure using CoolProp direct properties. Inversion of the radius yields the self-similar profile. Conservative states are integrated within each cell via Gauss-Legendre quadrature, with cut-off at the beginning of the expansion. Pressure error compares the evaluated pressures at these conservative averages. Between references at 8,192 and 16,384 pressure panels, with four and eight Gauss-Legendre points respectively, the sonic pressure change is approximately 0.004 Pa in HEOS and 0.015 Pa in PR. The largest pressure reference variation per cell is below 0.02 Pa in the compared profiles. These deviations measure the sensitivity to quadrature.

The spatial average weights each cell by its width. In HEOS, it decreases at all four dates on the three meshes, as does the maximum cell error. On 2,048 cells, the initial guess also reduces the absolute error at the face at the four indicated dates. On 1,024 cells, it increases to 10, 50, and 171 ms in HEOS, and to 10 and 100 ms in PR. The face and profile thus evolve differently after the relay. [Profiles](resultats.json)

| Target date (ms) | Historical average error → initial guess (Pa) | Historical maximum error → initial guess (Pa) | Signed deviation from the historical face → initial guess (Pa) |
|---:|---:|---:|---:|
| 10 | 377.8 → 177.0 | 59 637 → 42 291 | −21.4 → +8.6 |
| 50 | 378.0 → 227.0 | 25 862 → 22 335 | −2.5 → +1.7 |
| 100 | 380.7 → 257.4 | 19 086 → 17 368 | +2.5 → −2.0 |
| 171 | 397.3 → 287.1 | 15 465 → 14 491 | −0.4 → −0.3 |

At 2 048 cells, the mean absolute error of measured passage times since opening, compared to the exact solution at downstream sensors, decreases from 21.33 to 31.15 µs for 2 bar and from 12.44 to 14.40 µs for 5 bar. It drops respectively to 1.94, 0.016 and 0.017 µs for 10, 15 and 20 bar, compared to 3.16, 1.84 and 8.56 µs. The common 46 passage counts remain identical in number and no rejection changes between the two trajectories. At 1 024 cells, the mean errors of pressure drops of 2, 5 and 10 bar increase with the initial guess for both laws. At 512 cells in HEOS, the mean error at 2 bar slightly decreases while the maximum error at this pressure level increases from 199 to 309 µs. These delays exclude PT201. They describe the numerical comparison with the exact solution and start from a common instantaneous opening. [Passage Results](resultats.json)

## Mass, momentum, and energy balances over the total duration

The nine trajectories close their mass, momentum, and energy balances. Absolute residuals remain below 1.7 × 10⁻¹³ kg, 3.4 × 10⁻¹² N·s, and 3.7 × 10⁻⁸ J. The initial guess includes the integral of boundary fluxes over its duration. The five uniform starts reproduce the steps, minima, and archived balances. The HEOS control with Darcy 0.010 preserves the historical start, achieving a minimum of 0.925 MPa at the end of the window. The similarity-based initialization is rejected with friction. [Historical Archive](../paroi_reelle/resultats.json)

On the fine HEOS mesh without friction, all absolute errors on boundary integrals decrease with the initial guess: from 0.0834 to 0.0058 g for mass, from 0.0228 to 0.0016 N·s for momentum, and from 2.972 to 0.271 J for energy. Discrete closure and comparison to the reference can be independently verified from the signed contributions. [Balances](resultats.json)

## Perimeter and replay

The benchmark tests the effect of an instantaneous mathematical opening with no friction. The relay duration arises from the mesh and does not represent a measured opening duration. The comparison is based on an initial pressure of 5.13 MPa absolute. The dynamics of the disk, the jet, wall forces, and the actual sensor response remain outside this calculation. Rejection E06 remains in force. [E06 Perimeter](../../README.md) · [Perfect Gas Benchmark](ideal.md) · [Refinement in Perfect Gas](raffinement-ideal.md)

From this directory, use Python 3.12, CoolProp 8.1.0, NumPy 2.4.3, and a C++ compiler +17. The first test command checks the startup benchmark and the analytical reference case. The second replay performs the ten real-gas tests with friction. The campaign script outputs a JSON report to standard output. It uses at most two execution threads. The last digits may depend on the platform.

```sh
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_amorce.py test_initial.py
(cd ../paroi_reelle && python3 -B -m unittest -v test_reel.py)
python3 -B campagne.py > resultat-rejoue.json
cmp resultats.json resultat-rejoue.json
```
