# Air tanks with finite heat exchange

On the 96 Dutton and Coverdill readings, a wall maintained at the initial gas temperature reduces some pressure differences. The scenario with h = 100 W/(m²·K) yields the smallest mean absolute error across the five curves for each discharge. At h = 10 W/(m²·K), the curve intersects more published uncertainty rectangles. The choice thus depends on the metric. The three values of h are exploratory hypotheses fixed prior to computation. [Protocol](protocole.md) · [CLI Measurements](mesures.json) · [Dutton and Coverdill, Figure 4](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=7)

## Pressures

Errors are expressed as P = p/p₀. Bias is the mean of signed errors, calculated as measurement minus reading. The rightmost columns count the number of enlarged uncertainty rectangles encountered over 48, with published margins, then after adding the graphical reading margin.

| Discharge | Hypothesis | Bias | Mean absolute error | Absolute maximum | Published | Enlarged |
|---|---|---:|---:|---:|---:|---:|
| Rapid | Adiabatic | −0.01245 | 0.01297 | 0.02266 | 46 | 48 |
| Rapid | Isothermal | +0.04110 | 0.04110 | 0.08002 | 18 | 22 |
| Rapid | h = 1 | −0.01222 | 0.01275 | 0.02249 | 47 | 48 |
| Rapid | h = 10 | −0.01011 | 0.01074 | 0.02096 | 48 | 48 |
| Rapid | h = 100 | +0.00561 | 0.00970 | 0.01703 | 37 | 48 |
| Slow | Adiabatic | −0.05544 | 0.05544 | 0.09307 | 13 | 14 |
| Slow | Isothermal | −0.00347 | 0.01667 | 0.03476 | 34 | 45 |
| Slow | h = 1 | −0.04553 | 0.04554 | 0.08247 | 14 | 17 |
| Slow | h = 10 | −0.01992 | 0.01992 | 0.03472 | 47 | 48 |
| Slow | h = 100 | −0.00617 | 0.01341 | 0.02160 | 36 | 47 |

During rapid discharge, the adiabatic limit already intersects all enlarged uncertainty rectangles. During slow discharge, h = 10 increases the number of such rectangles from 45 at the isothermal limit to 48, while its mean absolute error increases. The time margin covers a larger pressure deviation where the curve is steeper. The signed mean bias of the isothermal curve remains smaller in absolute value than that of the three finite heat exchange scenarios for the slow case.

The volumes and diameters of parcel Z change simultaneously. The actual conductance and wall temperature during the experiment are not known, and thermocouples provide only qualitative information on gas evolution. These two discharges do not allow identification of conductance, validation of wall temperature, or characterization of the installation. [Experimental setup](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf#page=5) · [Domain E06](../../README.md)

## Reading controls

On the ten curves, grids of 121 points at horizons τ = 6 and τ = 5.25 yield a maximum deviation of 0.000208 in pressure at the centers and edges of rectangles. The 30 comparisons per predefined center grid yield maximum deviations of 0.000201 for the first grid and 0.000292 for the second, relative to the last point of a targeted date call. Terminal readings also resolve ambiguous intersections at grid resolution. Both limits reproduce the counts from the [initial campaign](../comparaison.json) and their interpolated pressures remain within 0.000170.

The replay CLI validates the number and dates of outputs as well as mass, pressure, temperature, and heat protocol controls. The date of convergence of the finite exchange series remains `null` for the six wall scenarios, consistent with the asymptotic approach of the model.

## Reproduce

From the root of the reservoir, after compilation of the backend binary in the Compose shared volume.

```sh
D=docs/science/validation/transient/e06/cuve/echange53
python3 -B -m unittest discover -s "$D"
docker compose run --rm --no-deps -T back \
  python3 -B "/app/$D/verifier.py" target/debug/gazflow-back --check
```

The replay test verifies exact counts and numerical values of the archive to within 10⁻⁶. A command without `--check` writes a new JSON result to its standard output.
