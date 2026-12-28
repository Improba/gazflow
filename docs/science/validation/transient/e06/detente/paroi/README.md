# R21 · Effect of friction on the first leg of an nitrogen expansion

**Friction delays sharp drops, but degrades the timing of 2 and 5 bar drops.** At 5.13 MPa, the mean absolute error over the same 42 measured passages decreases from 2.026 to 0.954 ms. At PT212, the reference case with friction no longer reaches 20 bar drop within the window. It still achieves **19.264 bar** compared to less than **18.8 bar** measured. The disappearance of an early passage thus does not guarantee that pressure is accurately reproduced.

The [74 ms minimum advance observed in HEOS](../trajet/README.md) justify the test. Here, both calculations use the ideal gas law. No conclusion can be drawn regarding the quantitative effect of friction in HEOS nor the unique origin of the discrepancy.

## Comparison of delay times

The [detailed results](resultats.json) include the three meshes. On the finest mesh (2,048 cells), the 42 observed passages are predicted in each variant. For the 13 other cases, a prediction before the end of the window counts as a minimal advance. A double censure contributes zero to the mean absolute error (EAM) capped at 55. The EAM and bias for 42 cases use only common passages. The bias is signed as calculated minus measured. All durations are in ms.

<!-- chiffres:paroi -->
| Absolute pressure (MPa) | Darcy | Clipped MAE over 55 | MAE over 42 | Bias over 42 | Predicted only | Both censored | Before / after bounds |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 5.13 | 0 | 4.208 | 2.026 | −1.092 | 4 | 9 | 9 / 11 |
| 5.13 | 0.010 | 0.728 | 0.954 | +0.465 | 0 | 13 | 0 / 13 |
| 5.23 | 0 | 4.411 | 2.137 | −1.284 | 4 | 9 | 12 / 7 |
| 5.23 | 0.010 | 0.893 | 1.030 | +0.125 | 1 | 12 | 1 / 9 |
<!-- fin:paroi -->

At 5.13 MPa, the thirteen delays outside the [sensitivity ranges of ±1.2 bar](../trajet/protocole.en.md) with friction pertain to the two weakest drops. These ranges are not confidence intervals. Returns above the threshold do not exclude the first passage. The subsequent ventilation isolates genuinely comparable delays.

