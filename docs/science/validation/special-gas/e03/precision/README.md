# R18, normal density of H₂

**Verdict.** The check recovers the 14 exceedances of the expanded uncertainty from laboratory measurements, with 11 in 2026 and 3 in the 2024 recalibrated data. The 14 reconstructed densities are below the measured values. The largest absolute relative deviation reaches 0,0577443% at measurement 94, corresponding to 1.5196 times its expanded uncertainty. All 151 values pass the non-regression threshold of 0.5%. Therefore, the accuracy at the level of laboratory uncertainties is not established across all points. No conversion error is demonstrated. This check neither motivates unit corrections nor calls for law recalibration.

The 151 measurements correspond to 148 distinct pressure-temperature pairs at the published precision. Repetitions are not independent references. The 14 cases fall between 18.0018 and 19.8107 MPa absolute and between 293.152 and 393.150 K. Among the 43 observations at or above 18 MPa, 29 remain within their published interval. All 108 observations below 18 MPa are within their interval. This segmentation describes the result after observation. It defines no new validity boundary.

## Details of the exceedances

The indices start at 1 for the first data entry in table 6. The CSV row number is this index plus one. The 151 points are supercritical in the sense of the E03 references for normal H₂, with T > 33.145 K and p > 1.2964 MPa. This classification results from the pure substance coordinates. It does not represent a phase equilibrium calculation for a mixture. Pressure and temperature values remain within the E03 domain.

The signed percentage deviation is 100 × (calculation − measurement) / measurement. U is the combined expanded uncertainty published with a coverage factor of 2. The last column lists the extreme rounding combinations that exceed U among the 16 examined cases.

| Index. | Campaign | T (K) | p (MPa abs.) | Measurement (kg/m³) | GERG reconstructed (kg/m³) | Deviation (%) | U (%) | Absolute deviation / U | Outside U over 16 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 56 | 2026 | 333.148 | 19.0021 | 12.498 | 12.492582 | -0.043350 | 0.035 | 1.2386 | 16 |
| 57 | 2026 | 333.149 | 19.0021 | 12.498 | 12.492548 | -0.043626 | 0.035 | 1.2465 | 16 |
| 58 | 2026 | 333.150 | 18.0019 | 11.903 | 11.897099 | -0.049579 | 0.036 | 1.3772 | 16 |
| 59 | 2026 | 333.149 | 18.0019 | 11.902 | 11.897132 | -0.040903 | 0.036 | 1.1362 | 15 |
| 69 | 2026 | 353.165 | 19.5021 | 12.125 | 12.119399 | -0.046193 | 0.036 | 1.2831 | 16 |
| 70 | 2026 | 353.165 | 19.5022 | 12.125 | 12.119455 | -0.045730 | 0.036 | 1.2703 | 16 |
| 71 | 2026 | 353.153 | 18.0021 | 11.277 | 11.271558 | -0.048258 | 0.037 | 1.3043 | 16 |
| 72 | 2026 | 353.154 | 18.0021 | 11.277 | 11.271528 | -0.048520 | 0.037 | 1.3114 | 16 |
| 83 | 2026 | 373.157 | 18.0018 | 10.714 | 10.709764 | -0.039541 | 0.039 | 1.0139 | 8 |
| 94 | 2026 | 393.150 | 19.0020 | 10.727 | 10.720806 | -0.057744 | 0.038 | 1.5196 | 16 |
| 95 | 2026 | 393.149 | 18.0018 | 10.208 | 10.202931 | -0.049657 | 0.040 | 1.2414 | 16 |
| 124 | 2024 | 293.154 | 19.8107 | 14.588 | 14.583085 | -0.033689 | 0.033 | 1.0209 | 8 |
| 125 | 2024 | 293.152 | 19.8107 | 14.588 | 14.583177 | -0.033064 | 0.033 | 1.0019 | 8 |
| 145 | 2024 | 313.151 | 18.0094 | 12.608 | 12.603382 | -0.036627 | 0.035 | 1.0465 | 8 |

## Reconstruction scope

The [aggregates reader](controle.py) retrieves the sizes, overages, biases, the 95th percentile, and the maximum of the three H₂ series at a printed precision of nine decimal places for relative differences. It also retrieves the H₂ density aggregates for the two groups of the [HEOS grid](../grid.json). The [line-by-line reader](../pointwise.py) additionally uses the Rust exports for the 151 densities and the 74 wave speeds. It aligns by series and source index, ensuring the repetition of pressure-temperature pairs, and then compares the state, measurement, uncertainty, and result.

In SI units, the maximum deviation between Rust and reconstruction is 1.60 × 10⁻¹⁴ kg/m³ for H₂ and 5.69 × 10⁻¹⁴ m/s for CO₂. The 225 lines pass the non-regression test at 0.5%. Both calculations recover the same 14 H₂ uncertainty overflows and no CO₂ overflows. The numerical comparison uses half of the last decimal digit in the log, i.e., 5 × 10⁻¹⁰ in relative deviation from measurement. Each uncertainty overflow and each non-regression verdict is compared separately.

