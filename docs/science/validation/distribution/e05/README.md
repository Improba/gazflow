# E05 and R20. Low-pressure distribution

[Low-pressure mesh between two expanders](cascade/README.md), inversion and comparison of two diameters.

**Scope.** Five steady-state tests verify branch flow rates, absolute pressure profiles in Pa, states of two expanders, and selection from a discrete catalog under three demand scenarios. The reference is analytical. The Cracow measurements motivate the choice of elevation and the sign control of relative pressure. They do not allow measuring GazFlow's accuracy on this network.

## Results as of December 17, 2026

The five Rust tests pass across the 18 planned configurations, with no test ignored or filtered. The seven Python reference checks also pass. Units and the exponential profile of the column have undergone an independent secondary verification.

| Test | Controlled configurations | Results within announced tolerances |
|---|---:|---|
| Tree | 2 | A split of 8 g/s per outlet in both directions. The reversed branch carries a signed flow rate of negative value. |
| Cell | 1 | The two paths transport 6.207708 and 9.792292 g/s. Midway pressures coincide with the common target. |
| Column | 4 | In both directions and on both meshes, absolute pressure decreases and relative pressure to local air increases. The twenty interior pressures of the two refined profiles meet their targets. |
| Expansion | 2 | Both expanders regulate at 8 g/s. At 16 g/s, only the first regulator operates, the second opens fully. |
| Diameters | 9 | Six fully served demands and three pressure downstream rejections. The smallest allowable diameters are 63, 75, and then 90 mm. |

For each pressure and each flow rate verified, the absolute error is at most 0.02 Pa and 10⁻⁸ kg/s, respectively. These bounds arise from successful assertions. The log does not provide the exact maxima. The proof applies to the synthetic configurations described below.

## Search and acceptability

