> English translation. [Original evidence file](protocole26.md) preserved verbatim.

# D03 · Independent evaluation of forecast intervals from January to October 2026

## Pre-freeze

This experiment completes the [historical campaign](README.md). The [2026 plan](plan26.json), the computation and reading programs, the tests, and historical dependencies are listed in the [freezing manifest](freeze26.sha256). The protocol is defined prior to consulting the 2026 exports or statistics on their targets. Development tests use only synthetic series. The 2025 figures motivated the choice of a correction, without selection on the new period. Any modification after the opening of exports requires preserving the initial verdict and distinguishing the subsequent exploratory analysis.

The test does not alter any default behavior. The point model, emission schedule, comparison points, and rejection rules remain fixed. The correction is identical across the ten series-scenario pairs. Each pair has its own learning state. A deficiency in a single pair prevents qualifying the correction for the entire set.

## Sample, clocks, and observations

The grid contains 7 296 start times of slots, from the 1th January 2026 inclusive to the 1th November 2026 exclusive, at midnight Europe/Paris. Each prediction pertains to the hour slot beginning at broadcast time. The progression advances in UTC. The days of 29 March and 25 October include 23 and 25 broadcasts. The two local hours of 02 h in October have distinct UTC instants.

The [three exports 2023 to 2025](sources.json) remain unchanged and retain their SHA-256. The last day of gas distribution starts on 31 December 2025 at 06 h. Its six final hours are targets of the new period. They are neither used to select constants nor to initialize a forecast prior to their reception. The last day of October 2026 is verified as a source line. Its six final civil hours, located in November, are excluded from evaluation and calibration.

The three new exports inherit the names and ODRÉ identifiers from the historical campaign, filtered by the line date filter `date >= date'2026-01-01' and date < date'2026-11-01'`. The files are stored outside the repository, in a separate directory. Their fingerprint is recorded before processing. Historical computation reads prior lines according to D03 conventions. The [new observation reader](../../../scripts/forecast-d03/protocol26.py) applies the following rules.

* Only the `Définitif` lines are acceptable. A provisional value never replaces a missing value. Duplicate components, extraction dates outside the period, invalid hours, negative or infinite values, and daily totals inconsistent across complete lines result in rejection of the proof. Historical tolerance on totals is set at either 0.5% or 1 MWh, whichever is greater.
* National and regional distribution starts at 06 h, while power plants start at 00 h. Lines crossing the missing or repeated hour without identification of the time shift are excluded, as in D03. The affected gas days begin on 28 March and 24 October. For power plants, the affected lines begin on 29 March and 25 October.
* For an incomplete new line, only an hour in which all definitive components of the series are available may be retained. Partial regional sums are not accepted. A missing hour does not retroactively remove previously usable hours from this line. This rule differs from the complete line removal in historical processing, which is preserved unchanged for legacy files. Both time intervals always use the same observations.
* The five series are national distribution (NaTran), regional distribution (Teréga), distribution in Île-de-France, distribution in Occitanie, and power plant distribution (NaTran). The first four follow the calendar with the most recent correction. Power plant data retains persistence. These selections are those of the 2024 primary selection. The sensitivity scenario, lacking a common historical comparison across the four methods, also adopts these choices.
* In `main`, a value enters at the end of the time slot plus one hour. In `sensitivity`, it enters at the end of the 24-hour line plus 24 hours. Receipt at the exact emission instant is accepted. Simultaneous arrivals are processed in increasing order of measured time. The final target may be received after October for score calculation.

Delays are simulated on definitive files. Publication times and versions prior to a revision are not available. Thus, the test evaluates a historical scenario conditioned by these assumptions, without proving actual operational performance.

## Fixed calculation

The [calculation](../../../scripts/forecast-d03/evaluate26.py) follows the time sequence of [D03](../../../scripts/forecast-d03/forecast.py) from 1 January 2023. The settings for the forecast point are those of the [historical plan](evaluation-plan.json). The peak threshold is the empirical 95th percentile of the 2024 targets received by midnight at the start of 2025 in the scenario under study. The rank is rounded up to the nearest integer. Any value at or above the threshold is a peak. Peak labels are excluded when issuing forecasts.

The two intervals are centered before truncation on the same point `f`. For a radius `r`, the inclusive bounds are `max(0, f − r)` and `f + r`. The historical reference uses absolute errors already received whose target time falls within the last 60 days of 24 hours, including the lower limit. The radius is the rank `ceil(0,90 × (n + 1))` among the `n` sorted errors, with at least 48 errors.

The alternative aims to distinguish a recent change in dispersion from a local time effect. Extremely large errors in a single hour should not alone determine the scale. Starting from January 1, 2025, it applies the following operations in sequence.

