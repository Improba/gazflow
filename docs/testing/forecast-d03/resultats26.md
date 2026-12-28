# D03-26 · Hourly demand intervals, January to October 2026

**Rejected correction for the ten series pairs and reception delay.** The average Winkler score decreases everywhere, from 3.1 to 19.9 %. Coverage falls outside the 89 to 91 % range in six cases and deviates excessively from the target of 90 % in six cases. The width exceeds the ceiling in two cases and the peak score degrades in six cases. These patterns overlap. The [frozen plan](plan26.json) required individual success for the ten cases. Default settings remain unchanged.

The [protocol](protocole26.en.md) extends the [2025 campaign](README.md) over a reserved period. At each hour, the forecast covers the hour that begins. The point selection method used in 2024 remains identical for both intervals: a recent calendar correction for distribution and persistence for power plants. ODRÉ data are final aggregated consumptions. Both reception calendars are simulated. The test neither qualifies a delivery point forecast nor a J/J+1 horizon.

## Why retain the reference case

In hourly reception, distribution coverage outside Teréga progresses to 88.949%, just below the 89% minimum. On Teréga and Occitanie, it remains within the required range but drifts from 90% by more than 0.25 points compared to D03. For power plants, the adjusted interval better covers observations at the cost of average widths exceeding 14.2% and 10.8% respectively, beyond the authorized 5%.

With delayed reception, the adjusted coverage of the four distribution areas remains below 89%. The peak score for distribution outside Teréga increases by 23.4%, and that for Île-de-France by 20.9%. Even a 0.037% deviation in Occitanie triggers a rejection, as the criterion allows no degradation in peak scores. These test thresholds do not express statistical significance. The period has now been reviewed. A further correction would require a new reserved period.

## Results by scenario

Each series and each scenario include 7 248 pairs out of 7 296 emissions, before restriction to peak periods or incomplete days. The arrow goes from reference case D03 to the adjusted interval. Coverage is given as a percentage. The mean absolute error (MAE), forecast bias, mean width, and Winkler score at 90% are in MWh PCS at 0 °C per hour evaluated. A negative bias indicates underestimation. A low score is preferable. Rejections use values before rounding.

### Reception one hour after the end of the period

| Series | MAE | Bias | Coverage (%) | Width | Winkler | Reasons for rejections |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Distribution outside Teréga | 1 655.6 | 72.3 | 88.231 → 88.949 | 7 494.8 → 6 942.8 | 11 310.3 → 9 064.8 | coverage |
| Distribution in Teréga | 170.8 | 9.6 | 89.528 → 89.114 | 814.8 → 699.4 | 1 182.8 → 955.4 | distance to 90% |
| Île-de-France | 440.1 | 11.6 | 87.514 → 88.838 | 1 917.2 → 1 792.0 | 2 852.5 → 2 342.0 | coverage, peak score |
| Occitanie | 113.7 | 6.1 | 89.970 → 89.335 | 542.2 → 461.5 | 759.5 → 622.1 | distance to 90% |
| Power plants | 916.5 | −1.2 | 88.756 → 90.273 | 3 886.3 → 4 439.0 | 7 330.5 → 6 787.3 | width, peak score |

**Peaks.** The threshold is the 95th percentile of consumption from 2024 already received at the first minute of 2025 for this scenario.

| Series | Threshold | Pairs | MAE | Bias | Coverage (%) | Width | Winkler |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Distribution outside Teréga | 56 703.0 | 202 | 1 852.6 | −484.3 | 99.505 → 92.574 | 10 295.6 → 8 255.0 | 10 430.0 → 9 575.4 |
| Distribution in Teréga | 4 803.0 | 255 | 231.4 | −78.7 | 99.216 → 92.549 | 1 409.6 → 1 052.0 | 1 424.0 → 1 217.0 |
| Île-de-France | 13 626.0 | 212 | 699.0 | −152.2 | 91.038 → 85.377 | 2 751.0 → 2 549.0 | 3 281.2 → 3 473.9 |
| Occitanie | 3 288.0 | 268 | 154.6 | −61.2 | 98.134 → 93.657 | 958.7 → 700.7 | 973.1 → 823.3 |
| Power plants | 9 165.3 | 303 | 1 121.3 | −722.9 | 90.099 → 94.719 | 5 798.0 → 8 771.7 | 11 192.9 → 11 967.8 |

