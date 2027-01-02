# 108. Methane and hydrogen density against a second laboratory sample

**The prediction held at all 96 points up to 12 MPa.** No GazFlow
GERG-2008 density differed from the laboratory value by more than the
printed expanded uncertainty Uc. The same observation holds for the
209 points above 12 MPa. The largest relative discrepancy still reaches
**1.17935%**. The measurement uncertainties are too large and their
derivation too uncertain to establish 0.1% accuracy.

The [protocol and data](protocol.md) were frozen in `c2211d48`
before the comparison. The [305 vibrating-tube measurements](owuna.csv)
by [Owuna et al. (2024)](https://doi.org/10.1016/j.ijhydene.2024.04.244)
span 278.07–397.93 K, 1.03–55.32 MPa absolute and 5.83–286.02 kg/m³.
The 95 points above 35 MPa fall in the
[extended GERG coordinate range](../../model/01-gas.md).
These are measurements of homogeneous mixtures with prescribed states.
There are no network data or time series in this comparison.

## Discrepancies

Bias is the mean signed relative difference (GazFlow minus laboratory).
The remaining columns use absolute discrepancies, with the 95th
percentile at the nearest rank rounded up. Each row has equal weight.
Pressure groups and mixture groups each partition the same sample.

| Sample | Points | Bias (%) | p95 (%) | Max (%) | Max (kg/m³) | Max ratio to Uc | Above Uc |
|---|---:|---:|---:|---:|---:|---:|---:|
| All | 305 | −0.07504 | 0.71108 | 1.17935 | 0.58671 | 0.39762 | 0 |
| 5.32 mol% H₂ | 80 | −0.03205 | 0.48663 | 1.15861 | 0.34253 | 0.22242 | 0 |
| 8.58 mol% H₂ | 91 | −0.00081 | 0.62244 | 1.03775 | 0.37149 | 0.19760 | 0 |
| 20.31 mol% H₂ | 134 | −0.15112 | 0.96789 | 1.17935 | 0.58671 | 0.39762 | 0 |
| p ≤ 5 MPa | 37 | −0.24704 | 1.09383 | 1.15861 | 0.21822 | 0.27977 | 0 |
| 5 < p ≤ 12 MPa | 59 | −0.18353 | 0.82074 | 1.17935 | 0.45928 | 0.35603 | 0 |
| 12 < p ≤ 35 MPa | 114 | −0.06762 | 0.52305 | 0.96789 | 0.58671 | 0.39762 | 0 |
| p > 35 MPa | 95 | +0.05041 | 0.17238 | 0.19734 | 0.42263 | 0.22242 | 0 |

All three maxima occur in Table 12 (20.31 mol% H₂), at different states.

| Criterion | Row | MPa | K | Measured kg/m³ | GazFlow kg/m³ | Difference kg/m³ | Uc kg/m³ |
|---|---:|---:|---:|---:|---:|---:|---:|
| Relative difference | 44 | 5.20 | 372.73 | 22.65 | 22.38288 | −0.26712 | 1.04 |
| Absolute difference | 126 | 20.73 | 278.07 | 131.83 | 132.41671 | +0.58671 | 2.15 |
| Ratio to Uc | 24 | 13.82 | 397.89 | 55.46 | 54.92321 | −0.53679 | 1.35 |

## What an operator can infer

For 1,000 m³ of gas at the uniform conditions of row 126, the calculated
inventory is about 587 kg higher than the 131,830 kg inferred from measured
density. The printed Uc corresponds to 2,150 kg. At up to 12 MPa the
largest absolute difference is −459 kg per 1,000 m³ (Table 12, row 25,
10.34 MPa and 397.89 K), against 1,290 kg from Uc.

As a retrospective illustration, compare rows 126 and 127 at 278.07 K.
For a change from 20.73 to 17.17 MPa in that volume, the measured
densities imply a decrease of 20,950 kg. GERG gives 21,181 kg, about
231 kg more (1.10% of the decrease). The errors at the endpoints
partly cancel. The uncertainty of the difference depends on unknown
correlations. This static calculation cannot resolve a delivery margin
of that size or predict errors accumulated during operation.

**Unresolved uncertainty budget.** The paper's Eq. 7 multiplies the
root sum of squares by two. With the stated systematic term of
1.21 kg/m³, this yields a lower bound of 2.42 kg/m³. Yet **291 of 305**
printed Uc values fall below it. We use those values unchanged and
treat the counts as descriptive. They range from 0.75 to 2.65 kg/m³,
roughly 0.56% to 22.13% of measured density. By contrast,
[C01](../h2-binary-thermophysics/README.md) reports uncertainties of
0.029–0.142 kg/m³ and 62 exceedances among 391 densities. The new
results neither resolve those exceedances nor qualify a replacement
equation of state. Narrow inventory margins need measurements with
a reconciled uncertainty budget at the relevant operating states.

## Offline replay

From the repository root with the backend Docker image available, run

```sh
python3 -B scripts/cpu/budget.py -- cargo test --locked -p gazflow-core --test density108 -- --nocapture
```

The [test](../../../../back/crates/gazflow-core/tests/density108.rs)
uses the frozen CSV, checks its digest, evaluates every state and
prints the full JSON array after `DENSITY108` followed by group summaries.
A passing test confirms data integrity, complete evaluation and range
checks. Read the `outside` count for the prediction separately. The
[extraction instructions](protocol.md) are only needed to audit the CSV.
