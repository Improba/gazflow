# E08 · Methane water content according to Bukacek

**The published range of the correlation does not overlap the R23 range.** It starts at 60 °F, or 288.706 K, while the [hydrate diagnostic](../../../../model/hydrates-e08.md) ends at 284.01 K. The six Frost measurements at 283.89 K are excluded before any calculation. The dew point at the local pressure and its uncertainty are still needed.

## Nominal comparison

The [protocol](protocole.en.md) precedes the first Bukacek calculation. The [HEOS results](../README.md) were already known. Both tests use the same liquid-gas equilibrium models, without calibration against these measurements. The present [calculation](bukacek.py) uses only the standard Python library. It does not employ any HEOS fugacity.

Out of 28 points, **22 allow comparison of composition and 21 enable reconstruction of temperature**. In the Fonseca and von Solms study, a measured composition is below the prediction at the lower bound of 60 °F. This contributes to the composition error. No temperature is assigned to it.

<!-- chiffres:teneur -->
| Water content at measured T and P | Out of range | Comparisons | Relative bias | Mean absolute relative error | Maximum absolute relative error |
|---|---:|---:|---:|---:|---:|
| Frost et al. | 6 | 16 | −11.03 % | 15.85 % | 30.07 % |
| Fonseca and von Solms | 0 | 6 | +42.86 % | 42.86 % | 69.86 % |
<!-- fin:teneur -->

<!-- chiffres:temperature -->
| Temperature at measured y and P | Bracketed roots | Bias (K) | Mean absolute error (K) | Maximum absolute error (K) | Maximum dry-basis effect (K) |
|---|---:|---:|---:|---:|---:|
| Frost et al. | 16 of 16 | +2.695 | 3.632 | 8.269 | 0.085 |
| Fonseca and von Solms | 5 of 6 | −5.735 | 5.735 | 7.765 | 0.016 |
<!-- fin:temperature -->

The [aggregates](resultats.json) use the calculated value minus measurement, with the measurement in the denominator of relative differences. The dry-base variant shifts the 21 temperatures by less than 0.086 K. Thus, this choice of unit and base is insufficient to explain the observed discrepancies.

## Comparison on the same measurements

After reviewing the individual results, the [paired calculation](apparie.py) retains only the triplets T, P, y for which both methods return a temperature. This exploratory comparison preserves all exclusions in the [record](apparie.json). Six temperatures are outside the domain, and one Bukacek inversion is not bounded.

<!-- chiffres:apparie -->
| Publication | Pairs | Bukacek mean absolute deviation (K) | HEOS (K) | Bukacek closer | HEOS closer | Ties |
|---|---:|---:|---:|---:|---:|---:|
| Frost et al. | 16 | 3.632 | 3.634 | 7 | 9 | 0 |
| Fonseca and von Solms | 5 | 5.735 | 7.727 | 5 | 0 | 0 |
<!-- fin:apparie -->

For the 16 Frost points, the mean absolute errors differ by less than 0.002 K. The biases differ more significantly: +2.695 K for Bukacek versus −0.457 K for HEOS. In the Fonseca and von Solms study, Bukacek is closer to observations in five common cases. The sixth temperature remains calculable with HEOS. Its exclusion reduces HEOS’s mean absolute error from 8.693 K over six cases to 7.727 K over five.

These are reconstructions of published equilibria, without direct dew point measurements via cooling or propagation of uncertainties. Both articles share a common author. These tests neither establish the first phase that appears nor guarantee precision for network gas.

## Formula, domain, and conventions

[Carroll, GPA 2002, part 1, equations 5 and 6](https://dexprodehy.com/wp-content/uploads/2021/06/Water-Content-of-Acid-Sour-Gas-2002.pdf#page=9) reports this form of Bukacek for natural gases without acidities between 60 and 460 °F and between 15 and 10,000 psia. The published constants are retained, including 459.6. Temperature t is in °F and both absolute pressures are expressed in the same unit. W is expressed in pounds of water per million standard cubic feet of gas.

```text
t = 32 + 1,8 (T[K] − 273,15)
W = 47 484 pₛₐₜ(T)/P + 10^(6,69449 − 3 083,87/(459,6 + t))
```

The water vapor pressure of pure water comes from [IAPWS SR1-86 (1992), equation 1](https://iapws.org/public/documents/6dGkr/Supp-sat.pdf#page=3). Constant-pressure inversion stops at 340 K as in the HEOS test. Both terms of W increase with T over this range. The program requires a bounded target, performs 40 dichotomies, and verifies that the relative residual on W remains below 10⁻¹⁰.

**Main convention.** For the molar fraction of water in the humid gas phase, the measurement is converted into W = 47,484 y, according to the conversion used by [Carroll, equation 1](https://dexprodehy.com/wp-content/uploads/2021/06/Water-Content-of-Acid-Sour-Gas-2002.pdf#page=7). This is a computational convention. ThermoML provides y and does not measure any water mass per standard volume.

**Sensitivity to a strictly dry base.** [Emms, British Gas, §5.1](https://nfogm.no/wp-content/uploads/2019/02/1994-01-Use-of-Calculated-Density-on-Offshore-High-Pressure-Wet-Gas-Metering-System-Emms-British-Gas-plc.pdf#page=6) gives 60 °F and 14.7 psia as the Bukacek base. For this single control, it is assumed that the volume at these conditions includes only ideal dry methane. The [reference GazFlow](../../../../model/00-conventions.md) is at 273.15 K and 101,325 Pa. With Z = 1 at both references, the [NIST conversions](https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b8) and the [constants M and R from the previous test](../README.md) yield

```text
S = M × 101 325 / (R × 273,15)
w = S y / (1 − y)                            en mg par m³ normal sec
F = (0,45359237 / 0,3048³) × (101 325 / Pₛ) × (Tₛ / 273,15)
W sec = w / F                                en lb par million de ft³ secs
```

Here Pₛ and Tₛ are the standard American conditions in Pa and K. F is approximately 16.926. Its first factor converts mass and volume. The last two factors change the reference conditions. The ratio y/(1 − y) expresses moles of water per mole of methane. This variant changes only the inversion target.

## Replay

Since this document, define `ROSEE` and download the two files [as for HEOS](../README.md), outside repository. SHA-256 fingerprints lock both archives before extraction. The Frost junction reuses the exact key (temperature, methane fraction in liquid). The water fraction without pressure at line 22 is not included among the 28 points. The [tests](test_bukacek.py) particularly control the three pressures from table 1 of IAPWS. Without `ROSEE`, only the replay is ignored.

```sh
set -eu
sha256sum -c protocole.sha256
python3 -B bukacek.py "$ROSEE" > "$ROSEE/bukacek.json"
cmp resultats.json "$ROSEE/bukacek.json"
python3 -B -m unittest -v test_bukacek.py
```

In the same directory, with the CoolProp 8.1.0 environment from [the HEOS test](../README.md), compare the two models.

```sh
python3 -B apparie.py "$ROSEE" > "$ROSEE/apparie.json"
diff -u apparie.json "$ROSEE/apparie.json"
```