### Reception 24 hours after the end of the daily period

| Series | MAE | Bias | Coverage (%) | Width | Winkler | Reasons for rejections |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Distribution outside Teréga | 2 610.2 | 479.6 | 89.556 → 88.231 | 12 349.3 → 11 598.7 | 16 201.2 → 14 866.5 | coverage, distance to 90%, peak score |
| Distribution in Teréga | 252.5 | 49.6 | 90.287 → 88.590 | 1 180.3 → 1 082.2 | 1 655.1 → 1 552.1 | coverage, distance to 90% |
| Île-de-France | 723.0 | 103.1 | 88.962 → 88.259 | 3 503.7 → 3 329.7 | 4 760.2 → 4 308.3 | coverage, distance to 90%, peak score |
| Occitanie | 166.0 | 31.9 | 90.439 → 88.521 | 794.8 → 745.0 | 1 053.7 → 988.8 | coverage, distance to 90%, peak score |
| Power plants | 2 353.9 | 935.6 | 88.135 → 89.321 | 8 669.0 → 9 607.1 | 12 726.1 → 12 328.5 | width, peak score |

**Peaks.** The threshold is the 95th percentile of consumption from 2024 already received at the first minute of 2025 for this scenario.

| Series | Threshold | Pairs | MAE | Bias | Coverage (%) | Width | Winkler |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Distribution outside Teréga | 56 315.0 | 211 | 5 279.6 | −817.2 | 93.365 → 88.152 | 22 436.8 → 24 942.3 | 24 179.1 → 29 835.9 |
| Distribution in Teréga | 4 750.0 | 266 | 578.7 | −307.3 | 95.113 → 92.857 | 2 270.6 → 2 214.9 | 2 875.2 → 2 800.2 |
| Île-de-France | 13 522.8 | 228 | 1 705.7 | −719.0 | 79.825 → 85.526 | 6 502.3 → 7 638.8 | 8 836.0 → 10 680.4 |
| Occitanie | 3 264.0 | 280 | 408.4 | −189.5 | 88.929 → 88.214 | 1 599.9 → 1 710.5 | 2 031.1 → 2 031.9 |
| Power plants | 9 167.3 | 303 | 3 846.2 | −3 659.2 | 76.898 → 89.769 | 12 861.0 → 16 062.6 | 18 540.8 → 20 092.0 |

## Incomplete civil days

The 48 hours without target for each series correspond to time changes. For distributions, gas days begin at 06 h. There are missing 18 hours on 28 March, 5 on 29 March, 18 on 24 October, and 7 on 25 October. Of the 96 emissions from these four days, 48 remaining hours are paired. For power plants, the 29 March (23 hours) and 25 October (25 hours) lines are entirely excluded. No measures are defined for these two days.

| Delay | Distribution | MAE | Bias | Coverage (%) | Width | Winkler |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Time slot | Distribution outside Teréga | 2 210.7 | 139.6 | 68.750 → 100.000 | 7 704.6 → 12 852.1 | 14 512.0 → 12 852.1 |
| Time slot | Distribution in Teréga | 144.6 | 11.7 | 72.917 → 100.000 | 731.3 → 921.2 | 1 310.3 → 921.2 |
| Time slot | Île-de-France | 628.7 | 103.5 | 68.750 → 97.917 | 1 985.3 → 3 293.6 | 4 008.4 → 3 297.8 |
| Time slot | Occitanie | 128.6 | 19.6 | 75.000 → 97.917 | 484.0 → 641.6 | 902.5 → 643.2 |
| Deferred | Distribution outside Teréga | 2 079.7 | 240.0 | 95.833 → 100.000 | 12 234.7 → 22 865.8 | 13 080.3 → 22 865.8 |
| Deferred | Distribution in Teréga | 118.6 | −19.5 | 93.750 → 100.000 | 1 089.2 → 1 939.2 | 1 197.6 → 1 939.2 |
| Deferred | Île-de-France | 895.2 | 110.3 | 87.500 → 100.000 | 3 589.8 → 7 079.1 | 4 300.8 → 7 079.1 |
| Deferred | Occitanie | 107.7 | −28.9 | 91.667 → 100.000 | 698.2 → 1 361.2 | 850.3 → 1 361.2 |

