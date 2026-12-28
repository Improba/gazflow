# A-M30, calibration measurement dating

The reference case [a-m30-timestamps.patch](a-m30-timestamps.patch) adds a test to the historical engine as delivered based on L10 (`db35556`). The test network includes a source at 70 bar and a sink. Two independent steady-state calculations with drawdowns of 12 and 18 m³/s yield the observations. The historical calibration receives only a drawdown map. The reference case calls its prediction function with the two time-stamped observations.

| Timestamp (UTC) | Drawdown (m³/s) | Observation (bar) | Historical prediction (bar) |
|---|---:|---:|---:|
| 10 h | 12 | 69.6819368 | 69.6819368 |
| 11 h | 18 | 69.2820364 | 69.6819368 |

The test fails because the two predictions remain equal while the observations differ by approximately 0.400 bar. This reference case concerns the choice of state by timestamping. The twin experiment and the core ranking check of version v2 are described in the [L10 document](../../../model/09-calibration.md).

To reproduce in an isolated working copy based on `db35556`, apply the reference case and then run the test in Docker. The failure of the assertion on predictions is expected. The component `gazflow-legacy` no longer exists in the current revision: the command applies only to `db35556`.

```bash
git apply --unidiff-zero /chemin/vers/a-m30-timestamps.patch
docker compose run --rm back cargo test --locked -p gazflow-legacy --lib \
  a_m30_timestamps_select_distinct_predictions -- --nocapture
```
