# E03 and R18. Properties of normal hydrogen and CO₂

## Decision and domain

The [calculation module](../../../../../back/crates/gazflow-study/src/special_gas.rs) evaluates on demand three properties of a pure homogeneous substance. It provides the density in kg/m³, the specific heat capacity at constant pressure in J/(kg·K), and the wave speed in m/s. Pressure is absolute and temperature is in kelvins. Each accepted state is directly calculated by GERG-2008. Extended off-grid tables and backup models are excluded.

| Pure fluid | Accepted temperature, K | Accepted pressure, MPa absolute | Laboratory observation retained |
|---|---:|---:|---|
| Normal H₂ | 250 to 400 | 0.1 to 21 | 151 densities |
| Gaseous CO₂ | 260 to 350 | 0.1 to 1.1 | 74 wave speeds |

The inclusive bounds define the observation points and grid nodes below. Deviations are only checked at sampled points. The temperature and pressure of an internal point do not, by themselves, guarantee uniform accuracy across the rectangle.

Control is **optional and limited to three properties**. The other solver paths retain their dedicated domains. The module rejects any mixing, including traces and the CH₄/H₂ pair at 90 mol% H₂. The [binary measures C01](../../h2-binary-thermophysics/README.md) reach approximately 50 mol% H₂. They do not cover intermediate states up to the pure substance. The [thermal memory C03](../../transient/c03/README.md) also uses enthalpy and solid heat transfer. Comparison of cp alone neither validates this coupling nor a compression cycle. No machine map, material compatibility, viscosity, expansion, regulation, or network dynamics is qualified by this recipe. Wet gases, mixtures of impurities, dense CO₂ states, liquid or solid phases, and multiphase equilibria remain excluded.

## Results as of December 17, 2026

The six Rust tests and four Python checks pass. All values remain within the non-regression threshold of 0.5%. **For 14 out of 151 hydrogen volumetric density measurements, the calculated deviation exceeds the published expanded uncertainty.** The 74 CO₂ wave speeds remain within the published uncertainties. This comparison does not provide a model uncertainty.

### Deviations from observations

The table shows relative deviations in percentage. The H₂ "ensemble" row combines the two campaigns below. Repetitions do not constitute independent states.

| Series | Measurements | Bias (%) | p95 absolute (%) | Maximum absolute (%) | Outside uncertainty |
|---|---:|---:|---:|---:|---:|
| H₂, volumetric density, ensemble | 151 | -0.0069882 | 0.0457302 | 0.0577443 | 14 |
| H₂, volumetric density, 2026 | 101 | -0.0102659 | 0.0482577 | 0.0577443 | 11 |
| H₂, volumetric density, 2024 re-calibrated | 50 | -0.0003674 | 0.0330642 | 0.0366267 | 3 |
| CO₂, wave speed | 74 | -0.0076113 | 0.0157642 | 0.0170767 | 0 |

### Deviations from HEOS

The 60 grid states are covered, corresponding to 180 comparisons. The largest deviation occurs in the specific heat capacity of gaseous CO₂. The grid provides no direct measurement of specific heat capacity. Phase classes are those from the independent CoolProp calculation.

| Fluid | HEOS class | Property | States | Bias (%) | p95 absolute (%) | Maximum absolute (%) |
|---|---|---|---:|---:|---:|---:|
| H₂ | `supercritical_gas` | Volumetric density | 10 | 0.0043160 | 0.0103944 | 0.0103944 |
| H₂ | `supercritical_gas` | cp | 10 | -0.0040011 | 0.0212581 | 0.0212581 |
| H₂ | `supercritical_gas` | Wave speed | 10 | -0.0020665 | 0.0094336 | 0.0094336 |
| H₂ | `supercritical` | Volumetric density | 20 | 0.0052672 | 0.0208554 | 0.0300882 |
| H₂ | `supercritical` | cp | 20 | 0.0561979 | 0.1419369 | 0.1774134 |
| H₂ | `supercritical` | Wave speed | 20 | 0.0129118 | 0.0383493 | 0.0424252 |
| CO₂ | `gas` | Volumetric density | 18 | 0.0030924 | 0.0055682 | 0.0055682 |
| CO₂ | `gas` | cp | 18 | -0.0532923 | 0.2463189 | 0.2463189 |
| CO₂ | `gas` | Wave speed | 18 | 0.0110109 | 0.0335436 | 0.0335436 |
| CO₂ | `supercritical_gas` | Volumetric density | 12 | -0.0010138 | 0.0031919 | 0.0031919 |
| CO₂ | `supercritical_gas` | cp | 12 | 0.0167733 | 0.0290909 | 0.0290909 |
| CO₂ | `supercritical_gas` | Wave speed | 12 | 0.0045194 | 0.0072151 | 0.0072151 |

