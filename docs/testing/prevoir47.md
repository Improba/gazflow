# R12 D03 · Retuning on the last day of received measurements

The forecast covers the aggregated consumption of a one-hour slot starting at emission, in MWh PCS at 0 °C. This test compares a retuning on the last 24 hours of measured data against references D03 and previous backups. The candidate retains the output of Forecast 46 as long as the measurement is no older than four hours. [Register R12](../plans/plan-implementation-simone.md#register-of-23-use-cases) · [D03](forecast-d03/README.md) · [Forecast 46](prevoir46.md)

## Frozen protocol

The [campaign plan](../../scripts/forecast-d03/prevoir47/plan.json) defines dates, parameters, inherited thresholds from D03-42, and projection fingerprints. The freeze includes the code, readers, references, and raw exports from 2023 to 2025. Values are definitive and receipts are simulated as in previous tests. The seven aggregates cover the two national transport operators, four regional series, and the power plants. National and regional distributions overlap. [Plan D03-42](../../scripts/forecast-d03/prevoir42/plan.json) · [Sources ODRÉ](forecast-d03/sources.json)

- The initialisation starts in September 2022. November and December 2022 are used to select the fixed reference prior to the cut-off at midnight on 1 January 2023, Paris time. These months correspond to the selection or annotation of the D03-42 rollback. Only targets received at the cut-off are considered. References covering at least 95% of these targets are compared based on their common targets. The peak threshold is the 95th percentile of 2022 measurements received at the cut-off, calculated by series and scenario. [D03-42 Test in December 2022](prevoir42.md#december-2022-results)
- The reserve covers the 2,159 UTC time slots from January to March 2023 in Paris. The transition to daylight saving time removes one time slot. January 1st and 2nd form the cohort of atypical days. These months are distinct from the time windows annotated by D03 campaigns on ODRÉ. They originate from the 2023–2025 export used to initialize D03 and to calibrate regional hours in 2023. The candidate parameters were fixed without error calculation for January to March 2023. [Initialization of D03 and alignment control](forecast-d03/README.md#datasets-and-protocol-fixed)
- Reception is simulated two hours after the start of the slot or 24 h after the end of the public line. Each operating mode is replayed with and without two permanent suppressions, from 12 h starting on 18 January to 04 h UTC and from 72 h starting on 15 March to 04 h UTC. The targets of the suppressed slots remain evaluable in the log. The 48 h following each loss are evaluated separately.
- Series and scenario criteria follow D03-42. They require 95% of targets on the grid and 95% of pairs with the reference among these targets, at least 20 peak pairs, a total mean absolute error (MAE) strictly below a threshold, no increase in MAE at peak times, during atypical days or during losses, and at least 85% coverage with an interval covering at least 95% of targets. The verdicts use values before rounding.

## Causal calculation

For a measurement older than four hours and up to seven days, the candidate searches back up to 42 days, at the same civil hour and for the same type of day. If fewer than three eligible sources are found for a non-working day, it searches among all non-working days. The categories follow the fixed calendar used by D03. Repeated civil hours remain excluded as seasonal anchors.

For each supplier, the realignment compares the 24 hours ending at the last observed time slot with the corresponding shifted hours based on the difference between emission and supplier timestamps. At least twelve pairs must have been received. The median of their differences, expressed in MWh, is added to the supplier's value. The correction weight is set to 1 for up to four hours of age and then decays with a half-life of 72 hours. Each estimate is clamped to zero. The published point is the median of the estimates from the five most recent eligible suppliers, or from three to four if the support period is shorter. Prevoir 46 provides the output when realignment lacks suppliers, during the first four hours of freshness and after expiry.

The interval uses the empirical radius at 90% of the absolute errors already received within the same age group, over the 28 most recent days and with at least 48 errors. The bounds of the groups are 24, 48 and 168 h. These residuals come from emissions that applied the recalibration. When the radius is not computable, the published interval is that of Forecast 46 extended to the point if necessary, provided that an interval of Forecast 46 exists. The lower bound remains non-negative.

The degraded mode indicator includes all emissions whose last measurement is more than four hours old, including nominal delayed receptions. The log also retains emissions where realignment activates, losses, and restarts. Comparisons between backups use common targets of the four backups and preserve intersections via method. Reference cases reconstruct a 45-day prefix up to March 17 by modifying and removing all received measurements after the cut. They compare points, bounds, used receptions, and modes. The audit verifies fingerprints, targets, their reception, freshness, activation conditions, and exported scores.

## Results

**Recalibration reduces MAE during outages in 13 of 14 cases compared with Forecast 46.** All seven hourly cases improve. Among the delayed cases, Grand Est is the only one to worsen (+3.1 %). The same 84 targets are used for all four fallback strategies in each of the 14 cases. Improvements range from 6.1 % to 67.3 %.

**The campaign rejects the full replacement of Forecast 46.** Calibration satisfies all criteria in 11 cases out of 28, versus 14 for Forecast 46, 15 for Forecast 45, and 7 for the rollback 42 on the same reserve. The verdicts cover the seven series and four scenarios. They include peak periods, atypical days, and common support with the selected reference.

| Series | Reception | MAE Forecast 46 | MAE Forecast 47 |
| --- | --- | ---: | ---: |
| Distribution outside Teréga | Time slot | 8 868.0 | 4 411.5 |
| Distribution outside Teréga | Deferred | 9 995.9 | 8 886.7 |
| Distribution in Teréga | Time slot | 873.0 | 285.6 |
| Distribution in Teréga | Deferred | 902.1 | 559.0 |
| Île-de-France | Time slot | 2 342.3 | 1 073.3 |
| Île-de-France | Deferred | 3 097.9 | 2 302.2 |
| Occitanie | Time slot | 406.1 | 181.2 |
| Occitanie | Deferred | 425.6 | 395.5 |
| Brittany | Time slot | 411.1 | 217.6 |
| Brittany | Deferred | 478.6 | 310.8 |
| Grand Est | Time slot | 827.9 | 771.2 |
| Grand Est | Deferred | 1 253.0 | 1 291.2 |
| Power plants | Time slot | 2 380.9 | 1 650.2 |
| Power plants | Deferred | 3 218.3 | 3 021.8 |

For the two losses considered together, calibration also improves the MAE of Forecast 45 and the 42 rollback in 13 out of 14 cases for each comparison. Compared to Forecast 46, the MAE decreases in all 14 cases during the 12-hour loss, in 11 cases during the 72-hour loss, and in all 14 cases over the 48-hour restart period. Across the entire set of 28 cases, the MAE decreases in 14 cases against Forecast 46. It decreases during peaks in 19 cases, remains unchanged in 8 cases, and increases in one case. For atypical days, it decreases in two cases, remains unchanged in 14 cases, and increases in 12 cases.

The candidate issues a point forecast for each of the 60 452 holdout slots. The clock change removes 23 targets per case. Each of the remaining 2 136 targets receives an interval. Coverage on the holdout ranges from 88.0 to 91.9 %. During data loss, coverage by case ranges from 65.5 to 95.2 %, compared with 65.5 to 92.9 % for Forecast 46. The Winkler score decreases in seven of the fourteen cases with data loss. The overlapping reasons for rejection are atypical days (14), paired sample coverage (3), peaks (2), overall MAE (2) and error during data loss (1). All three rejections for paired sample coverage occur when the previous day is selected and hourly readings are dropped. In these cases, 2 028 of the 2 136 targets are paired, or 94.94 %.

The 28 reference cases reproduce the 1,081 emissions of their prefix, with between 307 and 378 late measurements moved or removed. Calibration is active in 21 reference cases. The seven hourly reference cases without suppressions end before the time change. A complementary check on March 28 confirms the equality of 1,080 emissions per series without suppressions, including 21 calibration activations, with 97 late measurements moved or removed in each series. The audit verifies 101,444 emissions, including the selected range, and recalculates metrics on 1,158,865 intersection participations with overlaps. A second replay reproduces identically the 3,623 emissions of the distribution case outside Teréga with suppressions, including the selected range. The 95th percentile of the additional time introduced by calibration ranges from 0.003 to 0.952 ms depending on the case, with a maximum of 4.77 ms. These times exclude the calculation of Forecast 46, ingestion, and logging.

A reception-triggered activation is technically feasible if the source has a known cadence. The emission may detect that a useful reception is missing at its scheduled time. It only learns of the loss dates of the test after the fact. Deferred, the delay may appear one day after the start of the gap, and a partial batch may mask certain missing time slots. A cadence disruption may also indicate a time change or a reader rejection. Therefore, the measured gains on suppression dates are insufficient to validate a selective trigger in operation.

| Piece | SHA-256 |
| --- | --- |
| Ice freeze manifest | `6367c21822122d27b0029aca6e0fc17ea6b7279ba1b48298e5d1314f6464b978` |
| Compressed journal | `55699021a6887b00b7c82e96a1b7d1cba749f59bbbe3824330b57d4d15afdf19` |
| Scores | `d456fcc9bbd8be88bbfa47a0ad2b5754462fa849a409e165919d5a6cfbd6a6d8` |
| Journal audit | `08ac20b8b1e2231256701dd743a76cfad170645038be98830bccbb0aee786eb9` |

## Reproduction

Use Python 3.11 or higher and IANA time zone data. Reconstruct the 2021–2022 projection using the [acceptance test Forecast 42](prevoir42.md#december-2022-results). For the 2023–2025 projection, use the [raw exports from D03](forecast-d03/README.md) and their fingerprint manifest. Place the three lines in format `empreinte  nom-du-fichier` into `source.sha256` alongside the exports. The regional projector retains the operator-region pairs fixed in D03-42. The reader verifies the totals for each preserved line and excludes those crossing a time change and whose columns do not discriminate time shifts.

Starting from the root of the storage, define `HISTO` with the absolute path of the projection 2021–2022, define `BRUT` with the gross exports from 2023 to 2025, and define `RECENT` and `SORTIE` with two distinct absolute paths that do not yet exist. Launch under the [shared CPU budget](cpu-budget.md). The campaign uses Docker with a two-CPU quota without imposed affinity.

```sh
set -eu
S=scripts/forecast-d03/prevoir47
python3 -B scripts/forecast-d03/prevoir42/repli_sources.py "$BRUT" "$RECENT"
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli47.py" evaluate "$HISTO" "$RECENT" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli47.py" audit "$HISTO" "$RECENT" "$SORTIE"
```

The `1` code indicates a scientific rejection and retains the log and scores. The `2` code signals a contract or reading error. In `scores.json` and `robuste`, the candidate is designated. In the log, the same forecast appears under `secours47`. Computation times depend on the machine load.

The [example CSV for Forecast 42](prevoir42.md#issue-a-forecast) enables launching a single-unit forecast with the reception hours of the measurements.

```sh
python3 -B scripts/forecast-d03/prevoir47/cli47.py predict mesures.csv \
  --issue 2022-12-12T10:00:00Z --reception horaire
```

The scope covers aggregates at an hourly horizon. Real reception times, delivery-point data, and available meteorological forecasts at emission remain necessary to extend the evaluation.
