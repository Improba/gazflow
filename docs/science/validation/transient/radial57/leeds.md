# Leeds · Outlet temperature of a copper pipe surrounded by dry sand

[Protocol before comparison](protocole-leeds.md) · [Sources, sensors and boundaries](../mesures57/README.md) · [Cylindrical conduction](../../../model/radial57.md)

This is an exploratory comparison with laboratory measurements, distinct from the [numerical verification](README.md). Water circulates through 15.5 m of pipe, in three passes. Only the water heating test is used. The surface insulation removal test remains available for a different comparison. No coefficients are adjusted to outlet temperatures.

## Measurements and processing

Data by Saleh Meibodi and Simon Rees (2023), [*Pipeline Dynamic Thermal Response Experimental Data*](https://doi.org/10.5518/1439), © University of Leeds, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The [test bench conditions](https://eprints.whiterose.ac.uk/id/eprint/184944/) come from Tables 1 and 2 and Figure 4. The [`leeds.py`](leeds.py) extractor checks the workbook fingerprint, then reads columns A to C, rows 4 to 760 of `PipelineStepChange`. It converts hours to seconds on the nominal 200 s grid after checking rounding to within 0.019 s. It excludes the authors' predictions. Only the inlet temperature drives the calculation. The outlet temperature is used solely for comparison.

The [Rust test](../../../../../back/crates/gazflow-core/tests/radial_leeds.rs) adds to the conduction module a 1D water transport at constant velocity $u$, using finite volume upstream and implicit Euler. In each section of length $\Delta x$, the water capacity per meter is $C_w=\rho c_p\pi r_i^2$. By setting $a=u\Delta t/\Delta x$, the water balance is written as

$$ C_w(1+a)\left(T_j^{n+1} -\frac{T_j^n+aT_{j-1}^{n+1}}{1+a}\right)=-q_j\Delta t. $$

This equation is solved together with the solids via a call to `Gas::Finite` per section, from upstream to downstream. The name of this boundary in the API comes from its application to gas. Only the water's sensible capacity is involved here, evaluated for water. This benchmark does not call any hydraulic solver of the network. At each section and at each time step, it checks the water balance, then the combined water and solids balance, to within 10⁻⁶ J/m.

## Results as of December 26, 2026

Among the 756 strictly positive time points, the main calculation yields an absolute mean deviation of **0.05763 K**. The maximum reaches **1.06858 K** at the first reading at 200 s. Halving the time step reduces this to 0.62056 K. The time step thus strongly influences the initial response, even though the mean deviation evolves only slightly.

The main calculation uses 16 axial cells, 32 sand cells, a time step of 25 s, and a linearly interpolated inlet. The bias and signed differences are computed in the direction of calculation minus measurement. No time shift has been applied to any signal.

| Date | Measured output in °C | Calculated output in °C | Difference in K |
| --- | ---: | ---: | ---: |
| Departure, outside mean | 16.35428 | 16.00000 | −0.35428 |
| 1 h | 36.75799 | 36.87771 | +0.11972 |
| 24 h | 37.17370 | 37.08476 | −0.08894 |
| 42 h | 37.21161 | 37.11909 | −0.09252 |

Each variant modifies only one assumption from the main calculation. The last column gives the largest absolute difference between the two calculations at the same time instances after departure.

| Variant | Bias in K | Mean absolute deviation in K | Maximum absolute deviation in K | Time of maximum deviation | Deviation from main in K |
| --- | ---: | ---: | ---: | ---: | ---: |
| Main case | −0.036385 | 0.057629 | 1.068575 | 200 s | 0.000000 |
| 32 axial cells | −0.036831 | 0.057788 | 0.984027 | 200 s | 0.084548 |
| Time step of 12.5 s | −0.035667 | 0.057051 | 0.620555 | 200 s | 0.448020 |
| 64 sand cells | −0.036347 | 0.057633 | 1.066167 | 200 s | 0.002408 |
| External radius of 4.5 cm | −0.445759 | 0.447459 | 1.066751 | 200 s | 0.434622 |
| Start at 21.8 °C | −0.009724 | 0.074665 | 1.049763 | 400 s | 1.031475 |
| Inlet maintained on the left side | −0.036264 | 0.058322 | 1.105750 | 200 s | 0.154989 |

Energy controls are applied to the seven calculations. No compliance threshold is set for the measurements. At 1 h, 24 h, and 42 h, the absolute temperature deviations of the main calculation exceed each of the 0.062 K declared for a probe. Therefore, the mean deviation over the entire signal is insufficient to validate these three points.

Choosing 21.8 °C for the initial state reduces bias but increases the mean absolute deviation and creates an immediate deviation of +5.44572 K. The [ambiguity in publications](../mesures57/README.md) remains visible. The choice of 16.0 °C set prior to calculation is retained. Reducing the domain radius changes the calculated temperature by up to 0.435 K, whereas doubling the number of sand cells results in only a 0.0024 K change. The geometry of exchanges thus remains a significant limitation of this benchmark, even on a refined radial mesh.

## Scope of the comparison

The tube axis is 4.5 cm from the free edge. The bottom and lateral walls are insulated. The model replaces this domain by a circle of radius 11.28 cm with the same area, maintained at 16.2 °C over the entire perimeter. This choice affects heat losses and diffusion duration. It would be necessary to solve conduction in the actual cross-section with a surface exchange to compare the measured power above the sand. The flow through the copper includes the heat accumulated in the sand. The external cylindrical flow does not reproduce the boundary conditions imposed on the tank surface.

The velocity and ambient temperature are known only on average. Temperature sensors have a published uncertainty of 0.062 K. This value is insufficient to construct a combined uncertainty for the calculation. The sampled time series, taken every 200 s, does not resolve the opening nor the 63 s transit time. The calculation provides no confirmation of front precision. The benchmark does not measure interactions with the gas, contact with a coating, or soil behavior over 7 or 30 days.

## Reproduce

Since the root, with Python 3.10 or later and the project container. The intermediate extract remains outside versioning. The test requires its fingerprint and is executed only upon explicit request.

```sh
d=docs/science/validation/transient
bash "$d/mesures57/fetch-leeds.sh" /tmp/gazflow-mesures57-leeds
mkdir -p docs/temp
python3 "$d/radial57/leeds.py" /tmp/gazflow-mesures57-leeds > docs/temp/leeds57.json
docker compose run --rm --no-deps -T back cargo test --locked --profile validation -p gazflow-core \
  --test radial_leeds -- --ignored --nocapture --test-threads=1
```
