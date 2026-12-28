# R23 · Two dissociation series and a dew point check

**The 22 dissociation measurements enclosed outside excluded bands are compatible with E08.** Two campaigns add a total of 37 couples. Six fall within already excluded bands and nine are outside pressure limits. The two new measurements near 6.2 to 6.4 MPa are compatible with the enclosure, which does not resolve the prior discrepancy. The two exclusions from the [E08 diagnosis](../../../model/hydrates-e08.md) remain applicable. The separate dew point check reveals underestimations of 4.11 K and 4.43 K for the HEOS prototype.

## Methane dissociation into pure water

Dickens and Quinby-Hunt measured seven couples in deionized water and methane declared pure at over 99.99%. After formation, the temperature is increased at constant pressure until visual disappearance of the hydrate. The authors estimate errors at 0.07 MPa and 0.2 K. The values correspond to entry 39 in SRD 156. [Dickens and Quinby-Hunt, 1994, § Experimental Procedure and Table 1](https://doi.org/10.1029/94GL01858)

The methane-only block from Table 1 of Maekawa contains 30 observations in distilled and deionized water. Dissociation is detected by the transmitted light intensity during heating. The published half-widths are 0.1 K and 0.1 MPa. The 352 SRD 156 dataset identifies the 30 lines by methane fraction 1, ethane fraction 0, and salt fraction 0. Pairs of these lines correspond to the printed table. This table reuses part of the 1998 publication by the same author. These campaigns share a method and result in only one count. The two readings of the table at 3.8 MPa have distinct temperatures. [Maekawa, 2001, § Apparatus, §§ Experimental Procedures and Table 1](https://doi.org/10.2343/geochemj.35.59) [Maekawa, 1998](https://www.gsj.jp/data/bull-gsj/49-10_03.pdf)

The two publications describe distinct acquisitions of the [Nixdorf and Oellrich interpolation series and series that defined exclusions](../README.md). Their use as new benchmarks is independent of these datasets. Measurements from the same series may share a bias. The comparison embeds the sealed archives with reader E08. The archived pressures are treated as absolute, without atmospheric correction. [NIST SRD 156](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database)

| Series | Measurements | Enclosed outside exclusions | Enclosed but excluded | Outside pressure | Bias / mean absolute error in T outside exclusions (K) | Bias / mean absolute error in P outside exclusions (MPa) |
|---|---:|---:|---:|---:|---:|---:|
| Dickens and Quinby-Hunt | 7 | 3 | 2 | 2 | −0.201 / 0.201 | +0.112 / 0.112 |
| Maekawa | 30 | 19 | 4 | 7 | +0.006 / 0.133 | +0.009 / 0.065 |

The [complete report](resultats.json) retains 37 lines in each scenario, the enclosure supports, and signed differences between calculated and measured values. At a fixed nominal pressure, the maximum temperature difference outside exclusions is 0.289 K for Dickens and Quinby-Hunt and 0.247 K for Maekawa. At a fixed temperature, the inverse of the same interpolation reaches 0.156 and 0.137 MPa. This second calculation expresses the deviation in another unit. It does not provide an independent measurement. Nine points outside the range exceed the upper limit. The code does not extrapolate in pressure or temperature.

The 28 enclosed points, prior to exclusions, remain compatible with the reference monotonic enclosure and with the linearity sensitivity curve in T. For the inverse in P, 27 points have a complete interval and all are compatible. The Maekawa point 23 at 283.9 ± 0.1 K lacks a complete inverse interval, since the last support is at 284.01 ± 0.02 K. The interpolated pressure at nominal value remains available.

The linearity sensitivity curve computes the two extremes from the half-widths of the supports and from observations on both axes. For the lower bound, all supports are shifted toward large abscissas and small ordinates, then evaluated at the minimal abscissa of measurement. The maximal observed ordinate provides the lower bound of the residual. The upper bound reverses the shifts. Strict monotonicity and full coverage by both curves are verified. The calculation may cross a segment change. It produces a sensitivity range, with unknown correlations. It assigns no level of confidence.

An additional half-unit rounding brings the first band into contact with the Maekawa point 12. Among the points still enclosed outside bands, 21 out of 21 remain compatible in T. The exploratory hypothesis of a global shift of +101 325 Pa leaves 20 points enclosed outside bands, four of which are Maekawa points that exit the linearity sensitivity in both T and P. The broader monotonic enclosure still accepts them. These scenarios illustrate the metrology effect and justify no pressure correction.

| Excluded band (MPa) | Observations whose interval intersects the band | Verdict |
|---|---|---|
| 3.992 to 4.354 | Dickens and Quinby-Hunt at 4.21 MPa, Maekawa at 4.00, 4.20 and 4.40 MPa | Compatible with the supports. The previously identified inversions with Yang and Qureshi remain. |
| 5.994 to 6.434 | Dickens and Quinby-Hunt at 6.21 MPa, Maekawa at 6.40 MPa | The two observations at 281.9 K are compatible and do not introduce any new resolved inversion relative to Nixdorf. Previous data remain contradictory. |

The rejection controls use dissociation observations with 2.1% ethane by volume or 3% mass fraction of NaCl as reported by Maekawa, along with a seawater observation by Dickens and Quinby-Hunt. Forcing pure methane on this point and forcing pure water on the NaCl reference produce respectively `above_boundary` and `possible` at the observed dissociation. The actual composition results in two undetermined states in both cases, with `unsupported_composition`. Seawater is also rejected. The dew of these controls is synthetic. [Maekawa, 2001, Tables 1 and 2](https://doi.org/10.2343/geochemj.35.59) [Dickens and Quinby-Hunt, 1994, Table 1](https://doi.org/10.1029/94GL01858)

## Dew of humid methane

A direct mirror measurement is available from Avila et al. for four water contents. The table ends at 272.7 K, below the diagnostic temperature limit of 273.49 K. The condensed phase may differ from liquid water. None of these points qualifies the liquid dew of E08. [Avila et al., 2002, Table I and Figure 2](https://doi.org/10.1080/0031910021000043367)

Folas et al. provide the water content of methane at 283.15 K and 4 or 6 MPa absolute. The condenser bath temperature serves as the dew temperature. The pressurized mirror is used to assess stability and is bypassed during Karl Fischer titration. Both temperatures are above the upper E08 boundary calculated prior to exclusions, even after removing 0.5 K. The effective diagnostic rejects these pressures. The point on the same isotherm at 1.5 MPa remains outside the branch, and the three points at 10 MPa or higher on the high-pressure side exceed its domain. The calculation retains the reported methane at 99.964% as an approximation of pure gas. This series shares a common author with the Frost series already compared. Instrumental independence and absence of overlap with HEOS parameter origins have not been established. [Folas et al., 2007, §§ 2.1 and 2.2 and Table 2](https://doi.org/10.1016/j.fluid.2006.12.018)

The [replay](rosee-folas.json) applies the existing [HEOS prototype](../rosee/README.md) to the two compositions of 313.9 and 240.2 ppm mol. The reconstructed temperatures are 279.04 and 278.72 K. The sensitivity cross-checks ±15 kPa, comprising the sensor uncertainty and the declared variation in the test, and ±5% composition, the dispersion criterion of sample take-offs used as perturbation. The observed temperatures are examined at ±0.5 K, the allowed deviation between mirror and bath. These are sensitivity scenarios. The three combinations at 3.985 MPa fall outside the prototype window. At 6 MPa, the nine calculations range from 277.90 to 279.51 K, below the observed range of 282.65 to 283.65 K. This deviation is added to those from the [two ThermoML comparisons](../rosee/README.md). The local pressure dew point remains the input to the diagnostic. A mixture other than pure methane results in rejection.

## Replay

With Python 3.12 from the repository root, after [acquiring SRD 156](../README.md), define `E08_CACHE` on the two local archives. The comparison and its tests require no external Python dependencies. The dew point check uses the same CoolProp 8.1.0 environment as the prototype.

```sh
D=docs/science/validation/hydrates-e08/validation40
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
(cd "$D" && sha256sum -c protocole.sha256)
python3 -B "$D/confrontation.py" "$E08_CACHE" | cmp - "$D/resultats.json"
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/rosee_folas.py" "$E08_CACHE" | cmp - "$D/rosee-folas.json"
```
