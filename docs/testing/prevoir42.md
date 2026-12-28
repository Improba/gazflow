# R12 D03 · Causal hourly forecast on ODRÉ

**The candidate is rejected in the 28 sequential and scenario comparisons.** In hourly reception, it exceeds both the persistence and the previous day's error on each of the five complete series. Simple references remain preferable on this benchmark.

The test includes the aggregated load for a one-hour period starting at emission. Values are expressed in MWh PCS at 0 °C per time slot. It incorporates the three reference cases from [protocol D03](forecast-d03/README.md) and applies the forecasting criteria from [register R12](../plans/plan-implementation-simone.md#register-of-23-use-cases). The forecast is available via command line.

## Issue a forecast

From the repository root, using Python 3.11 or higher and IANA time zone data:

```sh
python3 -B scripts/forecast-d03/prevoir42/cli.py predict mesures.csv \
  --issue 2026-11-12T10:00:00Z
```

The CSV contains a time series with exactly the columns `debut_utc,reception_utc,mwh`. The start of the time slot is a full hour in UTC. Reception can be fractional and must occur no later than the end of the time slot. Duplicates and infinite or negative values are rejected. Values received after emission are ignored. The order of rows is free.

```csv
debut_utc,reception_utc,mwh
2026-11-12T07:00:00Z,2026-11-12T09:00:00Z,987.5
2026-11-12T08:00:00Z,2026-11-12T10:00:00Z,1041.0
```

The JSON output provides the four forecasts and their bounds, the start and end of the target period, the last received measurement, the method used, and the last received measurement and calibration data for each method. Missing forecasts or bounds are set to `null`. The short history in the example allows replay from persistence without interval. At least six weeks of observations are required to build profiles and perform calibration. The calendar is based on Paris local time. Duplicate civil hours are never used as seasonal anchors. The model uses fixed weekends and holidays from calendar D03.

The robust method takes the median of the most recent observations, up to twelve, within the last 42 days, at the same civil hour and with a comparable day type. If necessary, it expands the search by day type and then uses persistence if the last value is no older than 24 hours. It adds the median of the eight most recent residuals, with at least four samples covering no more than 24 hours. The term is bounded to ±35% of the profile, attenuated with a 48-hour half-life after four hours without measurements and removed beyond 96 hours. The candidate is abandoned after seven days without measurements. Reference methods display their own availability and the freshness of inputs.

At each emission, the empirical 90% nominal interval uses previously received absolute errors, with at least 48 errors over a 28-day sliding window. The program stores the emitted forecast before incorporating its residual. The lower bound is reset to zero if necessary. Temporal dependencies, level changes, and missing data limit the observed coverage.

## November 2026 campaign

The [frozen plan](../../scripts/forecast-d03/prevoir42/plan.json) sets the operating regimes, schedule, thresholds and criteria before the November values are opened. The campaign uses three public datasets for [national distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), [regional distribution](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/) and [power plants](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/). It adds Brittany and Grand Est, two series outside the Teréga area that were absent from earlier D03 comparisons. The D03 reader excludes rows that are incomplete, provisional or ambiguous during the clock change. It retains all 720 forecast issues for the month in each series, even where no value is available for scoring the forecast.

- **Chronology.** Amorce in July 2026, selection of the best simple reference in September and October, validation outside selection in November. During selection, a reference method must cover at least 95% of the targets received at the first midnight of November. The selected references are ranked based on their intersection. November forecasts continue to incorporate measurements as simulated receptions are received. The peak threshold is the 95th percentile of the hourly level of 2025, set separately for each series. The two atypical days are the 1th and 11th of November.
- **References.** Persistence of the last received measurement, even at the same civil time the previous day or the previous week. Each comparison score is based solely on available target, reference, and candidate pairs. Each denominator is published. In delayed reception, the strict previous day may be unavailable by construction.
- **Receipt and losses.** Receipt occurs two hours after the start of the period or 24 hours after the end of the public line. Each operating mode is replayed with two permanent measurement suppressions, at 12 hours and 72 hours, with targets remaining in the score if they appear in the exports. Scores during the loss period and for the following 48 hours are preserved. The receipt times at the producer or at a pipeline station are unknown. The portal indicates a monthly cadence for regional distribution. The two simulated delays represent the replay of potential remote measurements.
- **Negative benchmarks.** For each series, replace values with reception dates exceeding the cut-off date by `5 × valeur + 500`, then perform the same calculation after removing all such values. Points, boundaries, receipt times, and abstentions must remain identical up to the 11 November cut-off. The tests add the exact periodic profile, the reception at the inclusive emission instant, the delay, the repeated civil time, and the measure-based abstention.
- **Decision.** Require, for each series and scenario, 95 % of targets on the grid and 95 % of forecasts matched with the reference among these targets. The candidate must strictly reduce the total absolute mean error. The error must not increase at peak points, on atypical days, or during losses. At least twenty peak pairs must be present, with a global coverage of at least 85 %, and intervals covering at least 95 % of the targets. The criteria are thresholds from the aggregate test, without statistical or operational guarantees.

## Results on the reserve

For the five complete series, the table provides the MAE over 720 hours in November 2026 with hourly reception. The previous day refers to the same civil time of the prior day. Values are in MWh PCS per one-hour period.

| Series | Persistence | Previous day | Candidate | Candidate coverage |
| --- | ---: | ---: | ---: | ---: |
| Distribution outside Teréga | 3 905.4 | 3 409.1 | 5 102.7 | 88.2 % |
| Île-de-France | 879.6 | 897.4 | 1 455.3 | 88.3 % |
| Brittany | 220.8 | 259.5 | 284.7 | 81.5 % |
| Grand Est | 493.4 | 476.2 | 747.5 | 88.6 % |
| Power plants | 892.3 | 2 190.7 | 2 742.1 | 88.5 % |

The candidate beats the selected reference on overall MAE in seven of the twenty complete cases. In Brittany with hourly data reception, error falls from 373.9 to 283.2 MWh across the 714 pairs with the previous week’s profile. Coverage drops below 85 % and no hour exceeds the peak threshold. In Grand Est, the 27 hourly peaks raise the error from 437.9 to 978.4 MWh compared with the previous day. Power plants account for 252 peaks and error there rises from 605.7 to 2 294.3 MWh compared with persistence. Distribution outside Teréga, Île-de-France and Brittany have four, nine and zero peaks respectively under hourly reception without data loss, below the required twenty pairs.

With delayed receipt, every comparison with the strict previous-day baseline yields zero pairs. The selected reference is the previous week for all seven series. Without losses, the candidate reduces the MAE relative to this reference on four of the five complete series. In Brittany, MAE rises from 373.9 to 394.3 MWh over 714 paired hours. In Grand Est, coverage is 82.2 %. Distribution outside Teréga, Île-de-France and power plants exceed the reference error over the two atypical days combined. The scores still include the direct comparison with persistence.

Across all five complete series, the candidate issues forecasts for all 84 hours of the two data losses under both regimes. With hourly delivery, the previous-day baseline provides 36 pairs over these 84 hours. Relative to the selected reference, error during data losses increases for distribution outside Teréga, Île-de-France, Grand Est and power plants. With hourly delivery, the error for power plants changes from 936.5 to 5 967.3 MWh and that for Brittany from 320.4 to 241.9 MWh. Verdicts also account for coverage, peaks and monthly denominators.

The November export provides no definitive lines for the Teréga national distribution network or for the Teréga component of the Occitanie. For these two series, the only six targets from the grid come from the last day of the October gas period. The model abstains when the last data point exceeds seven days. Their 714 hours without targets are counted in each scenario. The withdrawal and mutation reference cases are informative for the five other series and preserve the 410 series-comparable emissions, with 481 or 487 future measurements actually modified or removed. The two series with six targets have no late measurements in this reference case.

The independent audit reviewed 20,160 emissions. It checks the uniqueness of time slots, the absence of future receptions, masked hours, and paired errors from the log. Under two shared CPUs in Docker, the p95 computation times were between 40 and 490 µs for the candidate, between 12 and 123 µs for the three references combined, and between 53 and 649 µs for the timed cycle including ingestion. The maximum cycle time was 3.30 ms.

## Reproduce

The three historical exports from 2023 to 2025 and the exports from January to October 2026 are those from the [D03-26 protocol](forecast-d03/resultats26.md#reproduce-without-modifying-the-freeze). With their absolute paths in `HIST` and `INTER` and an external path in `PREUVE`, execute:

```sh
S=scripts/forecast-d03/prevoir42
mkdir -p "$PREUVE"
python3 -B -m unittest discover -s "$S" -v
python3 -B "$S/cli.py" fetch "$PREUVE/novembre"
python3 -B "$S/cli.py" evaluate "$HIST" "$INTER" "$PREUVE/novembre" "$PREUVE/rejeu"
```

The command `evaluate` checks the fingerprints of the nine exports, records `scores.json` and `previsions.jsonl.gz`, and returns `0` if all criteria are met or `1` if rejected. A reading or contract error returns `2`. Use new directories for download and replay to preserve traces. Performance is measured according to the [shared CPU budget](cpu-budget.md). Times per emission exclude loading, proof writing, and score computation. Ingestion time is recorded separately, as is the candidate and the three reference computations. Measurements are indicative.

The model uses no meteorological data, nominations, pressure measurements, or data at delivery points. Definitive exports are used for evaluation with simulated receptions. The horizon covers only the next time slot.

The fingerprints of the extraction method and its proofs are preserved below. Downloading a revised export may result in different byte counts. To reproduce this campaign identically, use the archive copy corresponding to the three fingerprints. The journal is reproducible under identical Python environment and compression settings. Computation times in the scores vary from one replay to another.

| Piece | SHA-256 |
| --- | --- |
| `novembre/centrales.csv` | `501c679ae1c83e6f12c3db16600e6959b79e9920cf7f1462821fd1f8714bae6e` |
| `novembre/distribution.csv` | `c7c9205ed4808c8161707bf880a6f68f6938c33c9d20f3f060d51435e1cbb817` |
| `novembre/regional.csv` | `b33092ef3285c9e82e0e3e7008e9d0345beff09aa4e01201c7028c66a7718bd7` |
| Ice freeze manifest | `6231de4feb2c907a40de731becf6ee4a99c4df074df4f61bbbc99f80602f70c8` |
| Compressed journal | `4befe950504223bc3bba02b14d49349c680ca619adc4f55f8f9f80fc58dc36f2` |
| Scores from the first campaign | `9f18dbc445f09c96d0da1f816516fa2f6fb97e7113423c1940bb98e2bac4a46d` |

## Repli by online selection on a second reserve

The second method selects, for each emission, among persistence, watch, and weekly forecasts. To compare currently available methods, it considers only the time slots from the seven most recent days during which these methods issued a forecast and during which consumption data has already been received. The selection minimizes the mean absolute error with at least 48 common errors. Below this threshold or in case of equality, the order is persistence, watch, weekly. Beyond 48 hours without data and in the presence of another reference, persistence is excluded from selection. After seven days without data, the repli abstains. The empirical 90% interval is calibrated on the errors already received from the emitted repli.

The [second fixed reserve](../../scripts/forecast-d03/prevoir42/repli-plan.json) covers the 744 hours of December 2022. The export spans from January 2021 to December 2022. The 2021 data set establishes the peak threshold. The initial guess begins in August 2022, and the best fixed reference is selected in October and November 2022. The two atypical dates are December 25 and December 31. Simulated delays, loss durations, and decision criteria are inherited from the first campaign. The repli rules were fixed prior to reading the 2021–2022 files, after reviewing the November 2026 results.

The first replay returns code `2` and stops at reading an inconsistency between the hourly sum and the daily total for the Pays de la Loire on June 29, 2021. This region is not included in the plan. The projected replay returns scientific code `1`. It uses a regional export projection based only on the operator-region pairs fixed in the plan. The rejected line, source exports, and their fingerprints are preserved. The evaluated series values and the reader's criteria remain unchanged. The total control applies to all lines of the projection. Before score opening, the journal has been completed to include the last reception used in the reference ranking. The selection rules and thresholds remain those of the initial plan. Both gels are preserved.

### December 2022 results

**The rollback exceeds criteria in three out of 28 cases and fails the global criterion.** It improves the MAE of the selected reference on 21 cases. In hourly reception without losses, only Teréga and Brittany pass. In deferred reception without losses, only the power plants pass. The 14 cases with losses are rejected. Each of the seven series contains 744 targets, and the rollback produces a value for each emission.

| Accepted case | Selected reference | Reference MAE | Rollback MAE | Peak MAE reference → rollback | Rollback coverage |
| --- | --- | ---: | ---: | ---: | ---: |
| Teréga, hourly | Previous day | 410.61 | 410.36 | 966.66 → 966.66 | 88.3 % |
| Brittany, hourly | Persistence | 230.23 | 225.55 | 355.08 → 330.30 | 90.3 % |
| Power plants, deferred | Week | 3 501.73 | 1 790.61 | 1 938.02 → 1 885.38 | 94.8 % |

These three comparisons each count 744 pairs. Their peaks respectively count 32, 103, and 272. The MAE differences are measured in MWh PCS per one-hour slot. In deferred reception without losses, Île-de-France illustrates the peak criterion. The general MAE decreases from 3,943.3 to 2,825.0 MWh compared to the previous week. On 97 peaks, the error increases from 3,659.1 to 3,775.0 MWh. The overall coverage is 74.3%. Across all scenarios, 20 coverages are below the minimum of 85%.

During losses, the error of the recovery exceeds that of the reference in nine out of fourteen cases. In Brittany with hourly reception, it increases from 626.4 to 912.0 MWh across the 84 pairs with persistence. The off-Téréga distribution improves the loss error with deferred reception, decreasing from 19,700.2 to 17,331.9 MWh across the 84 pairs with the week. Some seasonal references disappear with losses. The cases selecting them may have only 660 pairs instead of the required 744, below the 95% threshold. Each verdict also takes into account peak risk, coverage, and atypical days.

The independent audit reviewed 20,832 emissions. The seven negative benchmarks retain their 361 outputs until the cutoff, with 505 to 511 future values modified or removed per series. Under two shared CPUs in Docker, the 95th percentile of the incremental recovery-specific computation ranges from 127 to 482 µs depending on the case. The maximum observed value is 24.94 ms. This time includes error reception and reference selection. The computation of the references themselves is measured in the first campaign.

National and regional series overlap. The two reserves cover disjoint dates and share common testing criteria. Results remain specific to aggregates, time windows, and simulated durations. They neither constitute a delivery point test nor a field validation.

The same CSV as in the first campaign enables emission with recovery:

```sh
python3 -B scripts/forecast-d03/prevoir42/repli.py predict mesures.csv \
  --issue 2022-12-12T10:00:00Z
```

To reproduce the second reserve, create a directory `BRUT` containing the 2021 and 2022 exports of the three previous datasets. Use the CSV ODRÉ API of each dataset with the parameters below. The directory `BRUT` must contain `distribution.csv`, `regional.csv`, and `centrales.csv`. Compare the fingerprints of the raw files against the campaign record.

```sh
mkdir "$BRUT"
while read -r fichier dataset; do
  curl --fail --silent --show-error --get \
    --data-urlencode "where=date >= date'2021-01-01' and date < date'2023-01-01'" \
    --data-urlencode 'order_by=date,operateur' --data-urlencode 'use_labels=false' \
    "https://odre.opendatasoft.com/api/explore/v2.1/catalog/datasets/$dataset/exports/csv" \
    --output "$BRUT/$fichier.csv"
done <<'ODRE'
distribution conso-jour-nat-eldgrd-grt
regional courbe-de-charge-eldgrd-regional-grtgaz-terega
centrales conso-horaire-cccg-nat
ODRE
(cd "$BRUT" && sha256sum centrales.csv distribution.csv regional.csv > source.sha256)
S=scripts/forecast-d03/prevoir42
python3 -B "$S/repli_sources.py" "$BRUT" "$PREUVE/projection-2022"
python3 -B "$S/repli.py" evaluate "$PREUVE/projection-2022" "$PREUVE/rejeu-2022"
```

| Piece | SHA-256 |
| --- | --- |
| Manifest of initial recovery freeze | `08f77f5c4a22c44d41b728845f66623625f99bdbafe2e08d5d8f5e5e913d1ae5` |
| Manifest of projected replay freeze | `4d84b87cb2925db37a822a266867079ec0822e5c92e7ce127aaf211dcc58b80c` |
| Raw central exports | `a8636097975c06e230ce06c9c00fc5ae8127f078c7c510631d2f3180dd4e5323` |
| Raw distribution exports | `a3fa1afa038b21ef94f10375c1b776e3a172dd24187a8058fc78b5bf9daa587d` |
| Raw regional exports | `d1ed540c51534201ae21c78abc4c85240d18933a0089cb87109f02f6c604118d` |
| Projected regional exports | `ab4681f11825529fe9157eabdbf873a1be0bae87b8fac5610916d45399bcb7f1` |
| Compressed journal of recovery | `0c4bd813481ce4d69f1b81e45b89acd07191eedc161412913a7e0ce2363d73a8` |
| Recovery scores | `b5db6e2ec64f9a5b02f0ba7a4d5362568fcdbcfbcc87b7f778c8e735ef70c0b3` |
