# R12 D03 · Forecast during reception interruptions

The calculation targets the aggregated consumption of a one-hour slot starting at emission. Values are expressed in MWh PCS at 0 °C. This test examines a backup that learns from interrupted reception exercises, then activates based on the age of the last measurement and its reception. It restarts the three fixed references: D03, the December 2022 line rollback, and the forecast45 backup. [Registry R12](../plans/plan-implementation-simone.md#register-of-23-use-cases) · [D03](forecast-d03/README.md) · [Forecast42](prevoir42.md) · [Forecast45](prevoir45.md)

## Frozen protocol

The [campaign plan](../../scripts/forecast-d03/prevoir46/plan.json) defines dates, backup parameters, and fingerprints of the three exports prior to the first calculation on the reserve. The campaign uses the already archived ODRÉ projections from 2021 and 2022. The reader maintains its rules on definitive lines, total integrity, and ambiguity at hour changes. The seven aggregates cover the two national transport operators, four regional series, and the central plants. National and regional aggregates overlap. [National Distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/) · [Regional Distribution](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) · [Central Plants](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/)

- The initial guess starts in September 2021. January and February 2022, already evaluated by forecast45, are used to select the fixed reference prior to the cutoff at midnight on March 1st in Paris. References covering at least 95% of received targets at the cutoff are compared on their common targets. The peak threshold for each series is the 95th percentile of 2021 values received at that cutoff.
- The reserve covers the 1,463 UTC slots of the civil months of March and April 2022 in Paris. The transition to daylight saving time removes one slot. The days of Easter Sunday and Monday, April 17 and 18, form the atypical cohort days. This reserve is disjoint from previously published campaigns, including January and February 2022, December 2022, 2025, and 2026.
- The reception regimes occur two hours after the start of the slot or 24 hours after the end of the public line. Each is replayed in presence and absence of two permanent suppressions, from 12 hours starting on 16 March at 04 hours UTC and from 72 hours starting on 20 April at 04 hours UTC. The targets of the suppressed slots remain evaluable in the log. Each loss and the 48 hours following are also evaluated.
- The series and scenario criteria adopt [D03-42](../../scripts/forecast-d03/prevoir42/plan.json). They require 95 % of targets on the grid and 95 % of pairs with the reference among these targets, at least 20 pairs at peak, a total MAE strictly below, no peak increase, on atypical days or during losses, and at least 85 % coverage over at least 95 % of the targets. The verdicts use values before rounding.

## Backup in case of delay

The published forecast comes from forecast45 as long as the latest available measurement is no more than four hours old or its reception is less than one nominal cadence. This cadence is one hour for hourly reception and 24 hours for deferred reception. The backup then selects the simulated age group closest to the current one. It reuses forecast45 if the comparison of its proposals lacks common data. The age is measured from the start of the last observed slot, and the absence of forecast45 beyond seven days continues to apply.

Every hour, a masked exercise hides measurements whose slot is more recent than the fictitious cut-off. The target age progresses through 12, 36, 60, 84, 120, and 156 hours according to the ordinal day and UTC hour. An exercise requires a measurement at the fictitious cut-off already received during emission. Available proposals include persistence, the same civil hour from one week prior, the median profile by day type, and this recalibrated profile. The profile examines up to 42 days and uses at most twelve donors. For weekends and fixed holidays defined by the D03 engine, it extends the search to other non-working days if the exact day type provides fewer than three donors. The recalibrated profile applies to each donor the median of level deviations calculated on the slot of the last measurement in the exercise and the seven preceding ones, with at least four pairs. The weight of this correction has a half-life of 48 hours. Repeated civil hours remain excluded as seasonal anchors.

The comparison of proposals uses absolute errors against common targets from the last 28 days' exercises, within the current age group and after target reception. It requires two proposals and at least 48 common errors. The weighted average of proposals uses the square of the ratio between the smallest error and the method's error. In the case of a zero error, only proposals with zero error are counted. The interval is centered on the published level. Its radius uses the maximum between the radius of forecast45 and the empirical 90% interval from exercises in this group, among those available. The lower bound is set to zero. Targets removed from the reception flow neither contribute to weighting nor to calibration. The rule constitutes a robustness test against simulated remote measurements. Coverage is measured on actually evaluated hours.

## Reading of scores

The three backup methods are compared against each reference on the intersection of targets where the four methods emit. The journal also preserves the support of each pair, the intersection of the three backups only, and the strict intersection of the six methods. In delayed reception, the strict prior day may be missing. An empty intersection has no scores. A series may lose support from the selected reference when a seasonal anchor is among the removed measurements.

Scores include the mean absolute error (MAE), bias, observed coverage, mean width, and Winkler interval score. Mutation and removal tests compare points, bounds, received data, and modes up to April 11. They reconstruct the history from received measurements and either modify or delete all those arriving after the cut-off. A re-read recalculates metrics and verdicts from the journal, verifies sources, and aligns each emission, target, and reception with its grid.

## Results

**The fallback passes one case out of 28 and fails the overall criterion.** The only accepted case is Grand Est with delayed reception and no losses, as with the two previous fallbacks on this holdout. Each of the three fallbacks produces a point for every one of the 40 964 forecast issues in the holdout. The reader excludes the 23 hours affected by the clock change in each series. This leaves 1 440 targets per case. Across the holdout, the fallback reduces MAE relative to the selected reference in all 28 cases, relative to repli 42 in all 28 cases, and relative to prévoir45 in 15 cases, each on the corresponding common set of targets.

**During the 84 hours of loss, the MAE decreases compared to forecast45 in eight out of fourteen cases, compared to rollback 42 in eleven cases, and compared to the selected reference in seven cases.** Compared to forecast45, the MAE decreases in one out of fourteen cases during a 12-hour loss, remains unchanged in seven cases, and increases in six cases. For a 72-hour loss, it decreases in eight out of fourteen cases. During the 48-hour recovery phase, it decreases in eleven out of fourteen cases. During losses, the MAE of forecast46 decreases compared to persistence in all fourteen cases and compared to the previous week in six cases. It decreases compared to the previous day in two of the seven paired hourly cases. No forecast is issued for the previous day in deferred reception.

The MAEs below concern the selected reference and the three backups on their common targets during losses. For comparisons between backups only, 84 targets are available in each case.

| Series | Reception | Selected reference | Pairs | MAE reference | Rollback 42 | Backup 45 | Backup 46 |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| Distribution outside Teréga | Time slot | Previous day | 36 | 806.3 | 806.3 | 1 629.2 | 2 305.1 |
| Distribution outside Teréga | Deferred | Persistence | 84 | 6 662.1 | 5 423.8 | 5 247.4 | 5 355.7 |
| Distribution in Teréga | Time slot | Previous day | 36 | 383.4 | 505.5 | 422.2 | 411.9 |
| Distribution in Teréga | Deferred | Week | 84 | 667.6 | 749.9 | 652.4 | 679.4 |
| Île-de-France | Time slot | Previous day | 36 | 258.0 | 352.4 | 530.8 | 623.8 |
| Île-de-France | Deferred | Week | 84 | 837.4 | 1 049.8 | 1 005.7 | 984.3 |
| Occitanie | Time slot | Persistence | 84 | 388.7 | 377.9 | 245.5 | 226.3 |
| Occitanie | Deferred | Persistence | 84 | 427.6 | 453.3 | 400.5 | 401.3 |
| Brittany | Time slot | Persistence | 84 | 351.1 | 239.8 | 203.5 | 148.9 |
| Brittany | Deferred | Week | 84 | 141.6 | 378.5 | 300.4 | 274.3 |
| Grand Est | Time slot | Previous day | 36 | 214.2 | 214.2 | 445.5 | 498.9 |
| Grand Est | Deferred | Week | 84 | 651.9 | 738.4 | 664.5 | 606.2 |
| Power plants | Time slot | Persistence | 84 | 2 753.6 | 2 836.6 | 2 065.4 | 1 798.9 |
| Power plants | Deferred | Persistence | 84 | 2 301.8 | 1 880.5 | 2 029.4 | 1 923.1 |

The 21 hourly activations and 23 deferred activations, in scenarios without simulated suppressions, follow the excluded measures during the transition to summer time. In the presence of suppressions, the backup activates for 76 out of 84 hours of loss per series in hourly mode. In deferred mode, it activates for 24 hours for the six distribution networks, and six hours for the central stations. The switch depends on the expected cadence and the number of common errors available.

The coverage on the 84 targets increases from 47.6–100 % with forecast45 to 88.1–100 % with forecast46. The average width of the interval increases in thirteen out of fourteen cases, reaching four times the previous width in Occitanie with hourly reception. The Winkler score decreases in four out of fourteen cases. Across the entire reserve, the coverage of forecast46 extends from 86.0 to 92.2 %, and each target receives an interval. Rejections originate from peak support in twenty cases, from atypical day errors in eighteen, from paired support in eight, from loss errors in seven, and from peak errors in four. These errors overlap. When the selected reference is seasonal and measurements are removed during the test, the support increases to 1 332 pairs out of 1 440, i.e. 92.5 %.

The 28 causal benchmarks retain their 1,080 emissions each, with between 6,265 and 6,384 late measurements mutated or removed. Each benchmark contains at least 21 activations. The audit re-reads 80,612 emissions within the selected period and recalculates scores for 187,412 targets, accounting for cohort overlaps and intersections. Under two shared CPUs, the 95th percentile of the prévoir46 calculation-inclusive of prévoir45-rises from 0.347 to 0.814 ms per case. The maximum observed duration is 32.28 ms.

| Piece | SHA-256 |
| --- | --- |
| Ice freeze manifest | `3890c34b007784e8608ef9f7a14aad3a0f6702658a7ab61249d600e385c0d357` |
| Compressed journal | `c129f1e56e5ccfd2d9ac9d204ccaa8e52e9db13e7c876e0794a41df2d75e6811` |
| Scores from the first campaign | `60e96f19a03719838c9d93fd9e7a397ff1dddebb0e22ddb59d7e5f15962ae43a` |
| Journal audit | `250783e74ea6de0bf63d808a84115f410ced38fc81230cb4fa396a6cbb19daf6` |

## Reproduction

Use Python 3.11 or higher and IANA time zone data. The [2021 and 2022 ODRÉ acceptance test](prevoir42.md#december-2022-results) describes the download of the three archives and regional projection. The three projection fingerprints are fixed in `plan.json`. Published files may be revised. To reproduce the proof identically, use the projection corresponding to the fingerprints.

From the repository root, define `SOURCES` with the absolute path of the projection and `SORTIE` with the absolute path of a new directory. Execute with the [shared CPU budget](cpu-budget.md). The documented replay here uses Docker under a two-CPU quota with no affinity imposed.

```sh
set -eu
S=scripts/forecast-d03/prevoir46
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli46.py" evaluate "$SOURCES" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli46.py" audit "$SOURCES" "$SORTIE"
```

The `1` code indicates a scientific rejection and retains the log and scores. The `2` code indicates a contract or reading error. In `scores.json` and `robuste`, the candidate is identified in the evaluation functions D03. The log identifies the candidate via `secours46`. The replay minutes and emission latencies vary across executions. The model latency with prévoir45 excludes loading, common ingestion, comparisons, and proof writing.

The CSV from [prévoir42](prevoir42.md#issue-a-forecast) enables unit-level forecasting. The `secours46` field specifies bounds, mode, and temporal origin. The `--reception` option sets the nominal cadence based on the source.

```sh
python3 -B scripts/forecast-d03/prevoir46/cli46.py predict mesures.csv \
  --issue 2022-04-21T10:00:00Z --reception horaire
```

Receipts are simulated from definitive values. The scope remains that of aggregates, at a one-hour horizon. Real receipts, delivery-point data, and emission meteorological forecasts remain necessary to extend the evaluation.
