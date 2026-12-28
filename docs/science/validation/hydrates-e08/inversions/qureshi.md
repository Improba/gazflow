# Methane hydrates, comparison with three tests in ultra-pure water

The first discrepancy range is confirmed by measurements from another laboratory. The second remains undetermined. Both exclusions from the [E08 model](../../../model/hydrates-e08.md) remain valid.

## Origin and method

[Qureshi, Khraisheh and AlMomani, Scientific Reports 10, 19463 (2020), table 3](https://www.nature.com/articles/s41598-020-76443-1#Tab3), [data under CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The thirteen pairs of temperature and pressure are transcribed by trial in the [reader](qureshi.py). Conversion of MPa to kPa. This is the reference case for ultra-pure water and methane declared at 99.9 %, without inhibitor. Table 4 reproduces part of the measurements with different rounding. It does not count as an additional test. The three tests from the same laboratory do not represent three independent measurement methods.

Pressure is assumed to be absolute, without barometric correction. The [method and Figure 4](https://www.nature.com/articles/s41598-020-76443-1.pdf#page=6) indicate a pressure sensor accuracy of 0.1% and an uncertainty of approximately 0.05 K for equilibrium. Since the base of the percentage is not specified, the calculation evaluates 0.1% of the reading, 0.1% of the 20 MPa instrument capacity, and then a broader sensitivity at 1% of the reading. The calculation adds half of the last displayed digit, 5 kPa and 0.005 K. These assumptions do not define confidence intervals.

## Results

The [report](qureshi.json) retains the thirteen lines in each calculation. Six are outside the pressure range of the SRD 156 branch retained. Four of the seven others fall within already excluded bands. For these seven measurements, the interpolated temperature from Nixdorf and Oellrich is below the observed value by between 0.135 and 0.469 K. The common sign warrants a metrological verification. It does not justify a bias correction.

| Examined range | Observations under the three hypotheses |
|---|---|
| 3.992 to 4.354 MPa | Tests 2 and 3 at 4.23 and 4.24 MPa show a temperature strictly above that of line 7 in series 569 at a lower pressure. After accounting for half-widths, the minimal differences are 0.095 and 0.135 K. |
| 5.994 to 6.434 MPa | The two observations at 6.10 and 6.13 MPa do not produce any inversion with the three series examined. They do not separate the earlier points in conflict. |

The [previous inversions](README.md) and humidity controls remain applicable. The absence of inversion is a necessary condition for monotonicity, but insufficient to guarantee the curve. Experience neither measures the dew point of dry gas nor the kinetics on a pipe.

## Reproduction

From the root, after [corpus acquisition](../README.md), execute the following commands. The reader does not load any remote files.

```sh
export E08_SOURCE="$PWD" E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
D=docs/science/validation/hydrates-e08/inversions
python3 -B "$D/qureshi.py" "$E08_CACHE" | cmp - "$D/qureshi.json"
python3 -B -m unittest discover -s "$D"
```