| Drop (bar) | Common passages | EAM without friction (ms) | EAM with friction (-than (ms) | Delays outside range with friction |
|---:|---:|---:|---:|---:|
| 2 | 10 | 1.234 | 1.290 | 8 |
| 5 | 10 | 0.597 | 0.946 | 5 |
| 10 | 9 | 2.954 | 1.028 | 0 |
| 15 | 7 | 2.440 | 0.582 | 0 |
| 20 | 6 | 3.849 | 0.729 | 0 |

The four predictions without measured passage become four double censures at 5.13 MPa. Without friction, at PT212 the calculation predicts 20 bar at 98.173 ms from PT201. At PT213, the delays are 122.642 and 147.463 ms for 15 and 20 bar, respectively. At PT214, the 15 bar drop occurs at 163.644 ms. The corresponding limits are 169.603 ms for 15 bar and 169.531 ms for 20 bar. With friction at 5.23 MPa, the 15 bar prediction at PT213 reappears at 163.729 ms. At PT212, the maximum calculated drop reaches 19.639 bar on the 20 bar threshold window.

## Convergence and balances

Absolute differences between the 55 delayed values capped at 5.13 MPa, in µs. The frictionless reference case is also compared to the similarity solution. For each of the two pressures and two Darcy values, no ranking between passage and censure changes with mesh.

| Cells | Darcy | Mean / maximum versus previous mesh | Mean / maximum versus exact solution |
|---:|---:|---:|---:|
| 512 | 0 | | 35.45 / 234.52 |
| 1 024 | 0 | 24.07 / 138.44 | 16.05 / 96.08 |
| 2 048 | 0 | 10.44 / 66.36 | 6.26 / 29.72 |
| 512 | 0.010 | | |
| 1 024 | 0.010 | 28.31 / 111.82 | |
| 2 048 | 0.010 | 12.49 / 53.58 | |

These errors decrease without bounding the solution error with friction. **The front is still diffused.** Without friction, at PT201, the 2 bar level reaches 198.2 µs on the fine mesh, before even the analytical head at 233.2 µs. A part of this error is accounted for in the time delays. The number of out-of-range delays without friction at 5.13 MPa is 11, 12, then 11, compared to 9 in the exact solution. The minimum outlet pressure without friction remains close to 1.387 MPa on all three meshes, compared to 1.432 MPa analytically. Refined mesh improves integrals but does not correct this startup extremum.

At 171 ms, on the fine mesh at 5.13 MPa, the signed contributions to the inventories are the sum of the left flow integral minus the right flow integral and the wall effort integral. The outgoing energy includes pressure work. The sign convention is specified below.

| Darcy | Mass outlet (kg) | Energy outlet (kJ) | Boundary impulse (N·s) | Wall impulse (N·s) | Final momentum (kg·m/s) |
|---:|---:|---:|---:|---:|---:|
| 0 | 1.56760 | 384.261 | −378.733 | 0 | −378.733 |
| 0.010 | 1.20279 | 302.395 | −549.995 | +309.508 | −240.487 |

The analytical solution without friction gives 1.56768 kg and 384.264 kJ. The six discrete balances close to less than 10⁻¹² kg, 10⁻¹¹ N·s, and 10⁻⁷ J before rounding. They use the scheme flows and verify their consistency. There is here no independent measurement of outlet flow rate, shear, or sonic state.

## Perimeter and origin

The [protocol](protocole.en.md) was set after reviewing previous errors and before the calculation. The two friction values were fixed in advance. The eleven paths and five drops all come from the same test. The 55 delays are correlated. This autonomous study does not modify the network engine nor the [rejection E06](../../README.md).

The [archived first passes](../trajet/delais.json) are derived from the [measurements of S. T. Munkejord, A. Austegard, H. Deng, M. Hammer, H. G. J. Stang and S. W. Løvseth, SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The calculation reuses positions at 10 °C, interpolated dates, and their sensitivity ranges. No raw signal readings. The [Table 6 of the article](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12) gives 5.13 MPa and 10 °C for Test 11. The [initial reference case](../README.md) specifies the assumed pressure absolute conversion and constants.

## Friction selection

The pipe of length 61.654 m and internal diameter 40.8 mm is modeled with constant cross-section. The [real device, §2 and Table 3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=4) has an opening diameter larger than that of the pipe and an average roughness Ra of 0.2 to 0.3 µm. Ra does not directly provide the equivalent sand grain roughness. A smooth pipe is used to estimate an order of magnitude.

The ideal density at rest is approximately 61 kg/m³. For scale, 20 m/s with this diameter and 17.8 µPa·s gives Re ≈ 2.8 × 10⁶. This velocity is illustrative and the viscosity is the [low-pressure limit at 300 K, Huber, NIST](https://tsapps.nist.gov/publication/get_pdf.cfm?pub_id=926439). In the [Colebrook correlation for fully turbulent flow](https://engineering.purdue.edu/~wassgren/teaching/ME30900/NotesAndReading/PipeFlows_PipeSystems_LectureNotes.pdf#page=2), the smooth-wall limit gives 1/√f = −2 log₁₀(2.51/(Re √f)). For f = 0.010, both sides are approximately 10 and 10.1. This [Darcy factor is four times the Fanning factor](https://personalpages.manchester.ac.uk/staff/david.d.apsley/lectures/turbbl/friction.pdf#page=6), yielding 0.0025 for Fanning here. This constant choice, even at startup, ignores variations in flow regime, boundary layer development, and transient effects. The source is zero at rest. The authors of the [paper, §3](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=11) use Friedel and include thermal transfers. This benchmark does not reproduce their calculation.

## Equations and scheme

The [integrator](euler.py) drives x and v from the opening toward the bottom. Thus, the discharge velocity is negative. The gas is ideal, single-phase, at rest at 283.15 K, with γ = 1.4 and R ≈ 296.803 J/(kg K). The model adds to the [Euler flows](https://www.clawpack.org/riemann_book/html/Euler.html) a wall effort in the momentum equation.

```text
∂t U + ∂x F = S                  E = p/(γ−1) + ρv²/2
U = (ρ, ρv, E)                   F = (ρv, ρv²+p, (E+p)v)
S = (0, −f ρv|v|/(2D), 0)
```

The force opposing v, of magnitude fρv²/8, acts on a perimeter normalized to area 4/D. Over a sub-step τ, v is divided by 1 + τf|v|/(2D) at constant density. The lost kinetic energy increases internal energy. The fixed pipe is adiabatic. Total energy remains constant during this braking.

The instantaneous total opening triggers an expansion. At each stage, the first cell is connected to the exit face via a local isentropic expansion. With c² = γp/ρ, the invariant v − 2c/(γ−1) gives c* = [2c − (γ−1)v]/(γ+1), v* = −c*, and p* = p(c*/c)^(2γ/(γ−1)). We require |v| < c in this cell and p* > 0.1 MPa at the face. This closure approximates the last half-volume. It neither models the disk nor the jet. The bottom receives the Rusanov flux against the mirror state of the last cell.

The interior slopes of ρ, v and p use minmod on divided differences between centers. They are zero at both ends. At internal faces, the flux is the average of the two reconstructed fluxes minus half the jump in U multiplied by the local maximum of |v| + c. Two explicit Runge-Kutta (Heun) stages are enclosed by two half-time steps. A fixed time step is selected using 2c₀ and the smallest cell to keep the CFL below 0.45 at both stages. The mesh is refined at the outlet to resolve PT201 to 80 mm.

The [comparison](paroi.py) interpolates in space between centers, then in time between two time steps. For each drop, the delays originate from their respective passage to PT201 on the measurement and calculation sides. The observable duration is 169.999 ms minus the measured date at PT201. The calculation at 171 ms covers each duration extended from the simulated date at PT201 and remains below L/c₀ ≈ 179.744 ms. For 5.23 MPa, multiplying ρ, p and E by 5.23/5.13 preserves v, c, the flows to the same factor, and the sonic exit condition. The two pressures thus share the same p/p₀ calculation. The balances concern 5.13 MPa.

## Replay

Since this directory, Python 3.12 and NumPy 2.4.3. The commands do not require CoolProp or a spreadsheet. The tests re-read the archive and cross-check results against the ideal case from [the previous study](../trajet/README.md). The following command recalculates the six trajectories and compares the JSON on the same environment. The last digits of the residuals may vary with numerical libraries.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_paroi.py
out=$(mktemp)
nice -n 18 python3 -B paroi.py > "$out"
cmp resultats.json "$out"
```