The calculation reads only the coefficients of constituent 15 from the local archive aga8 0.6.1, verified against the SHA-256 of Cargo.lock. It reformulates the 14 residual terms of the pure substance into SI pressure and solves by bisection in volumetric mass density. It thus reuses GERG data, with an independent numerical inversion unrelated to the Rust port. The reduction reference of the law, 33.19 K, plays a different role than the classification critical temperature. It is not replaced.

The CO₂ correlation reextracts the 74 measurements from the JSON ThermoML, verifies the CSV, and reads the coefficients of component 3 from the same archive. After pressure inversion, it derives the wave speed from the constant-volume heat capacity and the isothermal and isochoric derivatives. With R expressed per unit mass, A = (∂p/∂ρ)ₜ/(RT), B = (∂p/∂T)ᵨ/(ρR), and C = cᵥ/R, the wave speed satisfies c² = RT(A + B²/C). The agreement verifies two evaluations of the same GERG coefficients at these gaseous points. Comparison with HEOS and comparison to measurements remain distinct.

- In the [test Rust](../../../../../../back/crates/gazflow-study/tests/special_gas_e03.rs), the pressure in the table in MPa is multiplied by 10⁶. The [adapter](../../../../../../back/crates/gazflow-core/src/gas/eos/gerg.rs) divides the Pa by 1,000 to convert to kPa for aga8. The product of molar density in mol/L by 2.01588 g/mol yields g/L, numerically equivalent to kg/m³. Reconstruction directly uses the Pa and a molar mass of 0,00201588 kg/mol.
- The program compares the four columns of the [CSV](../h2.csv) with the HTML table 6. The absolute uncertainty equals the measured volumetric density multiplied by U in percentage and divided by 100. Contributions from temperature, pressure, and composition are already combined. They are not added a second time.
- Sensitivity to the last published digit is examined only for the 14 oversteps. Half-units of the last decimal are 0.0005 K, 50 Pa, 0.0005 kg/m³, and 0.0005 percentage points of U. The 16 extreme combinations result in an overstep for nine observations in all tested cases. For the remaining five, at least one combination changes the conclusion. This test is neither a statistical propagation nor a change in the verdict on published values.
- The fifth column of table 6 provides a rounded deviation from the Leachman law. Its denominator is the value of this law. If this column reads d percent, the Leachman deviation based on the measurement becomes −d / (1 + d/100). The measurement 58 exceeds U alone based on the displayed figures. The measurements 58 and 94 change ranking depending on the extreme rounding of d and U. This column therefore justifies no automatic model change. It reuses the same measurements.

The experimental source is the [paper by L. Soba and R. Span](https://doi.org/10.1007/s10765-026-03878-5), *International Journal of Thermophysics* 47, 207 (2026), DOI 10.1007/s10765-026-03878-5, table 6, license CC BY 4.0. The comparison columns and unit conversions are adaptations. The H₂ normal pure hypothesis follows E03, for a declared molar purity of 0,9999996. The control neither qualifies mixtures nor evaluates network behavior.

## Local reproduction

In the backend container under the computation ceiling, since `/app/back`, save the full output of laboratory tests and model comparison.

```sh
cargo test --locked -p gazflow-study --test special_gas_e03 -- --test-threads=1 --nocapture
```

Use the journal of this section together with the [reference HTML and ThermoML copies](../README.md) and the aga8 0.6.1 archive identified by the Cargo lock. Preserve the Rust return code. An older output containing only aggregates remains readable by `controle.py`. The nominal matching requires the new records `E03_SOURCE` and `E03_POINT`. From the root of the repository, specify absolute paths to local files. The source fingerprints, embedded inputs from the test, and the journal accompany the comparison.

```sh
export E03_HTML="$ARCHIVES/h2.html"
export E03_LOG="$ARCHIVES/e03.log"
export E03_CRATE="$ARCHIVES/aga8-0.6.1.crate"
P=docs/science/validation/special-gas/e03/precision
python3 -B "$P/controle.py" > "$ARCHIVES/diagnostic.json"
python3 -B -m unittest discover -s "$P"
python3 -B -m unittest discover -s "$(dirname "$P")" -p 'test_*.py'
python3 -B "$P/../pointwise.py" --crate "$E03_CRATE" --h2-html "$E03_HTML" \
  --co2-json "$ARCHIVES/co2.json" --log "$E03_LOG" > "$ARCHIVES/comparaison.json"
```

In the aggregated output, the bias, p95, and max fields are relative fractions, as in the Rust log. Fields suffixed with percent are already in percentage. The line-by-line reader returns 0 if all checks pass, 1 if a result diverges or fails non-regression, and 2 if a component or identity match is missing.
