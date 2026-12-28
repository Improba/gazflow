# R23, why two intervals remain undetermined

Local measurements are sufficient to establish **two inversions of the pressure-temperature order** between series 446 and 569. They do not allow attribution of the discrepancy to a device, a pressure convention, the actual sample composition, or the experimental method. The E08 diagnosis, its thresholds, its two exclusion bands, and its data remain unchanged.

## Verification of observations

The control only reconciles the two archived files from the NIST SRD 156 database. The SHA-256 fingerprints of the [result](diagnostic.json) match those of the report E08. Serial identifiers, descriptions, authors, lengths, and phases are checked upon reading. Reference points belong to Nixdorf and Oellrich (569, notice 167). The benchmarks are Yang and al. (446, notice 145) and Deaton and Frost (1006, notice 279). Each dataset line is numbered starting from 1.

The metadata of the selected datasets indicate the three phases A, G, and GH, with only water and methane as components, no other properties or variable compositions in the lines. This description is consistent with the hypothesis of dry methane and pure water. It does not provide purity analysis or dew point before cooling. Other local notices mention salts, inhibitors, mixtures, kinetic studies, or other gases. A mere agreement on phase labels would not justify including them.

E08 reads temperatures in K, pressures and their uncertainties in kPa, then multiplies these latter two values by 1,000 to work in absolute Pa. The independent control retains kPa units until band emission. Series 569 reaches 24.959 kPa, i.e., 24.959 MPa, consistent with the 25 MPa upper limit in notice 167 summary. The four archived series do not specify in each line the manometric reference or the confidence level of uncertainties. The absolute convention follows the model. No atmospheric or temperature correction is applied. Archived uncertainties are read as half-widths, without probabilistic interpretation.

## Independent contradictions in interpolation choice

Suppose that equilibrium temperature increases with pressure. If the maximum pressure at point A is less than the minimum pressure at point B, then a minimum temperature at A exceeding the maximum temperature at B is sufficient to detect a contradiction. The calculation uses decimal numbers from the JSON. The pressures at the two points must be strictly separated, as must the temperatures. The table shows the differences **after** accounting for uncertainties.

| Forced ordering by pressure | Max pressure at A / min pressure at B (kPa) | Difference (kPa) | Minimal of A / maximal of B (K) | Inversion (K) |
|---|---:|---:|---:|---:|
| Line 446, position 2 before line 569, position 7 | 4 250 / 4 342 | 92 | 278.495 / 278.270 | 0.225 |
| Line 569, position 11 before line 446, position 4 | 6 006 / 6 010 | 4 | 281.360 / 281.305 | 0.055 |

No monotonic curve can therefore traverse all measurement intervals. Changing the interpolation shape cannot resolve these two discrepancies. The reference linear interpolation minus the observed nominal temperature yields respectively −0.618537 K and +0.192850 K. These residuals differ from the minimal deviations in the table.

Series 477 (notice 152, same first author) repeats the same ten pressure-temperature pairs and the same pressure uncertainties. Its temperature half-width is 0.05 K versus 0.005 K for series 446. Even with this alternative transcription, the inversions remain at 0.18 K and 0.01 K. The second case is thus closer to interval contact. Series 477 is not counted as a new benchmark.

At constant temperature, a uniform shift of Yang’s only pressures should reach at least +92 kPa to eliminate the first separation and at most −4 kPa for the second. At constant pressure, a uniform shift of his temperatures should be at most −0.225 K and at least +0.055 K. In each case, both conditions are incompatible. This observation neither isolates a cause nor corrects the measurements.

## What is covered by the diagnosis

* Branch 569 ends at line 15, before pairs 16 and 17 whose uncertainties overlap. The allowable pressure intervals must remain between 2.722 and 7.919 MPa. Among the 23 benchmarks, 18 are bounded and 16 are compatible with the branch temperatures.
* The two bands from 3.992 to 4.354 MPa and from 5.994 to 6.434 MPa result from the lines 5 and 7, then 11 and 12 of the reference. They are wider than Yang's sole intervals. The line 10 at 1006 is compatible with the bounding range and touches the second band. There remain 15 pressure comparison points outside the two bands. The exclusions originate from these same measurements; this count does not constitute independent validation of the remaining domain.
* If the upper pressure bound exceeds 7.424 MPa within the covered range, pipe 15 becomes the upper temperature bound and yields 284.03 K after uncertainty. All admissible dew point intervals remain at most 284.01 K. The strict separation required by E08 becomes impossible. Case Yang line 7 applies to this situation.
* If the lower pressure bound is below 2.967 MPa within the covered range, the line 1 provides 273.47 K as the low temperature. The local state must remain above 273.49 K or at this value. Qualification of the cold side of the boundary becomes impossible. A response on condensation may remain available with a provided and separate dew point.

Both discrepancies pertain to the three-phase boundary. Condensation has not been measured in these series. The common rejection of both outputs in excluded zones stems from rule E08, which requires demonstrating that dew formation on liquid water precedes entry into the hydrate domain during cooling. None of the reference cases validates a prediction of humidity, free water content, or the presence of a deposit in a pipe.

## Local reproduction

Starting from the deposit root, after retrieving the [NIST archives](../README.md), use Python 3.10 or later and its standard library.

```sh
export E08_SOURCE="$PWD"
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
P=docs/science/validation/hydrates-e08/inversions
python3 -B "$P/diagnostic.py" "$E08_CACHE" | cmp "$P/diagnostic.json" -
python3 -B "$P/test_diagnostic.py" -v
```

The first program computes inversions independently of code E08. The six tests then verify published counts, interval overlaps, four exclusion boundaries, two decision limits, units, composition, and dew point pressure. All six passed on both sealed archives with unchanged decision function.

The [three Qureshi and al. tests](qureshi.md) confirm the first inversion with another set of measurements.
