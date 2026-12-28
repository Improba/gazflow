# GazFlow R12 · Masked flow on an industrial compressed air network

A flow is masked for 867 consecutive lines in the published branched network by Yuan et al. The main variant, with variations, reduces the average absolute error from 0.17029 to 0.05849 in the workbook unit, a decrease of 65.7%. The static variant reaches 0.05821. The case does not allow concluding on R12. The peak threshold was set prior to computation and no reserved value reaches it. The 867 lines contain only six distinct target values. The last 720 are strictly constant. Both intervals cover the entire reserve, with a width nearly 9.4 times larger than the observed range. [Public data and license](https://zenodo.org/records/13927178) · [Publication in EnG2S](https://doi.org/10.1016/j.egyai.2025.100597)

<!-- chiffres:eng2s -->
| Model | Mean absolute error | 95th percentile | Maximum error | Coverage | Width |
| --- | ---: | ---: | ---: | ---: | ---: |
| Last reading carried forward | 0.17029 | 0.18391 | 0.18391 | | |
| Flows at the same sample index | 0.05821 | 0.12695 | 0.13398 | 867/867 | 1.73014 |
| Flows and changes in flow | 0.05849 | 0.12720 | 0.14083 | 867/867 | 1.73240 |
<!-- fin:eng2s -->

The model uses only G5, G6, and G7 from the flow workbook to estimate G2. It does not observe any G2 value from rank 3 466 onward. The inlet flow G1 is excluded. It could reproduce information from sampling if the source published a reconstructed balance. In reserve, the absolute difference between G1 and the negative sum of the sampling values has a median of 0.53656 and a 95th percentile of 0.71216. No rank closes the balance to within 0.01. This excludes a strict arithmetic identity over the period and leaves the origin of the inputs open. The dynamic model never exits the adjustment envelope. The peak threshold set on the development data is 9.12353 in absolute value. The reserve ranges from 8.66655 to 8.85046. [Protocol](protocole.en.md) · [Sealed results](resultats.json)

Both spreadsheets have 4,332 rows and the same seven identifiers. The publication code provides a seven-node hierarchy, uses the spreadsheets in row order, and identifies five active points. The spreadsheets do not contain a timestamp column. Instrumentation, verified sampling rate, control commands, and physical synchronization between the two quantities remain to be documented. The test relies exclusively on row-level coincidences within the same spreadsheet of flow rates and retains its original units. [Support code pinned](https://github.com/Lirdon/EnG2S/blob/45c7d2f2fa760bd528c1f74dc6a0d2d7e01b0e80/script/get_data.py)

The mask is projected before estimation. Predictions are sealed before the target is revealed. Four tests check the mask, causality, the calculation and detection of changes to the files. A complete replay reproduces all seven files byte for byte. A second XML read of the held-out values and a calculation in decimal arithmetic confirm the errors, coverage and absence of peaks. Each of the two sequential runs took less than one second. [Protocol fingerprints](protocol.sha256) · [Independent verification](recheck.py)

## Reproduce without publishing measurements

In a temporary directory, copy the contents of this folder and place the two files from the [version 2 of Yuan et al.](https://zenodo.org/records/13927178) under the names `preair_G.xlsx` and `preair_P.xlsx`. Fingerprints verify the version before extraction. Under Python 3.11 with the standard library, run the following commands once, without a pre-existing directory `sealed`.

```sh
sh run.sh sealed
python3 -B recheck.py
cmp resultats.json sealed/results.json
```

The [program](predict.py) performs a **quadratic penalty linear regression** on standardized coefficients, without predictor squaring. This precision resolves the ambiguity of the term "quadratic regression" in the preserved protocol with its original fingerprint. The compressed air series documents no error in kg/s on a natural gas network.
