# Tank discharge with finite thermal exchange

The exploratory protocol is fixed prior to execution of the new CLI series. The measurements and results from the two thermal limits are already known. The scenarios and metrics below are fixed before viewing the new curve. No parameter or clock offset will be adjusted.

## Data

Reinitialize the 48 symbols from each panel of Figure 4 by J. C. Dutton and R. E. Coverdill, *International Journal of Engineering Education*, 13(2), 123–134, 1997. Pressures are graphical readings. The authors indicate ±0.15 for reduced time and ±0.0075 for reduced pressure at 95%. [Article, Figure 4 p. 129](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7) · [Depot records](../points.json) · [Reading protocol](../protocole.md)

| Case | Volume (m³) | Nozzle | Throat diameter (mm) | pᵦ/p₀ |
|---|---:|---|---:|---:|
| Rapid | 0.00492 | QN1.4 | 6.36 | 0.085 |
| Narrow | 0.0291 | QN1.1 | 1.63 | 0.093 |

Reinitialize the cross-sectional geometry of the throat from origin and assume perfect air with γ = 1.4, R = 287.053 J/(kg·K), T₀ = 298.15 K and p₀ = 1 MPa. T₀ and p₀ are the conventional normalizations of the previous case. The article specifies that air returns to ambient temperature after pressurization and before or during opening. Its thermocouples mainly record the initial temperature and provide qualitative insight into thermal evolution. The comparison is made between P = p/p₀ as a function of τ = t/t꜀, where t꜀ = V/(A√(γ R T₀)). [Article, device and Table 1, p. 126–127](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=5) · [Comparison of the two limits](../comparaison.json)

## Heat exchange assumptions

The third series maintains perfectly mixed gas and a uniform wall kept at T₀. For an outlet mass flow rate q ≥ 0, it solves dm/dt = −q and d(m cᵥ T)/dt = −q cₚ T + UA(T₀ − T). UA is constant for each trajectory. The adiabatic and isothermal benchmarks retain the same nozzle law. [Tank model](../../../../../model/blowdown-e06.md)

The published device provides throat volumes and diameters. It does not provide UA or quantitative measurement of heat transfer. Define Aₛ = (36πV²)^(1/3), the surface area of a sphere of equal volume, as a geometric scaling factor for each tank. This area is used solely to convert a illustrative heat transfer coefficient into W/K. The device figure depicts a cylindrical tank with rounded ends. Apply the same surface heat transfer assumption for both tanks. Retain h = 1, 10 and 100 W/(m²·K), corresponding to UA = h Aₛ for each volume. These three orders of magnitude define the sweep and do not bound the physical conductance. The actual area, internal convection, its evolution, and the thermal inertia of the wall remain unknown. [Article, Figure 2](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=4) · [Discussion of Figure 4](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7)

Also report Λ = UA t꜀ / (m₀ cᵥ), the ratio between the reference discharge time and the initial thermal time m₀ cᵥ / UA, with m₀ = p₀V / (RT₀) and cᵥ = R / (γ−1). The identical heat transfer coefficient h yields different Λ values due to the volume and cross-sectional area of the col. This comparison illustrates the combined effect of these scales under the chosen assumptions. Maintain the three scenarios and two reference cases, including in case of degradation of agreement. Available observations are insufficient to identify a conductance or to qualify the wall model.

| h (W/(m²·K)) | Fast UA (W/K) | Fast Λ | Slow UA (W- K) | Slow Λ |
|---:|---:|---:|---:|---:|
| 1 | 0.1399 | 0.00152 | 0.4575 | 0.0755 |
| 10 | 1.3989 | 0.0152 | 4.5752 | 0.755 |
| 100 | 13.9892 | 0.152 | 45.7523 | 7.55 |

These conversions yield t꜀ ≈ 0.4474 s and 40.2870 s, respectively. The scenario conductance is constant, while the gas thermal capacity m cᵥ decreases with mass.

## Replay and read

1. Call `gazflow-back vessel -` with a target of 0.15 p₀ and a duration of 6 t꜀. Replay each case without conductance, then with each of the three values. Check the 121 dates, mass balance from pV = mRT, pressure and temperature bounds, positive or zero flow rate, pressure decay, and cumulative outlet mass and heat. The finite exchange series must leave `equalization_s` at `null`. Verify that the two reference cases are identical with or without the third series.
2. Linearly interpolate P at symbol centers. Report signed bias (calculation minus reading), mean and maximum absolute deviations. Redo the reading on a grid derived from a duration of 5.25 t꜀. Report the maximum variation of P between the two grids at center and edge of rectangles. At three centers per panel (first, 25th, and last), compare the two interpolations at the end point of a call whose duration exactly matches the targeted date. The check reflects both interpolation and potential dependence of integration on output discretization.
3. Count intersections with published rectangles and expanded rectangles to ±0.162 for τ and ±0.0115 for P, as in the initial campaign. At each temporal boundary, monotonicity bounds P between the two adjacent outputs. If this bounding interval overlaps the rectangle limit, re-read pressure via a call whose duration matches that boundary. Set the left boundary to zero. The counting is descriptive, with correlated observations and uncertainties.
4. Compare the interpolated pressures from the two reference cases to the archived pressures within 10⁻³ Pa. Require the same number of rectangles encountered. These numerical checks do not constitute experimental qualification thresholds.

From the root of the reservoir, after compiling the backend binary in the shared volume accessed by Compose.

```sh
D=docs/science/validation/transient/e06/cuve/echange53
docker compose run --rm --no-deps -T back \
  python3 -B "/app/$D/verifier.py" target/debug/gazflow-back > /tmp/gazflow-cuve-echange53.json
```

No adjustment is performed by comparing sonic passages or setpoints. Emissions, ruptures, and pipe dynamics remain outside the scope of this tank scenario.
