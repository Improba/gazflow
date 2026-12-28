> English translation. [Original evidence file](protocole.md) preserved verbatim.

# D02 · Instantaneous estimation on MetroPT2

The `TP3` pneumatic panel pressure and the `Flowmeter` volumetric flow rate are two distinct instrumented channels from MetroPT2. They are masked together. At each recorded timestamp, the estimator receives only `TP2` (compressor pressure, bar), `Oil_temperature` (°C), and `Motor_current` (A) on the same line. `Reservoirs` (drier pressures), commands, alarms, and `Caudal_impulses` are excluded. No algebraic identity, no mass balance, and no density-flow conversion is used. The series measures an embedded compressed air module. It provides an empirical reference case of estimation for masked channels, without qualification of a meshed natural gas network. [MetroPT2 v2, INESC TEC](https://doi.org/10.5281/zenodo.7766691) · [Sensor Description, §2](https://link.springer.com/article/10.1007/s41060-026-01039-3)

## Extracts and chronology

The file `MetroPT2.csv` is announced at 1,209,663,443 bytes, under CC BY 4.0, MD5 `056e04fd1874eaef4697d6b6657502c3`. The reader requires HTTP 206 responses of 524,288 bytes starting from fixed byte positions, without downloading the full 1.2 GB. The complete file's MD5 fingerprint remains unchanged. SHA-256 hashes are computed locally for each range, the plan, and derived products. At both boundaries of each range, a line whose integrity cannot be verified by its separator is excluded. The file timestamps are preserved without timezone imposition, strictly increasing within each extract and across extracts. Gaps are counted and observations remain on original lines.

| Phase | Start of 524,288-byte ranges |
| --- | --- |
| Adjustment | 0, 12,096,634, 24,193,268 (approximately 0%, 1%, 2%) |
| Interval calibration | 60,483,172, 120,966,344 (approximately 5%, 10%) |
| Reserved test | 302,415,860, 604,831,721, 907,247,582 (approximately 25%, 50%, 75%) |

These positions sample different time periods without value sorting, without prior regime identification, and without using failure reports. Adjacent instants remain autocorrelated. The three test blocks are reported separately. Each complete line is preserved. A non-finite value or an unexpected missing or absent field renders the extract unreceivable.

## Estimation and fixed criteria

The three inputs are centered and scaled with respect to the calibration, using population standard deviation. A zero input variance leads to rejection. A ridge quadratic regression targeting the output uses the three linear terms, three squared terms, and three interaction terms. The penalty is `0,001 × nombre de lignes d’ajustement`, without penalizing the intercept. No future or past value windows feed the predictor. The predicted flow rate may be negative, for transparency since the direction and volumetric reference are not defined here. The absolute residuals from the single calibration determine the half-width per target, at the ceiling of `0,90 × (n + 1)` over n values, with at least 30 values. The result is conditioned by the observed operating regimes and no coverage guarantee is derived under autocorrelation.

The fixed reference is the measured median during calibration. Persistence reuses the last instantaneous estimate within the same block when it is older than 0 s and no older than 2 s. It receives no target value and does not traverse any gap exceeding 2 s. The three MAE values are also compared against the dates when persistence is available. The current prediction must strictly outperform both references in MAE on these dates. At least 95% of common dates and at least 90% of target coverage by the interval over all current estimates must be achieved. The criteria are identical for both pathways. Block-wise comparisons, bias, width, and the 95th percentile of absolute error remain descriptive. No metrological thresholds for pressure in Pa, mass flow rate, or safety are derived.

The model and its half-widths are fixed prior to test acquisition. The test separation writes two distinct artifacts. The estimation process opens only the masked inputs and the sealed model. The evaluator checks their fingerprints and the prediction log before reading the targets. Code `1` denotes a failure of a criterion and preserves the result. Code `2` indicates a reader rejection.
