# D03 · Hourly demand forecast from ODRÉ time series

The test covers the energy consumption during the period starting at the emission time in UTC and ending one hour later. It includes two distribution series by operator, two regional aggregates, and the consumption of combined-cycle power plants. The filtered operators are listed in the [sources](sources.json). Public exports are aggregated with targets published by series and by region. The three datasets correspond to the [national distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), the [regional distribution](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/), and the [power plants](https://www.data.gouv.fr/datasets/consommation-quotidienne-de-gaz-des-centrales-a-cycle-combine-gaz).

## Response to a demand variation

The [level correction](variation.md) follows a one-day delay better, but incorrectly extends certain short peaks. The effects differ across the [already studied exports](variation-odre.md) depending on the series and reception lag. The method selection remains unchanged.

## Extension from January to October 2026

The [test on reserved periods](resultats26.md) retains the point-wise method selected in 2024. After verifying 72,960 emissions, the correction is rejected in ten cases despite a reduction in the average Winkler score. See the [initial criteria](protocole26.en.md) and the [re-reading supplement](arrondi26.md). The 2025 results and default choices are preserved.

## Datasets and protocol fixed

The [manifest](sources.json) identifies the 2023–2025 exports acquired on December 16, 2026, and their fingerprints. The start time for distribution lines is 06 h in Europe/Paris. Columns from 00 h to 05 h belong to the following civil date. Although the regional table displays its columns in civil order, alignment between value by date and time and the national total has been verified in 2023. On hours 00 h, 02 h, and 05 h, a one-day shift increases the median relative difference from less than 0.04% to approximately 10–13%. For power plants, the source timestamp is controlled at local midnight. Lines crossing a time change and whose columns do not distinguish time shifts are excluded without imputation. Power plant lines also include temporary lines that are excluded.

The [evaluation plan](evaluation-plan.json) sets 2023 for initialization, 2024 for method selection, and 2025 for out-of-sample evaluation. Christmas, January 1st, and July 14th, 2025, are defined prior to evaluation. Peaks correspond to the 95th percentile of the selected values received no later than the first emission of 2025. This same availability criterion applies to the scores used to select the model. The windows remained unchanged during preparation. The definitive rules for backfilling on underrepresented days and for truncating the last 2024 receptions have been established prior to reading the results.

Final exports do not specify the actual date when each hourly value was accessible. The main scenario places reception one hour after the end of the slot. The sensitivity test places it 24 hours after the end of the daily period. Both scenarios replay arrivals in chronological order and distinguish the coverage of each method from the common subset used to compare MAEs. This is a retrospective evaluation conditioned on these reception calendars. The test uses calendars and historical data. No meteorological forecast archive aligned with emission times has been verified for these series. [ERA5](https://www.ecmwf.int/en/forecasts/datasets/complete-era5-global-atmospheric-reanalysis) uses observational archives. A realized temperature would have introduced future information into this protocol.

| Method | Accessible inputs at emission time |
| --- | --- |
| Persistence | Latest received hourly measurement, sorted by measurement date |
| Same hour | Previous day's civil hour slot, if received |
| Previous week | Civil hour slot from seven days prior, if received |
| Calendar and recent correction | Median of occurrences of the slot over the last 56 days by day type. Backfilling is declared for rare days or categories, followed by correction using the median of the latest received hourly residuals |

The 90% intervals use the corrected absolute error quantile already received, with a 60-day window and at least 48 completed errors. Their coverage is empirically verified on the series. Bias is defined as forecast minus published value. Errors, widths, and MAEs are in MWh PCS 0°C per slot.

## Reproduce and verify

Place the three fixed CSV files outside the repository under the manifest names. The public export API is `https://odre.opendatasoft.com/api/explore/v2.1/catalog/datasets/{identifiant}/exports/csv`, with filter `where=date >= date'2023-01-01' and date < date'2026-01-01'`. The program checks their SHA-256 before opening them for calculation. From the repository root, use Python 3.11 or higher and the standard library.

```bash
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts/forecast-d03 -v
PYTHONDONTWRITEBYTECODE=1 python3 scripts/forecast-d03/evaluate.py /chemin/exports-odre /chemin/nouveau-dossier-preuves
PYTHONDONTWRITEBYTECODE=1 python3 scripts/forecast-d03/audit.py /chemin/nouveau-dossier-preuves docs/testing/forecast-d03/evaluation-plan.json
```

The gzip CSV contains the predictions on the fixed mesh, available labels, bounds, and the last date of receipt of inputs and residuals. The JSON contains emission denominators, labeling denominators, and common comparison denominators, as well as scores by series and scenario. The audit recalculates the metrics from the CSV, verifies the fingerprints of the evidence, checks the temporal bounds of the windows, and ensures no reception occurs after emission in recorded inputs. Negative tests modify future observations, delay a reception, and present invalid data. The periodic reference case verifies exact equality at 24 hours and one week.

## Results 2025

The three exports contain 20,794 raw lines, of which 1,096 are temporary lines from excluded power plants. After removing the six hourly change lines per series from 2023 to 2025, the four distribution series have 1,090 complete days, and the power plants have 1,060. The main scenario enables comparison of the four methods across 8,616 time slots per distribution series and 7,728 time slots for power plants in 2025.

| Series | Persistence MAE | Same-hour MAE | MAE from previous week | Calendar MAE | Method selected in 2024 | 2025 bias of the selected method | 2025 coverage of its interval |
| --- | ---: | ---: | ---: | ---: | --- | ---: | ---: |
| Distribution outside Teréga | 2 853.6 | 2 421.9 | 5 169.7 | 1 905.3 | Schedule | +36.4 | 88.6 % |
| Distribution in Teréga | 296.4 | 230.4 | 487.9 | 204.4 | Schedule | +5.3 | 87.8 % |
| Île-de-France | 639.2 | 628.3 | 1 416.5 | 505.3 | Schedule | +4.3 | 87.8 % |
| Occitanie | 197.4 | 147.3 | 300.6 | 133.2 | Schedule | +2.7 | 87.8 % |
| Power plants | 725.4 | 1 308.0 | 2 263.1 | 1 140.5 | Persistence | −0.5 | 89.9 % |

Compared to the best simple reference selected in 2024, the 2025 MAE improvement is 21.3% for distribution outside Teréga, 11.3% for Teréga, 19.6% for Île-de-France, and 9.6% for Occitanie. For power plants, the test confirms the choice of persistence.

| Series | Comparable peak periods in 2025 | MAE at peak periods | Bias at peak periods | Coverage at peak periods | MAE over the three holidays | Coverage over the three holidays |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Distribution outside Teréga | 491 | 2 622.7 | −1 206.0 | 89.8 % | 1 756.0 | 95.8 % |
| Distribution in Teréga | 403 | 391.4 | −223.0 | 85.4 % | 199.6 | 95.8 % |
| Île-de-France | 607 | 694.1 | −276.8 | 89.5 % | 388.1 | 100.0 % |
| Occitanie | 383 | 278.2 | −184.9 | 82.8 % | 110.6 | 100.0 % |
| Power plants | 393 | 1 115.6 | −780.9 | 88.3 % | 514.8 | 88.9 % |

The figures in this second table refer to the method selected for each series. Each cohort of public holidays includes 72 paired time slots. For Christmas alone, the schedule yields a MAE of 523.6 MWh in Île-de-France against 751.1 for persistence, while on power plants, persistence gives 934.4 MWh against 2 219.1 for the schedule.

Sensitivity to a daily publication shifted by 24 hours makes the reference "same hour the previous day" unavailable across all horizons. The scores file provides results by method for this assumption, along with their denominators. The absence of common cases prevents the ranking from being reduced to four. Peaks remain under-estimated even with the methods retained in the main scenario.

The `predictions.csv.gz` file of the proof has a SHA-256 hash of `4a686ff748a5479bdf20f49c92e24b0b635a4146fe3d1ea2c05e44fb8b805198`. The audit recalculates 320 paired and individual metric sets. It checks 701,760 lines and verifies that the inputs for 610,450 forecasts and 610,440 intervals were received no later than at emission under the relevant hypothesis.
