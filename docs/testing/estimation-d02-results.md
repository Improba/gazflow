# D02 · Hydraulic estimator results

The [R12 protocol](estimation-d02.en.md) was frozen prior to implementation with SHA-256 fingerprint `f19625dad3ca9dae853da6274808c924486aac2930a30ac24ed6cdb41f6c5bc2`. The first test launch fails due to the absence of the module. The proof uses an [independent analytical solution](replay-d01.md) for the quasi-steady-state model of a single pipe. The downstream pressure remains reserved for evaluation.

| Downstream measurement | Robust instantaneous adjustment | Causal window |
|---|---:|---:|
| Mean absolute error over 4 191 common points | 38.175 Pa | 35.532 Pa |
| Absolute error p95, across all restorations | 105.562 Pa | 91.958 Pa |
| Maximum absolute error, across all restorations | 116.944 Pa | 298.926 Pa |
| Coverage of the nominal interval | 100 % | 100 % |
| Half-width p95 of the interval | 1 926.929 Pa | 2 739.846 Pa |
| Downstream states published on 4 200 | 4 192 | 4 194 |
| Published states with diagnostics | 2 158 | 2 160 |
| Median / p95 time per call, profile `dev` | 20.113 / 24.996 µs | 74.775 / 90.792 µs |

The half-width p95 of the window was recalculated by replay on December 2026, 24, after correction `n/(n − 2)` of the mean square of the residuals of the window. It amounted to 2 720.805 Pa, i.e. +0.70 %. The errors, coverage, published states, and diagnostics are identical. Maintaining the last instantaneous result yields 110.427 Pa of average absolute error on the same points. It preserves each available numerical value, including flagged values. Both estimators satisfy the predefined thresholds of the reference case. The window restores two flagged states within the six-minute gap, whose maximum error approaches the ceiling of 300 Pa. It improves the mean error and widens the bias interval. No 2 158 bias instants at simultaneously available flow and pressure are missing. For the two dates without flow, both methods leave the downstream undetermined. Restarting the replay at minute 2 160 exactly preserves the remaining results and their log.

## Reproduction

Build the example with `cargo build --offline --locked -p gazflow-study --example estimate_d02` in the local image. Mount `target/debug/examples/estimate_d02` or its volume in three distinct offline containers. The timing measurements from the table pertain only to the Rust estimation call within a development container. They exclude container startup, data reading, and cold restart replay.

```sh
estimate_d02 prepare /proof
estimate_d02 estimate /observations.json /run.json
estimate_d02 score /run.json /truth.json
```

The first command produces two files. Mount only `observations.json` read-only in the estimation container, then provide `truth.json` separately to the scoring container. The SHA-256 fingerprint of the observations is `33fa50dc140f83568200aa2bd6b8aeef12eaf009f644f55f8c2fc0fcbad6a408`. The SHA-256 fingerprint of the downstream reference is `4bcbc92d37601e2b47bd8ce4d050e1048b999977ecb765faa6a3309ffc34b983`. The serialized durations in `run.json` vary between runs.

The [model](../science/model/12-offline-estimation.md) applies to a quasi-steady-state pipe. Accuracy on an instrumented network and command reconstruction remain to be established. The [statistical acceptance test H₂-SimNet](../science/validation/series/h2-simnet-d02/results.md) fails the criteria on both masked sensors.