The perfect gas checks pass for both molar masses. The 18 expected rejections cover two critical neighborhoods, four phase risks, eight domain exits, and four uncovered compositions. No extrapolation contributes to the tables.

## Domain preservation

1. Check the complete composition, equal to the prescribed pure composition. A fraction equal to one and an additional component, even within the molar sum tolerance of the core, are rejected.
2. Reject the critical neighborhood if the relative deviations from the critical temperature and pressure are respectively at most 5% and 10%. The rounded references are 33.145 K and 1.2964 MPa for H₂, 304.1282 K and 7.3773 MPa for CO₂. These margins are precautionary exclusions.
3. Signal a phase risk for H₂ at T ≤ 33.145 K. For CO₂, signal it below 216.6 K, then below 260 K at 0.5 MPa, and up to 304.1282 K at 2.4 MPa. These rounded values are conservative with respect to the triple point and the saturation vapor pressure calculated at 260 K, verified between 2.4 and 2.5 MPa. The monotonicity of the saturation pressure along the liquid-vapor curve of the pure substance leaves the entire admitted range below saturation at subcritical temperatures. This filter may reject a stable gas. It does not locate a phase transition.
4. Reject any other state outside the proper rectangle for the fluid. An error in the equation of state remains an error. The numerical success of GERG-2008 never replaces domain control.

## Independent observations

Acquisition and extraction on December 17, 2026. None of the GazFlow outputs participates in the line selection or in the uncertainty estimation.

