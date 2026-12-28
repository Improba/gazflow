# Pure hydrogen, measured Joule-Thomson coefficient

The **84 GERG predictions are negative**, matching the measurements. The mean absolute deviation is 0.00378 K/MPa. The maximum, 0.01121 K/MPa, occurs at 298.15 K and 3.00 MPa. The bias changes sign at the two highest temperatures. No experimental value is used to adjust the model.

## Source and scope

[Zhang et al., Chinese Journal of Chemical Engineering, 54 (2023), 215–231](https://doi.org/10.1016/j.cjche.2022.03.017) study the CO₂ and H₂ system. The [Table 4, page 220](https://cjche.cip.com.cn/EN/article/downloadArticleFile.do?attachType=PDF&id=16538#page=6) isolates pure hydrogen. The 14 pressures for each isotherm are given in MPa in the table, interpreted as absolute values without rounding to the integer. For example, the measurement at 398.15 K near 6 MPa is recorded as 6.21 MPa. The coefficients in K/MPa are provided to two decimal places. The data is extracted from the text layer of the PDF and verified against the sequence of six temperatures, triplets, and the sign of expansion. The repository does not redistribute the article or its table.

The authors provide type uncertainties of 0.03 K and 0.02 MPa, and a relative type uncertainty of 1.5 % on μ. Biases and deviations below in K/MPa, with e = μ GERG − μ measured and u = 0.015 |μ measured|.

<!-- chiffres:detenteh2 -->
| T (K) | Measurements | Bias | Mean absolute deviation | Maximum absolute deviation | Beyond u | Beyond 2u + 0.005 |
|---|---:|---:|---:|---:|---:|---:|
| 298.15 | 14 | +0.00349 | 0.00442 | 0.01121 | 4 | 0 |
| 323.15 | 14 | +0.00274 | 0.00310 | 0.00734 | 2 | 0 |
| 348.15 | 14 | +0.00335 | 0.00374 | 0.00790 | 4 | 0 |
| 373.15 | 14 | +0.00343 | 0.00365 | 0.00797 | 4 | 0 |
| 398.15 | 14 | −0.00086 | 0.00377 | 0.00901 | 3 | 0 |
| 423.15 | 14 | −0.00345 | 0.00403 | 0.01082 | 2 | 0 |
| Total | 84 | +0.00145 | 0.00378 | 0.01121 | 19 | 0 |
<!-- fin:detenteh2 -->

The last column compares |e| with twice u plus half a rounding unit (0.005 K/MPa). This descriptive reference is neither a combined uncertainty nor an acceptance criterion. Input uncertainties are not propagated. Rounding may already contribute to u. The 19 differences greater than u remain visible. No direct conclusion follows for [CH₄/H₂ mixtures](../README.md#expansion), downstream valve temperature, wave speed or pipeline heat losses. The [internal consistency check](../../cases/gerg-nist-grid/README.md#speed-of-sound-and-constant-enthalpy-expansion) and [HEOS cross-check](../../cases/v2_coolprop_heos/README.md) address other questions.

## Reproduction

In a private directory, transcribe the numerical body of Table 4 from `tableau.txt`, with triplets T, p and μ separated by spaces, decimal point, without titles or notes. The order of triplets is free. The [reader](compare.py) sorts and verifies the fingerprint of the numbers. The [sensor inputs](../../../../../back/crates/gazflow-core/examples/h2_binary_properties.rs) contain only the identifier, T, and x(H₂) = 1. Starting from the root with the file available and the development container in place, reproduce the [aggregated report](resultats.json).

```sh
d=docs/science/validation/h2-binary-thermophysics/detente-h2
out="$(mktemp -d)"
python3 -B "$d/compare.py" tableau.txt > "$out/points"
docker compose run --rm --no-deps -T back cargo run --quiet --locked --release -p gazflow-core --example h2_binary_properties -- --joule-thomson < "$out/points" > "$out/gerg"
python3 -B "$d/compare.py" tableau.txt "$out/gerg" > "$out/resultats.json"
diff -u "$d/resultats.json" "$out/resultats.json"
```
