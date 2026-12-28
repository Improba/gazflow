# R12 D03 · Trigger of realignment due to reception delay

[Forecast 47](prevoir47.md) improves forecast accuracy for removed time slots in simulation. An operational emitter knows the time and reception times, but is unaware of the exact start of a removal and future targets. Forecast 47b tests the triggering of the same realignment based solely on the nominal cadence. This pre-recorded test, following Forecast 47, uses a subsequent and disjointed reserve. [Log R12](../plans/plan-implementation-simone.md#register-of-23-use-cases)

## Rule and chronology

At each emission, the engine identifies the most recent time slot among the measurements already received. It publishes the output of Forecast 47 if the last useful reception dates back at least to the nominal cadence, one hour within the scheduled scenario, and 24 hours within the deferred scenario. Otherwise, it publishes the output of Forecast 46. Forecast 47 maintains its calibration in parallel, using the same providers, parameters, age groups, and intervals. Its rule of an age exceeding four hours remains applicable when realignment is triggered. The seven-day abstention threshold continues to apply.

This decision does not include the dates of loss nor the arrival time of a future measurement. The ODRÉ reader rejects final lines upon duplication. Concatenation requires strictly increasing time slots, and the engine rejects duplicated observations before its first emission. The reception index is consulted to retrieve the last revealed time slot already identified by causal replay. The contract covers a single definitive measurement per time slot. Successive corrections would require a version history accessible at each emission.

Delay becomes observable at the first due date without any useful reception. In deferred mode, a simulated loss may begin while an earlier lot remains the last expected lot. A partial lot may also mask missing time slots. A cadence break may follow the exclusion of a line at the time of winter hour change. The log distinguishes missed due date, actually published realignment, and membership in a loss time slot, known at measurement annotation.

## Frozen protocol

The [campaign plan](../../scripts/forecast-d03/prevoir47b/plan.json) specifies the dates, sampling intervals and rule. It freezes the code, policy, sources and D03-42 criteria before scoring. The candidate uses the same 2021–2022 and 2023–2025 exports as [Forecast 47](prevoir47.md#frozen-protocol). The holdout set covers October to December 2023, outside the scoring windows of the published campaigns. D03 previously used this period for initialization and a spot check of alignment. [D03 datasets and protocol](forecast-d03/README.md#datasets-and-protocol-fixed) · [D03-42 criteria](../../scripts/forecast-d03/prevoir42/plan.json)

- The initialisation starts in June 2023. August and September are used for reference selection, among persistence, the same civil time the day before, and the same civil time one week prior. Only targets received at the first minute of October in Paris are counted, and eligible references are compared based on their common targets. The annual peak threshold remains the 95th percentile of 2022 values received at cut-off, calculated by series and scenario. November 11 and December 25 form the atypical cohort.
- Four scenarios intersect the two usual time periods with the presence or absence of two permanent suppressions, of 12 h from 15 November to 04 h UTC and of 72 h from 13 December to 04 h UTC UTC. Seven aggregates are evaluated, with overlaps between national and regional distributions. The targets of the suppressed time slots remain assessable in the log.
- The unchanged criteria compare each method against the selected reference. They require 95% of targets on the grid and 95% of pairs among the targets, at least 20 pairs at peak, a total mean absolute error (MAE) strictly below, no peak increase, during atypical days or outages, and at least 85% coverage with an interval over at least 95% of the targets.
- The comparisons between backups use common targets, during outages, outside, and during the 48-hour restart period. Each reference case reruns a 14-day prefix until midnight on December 15 in Paris, with a mutation and a withdrawal of received measurements later. It verifies equality of points, bounds, temporal origin, and triggering. The audit reconstructs receptions, triggering, and scores from the log.

## Results

**Delay-based triggering fails the overall criterion.** Four cases out of 28 meet all criteria, compared with two for Forecast 45, three for Forecast 46 and five for Forecast 47 on the same holdout set. The four successes cover Brittany and Grand Est with hourly delivery, with and without deletions. Reasons for rejection overlap, with 19 coverage failures on the holdout set, 16 cases with insufficient peak samples, two increases in error on atypical days and one during data losses. Depending on the series, only 16 to 45 peaks are paired. Four distribution series have fewer than 20 pairs in all four scenarios. This holdout set cannot establish reliability at peak demand.

**During the 84-hour outage, MAE decreases in one out of 14 cases compared to Forecast 46 and in three cases compared to Forecast 45.** Compared to Forecast 47, triggering improves five cases and degrades two, all deferred. The seven hourly cases exactly reproduce the points of Forecast 47 during outages. The four backup cases share the 84 common targets in each scenario. MAE is expressed in MWh PCS at 0 °C.

| Series | Reception | MAE Forecast 45 | Forecast 46 | Forecast 47 | Forecast 47b |
| --- | --- | ---: | ---: | ---: | ---: |
| Distribution outside Teréga | Time slot | 1 877.4 | 1 151.5 | 4 873.3 | 4 873.3 |
| Distribution in Teréga | Time slot | 380.7 | 295.7 | 491.2 | 491.2 |
| Île-de-France | Time slot | 408.9 | 274.4 | 1 379.1 | 1 379.1 |
| Occitanie | Time slot | 254.0 | 198.7 | 312.8 | 312.8 |
| Brittany | Time slot | 122.2 | 92.6 | 147.5 | 147.5 |
| Grand Est | Time slot | 438.7 | 374.2 | 478.1 | 478.1 |
| Power plants | Time slot | 1 502.6 | 1 833.1 | 2 119.8 | 2 119.8 |
| Distribution outside Teréga | Deferred | 2 405.5 | 1 930.6 | 4 850.2 | 2 902.5 |
| Distribution in Teréga | Deferred | 400.1 | 416.2 | 551.7 | 463.0 |
| Île-de-France | Deferred | 561.9 | 478.2 | 1 402.7 | 828.3 |
| Occitanie | Deferred | 268.6 | 282.6 | 353.1 | 304.6 |
| Brittany | Deferred | 145.5 | 113.7 | 156.3 | 115.2 |
| Grand Est | Deferred | 516.2 | 406.3 | 466.1 | 487.9 |
| Power plants | Deferred | 2 008.2 | 1 985.2 | 1 773.4 | 1 959.6 |

In hourly reception, retuning is activated during 76 of 84 hours of pressure drop per series. In deferred mode, it is not activated during any of the 12 hours of the first pressure drop. During the second, it is activated during 23 hours per distribution and five hours for central plants. In the absence of suppressions, the switch to winter time triggers 23 activations per series in hourly mode and 25 in deferred mode.

Outside the 84 hours of loss, the MAE decreases compared to Forecast 46 in 23 out of 28 cases, with improvements of up to 2.8 % and an increase of up to 2.0 %. Compared to Forecast 45, it decreases in 24 cases, remains unchanged in one, and increases in three. Compared to Forecast 47, it decreases in five cases, remains unchanged in fourteen, and increases in nine. During the 48 hours of restart, the MAE decreases in 12 of 14 cases compared to Forecast 46. The coverage of the Forecast 47b intervals extends from 78.5 to 90.2 % across the entire reserve and from 89.3 to 100 % during losses. The benefit of Forecast 47 during January to March losses is not reproduced during October to December losses, with or without delayed triggering.

The reserve includes 61,852 emissions, with 2,184 targets available per case across 2,209 time slots. The audit checks 102,844 emissions, including selected ones, of which 1,568 are retuning events. The 28 pre-recorded benchmarks recover the same 337 emissions per case, with 379 to 450 measurements removed or relocated. Their 280 activations occur within the seven hourly benchmarks with suppressions. The prefix stops before the missed deadline in deferred reception. Two additional deferred benchmarks with suppressions, terminated on December 17, each reproduce 337 emissions with 379 subsequent measurements removed or relocated. They include 43 activations for distribution outside Teréga and 25 for central plants. A dedicated test confirms the rejection of a subsequent revision on an identical time slot.

| Piece | SHA-256 |
| --- | --- |
| Ice freeze manifest | `35dc1435e296f08ee4081ee803442bf31b5fb3de3055ca277e8d5fdef17698a9` |
| Compressed journal | `3acb4788e0cd935e3e62d1ff1140271c145bc56cdb0f7217412a196a466d6c8d` |
| Scores | `250c25ff8d20e64793db5c6d1ad82ce7d76d01c64771cf8b29ab09843afc71a2` |
| Journal audit | `a9b7389076a6c3471a5e864b97e3fae2f298d7a1a8050df5426d783f3b084814` |

## Reproduction

Use Python 3.11 or higher and IANA time zone data. Obtain the two verified ODRÉ projections according to [Prevoir 47](prevoir47.md#reproduction). Define `HISTO` and `RECENT` with their absolute paths, and `SORTIE` with the absolute path of a new directory. Execute from the root of the repository under the [shared CPU budget](cpu-budget.md). The campaign uses Docker under a two-CPU quota with no affinity constraints.

```sh
set -eu
S=scripts/forecast-d03/prevoir47b
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli47b.py" evaluate "$HISTO" "$RECENT" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli47b.py" audit "$HISTO" "$RECENT" "$SORTIE"
```

The code `1` indicates a scientific rejection and retains the log and scores. The code `2` signals a contract or reading error. In `scores.json`, `robuste` designates the policy triggered by the delay. In the log, it appears under `secours47b`, with `reception_utile_utc` and `retard_detecte`.