- **H₂.** L. Soba and R. Span, *International Journal of Thermophysics* 47, 207, December 3, 2026, [DOI 10.1007/s10765-026-03878-5](https://doi.org/10.1007/s10765-026-03878-5). [Original HTML PMC13830556](https://pmc.ncbi.nlm.nih.gov/articles/PMC13830556/), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). [CSV Adaptation](h2.csv) of the first four columns of Table 6, units preserved, removal of the Leachman deviation column. The 101 lines from 2026 precede the 50 lines from 2024 corrected by the authors after retuning the plunger. Repetitions are retained. After rounding for publication, 150 distinct quadruplets remain. Gas 6.6 has an announced molar purity of 0,9999996. The calculation treats it as pure normal H₂. The test covers 253.147 to 393.153 K, 4.9012 to 20.0112 MPa, and 3.011 to 16.602 kg/m³. The calculation multiplies the MPa by 10⁶ and applies to each density its own expanded uncertainty relative (k = 2, ranging from 0.031 to 0.101 %), divided by 100.
- **CO₂.** Q. Liu, X. Feng, B. An and Y. Duan, *Journal of Chemical & Engineering Data* 59, 2788-2798, 2014, [DOI 10.1021/je500424b](https://doi.org/10.1021/je500424b). [ThermoML record](https://trc.nist.gov/ThermoML/10.1021/je500424b.html) and [NIST JSON](https://trc.nist.gov/ThermoML/10.1021/je500424b.json), version 2.0, dateCit 29 September 2020. [CSV extract](co2.csv) of the 74 rows in the first dataset, CO₂ at 99.995 % purity by mass, gas phase and cylindrical resonator. The second dataset concerns propene and is excluded. Temperature ranges from 260 to 332.75 K, pressure from 228.71 to 1 017.33 kPa and sound speed from 242.761 to 281.299 m/s. Values in kPa are multiplied by 1 000. The file provides the combined expanded uncertainty at 95 % for each row, ranging from 0.049 to 0.057 m/s. The extract comes from the National Institute of Standards and Technology (NIST), [ThermoML archive, DOI 10.18434/mds2-2422](https://doi.org/10.18434/mds2-2422), [corpus overview](https://doi.org/10.1002/jcc.26842), [terms of reuse](https://www.nist.gov/open/license). The transformation on 17 December 2026 retains four numerical values per observation and replaces the XML/JSON metadata with unit headers. NIST has not reviewed this transformation.

The published uncertainties remain distinct from the numerical threshold. Pressure, temperature, and composition contributions are not added a second time. Values below the declared purity do not represent data on a controlled mixture.

## Reference by distinct model

The [NIST Chemistry WebBook](https://webbook.nist.gov/chemistry/fluid/) provides tabulated properties. The reproducible reference used is a HEOS calculation from CoolProp 8.1.0 under MIT license, distinct from a measured value. The [mesh](grid.json) is obtained through free search of the state at given pressure and temperature. The phase is never imposed. Extraction verifies that the solution reproduces the pressure at 0.01 Pa and the temperature at 10⁻⁸ K. It rejects any loss of a line, a liquid phase, or non-finite values. Each fluid has 30 states, each carrying three properties.

| Fluid and equation | Temperatures in K | Pressures in MPa absolute |
|---|---|---|
| [Normal hydrogen](https://coolprop.org/fluid_properties/fluids/Hydrogen.html), [Leachman et al.](https://doi.org/10.1063/1.3160306) | 250, 275, 300, 350, 400 | 0.1 / 1 / 5 / 10 / 15 / 21 |
| [CO₂](https://coolprop.org/fluid_properties/fluids/CarbonDioxide.html), [Span and Wagner](https://doi.org/10.1063/1.555991) | 260, 275, 300, 320, 350 | 0.1 / 0.25 / 0.5 / 0.75 / 1 / 1.1 |

States of H₂ above the critical temperature and pressure are classified as supercritical in HEOS (20 states). The remaining ten H₂ states carry the annotation `supercritical_gas`. For CO₂, the 18 states below the critical temperature are gaseous. The remaining twelve carry the annotation `supercritical_gas` at pressure below the critical pressure. The equations may share historical adjustment data. Agreement between them does not measure error relative to real gas.

## Criteria and reproduction

The [Rust benchmark](../../../../../back/crates/gazflow-study/tests/special_gas_e03.rs) computes the signed mean bias, the 95th percentile at the next integer, and the maximum absolute relative deviation per property, per fluid, and per HEOS phase class or laboratory series. Logs provide fractions. Bias uses `(calcul − référence) / référence`. The number of exceedances of the published uncertainty is counted separately for observations. The non-regression threshold, set before execution at 0.005 per value, excludes deviations at least one order of magnitude above the usual dispersion of these acoustic measurements. It tolerates larger model deviations than experimental uncertainties alone. It imposes no industrial precision requirement. The 0.5% criterion does not eliminate any uncertainty exceedance. A pressure value in kPa provided instead of Pa is injected into a copy of the mesh and must be detected.

A separate analytical check imposes 300 K, 500 000 Pa absolute, and an ideal gas with constant specific heat capacity. Using the molar masses from GERG of 2.01588 and 44.0095 g/mol, the relations `p = ρRT` and `c² = cp RT / (cp − R)` are controlled in both cases. These two states are never included among the measurements.

From the root of the deposit with the Docker environment prepared, the rapid acceptance test reads the extracts and the fixed mesh outside the network.

```bash
docker compose run --rm --no-deps back python3 -B /app/docs/science/validation/special-gas/e03/test_sources.py
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test special_gas_e03 -- --nocapture
printf '%s\n' '{"components":[["carbon_dioxide",1]],"pressure_pa_abs":500000,"temperature_k":300}' |
  docker compose run --rm -T --no-deps back cargo run --quiet --locked -p gazflow-study --example special_gas
```

The [example](../../../../../back/crates/gazflow-study/examples/special_gas.rs) expects a single state and rejects unknown fields. To re-examine the sources, launch in a temporary directory with Python 3.12 and CoolProp 8.1.0, after defining `E03` as the absolute path of the current directory.

```bash
curl -fsSL https://pmc.ncbi.nlm.nih.gov/articles/PMC13830556/ -o h2.html
curl -fsSL https://trc.nist.gov/ThermoML/10.1021/je500424b.json -o co2.json
python3 -B "$E03/sources.py" extract h2.html co2.json
python3 -B "$E03/sources.py" grid > grille-recalculee.json
cmp grille-recalculee.json "$E03/grid.json"
```

The HTML page may vary with its styling. The script publishes the fingerprint of each original retrieved and checks the equality of the two extractions. Do not replace targets after reviewing the engine's results.

```text
ea366625eb9cfb98cffaa24221f5e0d0ffcc73b7cc164dc8687441f84abe45ae  h2.html
8a6f64845df966b3fd0e05d8a92e0de61f32945686bac6276c55457df2c10723  co2.json
fef9e600f66eaf19aae06d94bbeeccd37deac849681a3bf1f4b6ca99b3521742  h2.csv
4b8b6faa103e9ebb4bc5b2c91d6495a90d0ce07ad7ac4e0b5174927961022fb4  co2.csv
711cc2b02ca82b0e11cbd7c94322a1cf172fe8c153d8959175b9807606ec9c52  grid.json
```

The [unit conversion reconstruction](precision/README.md) matches line by line the 151 hydrogen densities and the 74 CO₂ wave speeds from the Rust results. It identifies the 14 uncertainty exceedances in hydrogen and examines their sensitivity to the rounding of published measurements.