## Traceability of the 17 December 2026 re-read

1. The [initial manifest](freeze26.sha256) identifies the ten frozen files prior to acquisition. The [manifest of the three new exports](new26.sha256) completes the [sources from 2023 to 2025](sources.json). Exports, hourly forecasts, and calculation files remain off deposit.
2. The original reader stops with **exit code 2** on 3 May at 16 h UTC for distribution in Île-de-France. Its intermediate addition shifts the scale by one floating-point increment. The original failure remains on record.
3. The [rounding complement](arrondi26.md) describes the correction applied after opening the results to a copy of the sole reader. The forecast and score files have preserved their fingerprints before and after reading. The copy verified 72,960 emissions, including 72,480 pairs, and recovered the rejection reasons for the ten cases. Its **code 1** corresponds to scientific rejection. No new model adjustment or threshold modification occurred.

| Piece | SHA-256 |
| --- | --- |
| Ice freeze manifest | `a24585c6f7cf7ea84be9824cc67ca9e8bda72418bd45118b5602ca6caf8ed6cb` |
| Manifest 2026 | `de057f81e73c29821ee56e44ed952e59d097183e915755fcb182e4def63d4947` |
| Compressed predictions | `9c8000d2a4b8cba5021d41ec21172f3dbda43533f7e5a4dffb33435f59ddedfe` |
| JSON scores | `74287495551ebaf79923ce14bbaef379c4a0bcc1111991703c41d94dca174f8e` |
| Reader after correction | `b217341600afa4aa51324fb5ba58a62b408a3aa1cc0e33061f18eed21e49e04e` |
| Re-reading report | `4a0b41550b470b510cc13a042c27e333e8c1bcbf51361d720c15912f68fdacb5` |

### Reproduce without modifying the freeze

The initial protocol preserves its historical commands to maintain the freeze. The reported test used Python 3.12.3 under a shared CPU quota, with no imposed affinity. Use the same environment and the [shared CPU budget](../cpu-budget.md). From the repository root, define `HIST` and `NEW` with absolute paths distinct from the three historical exports and the three 2026 exports. Choose a new absolute path `PROOF` outside the repository.

```bash
set -eu
S=scripts/forecast-d03
D=docs/testing/forecast-d03
AJOUT="$PWD"
echo "a24585c6f7cf7ea84be9824cc67ca9e8bda72418bd45118b5602ca6caf8ed6cb  $D/freeze26.sha256" | sha256sum -c
sha256sum -c "$D/freeze26.sha256"
(cd "$NEW" && sha256sum -c "$AJOUT/$D/new26.sha256")
python3 -B -m unittest discover -s "$S" -p test_forecast26.py
mkdir "$PROOF"
cp "$D/new26.sha256" "$PROOF/"
python3 -B "$S/evaluate26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run"
code=0
python3 -B "$S/audit26.py" "$HIST" "$NEW" "$PROOF/new26.sha256" "$PROOF/run" > "$PROOF/rapport26.md" 2> "$PROOF/lecture26.log" || code=$?
echo "$code" > "$PROOF/status"
test "$code" = 2
grep -F 'distribution-idf 2026-05-03T16:00:00+00:00 diffère sur scale_mwh' "$PROOF/lecture26.log"
```

Proceed with the [separate re-reading](arrondi26.md#separate-re-reading), preserving the same paths. Compare the file fingerprints as shown in the table above. The historical D10 acceptance test remains tied to the 2025 campaign.