K. Kogut, P. Narloch, K. Kapusta and E. Zięba, *Fuels* 6(4), 82, 6 November 2025, [DOI 10.3390/fuels6040082](https://doi.org/10.3390/fuels6040082), [article and tables](https://www.mdpi.com/2673-3994/6/4/82), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Accessed on 17 December 2026. [Transcribed excerpt](krakow.csv) of §2.1 and the "Measurement" row of Table 4. The two values are associated with altitudes in meters and decimals are preserved. The fingerprint covers this excerpt. The publisher's HTML page is not archived here.

Point A is located approximately 1,100 m after point C, 38 m higher. The published pressure increases from 2.600 to 2.788 kPa, a change of +188 Pa. The discussion of air and gas densities suggests a relative reading with respect to local air. The table alone does not establish this reference. No measurement B is provided on this line. The sensor dispersion indications in Table 3 refer to other identifiers. The synchronized suction series and atmospheric conditions are missing, as is the complete sensor correspondence, the hydraulic detail per branch, and the uncertainty associated with this pair. No volumetric flow rate from the article is converted into mass flow rate without a known thermodynamic basis. The steady-state case below retains the height, the rounded length, and a selected relative pressure of 2.6 kPa. There is neither adjustment to measurements nor a numerical validation criterion for these two readings.

## Fixed protocol before engine computation

The [Python reference](reference.py) uses 36-digit decimal arithmetic and is independent of the GazFlow code. The [target table](expected.json) is rounded to floating-point numbers for the [Rust tests](../../../../../back/crates/gazflow-study/tests/distribution_e05.rs). The calculation is deterministic. The equations are closed-form solutions of the [isothermal laws](../../../model/02-pipe.md) in the following subdomains. The reference ideal gas has R = 500 J/(kg·K), T = 26.85 °C = 300 K and cp = 1 750 J/(kg·K). The CH₄ composition is used for the transport calculation. R and cp are prescribed for this fictitious gas. Convection is disabled. The first four tests impose λ = 0.02 and μ = 10⁻⁵ Pa·s.

At flat profile, the integrated law yields `p_amont² − p_aval² = λ (L/D) RT (q/A)²`, with `A = πD²/4`, q positive in the physical direction of flow. The stored sign follows the pipe orientation. Diameters are internal diameters. The reference converts millimeters to meters and grams per second to kilograms per second by division by 1,000. The Rust test directly provides SI flow rates. Boundary pressures remain absolute.

| Case | Loadings | Expected free observables |
|---|---|---|
| Tree | Injection of 16 g/s, trunk 100 m × 90 mm, two branches 100 m × 75 mm, exits at 103,325 Pa | 8 g/s per exit, junction at 103,388.452 Pa and head at 103,490.371 Pa. Reversing the storage of one branch changes the sign of its flow rate |
| Rhombic cell | Head at 103,925 Pa, two paths of 2 × 100 m, diameters 75 and 90 mm, suction of 16 g/s | Flow split proportional to D^(5/2), yielding 6.207708 and 9.792292 g/s. The pressures at the two intermediate points are 103,886.996 Pa and the exit is at 103,848.978 Pa |
| Column at rest | 1.1 km, diameter 75 mm, altitude from 227 to 265 m, pressure at the base 103,925 Pa, flow rate zero | Exponential profile over 1 and 11 cells, in both orientations, peak at 103,667.134 Pa |
| Cascade expansion | Head at 104,525 Pa, setpoints at 104,000 and 103,400 Pa separated by 300 m × 75 mm | At 8 g/s both regulators operate; inlet of the second at 103,810.649 Pa. At 16 g/s the second regulator is fully open and the downstream pressure drops to 103,240.511 Pa |

The column follows `p(z) = p₀ exp(−9,80665 Δz/(RT))`. The air pressure is a synthetic input computed separately using R = 287 J/(kg·K), T = 300 K, and 101 325 Pa at sea level. The core conversions change from 0.026 bar relative to 1.03925 bar absolute at the bottom. At the top, with 100 887.399 Pa of air, a relative pressure of 2 779.735 Pa is expected, representing an increase of 179.735 Pa. Using sea-level atmosphere inverted everywhere would reverse this sign. The benchmark rejects a non-positive absolute pressure. GazFlow does not predict the local atmosphere.

### Diameter catalog

The comparison [C08](../../nominations/c08/README.md) evaluates a horizontal pipe of 300 m for each available diameter, with 103 925 Pa at the inlet and a minimum outlet pressure of 103 325 Pa. The roughness k is 0.1 mm. The reference uses the turbulent branch of Nikuradse `λ = [−2 log₁₀(k/(3,7D))]⁻²`. The engine employs the mixture viscosity. Scenarios are independent, with no reserve, no failure, and no cost. The table provides the analytical absolute pressures in Pa.

| Year | Flow rate in g/s | 63 mm | 75 mm | 90 mm | Minimum retained |
|---|---:|---:|---:|---:|---:|
| 0 | 8 | 103 424.827 | 103 725.210 | 103 848.324 | 63 mm |
| 5 | 12 | 102 796.189 | 103 474.930 | 103 752.398 | 75 mm |
| 10 | 16 | 101 909.580 | 103 123.518 | 103 617.954 | 90 mm |

Each pair is evaluated once per full request. The three rejections must identify the downstream node pressure and return the computed pressure. No conclusion is drawn regarding the deliverable quantity at reduced flow or on an economic optimum. This catalog is an enumeration within the test. The automatic selection in a user study remains to be treated separately.

## Controls and reproduction

Absolute differences are point-wise controlled at 0.02 Pa and 10⁻⁸ kg/s, without averaging. The pressure tolerance is twice that of the operational check at 0.01 Pa and remains below 0.01% of a 600 Pa margin. The flow threshold is that of the replay C08 and is less than two millionths of the smallest non-zero flow in the parcel. The modes and diameters must match exactly. Imposed values count only as input checks. A pressure presented in mbar as Pa in a copy of targets is detected. A calculation without a real positive solution explicitly fails.

From the root, in the Docker environment prepared, run the two controls separately.

```bash
docker compose run --rm --no-deps back python3 -B /app/docs/science/validation/distribution/e05/test_reference.py
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test distribution_e05 -- --nocapture
```

SHA-256 fingerprints before engine execution.

```text
4f5c1d26395c5135d183b691c7504d4d64d955baf72afb299d22ac89f03d4e29  reference.py
1915c47400cec00f6fee1c90f6e686e04e44169e2e1393bae950dac495e45f30  expected.json
2445eb12b51833a4fb060f3c4ce01a5f27480db31967fed630c4710ef22e6f77  krakow.csv
```

## Demand and inventory variation

The [transient reference case](rampe.md) extends the tree control. From the server development container working directory, launch

```sh
cargo test --locked -p gazflow-study --test distribution_ramp --test distribution_e05 -- --nocapture
```

On December 20, the five steady-state controls and the transient test pass. Over 360 time steps, both branches have the same pressure and same signed flow rate within the prescribed tolerances. The end-of-stage outputs yield 12, 6, and 8 g/s for the two orientations. Relative to the initial inventory, the largest observed variation reaches 0.88003 g. The test reconstructs the inventory from the pressures at the ends of each cell. It checks the discrepancy against the solver-integrated net mass. The actual transient response of distribution networks remains to be compared with synchronized measurements.
