# R12 D03 · Causal support in case of measurement loss

The [register R12](../plans/plan-implementation-simone.md#register-of-23-use-cases) requests a chronological forecast without using targets. This test forecasts the aggregated consumption of an hourly slot starting at emission time. It compares the backup against the three reference cases D03 and the [online selection replay](prevoir42.md#repli-by-online-selection-on-a-second-reserve). Hourly volumes are expressed in MWh PCS at 0 °C.

## Frozen protocol

The [campaign plan](../../scripts/forecast-d03/prevoir45/plan.json) defines the chronology, losses, and fingerprints of the three exports prior to the first calculation on the reserve. The campaign uses the final distribution lines from [national distribution](https://odre.opendatasoft.com/explore/dataset/conso-jour-nat-eldgrd-grt/), [regional distribution](https://odre.opendatasoft.com/explore/dataset/courbe-de-charge-eldgrd-regional-grtgaz-terega/), and [central stations](https://odre.opendatasoft.com/explore/dataset/conso-horaire-cccg-nat/). For the regional file, it reuses the archived projection covering only regions and operators from the previous protocol's seven series. The D03 reader exclusions remain in force.

- The initial guess starts in September 2021. The best fixed reference is selected in November and December 2021, among persistence, same civil time the day before, and same civil time the week before. Only targets received at the first midnight of January in Paris are counted. References covering at least 95% of these targets are compared on their common targets. The peak threshold for each series is the 95th percentile of the 2021 measurements received at this same cut-off.
- The reserve covers the 1,416 hours of January and February 2022. The two expected atypical days are January 1 and 2, during the New Year's weekend. This reserve is distinct from the periods evaluated in the two previous campaigns. The same aggregates are used, and the national and regional series overlap.
- Two operating modes simulate a reception two hours after the start of the peak period or 24 hours after the end of the public line. Each scenario is replayed with and without two permanent suppressions, from 12 hours starting on 12 January to 04 hours UTC and from 72 hours starting on 9 February to 04 hours UTC. The target values for masked time slots remain evaluable. The 48 hours following each pressure drop are published.
- The criteria by series and scenario are those from [D03-42](../../scripts/forecast-d03/prevoir42/plan.json). A minimum of 95% of targets on the grid and 95% of pairs with the reference among these targets must be achieved, at least 20 pairs at peak, an absolute mean error total strictly below, no peak increase, during atypical days or during losses, and at least 85% coverage over at least 95% of the targets. The verdicts use values before rounding.

## Backup model

The backup examines the 42 most recent days at the same civil hour. It prioritizes the same type of day, then non-working days for weekends or fixed holidays, with at least three analogues. The D03 engine excludes repeated civil hours as seasonal anchors. For each retained supplier, it compares up to the eight most recent observations against their equivalents at the supplier, obtained via UTC time shift between the supplier and the emission. If at least four differences are available, their median corrects the supplier level. Recent observations cover at most 24 hours. The correction is attenuated as the latest observation ages. The median of forecasts from at most twelve suppliers provides the analogue. With an age of no more than four hours, a second proposal adds to this measure the median of analogous slopes on the same time step.

The model combines these proposals and available references based on their absolute error over the last seven days. The errors come from already issued forecasts whose target has been reached, for comparable ages of the last measurement (up to 4 h, 5 to 24 h, 25 to 48 h, 49 h to seven days). The combination requires at least 48 common errors among available proposals and assigns a relative weight equal to the fourth power of the ratio between the best error and the method error. Below 48 errors, the selection prioritizes persistence in fresh reception and then the analogue. After 48 hours, persistence is excluded from the combination if another proposal remains available. After seven days without measurement, the model abstains.

The empirical 90% nominal interval uses the absolute errors already received from the aid signal, over 28 days and with at least 48 values. It prioritizes residuals corresponding to current age. In the absence of such, it aggregates residuals from all groups and extends the age radius beyond 48 hours according to the square root of the ratio between age and 48 hours. The lower bound is set to zero if necessary. The bounds, the last reception used for the point, and the last calibration reception are logged.

Mutation and withdrawal tests modify or delete all received measurements after the cutoff on January 25. They compare points, bounds, receptions used, and modes up to that cutoff across the four scenarios. The proof reader then verifies each target, reception, and emission in the log and recalculates the matched errors and coverages.

## Results

**The backup method passes 12 of 28 cases and fails the overall criterion.** The previous fallback passes 7 on the same grid with the same thresholds. The new backup reduces overall MAE relative to the fixed baseline in all 28 cases, by 6.8 to 68.8 % across available pairs. It also improves on the previous fallback's overall MAE in 27 of 28 cases. Both models give a point forecast for each of the 39 648 issue times. Overall coverage of the new backup ranges from 85.2 to 93.6 % depending on the case.

**During the 84-hour loss period, the MAE decreases compared to the previous rollback in ten out of fourteen cases and compared to the fixed reference in five out of fourteen cases.** The Île-de-France and Brittany hourly reception cases are the only two with losses that exceed all thresholds, compared to four for the previous rollback. The table compares errors on the 84 common targets between the two aid models, in MWh PCS per one-hour interval.

| Series | Hourly, rollback 42 → new | Deferred, rollback 42 → new |
| --- | ---: | ---: |
| Distribution outside Teréga | 5 424.7 → 4 126.0 | 7 011.2 → 5 452.4 |
| Distribution in Teréga | 725.5 → 750.4 | 1 066.6 → 924.3 |
| Île-de-France | 1 585.1 → 1 112.6 | 1 434.1 → 1 388.2 |
| Occitanie | 453.0 → 532.1 | 497.7 → 600.4 |
| Brittany | 324.1 → 164.5 | 220.9 → 170.8 |
| Grand Est | 909.8 → 577.4 | 701.7 → 853.1 |
| Power plants | 1 991.8 → 897.2 | 1 387.2 → 1 341.3 |

During losses, the MAE of the backup exceeds that of the reference in nine cases. For example, the off-Téréga distribution with delayed reception increases from 4,130.6 to 5,452.4 MWh compared to the previous week's profile. The hourly MAE during losses in the Île-de-France region decreases from 2,495.8 to 1,112.6 MWh compared to persistence. In scenarios with suppressions, the previous day or previous week slot may correspond to a lost measurement. The reference unavailability caps the support at 1,332 pairs out of 1,416 in eight cases, i.e., 94.1%, below the minimum threshold of 95%. Atypical days lead to eight rejections and two peaks. These reasons overlap.

The 28 causality reference cases retain their 745 emissions per case. Depending on the scenario, between 8,065 and 8,184 late measurements have been moved or removed. A re-reading of the log verifies 39,648 emissions and recalculates 238,922 pairs by accounting for overlapping methods and cohorts. Under a two-CPU quota, the 95th percentile of the backup point and interval computation ranges between 0.174 and 0.303 ms per case. The maximum observed value is 11.84 ms.

| Piece | SHA-256 |
| --- | --- |
| Ice freeze manifest | `9692d885f2346bcab5a9f827bec8c8962c3ed3e9b953e6090ed901af27f4a1c4` |
| Compressed journal | `f2365e4270139ecfd7ae7c67c9f5746f66d707e1270f064b502fd86a7b19dfcb` |
| Scores from the first campaign | `402d1d44670d10e96f15649f539d3131c8ebd07aaba95231a640598b61bbd866` |

![Evolution of the error during interruptions](../assets/prevision-index.svg)

The [balance of the 28 cases](../../scripts/forecast-d03/prevoir45/bilan.json) preserves the rejection reasons and means before and after modification. The comparison is conducted on the same targets. It distinguishes the 1,416 hours of reserve from the 84 hours of outage.

## Reproduction

Use Python 3.11 or higher and IANA time zone data. The three 2021 and 2022 archives and the regional projection are reconstructed according to the [previous acceptance test](prevoir42.md#december-2022-results). The three fingerprints of the projection are fixed in `plan.json`. From the repository root, define `SOURCES` with the absolute path of the projection and `SORTIE` with the absolute path of a new directory. Execute with the [shared CPU budget](cpu-budget.md). During the campaign, the systemd scope applied a verified CPU quota of two cores without imposing affinity.

```sh
set -eu
S=scripts/forecast-d03/prevoir45
python3 -B -m unittest discover -s "$S" -v
code=0
python3 -B "$S/cli45.py" evaluate "$SOURCES" "$SORTIE" || code=$?
test "$code" -le 1
python3 -B "$S/cli45.py" audit "$SOURCES" "$SORTIE"
python3 -B "$S/bilan.py" "$SORTIE/scores.json" > "$SORTIE/comparaison.svg"
cmp docs/assets/prevision-index.svg "$SORTIE/comparaison.svg"
```

The code `1` indicates a scientific rejection and preserves the log and scores. The code `2` indicates a contract or reading error. Computation times vary from one replay to another. They separate the backup computation, the old rollback, and the references, while ingestion is measured for all methods.

The experimental control accepts the same CSV unit as D03-42. The level and bounds are in the field `secours` with their temporal origin.

```sh
python3 -B scripts/forecast-d03/prevoir45/cli45.py predict mesures.csv \
  --issue 2022-01-12T10:00:00Z
```

Reception timestamps are simulated on final public consumption data. Validation scope is limited to a one-hour horizon and aggregated consumption values.
