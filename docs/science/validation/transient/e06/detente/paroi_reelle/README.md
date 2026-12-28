# R21 · Does friction also improve predictions for small pressure drops in real gas?

**Yes for HEOS in this test. For Peng-Robinson, the error still increases
at 2 bar.** At 5.13 MPa, friction reduces the mean absolute error (MAE)
over the 42 measured delays from 2.339 to 0.994 ms for HEOS and from
2.163 to 0.861 ms for Peng-Robinson (PR). The lowest overall mean
therefore does not guarantee improvement at every level.

**A predicted 15 bar drop at PT213 is still absent from the measurements.**
With friction at 5.13 MPa, HEOS predicts it 158.655 ms after PT201,
and PR predicts it at 160.318 ms. The observation window ends at
169.603 ms. At PT212 neither model yet predicts a 20 bar drop, but
the maximum drop in the window reaches 19.734 bar for HEOS and
19.668 bar for PR. The [measured drop remains below 18.8 bar](../trajet/README.md).
At 5.23 MPa, both models even predict a 20 bar crossing at PT212
before the 169.531 ms limit, at 166.065 ms for HEOS and 167.868 ms
for PR.

These results do not qualify either model for rupture simulations.
They come from 55 correlated position and pressure-drop pairs in a
single test. The [protocol](protocole.en.md) was fixed after reviewing prior work
and before running the simulations, without fitting. Neither outlet
flow nor wall forces were measured here. Flow at the outlet is sonic.
The [E06 rejection](../../README.md) remains in force. The network engine is unchanged.

## Delays on the 2,048-cell grid

All variants predict the 42 observed crossings. For the other 13 pairs,
the “Predicted only” column counts predicted crossings with no observed
crossing. The rest are censored on both sides. MAE and bias are in ms.
The last column counts predictions before and after the
[sensitivity ranges](../trajet/protocole.en.md).

| Absolute MPa | Model | Darcy | Capped MAE over 55 | MAE over 42 | Bias over 42 | Predicted only | Before / after |
|---:|:---|---:|---:|---:|---:|---:|---:|
| 5.13 | PR | 0 | 4.523 | 2.163 | −1.995 | 4 | 13 / 0 |
| 5.13 | PR | 0.010 | 0.826 | 0.861 | −0.621 | 1 | 1 / 0 |
| 5.13 | HEOS | 0 | 4.726 | 2.339 | −2.333 | 4 | 13 / 0 |
| 5.13 | HEOS | 0.010 | 0.958 | 0.994 | −0.977 | 1 | 1 / 0 |
| 5.23 | PR | 0 | 4.775 | 2.335 | −2.208 | 4 | 14 / 0 |
| 5.23 | PR | 0.010 | 1.180 | 1.116 | −0.963 | 2 | 2 / 0 |
| 5.23 | HEOS | 0 | 5.009 | 2.550 | −2.550 | 4 | 15 / 0 |
| 5.23 | HEOS | 0.010 | 1.398 | 1.321 | −1.321 | 2 | 3 / 0 |

The comparison by pressure drop at 5.13 MPa covers common crossings
only. Each model column gives the MAE in ms without and then with
friction. The ideal gas reference uses the same reconstruction as both
real gas models.

| Drop (bar) | Crossings | Ideal gas | PR | HEOS |
|---:|---:|---:|---:|---:|
| 2 | 10 | 1.234 → 1.290 | 0.318 → 0.340 | 0.209 → 0.162 |
| 5 | 10 | 0.597 → 0.947 | 0.776 → 0.422 | 1.051 → 0.625 |
| 10 | 9 | 2.955 → 1.029 | 3.598 → 1.553 | 3.935 → 1.871 |
| 15 | 7 | 2.440 → 0.582 | 2.984 → 0.931 | 3.204 → 1.127 |
| 20 | 6 | 3.849 → 0.729 | 4.439 → 1.342 | 4.632 → 1.523 |

The predefined criterion requires all 42 crossings, a reduction in both
overall means and no increase in MAE at 2 or 5 bar. Both pressures give
the same verdict for each model. At 5.23 MPa, the MAE at 2 bar changes
from 0.282 to 0.303 ms for PR and from 0.267 to 0.220 ms for HEOS.
At 5 bar it decreases for both models. At 5.13 MPa, the bias at 2 bar
changes from +0.209 to +0.261 ms for PR. Friction increases the mean
lag. At the same level, HEOS with friction retains a mean lead of
0.145 ms.

## Why does the outlet minimum persist under refinement?

The [startup check](../amorcage/README.md) distinguishes the two Heun stages from physical
times. The frictionless tests reduce the initial dip but worsen some
crossing times. The historical campaign below remains unchanged.

## Mesh and table effects

