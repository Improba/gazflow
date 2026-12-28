# D03 · Correction of a level change for a time shift

**Development result on the synthetic profile R12.** A ±2 kg/s shift over 24 hours leaves three hours for error onset and three for error disappearance. For a three-hour peak, the correction arrives after the peak and doubles the daily error from calendar D03. These cases neither validate the method nor its intervals. Selection D03, its protocols, and default values remain unchanged.

[Results on 15 reserved scenarios](variation-reserve/resultats.md) · [Comparison with ODRÉ series](variation-odre.md)

## Calculation at each emission

The [isolated module](../../../scripts/forecast-d03/variation.py) generates a `Prediction` for the time period starting at UTC emission. It accepts non-negative, finite, unique hourly measurements received no later than the end of their respective time slot. Repeated civil hours in the measurements are rejected as in D03. Civil dates follow Europe/Paris for this test.

1. At time t, only receptions at latest by t are included. The raw profile is the median of measurements at the same civil hour over the 56 preceding days, all day types combined. Below six measurements, the forecast is absent.
2. For an earlier target s, the error is the received measurement minus the preserved raw profile at emission s. A target without an emitted profile provides no error. Among the eight UTC hours preceding t, the three most recent available errors per target hour are retained. Their median is added to the t profile, with a floor at zero. With fewer than three errors, the raw profile is kept. Thus, an old measurement received late does not refresh the correction.
3. The D03 radius is recalculated from the absolute errors of the corrected variant, after effective reception of each target. Over the last 60 days, at least 48 errors are required, with rank ⌈0.90 × (n + 1)⌉. The lower bound is capped at zero. The last entry timestamp of the point and the calibration timestamp are separately preserved.

Numerical values of parameters come from the [D03 plan](evaluation-plan.json). The role of the eight hours changes. They now bound the age of errors, whereas D03 considers the eight most recent known measurements. The common profile across all days may confuse weekend transitions and level changes.

## Measurements on comparable hours

The [benchmark R12](../observation-prevision-r12.md) starts on the 1th December 2024. Hourly measurements arrive two hours after the start of the time slot. I denote the 1th January 2025, the first of the seven comparison days. The unchanged periodic profile is exactly recovered by the variant over the 168 hours. The table shows the mean absolute error in kg/s for a shift of +2 or −2 kg/s limited to J. Both signs yield the same absolute errors.

| Method | J, 24 h | J+1, 24 h | J+2 to J+6, 120 h | Coverage of day J then day J+1 |
|---|---:|---:|---:|---:|
| Same hour the previous day, reference retained on R12 | 2 | 2 | 0 | 0/24 then 0/24 |
| Same hour from the previous week | 2 | 0 | 0 | 0/24 then 24/24 |
| Calendar D03 with residuals | 0.4583 | 0.4583 | 0 | 18/24 then 18/24 |
| Variant | 0.25 | 0.25 | 0 | 21/24 then 21/24 |

For the increase, the variant bias-forecast minus measurement-equals −0.25 kg/s on day J and +0.25 kg/s on day J+1. The sign reverses for the decrease. The first delayed measurement arrives at 02 h. At 03 h, two of the last three deviations change level, shifting the median. The same inertia persists during the return. The width of the intervals is zero on this deterministic signal. An 87.5% coverage at both transitions remains below the 90% target. Tracking stops before any potential echo at day J+7.

## Limits maintained in the tests

- **+2 kg/s peak from midnight to 03 h.** On day J, the variant misses the first three hours and overestimates the following three. Its MAE reaches 0.50 kg/s compared to 0.25 kg/s for the calendar. The zero bias masks these two errors. Both methods recover a zero MAE on day J+1 and for the following five days.
- **Receipt 24 hours after the end of the civil day.** For a rise limited to day J, no shock measurement arrives before day J+2. Both the variant and the calendar miss the full 24 hours of day J, with a MAE of 2 kg/s, then recover a zero MAE on day J+1. From day J+2 to day J+6, the variant has a zero MAE and the calendar has a MAE of 0.40 kg/s. The previous day’s reference has no comparable target at this delay.
- **Causality.** A J measurement is delayed beyond 03 h. Remove all unavailable measurements or modify their values and reverse the order of the lines, leaving the complete prefix up to and including 03 h unchanged, including bounds and timestamps. A separate test with a short window verifies the rank of the radius on already corrected errors.

## Light reproduction

Starting from the project root, run the eight tests and display metrics by window. The series are generated in memory. No ODRÉ files or selection settings are read.

```sh
python3 -B -m unittest discover -s scripts/forecast-d03 -p test_variation.py
PYTHONPATH=scripts/forecast-d03 python3 -B - <<'PY'
from test_variation import compare, series
for case in [(2,), (-2,), (2, 3), (2, 24, "sensitivity")]:
    print(case, compare(series(*case)))
PY
```
