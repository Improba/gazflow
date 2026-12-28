# D03 · Results of the reserve on demand variations

The candidate satisfies the **182 frozen criteria** out of 15 cases, each evaluated with a fixed delay of 2 hours and variable delays between 2 and 7 hours. Both methods produce a forecast for the 5,040 reserved time slots. The 140 prefix rejections yield exactly the same emissions, intervals included, when late observations are removed.

For the six abrupt level changes, the MAE over seven days decreases by 84% with fixed delays and by 79% with variable delays. The peak MAE decreases respectively by 84% and 77%. The peak thresholds are computed from the 14 days already observable at the start of each case.

| Window of abrupt changes | Peaks per mode | 24-hour persistence | Candidate, fixed delay | Candidate, variable delays |
| --- | ---: | ---: | ---: | ---: |
| Seven days | 1 008 | 0.620 | 0.101 | 0.133 |
| Points | 303 | 0.706 | 0.115 | 0.165 |
| First 24 hours of the change | 144 | 2.421 | 0.335 | 0.447 |

The absolute average errors in the table are in kg/s. Over the 15 cases, the seven-day MAE drops from 0.465 kg/s to 0.092 kg/s with fixed delays and to 0.117 kg/s with variable delays. The three reference cases satisfy the predefined margins for each day. The thresholds related to return to initial level and cumulative volume bias are assessed for each case.

With variable receptions, case R12 shows a two-hour increase. During the rise, the candidate has a MAE of 2.879 kg/s, compared to 2.927 kg/s for persistence. Over the 24 hours following the return, the candidate reaches 0.390 kg/s compared to 0.335 kg/s. This increase of 0.055 kg/s remains within the fixed margin of 0.10 kg/s set before the opening. The case illustrates the correction lag when a disturbance ends before its first measurement.

The observed coverage of the nominal interval at 90% reaches 86.5% with fixed delays and 85.9% with variable delays, compared to 78.3% and 78.4% for persistence. The average width of the candidate is respectively 0.102 and 0.147 kg/s, compared to 0.725 kg/s in both modes. These figures describe the intervals on this synthetic reserve. The verdict concerns the accuracy of point forecasts and causal checks.

## Reproduction from the deposit root

The [frozen protocol](protocole.en.md), the [open scenarios](reserve.json), and the [detailed report](resultats.json) are distributed together. The original report was written during the sole run. Use a new output path to reproduce the calculation.

```sh
python3 -B docs/testing/forecast-d03/variation-reserve/evaluate.py \
  --candidate scripts/forecast-d03/variation.py \
  --baseline scripts/forecast-d03/forecast.py \
  --output /tmp/gazflow-d03-variation-reserve.json
```

| File | SHA-256 |
| --- | --- |
| `gel.sha256`, communicated before the run | `6a35d177dec6e54bcb0686f9defcf9c69dc561b0426d6c82246c89d3fa1bf059` |
| `reserve.json` | `d99f5dec3da3de7d1d020c61b356cc85c9febdddd7d03a58d120562e0a317a31` |
| `resultats.json` | `93b10b049be062573a6e80c713bca6877e830c8591b681ba04253ff7dc60a612` |