An [additional check](raffinement.py), chosen after the campaign because of the small
difference at 2 bar, repeats the two small drops on the first two grids
as well. The [record in µs](raffinement.csv) reports MAE with friction minus MAE
without friction. At 5.13 MPa and 2 bar, the differences are +23.5,
+21.7 and +22.3 µs for PR and −20.9, −34.1 and −46.9 µs for HEOS.
The sign persists at both pressures on all three grids. The magnitude
for HEOS remains sensitive to the mesh.

The [full report](resultats.json) includes meshes of 512, 1,024 and 2,048 cells.
The table gives mean and maximum absolute differences in µs across
the 55 capped delays at 5.13 MPa. Without friction, the similarity
solution comes from [direct pressure quadrature](../gaz_reel.md).

| Model | Darcy | 512 → 1,024 | 1,024 → 2,048 | 2,048 vs. similarity solution |
|:---|---:|---:|---:|---:|
| PR | 0 | 25.08 / 134.56 | 10.93 / 66.85 | 6.31 / 29.37 |
| PR | 0.010 | 27.68 / 117.42 | 12.37 / 54.16 | |
| HEOS | 0 | 24.85 / 133.47 | 10.82 / 66.10 | 6.24 / 28.98 |
| HEOS | 0.010 | 27.33 / 116.55 | 12.18 / 53.59 | |

At both pressures, the classification of crossings and censored cases
remains the same across grids. However, without friction at 5.23 MPa
for PR, the number of predictions before the lower bound rises from 13
to 14. The front remains smeared. For HEOS at 5.13 MPa without friction,
the 2 bar crossing at PT201 occurs at 192.3 µs on the fine grid, even
before the theoretical wave head at about 227 µs. All five checks recover
the sonic pressure from rest to within 0.006 Pa, but the dynamic outlet
minimum falls to 1.355 MPa for HEOS compared with 1.397 MPa from the
similarity solution. The discrepancy persists on all three grids. Relative
delays and integrals therefore do not represent all extrema.

Across 16,384 off-grid points per model, maximum relative differences
from CoolProp remain below 8.1 × 10⁻¹⁰ for p and 2.1 × 10⁻⁹ for c.
At 512 cells, halving the number of table intervals along each axis
shifts capped delays by less than 0.0002 µs. At 2,048 cells for ideal
gas at 5.13 MPa, the two implementations reconstructing e or p differ
by at most 1.7 µs on these delays. None of these checks changes the
censoring classifications.

## Balances at 171 ms

Fine grid at 5.13 MPa. The table treats mass and energy outflows as
positive. Impulses follow the tube axis from the outlet toward the
closed end. Their sum gives final momentum in kg·m/s.

| Model | Darcy | Mass discharged (kg) | Energy discharged (kJ) | Boundaries (N·s) | Wall (N·s) | Final momentum |
|:---|---:|---:|---:|---:|---:|---:|
| PR | 0 | 1.59221 | 367.722 | −389.161 | 0 | −389.161 |
| PR | 0.010 | 1.22100 | 289.500 | −558.109 | +310.847 | −247.262 |
| HEOS | 0 | 1.58339 | 368.246 | −389.735 | 0 | −389.735 |
| HEOS | 0.010 | 1.21318 | 289.692 | −559.199 | +311.942 | −247.257 |

All 34 trajectories, including eight with the reduced table and two with
ideal gas, close their discrete balances to within 2 × 10⁻¹³ kg,
9 × 10⁻¹² N·s and 4.3 × 10⁻⁸ J before rounding, below 1.7 × 10⁻¹³ of
the absolute value of each net boundary contribution. These balances
use the numerical scheme's fluxes. Without friction on the fine grid,
differences from [similarity fluxes](../trajet/bilans.json) scaled to 171 ms remain below
0.087 g, 0.024 N·s and 3.11 J at both pressures.

## Assumptions and sources

