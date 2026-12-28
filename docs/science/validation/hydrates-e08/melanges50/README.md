# R23 · Methane and CO₂ hydrate dissociation

**Keep the rejections of mixtures in [E08](../../../model/hydrates-e08.md).** Out of 48 mixture equilibria, the diagnosis abstains 48 times. Declaring pure methane would classify 27 of these equilibria above the hydrate boundary, with a fictitious dew point. A published mixing rule yields average absolute errors below 0.4 K. However, error compensation for pure gases masks part of the discrepancy for mixtures.

[Pre-calculation protocol](protocole.en.md) · [Calculation](melanges.py) · [Line-wise results](resultats.json) · [Tests](test_melanges.py)

## Two distinct experiments from reference E08

The [NIST SRD 156 archives](../README.md#source) provide temperatures in K, pressures in kPa treated as absolute and gas-phase CO₂ mole fractions (`XF`, phase `G`). Both hashes are checked before extraction. Each dataset contains only water, methane and CO₂ in the aqueous, gas and hydrate phases (`A`, `G`, `GH`). Numbering starts at 1 in `GHTP`.

* [Ohgaki et al., 1996](https://www.jstage.jst.go.jp/article/jcej/29/3/29_3_478/_article), dataset 10, notice 8. On the isotherm at 280.3 K, lines 1 and 31 give the pressures of pure CO₂ and pure methane hydrates. The 29 intermediate lines represent mixtures. Archived half-widths of 0.01 K and 5 kPa.
* [Seo and Lee, 2001](https://pubs.acs.org/doi/10.1021/jp011095%2B), dataset 337, record 112. The five isobars include 19 mixtures and 7 pure-component points. The half-widths are 0.1 K and 10 kPa. Each of the 16 rows in dataset 970, record 269, [Seo, Lee and Yoon, 2001](https://doi.org/10.1021/je000237a), matches exactly one triplet of temperature, pressure and CO₂ fraction in dataset 337. The mapping appears in `rows_970_in_337`. These 16 rows add no independent reference points.

The comparison is independent of series 569 and reference cases 446 and 1006, which were used to construct the methane-pure exclusions. These mixture publications are already cited by Kastanidis et al. (references 132, 135, and 144). Observations from the same cell may share biases. Neither the selection nor the result reading constitutes a blind test.

## Gas-phase composition equilibrium boundary fixed

The [Lipenkov and Istomin rule as evaluated by Kastanidis et al., 2024, Table 1 and equations 1 to 3](https://doi.org/10.3390/en17020440) assumes an ideally diluted solid solution and a constant, shared cage occupancy ratio between the two species. These are hypotheses to be tested, without any measured cage occupancy in this benchmark. For the hydrate branch, liquid water and vapor, with T in K and pressures in kPa, the Holder coefficients taken from the table give

```text
p_CH4(T) = exp(38.9803 -  8533.800 / T)
p_CO2(T) = exp(44.5776 - 10245.010 / T)
p(T, y)  = 1 / ((1 - y) / p_CH4(T) + y / p_CO2(T))
```

The fraction y is that of CO₂ gas at equilibrium. The remainder is approximated as methane, neglecting water vapor in this normalization. No feed composition, liquid or solid, is substituted for it. The rule neither resolves phase partitioning nor phase stability nor fugacity.

The benchmark requires that the entire temperature range lies within [273.49 K, 283 K[. The lower bound adopts E08. The upper bound avoids overlap starting at 283 K for the vapor and liquid branches of pure CO₂ in table 1. It prevents extending the correlation across the [upper quadruple point](https://doi.org/10.1021/acs.jced.4c00288). This choice does not locate a quadruple point of the mixture. In Seo and Lee, mixtures 1, 2 and 5 exit at the bottom, mixtures 25 and 26 exit at the top, and the pure reference mixture 10 exits at the bottom. The rule comparison uses all measured pressures at retained temperatures. The excluded bands from E08 pertain exclusively to the separate diagnosis.

## Deviations for mixtures

Signed residue equal to calculation minus measurement. The absolute relative error is reported relative to the measured pressure before averaging. Pure pressures increase strictly with T, hence so does the mixture pressure at fixed y. The pressure-based dichotomy yields 43 roots enclosed over 43, without extrapolation. These are the same deviations expressed on two axes.

| Series | Calculated mixtures | Bias in p (kPa) | Mean absolute error in p (kPa and %) | Maximum absolute value in p (kPa) | Bias in T (K) | Mean absolute error in T (K) | Maximum absolute value in T (K) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ohgaki | 29 out of 29 | +162.56 | 173.28 and 4.40 % | 290.21 | −0.341 | 0.361 | 0.663 |
| Seo and Lee | 14 out of 19 | +49.70 | 71.97 and 2.38 % | 245.04 | −0.109 | 0.189 | 0.457 |

At y fixed, the calculated and measured pressure intervals overlap for 0 mixture out of 29, then 5 out of 14. The base does not provide uncertainty in molar fraction along these lines. A perturbation of ±0.01 on y, i.e., a mole percent point, brings these numbers to 2 and 7. The calculation evaluates the corners of the rectangle in T and y, then subtracts the opposite extremes of the measured pressure. Monotonicity in T and the linearity of 1/p in y justify these extremes. A distance to zero less than or equal to 10⁻⁸ kPa is considered numerical contact. These ranges do not include any uncertainty on coefficients and are not associated with a confidence level.

### What errors on pure gases hide

At 280.3 K, the correlations yield residuals of +23.89 kPa for CO₂ and −369.85 kPa for methane. Replacing both calculated pressures with those of the two pure points on the same isotherm shifts the mixture bias to **+343.23 kPa**. The 29 residuals are then all positive, even when y is perturbed by ±0.01 and each of the three pressures is perturbed by ±5 kPa. This comparison assumes an exact common temperature between tests. It isolates the combination of pressures on this isotherm, without correcting other series.

At pipe 30, with 6.5 % CO₂ in the gas and 4 990 kPa measured, the rule yields −109.64 kPa using correlations and +201.38 kPa using pure pressure measurements. The sign changes even for the methane-rich mixture on the isotherm. The disturbed ranges remain disjoint, respectively from −150.78 to −68.07 kPa and from +152.19 to +251.12 kPa. It would be premature to deduce a flow margin from average errors.

## Rejection of diagnosis and reproduction

The [existing diagnostic](../../../../../scripts/hydrates-e08/equilibrium.py) takes the 48 actual compositions and a **synthetic** dew point of 283.8 ± 0.1 K at local pressure. The reason is always `unsupported_composition`, with water and hydrates indeterminate. Substituting pure methane gives 19 then 8 `above_boundary` responses, ten conflicts with the references, eight cases outside the pressure range and three outside the temperature range. These responses test data entry. They establish neither the presence of condensed liquid in a pipe, nor deposition, nor time to formation. The benchmark predicts no dew point and supplies no inputs to the engine.

With Python 3.10 or later and only the standard library, from the root of the repository, after [acquiring the two archives](../README.md#reproduction) and within the [shared CPU budget](../../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization).

```sh
set -eu
D=docs/science/validation/hydrates-e08/melanges50
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
(cd "$D" && sha256sum -c protocole.sha256)
python3 -B "$D/melanges.py" "$E08_CACHE" | cmp - "$D/resultats.json"
python3 -B -m unittest discover -s "$D" -v
```

Without `E08_CACHE`, the numerical and consistency tests from the report remain available. The full replay of the archives is ignored. The calculation command fails if an archive is missing or its fingerprint has been modified. The JSON rounds floating-point values to six decimal places after computing balances.
