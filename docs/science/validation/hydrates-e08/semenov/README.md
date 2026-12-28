# R23 · Water dissociation in Semenov's tests

**Six out of twelve points are enclosed in pressure by branch 569. None of these six points touches an excluded band and all are consistent with the monotonic enclosure.** Among these six points, interpolation underestimates the dissociation temperature by 0.047 to 0.139 K. The mean absolute error is 0.084 K. The reference and exclusions from the [E08 model](../../../model/hydrates-e08.md) remain unchanged. This external comparison therefore does not resolve either of the [two disagreements](../inversions/README.md).

## One campaign retained

The [Table 1 of Semenov et al., Data in Brief 53, 110138 (2024)](https://doi.org/10.1016/j.dib.2024.110138) provides the three-phase conditions at dissociation. The [reader](semenov.py) retains the entire system 1, deionized water and methane declared at least 99.99% by volume, without methanol or magnesium chloride. Heating is at 0.1 K/h. Assimilating the system to an ideally pure binary remains an approximation. The test excludes measurements of nucleation and freezing.

The [data reduction method, Mendeley Data, version 1](https://data.mendeley.com/datasets/ngr2pntbmy/1) specifies adding 1 bar to manometric readings before determining line intersections and converting to MPa. The reader takes the table pressures as absolute values and multiplies them by one million to obtain Pa. It adds no atmospheric pressure and does not re-estimate the intersection from raw records.

The five pairs from the DW group in the [Table 1 of Semenov et al., Data in Brief 46, 108892 (2023)](https://doi.org/10.1016/j.dib.2023.108892) coincide with points 3 to 7 from 2024 at identical temperature and within 0.005 MPa, half the last digit of the 2023 pressure value. They include no reference case. The authors describe separate tests of the [reference SRD 156 and series that fixed exclusions](../README.md). Points from the same device may share systematic errors.

## Deviations and rejections

The [report](comparaison.json) retains the count before exclusions, reference lines, and residuals, defined as the interpolated temperature minus the measured temperature. The points 7 to 12 exceed the pressure range. No extrapolation is performed. The six nominal residuals are negative. At point 1, the absolute deviation of 0.139 K exceeds by itself the expanded uncertainty of temperature of the test, 0.1 K.

To assess interpolation sensitivity, each pressure and each temperature varies within its own range. For Semenov, the notes a and b in the table give 0.1 K and 0.02 MPa, an expansion factor of 2. For the two NIST supports, 0.02 K and 6 kPa are retained. No additional factor is applied.

On the six points, the entire pressure range of the test remains between two consecutive supports, including uncertainties. To maximize the residual on this increasing segment, the test pressure and support temperatures are increased, while the support pressures and the test temperature are decreased. The reverse choices yield the minimum. The [tests](test_semenov.py) verify these extremes by enumerating all 64 combinations on a synthetic segment. **The six residual ranges contain zero.** This sensitivity ignores correlations and interpolation shape error. It neither constitutes a confidence interval nor justifies bias correction.

No test provides a dew point of the gas prior to cooling. At point 6, even with such a measurement, the upper bound of the enclosure reaches 284.03 K and exceeds the allowable maximum dew point of 284.01 K. The diagnosis would remain indeterminate. These tests neither qualify condensation nor confirm the actual presence of hydrates in a section.

## Reproduction

Starting from the root of the repository, with Python 3.10 or later and the [two verified NIST archives](../README.md#reproduction), respect the [shared CPU budget](../../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization). The two PMC Open Data XML files remain outside the repository. The articles indicate the license [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/). The reader rejects a different fingerprint before XML analysis. The external test requires both environment variables.

```sh
set -eu
D=docs/science/validation/hydrates-e08/semenov
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
E08_XML=$(mktemp -d)
export E08_XML
for id in PMC10877679.1 PMC9876827.1; do
  curl -fsSL "https://pmc-oa-opendata.s3.amazonaws.com/$id/$id.xml" -o "$E08_XML/$id.xml"
done
nice -n 18 python3 -B "$D/semenov.py" "$E08_CACHE" "$E08_XML" > "$E08_XML/rejeu.json"
cmp "$D/comparaison.json" "$E08_XML/rejeu.json"
nice -n 18 python3 -B -m unittest discover -s "$D" -v
```
