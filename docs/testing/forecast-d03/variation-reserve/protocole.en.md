> English translation. [Original evidence file](protocole.md) preserved verbatim.

# D03 · Independent hourly forecast comparison

The comparison focuses on synthetic demand in kg/s. It contrasts the candidate variation against the persistence D03, which reproduces the previous day's profile at the same civil time. Emission at the start of the period covers the following hour. The evaluation week begins at midnight on 3 February 2025 in Europe/Paris. It spans 168 hours after 70 days of historical data, without any change in civil time.

The reserved corpus covers level increases and decreases, with and without return, progressive variations, three brief disturbances, and three reference cases with no level change. Background profiles cover a daily cycle, a cycle with a weekday–weekend difference, and a cycle with both intra- and inter-daily variations. The developer receives only the call contract. Parameters and seeds remain in `reserve.json` until opening. After opening, this reserve is consumed.

Each case runs once per mode. Mode R12 makes the measurement available at the start of the period plus two hours. The variable mode distributes receptions between two and seven hours, with possible out-of-order receptions. A reception at emission time is included. The program compares forecasts and emitted intervals based on recalculated prefixes after removing all observations still unavailable at the last emission. The prefixes cover the day before the reserve, on both sides of the reception of the first measurements during transitions, and at the end. It also checks the dates of receptions claimed by the candidate at each emission.

Peaks are the flow rates reaching the empirical percentile 95 % of the flow rates from the 14 days preceding the reserve and available at the first emission. The threshold is set by case and mode, rounded up to the next integer. The notation uses the same emission intervals for both methods. It publishes the expected and matched volumes, the mean absolute error, the bias, the maximum absolute error, the signed volume error, and the sum of hourly absolute errors, as well as the actual volume, the observed coverage, and the mean width of intervals. Volumes multiply the sum of errors in kg/s by 3 600 s. Tables cover seven days, each day, the peaks, the first 24 hours of the change, and the first 24 hours of the return, when they exist in the reserve. The interval remains descriptive.

All criteria apply separately to both modes. They were set prior to the test. All weekly emissions must be matched. All causality checks must pass.

- For abrupt level changes, with and without return, require at least a 10% improvement in MAE for each of the three aggregates per time slot over seven days, including peak periods and the first 24 hours of the change.
- For each case, allow at most 0.05 kg/s increase in MAE over seven days and 0.10 kg/s at peak periods, if applicable. Allow at most 30,240 kg increase in the absolute value of volume error over seven days, equivalent to an absolute bias increase of 0.05 kg/s.
- For each reference case day, allow at most 0.05 kg/s increase in MAE. For each 24-hour window following a return, allow at most 0.10 kg/s increase.

Absolute margins retain interpretability when the reference is exact. The numerical comparison tolerance is 10⁻¹⁰ in the unit of the criterion. The synthetic verdict concerns the families constructed and their time limits. Extrapolation to operational series requires a separate evaluation on their actual reception dates.

## Replay

Python 3.11 or later and the system’s IANA time zone data are sufficient. The corpus, the program, the settings, and this note are verified by SHA-256 before and after computation. Before launching the only exploratory test permitted, verify the fingerprint of `gel.sha256` communicated to the responsible party and wait for their approval. Publish the full report, including failures. Any subsequent adjustment requires a new reserve.

From the `work/reserve31` directory, with the two frozen revisions:

```sh
python3 -B evaluate.py \
  --candidate ../demande31/scripts/forecast-d03/variation.py \
  --baseline ../prod30/scripts/forecast-d03/forecast.py \
  --output resultats.json
```
