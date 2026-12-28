# D02 · Preserve uncertainty when manometers diverge

The optional module [`conflict_window`](../../../back/crates/gazflow-study/src/conflict_window.rs) combines two results from the [pipe estimator](12-offline-estimation.md). It pertains to offline replay on a single quasi-steady-state trunk. The historical method, network calculation, and original call in D04 remain unchanged.

## Origin of the error

On the development profile R12, the median sensor exhibits a bias starting at minute 2 160. When flow data is missing at minutes 2 300 and 2 301, only the inlet pressure is directly usable. The median sensor can no longer be traced upstream to verify agreement with the inlet sensor. The estimator retains the upstream measurement and leaves the downstream value undetermined.

Upon return of the flow rate, the discrepancy widens the interval of the newly reconstructed pressures. The temporal regression weights each measurement by the inverse square of its uncertainty scale. Thus, the two isolated previous measurements can impose a very sensitive slope to noise. At minute 2 304, the pressure is fresh and a conflict is signaled. The historical window yields a downstream error of 307.959 Pa for a nominal half-width of 695.665 Pa (700.593 Pa since the correction of the window residual degrees of freedom, see below). The interval contains the target but the error exceeds the ceiling of 300 Pa.

## Decision rule

At the replay instant, the function `conflict_window::estimate` first requests the ordinary estimate. A window with fresh pressure and conflict alert also triggers instantaneous calculation on the same previously received readings. The function retains this instantaneous value if the following three conditions are met.

1. The instantaneous value confirms an ongoing conflict between the probes.
2. Both methods provide upstream pressure and have the same downstream availability status.
3. The nominal half-width of the upstream window is strictly less than that of the instantaneous value.

This rule preserves the uncertainty due to the current discrepancy. It combines the upstream pressure, its hydraulic propagation downstream, and the instantaneous intervals. The field `method` indicates `Snapshot` and the diagnostics from both methods are merged. In all other cases, the function returns the initial result unchanged. It neither modifies the freshness delay, nor the temporal support, nor the calibration. It uses no period parameter, incident date, seed, or hidden state.

## Development verification

The [comparative test](../../../back/crates/gazflow-study/tests/r12_periodic_fallback.rs) preserves the [acceptance test D02](../../testing/estimation-d02.en.md) on the [profile R12](../../testing/observation-prevision-r12.md) of phase 173 min and seed 913. The 4 200 decisions follow the 120 minute calibration. Six folds occur at minutes 2 160 to 2 162 and 2 302 to 2 304.

| Downstream measurement | Historical window | Window with fold |
|---|---:|---:|
| Mean absolute error over 4 191 common points | 35.171 Pa | 35.064 Pa |
| Maximum error over 4 194 restitutions | 307.959 Pa | 125.308 Pa |
| Minute of maximum error | 2 304 | 4 022 |
| Descriptive coverage of the intervals | 100 % | 100 % |
| Nominal half-width p95 | 2 707.374 Pa | 2 707.374 Pa |
| Duration p95 per call, Docker profile with two shared CPU cores | 61.495 µs | 76.881 µs |

Since the correction `n/(n − 2)` of the mean square residuals over the window (audit of studies, E-09), the nominal half-width p95 of the two windows decreases from 2 707.374 to 2 723.144 Pa (+0.58 %). The half-width of the worst minute with retraction, 4 022, decreases from 2 415.297 to 2 429.509 Pa (+0.59 %). Errors, coverage, and the six minutes of retraction remain unchanged. For the five replayed reserves, the half-width p95 increases from +0.53 to +0.78 %, while the minutes of retraction remain unchanged. The table retains the initial verification values.

Rollback relies on the window conflict flag. This flag compares each pair of sensors at 4σ at each anchoring point, without correction for the number of comparisons. On a long window with rapid sampling rate, it may therefore trigger without any actual defect (see [single pipe](12-offline-estimation.md#observability-and-estimation)). Rollback remains inactive unless the current snapshot also confirms the conflict.

Maintaining the last instantaneous result yields an average absolute error of 110.277 Pa on the intersection. The instantaneous estimate alone reaches 38.018 Pa on this intersection and a maximum of 116.748 Pa across its 4,192 restitutions. Both windows report the expected 2,158 conflicts under bias and publish the first two minutes of pressure loss with age indication. The following four minutes and the two instances with no flow remain without downstream estimation. The times come from a single execution and exclude replay management. The additional cost includes the second estimation when control is required.

A distinct test replaces all values with a pressure ramp at zero flow, at 50-second intervals. It verifies rollback after flow loss, the preservation of an alert on a previously suspect measurement, and the absence of change during an old pressure reading or a persistent conflict whose window already retains uncertainty.

The rule was designed after analyzing the failure of development. These results therefore do not measure its generalization. The success of the historical control confirms the reproduction of the failure. The candidate must separately satisfy the thresholds on each new realization. The rule does not identify the faulty sensor, does not guarantee nominal coverage, and may increase estimation noise if the instantaneous measurement is less precise. Validation on instrumented networks remains open.