1. Upon each reception, retrieve the point forecast issued for the measured hour. Add its absolute error to the raw windows. If a scale had been produced at this emission, record the absolute error divided by the stored scale. Future values never allow recalculation of an old scale.
2. If a corrected interval had been issued, increase the level by 18 base points after a breach or decrease it by 2 base points after a success. Cap the level after each reception between 8,000 and 9,700 base points. The initial level is set at 9,000. The average shift is zero at 90% success outside saturation. Small increments limit the impact of grouped arrivals. The level and windows remain continuous across the transition into 2026.
3. Compute the empirical third quartile of raw errors over 60 days, on the 7 most recent days, and in the 6 civil hours blocks during the 60 most recent days. The blocks start at 00, 06, 12, and 18 h. The rank is `ceil(0,75 × n)`. A total of 48 errors are required for the global quartile. For a smaller sub-window, recompute the global quartile. The scale combines the global, recent, and block quartiles with respective weights of 25 %, 50 %, and 25 %. These weights assign half the influence to the most recent week while preserving a longer-term reference. A floor of 1 MWh prevents division by zero during periods of low activity.
4. If at least 48 normalized errors are received within the 60-day window, multiply the current scale by their rank `ceil(niveau × (n + 1) / 10 000)`. Otherwise, if the point is missing, abstain for the corrected interval. The level limits ensure a valid rank from 48 errors onward.

The adaptation uses only the received information. It provides no guarantee of theoretical coverage under temporal dependence, operating mode changes, or observation revisions.

## Measurements and decision

The report provides emissions, available targets, points, available intervals for each type and evaluable pairs. It separately presents results for the period, peak periods, and incomplete civil days. A day is incomplete if the number of targets is below its 23, 24, or 25 real hours. A day with no target remains in the emission denominator. The JSON indicates missing hours by date. The bias is the mean of forecasts minus published values. The MAE is the mean of absolute errors. These two metrics apply to all available point-target pairs. Interval metrics apply to their intersection with the two available intervals.

Coverage is the proportion of observations falling within the bounds. Width is the mean of `U − L`. The Winkler score at 90% is the mean of `U − L + 20 × max(L − y, y − U, 0)`. Penalty equals twice the inverse of the desired 10% exceedance probability. A low score is preferred. MAE, bias, width, and score are in MWh PCS at 0 °C per time slot. A measure with no observations remains undefined.

Each series in each scenario must simultaneously satisfy the following conditions on values before rounding.

| Criterion | Mandatory condition |
|---|---|
| Comparability | All time-labeled hours are paired, at least 6,567 out of 7,296 and at least 100 points |
| Corrected coverage | Between 89% and 91% inclusive |
| Distance to 90% | At most the reference case value increased by 0.25 percentage points |
| Average width | At most 105% of the reference case |
| Winkler average | Strictly below the reference case and at most 99.5% of that value |
| Points | At least 85% coverage and Winkler score at most equal to the reference case |

The width ceiling and the mandatory improvement of the score prevent an arbitrary widening from being declared better. These acceptance thresholds are benchmark-defined choices made in advance. They do not constitute a significance test. There is neither weighted aggregation of series nor scenario compensation.

## Independent reproduction and check

Starting from the root of the deposit, define `HIST` for the three previous files, `NEW` for the three new files, and `PROOF` for a dedicated external directory that is still absent. Use Python 3.11 or higher with Europe/Paris time zone rules. Also verify the manifest freeze fingerprint against the independently preserved one prior to acquisition.

```sh
set -eu
S=scripts/forecast-d03
D=docs/testing/forecast-d03
sha256sum -c "$D/freeze26.sha256"
taskset -c 0 python3 -B -m unittest discover -s "$S" -p test_forecast26.py
mkdir "$PROOF"
(cd "$NEW" && sha256sum distribution.csv regional.csv centrales.csv) > "$PROOF/new26.sha256"
taskset -c 0 python3 -B "$S/evaluate26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run"
taskset -c 0 python3 -B "$S/audit26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run" > "$PROOF/rapport26.md"
```

The calculation writes `predictions26.csv.gz` and `scores26.json` into the new external directory. The [independent reader](../../../scripts/forecast-d03/audit26.py) shares file control and observation import with the calculation. It re-implements delays, point-in-time forecasts, windows, quantiles, level evolution, metrics, and criteria. It directly reconstructs the calendar data and sorts the acceptable errors into nine categories. It verifies each expected line, the 72,960 emissions, reception dates, fingerprints, and JSON content before producing the tables. The [synthetic tests](../../../scripts/forecast-d03/test_forecast26.py) cover among other aspects future corrections, delays, absences, provisional lines, daylight saving time transitions, and a falsified bound.

A reader exit code of 0 indicates a consistent proof and ten accepted pairs. A code of 1 retains the tables and signals at least one rejection. A code of 2 signals an invalid proof. A calculation failure or an incomplete proof precludes any positive conclusion. Keep files, logs, and statuses outside the repository, without importing CSVs into Git.
