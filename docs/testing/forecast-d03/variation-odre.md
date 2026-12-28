# D03 · Does the level correction withstand real-time peaks?

**Keep it at the experimental stage.** The mean absolute error decreases on five out of ten comparisons. At peak loads, it increases in nine cases. Only the Île-de-France distribution with rapid reception improves on both measurements. The method selection remains unchanged.

The [synthetic reserve](variation-reserve/resultats.md) yields a different result. The correction well follows several-hour delays, but carries a risk of extending short peaks. The manually constructed profiles do not reflect the diversity of published consumption patterns.

## Hourly comparisons

The numbers are mean absolute errors in MWh PCS per hour slot. The smaller the figure, the better the forecast. Each line covers 7,248 comparable hours out of the 7,296 hours from January to October 2026 inclusive. Peaks are the subset where the actual value reaches or exceeds the 95th percentile set on 2024 values received at the first minute of 2025. Thus, the two calendars may have distinct thresholds.

<!-- chiffres:demande -->
| Receipt | Series | Peaks | Baseline MAE | Variant MAE | Baseline peak MAE | Variant peak MAE |
|---|---|---:|---:|---:|---:|---:|
| Fast | Distribution excluding Teréga | 202 | 1655.57 | 1413.32 | 1852.59 | 1954.98 |
| Fast | Teréga distribution | 255 | 170.84 | 147.95 | 231.44 | 255.37 |
| Fast | Île-de-France | 212 | 440.06 | 350.22 | 698.99 | 599.59 |
| Fast | Occitanie | 268 | 113.71 | 100.98 | 154.64 | 179.91 |
| Fast | Power plants | 303 | 916.55 | 1095.67 | 1121.29 | 1750.93 |
| Late | Distribution excluding Teréga | 211 | 2610.21 | 5688.30 | 5279.57 | 15435.73 |
| Late | Teréga distribution | 266 | 252.55 | 479.39 | 578.66 | 1647.12 |
| Late | Île-de-France | 228 | 723.04 | 1386.79 | 1705.70 | 4590.09 |
| Late | Occitanie | 280 | 165.97 | 333.26 | 408.44 | 1106.24 |
| Late | Power plants | 303 | 2353.93 | 1950.97 | 3846.16 | 7045.83 |
<!-- fin:demande -->

The rapid scenario places reception two hours after the start of the peak period. The late scenario places it 24 h after the end of the daily period. The actual availability dates are unknown. In this second case, the [variant](variation.md) does not receive any of the three recent deviations required within its eight-hour window. It thus uses its raw profile without correction. The distribution networks and regions overlap, and the ten lines are not ten independent trials.

The reference is that of [plan D03-26](plan26.json), fixed prior to the 2026 review based on the 2024 selection. It is the calendar with recent corrections for the four distribution series and persistence for the power plants. Interval diagnostics use the original bounds of each method, with a nominal target of 90%. The [full report](variation-odre.json) also provides the bias, width, coverage, and Winkler score for each subset.

## Traceability

This retrospective analysis reuses consumption data **already examined**. Reference forecasts come from the verified archive of the [2026 protocol](resultats26.md). Hashes are checked for all six exports and the compressed forecast log. The measurements come from the [ODRÉ data providers](README.md) in the three datasets listed in the [manifest](sources.json). Incomplete or ambiguous targets remain excluded. The [reader](../../../scripts/forecast-d03/variation_odre.py) verifies that hours, receipt times and targets match before computing the 72 480 pairs. Each forecast must be available without any readings taken after issuance.

Starting from the root of the repository, after reproducing the [D03-26 forecasts](resultats26.md#reproduce-without-modifying-the-freeze) using the HIST, NEW, and PROOF directories specified in the procedure, launch the following command.

```sh
python3 -B scripts/forecast-d03/variation_odre.py "$HIST" "$NEW" \
  "$PROOF/run/predictions26.csv.gz" > "$PROOF/variation-odre.json"
cmp "$PROOF/variation-odre.json" docs/testing/forecast-d03/variation-odre.json
```