The [archived first crossings](../trajet/delais.json) come from test 11 by S. T. Munkejord,
A. Austegard, H. Deng, M. Hammer, H. G. J. Stang and S. W. Løvseth
([SINTEF, 2020](https://doi.org/10.5281/zenodo.3928227), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). This study reuses the interpolated
times and their bounds without reprocessing the signals. To obtain delays from sensor PT201 to each
channel from PT206 through PT216, we subtract the time at PT201 for the
same drop, separately for calculations and measurements. The [ideal gas reference score](../paroi/paroi.py) retains the first
crossing even if pressure subsequently rises. The maximum duration is
169.999 ms minus the measured time at PT201 for that threshold. Both delays
are capped at this duration. The capped absolute difference is therefore
zero if both crossings are missing. This provides no evidence of agreement
beyond the window. Signed bias is calculated minus measured. Delay bounds
reflect sensitivity to ±1.2 bar and to the acquisition rate, without a
confidence level.

The tube is 61.654 m long with an inside diameter of 40.8 mm. Pure
nitrogen is initially at rest at 283.15 K. The pressure of 5.13 MPa in
[Table 6](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=12) is assumed absolute. The 5.23 MPa variant tests the effect
of this convention. Each model and pressure requires a separate run.
The [two Darcy factors](../paroi/README.md) remain prescribed. The value 0.010 is
representative in magnitude of fully developed turbulent flow in a
smooth tube. Boundary layer development and shear history are ignored.
The simulation omits the disk, jet and heat transfer with the wall.

### Energy and sound speed

The [property calculation](lois.py) uses the CoolProp models
[Peng-Robinson](https://coolprop.org/coolprop/Cubics.html) and [HEOS for N₂, the reference equation of Span et al.](https://coolprop.org/fluid_properties/fluids/Nitrogen.html).
For a state with density ρ and specific internal energy e, the calculation
interpolates p(ρ,e). Along an isentrope, de = p dρ/ρ². We therefore use
the [sound speed for the Euler equations with a general equation of state](https://ammar-hakim.org/sj/euler-eigensystem.html).

```text
e = E/ρ − v²/2
c² = (∂p/∂ρ)ₑ + (p/ρ²) (∂p/∂e)ᵨ
```

The table for this study spans 2 to 70 kg/m³ and 110 to 245 kJ/kg.
At each vertex, CoolProp supplies p, its two first derivatives and its
[mixed derivative](https://coolprop.org/coolprop/LowLevelAPI.html#partial-derivatives). [Bicubic Hermite interpolation](https://coolprop.org/coolprop/Tabular.html#bicubic-interpolation) uses
these four quantities at the four vertices in normalized local coordinates.
The two derivatives in the formula for c² come from the same polynomial
as pressure. Temperatures at grid nodes and check points exceed the
critical temperature. The code rejects states outside the tabulated
rectangle. The off-grid test assesses the approximation to the CoolProp
model on a sample. It provides neither a uniform bound nor an estimate
of the physical model's uncertainty.

### Integration and boundaries

The [tube solver](tube.cpp) takes the positive direction from the outlet toward
the closed end. It solves the following three conservation equations in SI
units, where D is the inside diameter and f is the Darcy factor.

```text
∂t U + ∂x F = S
U = (ρ, ρv, E)       F = (ρv, ρv²+p, (E+p)v)
S = (0, −fρv|v|/(2D), 0)
```

During each friction half-step of duration τ, v becomes
v/(1 + τf|v|/(2D)) at fixed ρ and E. Internal energy increases by the
loss of kinetic energy. The energy flux includes pressure work. Energy
references are the defaults for each model. Shifting e changes exported
energy by the shift multiplied by the discharged mass. Only differences
with a common reference are meaningful.

At the outlet, [equation 3 of Munkejord et al.](https://www.pvv.ntnu.no/~stm/dring/depress-co2-exp.pdf#page=16) gives dv = dp/(ρc)
under our sign convention. Starting from the first cell, the solver
integrates an isentropic expansion to v+c = 0. With z = ln(ρ/ρ₁),
the system becomes

```text
d(ρ,v,e)/dz = (ρ, c, p/ρ).
```

Fourth-order Runge-Kutta advances in steps of −0.02 in z. Secant
interpolation between opposite signs resolves the final fraction of
the step, with reintegration until |v+c| < 10⁻⁹ m/s. The calculation
requires a subsonic outlet cell and sonic pressure above 0.1 MPa.
This local expansion neglects friction between the first cell center
and the outlet. Flow along the full pipe with friction does not follow
an isentrope. At the closed end, the Rusanov flux uses a mirror state
with reversed velocity.

The mesh, minmod limiter, two Heun stages, maximum CFL of 0.45 and
pressure interpolation between centers and then in time follow the
[ideal gas calculation](../paroi/README.md). Here the interior faces reconstruct ρ, v
and e. The theoretical expansion wave head has not reached the closed
end at 171 ms. This does not rule out reflection in the experiment.

## Replay

Run from this directory with Python 3.12, NumPy 2.4.3, CoolProp 8.1.0 and
a C++17-compatible g++. The temporary C++ program exchanges native doubles
with Python on the same machine. No workbook or network service is required.
Keep the sibling directories and reference archives. The [study](etude.py)
checks their fingerprints and the protocol fingerprint. The [tests](test_reel.py)
also compare discharge from a moving cell against direct pressure
integration with CoolProp. The final command compares results in the
same environment. The last digits, especially those of residuals, may
vary on another platform.

```sh
set -eu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest -v test_reel.py
out=$(mktemp)
nice -n 18 python3 -B etude.py > "$out"
cmp resultats.json "$out"
nice -n 18 python3 -B raffinement.py > "$out"
cmp raffinement.csv "$out"
```
