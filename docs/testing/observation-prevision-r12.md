# R12 · Analytical profile observation and forecasting

As a fallback for the public series campaign, the [R12 register](../plans/plan-implementation-simone.md#register-of-23-use-cases) specifies an analytical hydraulic state with a hidden sensor and periodic demand over several 24 h days. This acceptance test uses the [D01](replay-d01.md) model, the [D02](estimation-d02.en.md) configuration, the [D03](forecast-d03/README.md) methods and the [D04](anticipation-d04-protocole.json) benchmark limits. It reads no public measurement files or previously opened datasets.

**Five successes out of five with conflict protection.** The original window satisfies two realizations. The maximum error across the five cases decreases from 376.56 to 140.91 Pa. This comparison applies to the pressure of a simulated pipe. It does not modify the [rejection on flow G3](../science/validation/series/h2-simnet-transfert/README.md).

## Profile and execution flow

The [Rust test](../../back/crates/gazflow-study/tests/r12_periodic_fallback.rs) generates 4,320 states per minute over three physical days. The initial phase is advanced by 173 minutes and pressure noise uses seed 913. The same periodic functions prescribe the downstream flow rate and upstream pressure. The oracle then computes pressure at each location using the quadratic analytical relation of D01. The D01 archive, provided to the estimator and forecaster, contains upstream, midsection, and withdrawal revisions as delivered. It contains no downstream pressure series. The comparison code receives the downstream truth separately after the estimations or forecasts have been issued.

- **D01 and D02.** The replay handles delay, duplication, correction, and gaps. The median calibration receives a 120-minute prefix and remains fixed at the beginning of the notation. Pressure losses cover minutes 1,800 to 1,805 inclusive, and flow losses occur at minutes 2,300 and 2,301. A +900 Pa bias appears at minute 2,160. The control also reinitializes the clock from a serialized checkpoint at this instant and compares the log and subsequent states. The variant without any pressure anchor exposes only the flow rate.
- **D04.** The model reconstructs the state using D02, then launches nominal and +40% variants for 15 and 60 minutes. The noise-free periodic case executes 47 hourly emissions starting from the 24th hour up to the 70th hour inclusive. The code verifies, for each node in the profile, correspondence with the D01 measurement from the same minute of the previous day, its identifier, and its availability at emission time. An artificial target modification and a late correction leave the initial emission unchanged. A subsequent emission uses the correction as soon as it is received. The rejection path calls the same API with a degraded archive. It checks the inclusive age of 60,000 ms, expiration at 60,001 ms, absence of pressure, bias conflict, flow loss, and incomplete history. Two missed time slots beyond the recovery window remain flagged. The two recovered slots regain the states, histories, and continuous window from the original path.
- **D03.** A self-contained [Python test](../../scripts/forecast-d03/test_r12_periodic_fallback.py) submits the analytical flow rate, sampled hourly over 38 days, to the existing API D03. It uses the D03 plan parameters and a synthetic selection period from 15 to the end of December 2024. Values are received two hours after the start of the slot. The reserved period runs from 1 to 7 January 2025 and includes a shifted variant of +2 kg/s on 1 January. The results include the best method selected before the reserved period, with scores on common slots and peak cohorts. The test modifies the labels on 1 January and verifies equality of the entire emission prefix up to the first emission of that date, including intervals. D03 operates here on a digital flow rate in kg/s. D04 uses the previous causal reference at the minute of its own API.

The original D02 criteria remain valid. Both methods must achieve persistence on the intersection, cover at least 90% of downstream pressures, and remain below a maximum of 175 Pa for the instantaneous case and 300 Pa for the window. The window publishes the first two states of the pressure deficit by signaling them. It rejects the next four states and the two states with zero flow. The D04 controls preserve 500 ms, 1 000 Pa, 10⁻¹² kg/s, and 0.001 kg for the budget, nominal pressure deviation, periodic demand deviation, and mass residual. Periodic demand is tested for exact equality. The lead or lag of the first nominal crossing is limited to 60 s at the numerical step.

## Results

The reference case R12 confirms the causal forecast path, rejections, and restart. The original D02 window fails the maximum criterion on this independent run. The threshold and profile are preserved.

| D02, downstream pressure hidden | Instantaneous value | Causal window | Persistence |
| --- | ---: | ---: | ---: |
| MAE over 4,191 common points | 38.018 Pa | 35.171 Pa | 110.277 Pa |
| Bias, all available restitutions | +23.653 Pa | +24.852 Pa | +19.384 Pa on common points |
| Maximum absolute error | 116.748 Pa | **307.959 Pa** | 892.965 Pa on common points |
| 95% coverage of nominal interval | 100 % | 100 % | |
| Half-width p95 | 1 912.064 Pa | 2 723.144 Pa | |
| Restitutions over 4,200 points | 4 192 | 4 194 | |
| p95 time per call, development profile | 7.771 µs | 32.042 µs | |

The two estimators detect the 2,158 bias instants where both pressures and flow rates are available. The largest error occurs at minute 2,304, with fresh pressure, immediately following the flow loss at minutes 2,300 and 2,301, and remains within the median bias. The estimated value is 5,992,178.385 Pa, with a true value of 5,991,870.425 Pa and a half-width of 700.593 Pa. At the two instances with no flow, only the upstream pressure can anchor the model. The window-weighted calculation strongly emphasizes these single anchors relative to two conflicting anchors with two sensors. The [rollback on instantaneous data in case of conflict](../science/model/d02-fenetre-conflit.md) applies to six instants and reduces the maximum error to 125.308 Pa on this same realization, now serving as a development set. The [comparative results](observation-prevision-r12-developpement.json) include the times of both variants from a second execution.

**Replay of December 24, 2026.** The window now corrects the mean square of its residuals by `n/(n − 2)`, as the consumption line consumes two degrees of freedom. This replay only modifies the half-widths of the window. The half-width p95 increases from 2,707.374 to 2,723.144 Pa (+0.58%), the half-width at minute 2,304 rises from 695.665 to 700.593 Pa, and that at minute 4,022 with rollback increases from 2,415.297 to 2,429.509 Pa. Errors, coverage, bias detections, the six rollback minutes, and threshold verdicts remain identical. The table above and the comparative results reflect the replayed values. The [reference record](observation-prevision-r12-resultats.json) remains that from the first launch, with its original value of 2,707.374 Pa.

D04 generates 188 complete windows. The 2,820 demand and upstream pressure nodes exactly recover the independent profile over 24 hours. The downstream pressure at nominal horizons every 60 minutes shows a MAE of 0.869 Pa, a bias of +0.110 Pa, and an absolute maximum of 1.665 Pa across 2,820 samples. The maximum mass balance is 4.33 × 10⁻⁹ kg. The first 24 window crossings at nominal 60-minute horizons match exactly at the numerical step level. The peak variant advances or adds two crossings among the compared horizon pairs. The measured maximum over the 47 continuous cycles is 140.472 ms. Both D04 tests are successful.

D03 selects persistence at the same hour from the previous day, for which the MAE, bias, and interval width are zero over the 168 periodic hours reserved. Weekly persistence is also exact. On January 1st, perturbed, the selected method shows a MAE of 2 kg/s, a bias of −2 kg/s, and a coverage of 0 out of 24. Across the 24 peaks of the variant, its MAE reaches 1.167 kg/s and its interval covers 10 values. The 745 emissions of the prefix remain identical with or without future perturbation. Test D03 passes with these observations, including the failure to cover in the atypical day case.

### Does a correction respond in time?

The [experimental variant](forecast-d03/variation.md) reduces the MAE of the perturbed day from 2 to 0.25 kg/s and covers 21 hours out of 24, with zero-width intervals. It arrives too late on a three-hour peak. On the [ODRÉ series](forecast-d03/variation-odre.md), the MAE of the peaks increases in nine out of ten cases. The initial decisions and D04 forecasts remain unchanged.

## Replay

In the backend container, run the Rust test since `/app/back`. In the repository, run the Python test with the standard library.

```sh
cargo test --locked -p gazflow-study --test r12_periodic_fallback -- --nocapture
PYTHONDONTWRITEBYTECODE=1 python3 -m unittest discover -s scripts/forecast-d03 \
  -p test_r12_periodic_fallback.py -v
```

The first Rust launch failed the D02 criterion within the window. The reference test now verifies the reproduction of this failure at minute 2 304. A second test checks the initial thresholds on the candidate. To verify only rejections, restart, and forecast D04, add filter `d04_` before `-- --nocapture`. The Rust test emits a JSON line per section. The [reference record](observation-prevision-r12-resultats.json) preserves the unrounded figures from the first launch. The Python test provides the four methods, the peak threshold, the denominators, and the evaluated intervals. The timing measurements concern the Docker development profile with two shared CPUs. They exclude disk persistence.

## D02 comparison on five reserves

The protocol preserves the thresholds, denominators, the 240 s window, and the two restorations with diagnostics at the beginning of the gap. Freeze the code and the criteria before opening five distinct `graine_u64:phase_minute` pairs. The phases are bounded between 0 and 1 439. Publish the SHA-256 fingerprint of the keys file and the identity of the candidate revision. At opening, replay the two methods on each key, including after a failure. Store the JSON lines of both policies along with the position of the maximum error and its diagnostics. The historical window publishes its verdict under `window_gate_passes`. The candidate must successfully pass each draw separately under the initial criteria.

```sh
GAZFLOW_R12_RESERVE="$CLE_SCELLEE" cargo test --locked -p gazflow-study \
  --test r12_periodic_fallback d01_d02_ -- --nocapture
```

## Results of the five draws after code freezing

The [complete records](observation-prevision-r12-reserves.json) contain the five pairs in the order of drawing. Both estimators processed the same 4,320 states per realization. No draw was excluded. The initial calibration instants are excluded from scoring. Both maxima pertain to the 4,194 outputs of the window. The mean is computed over the 4,191 common dates shared by persistence, the window, and the instantaneous data. All errors in the table are in Pa.

<!-- chiffres:reserves -->
| Draw | Phase (min) | Original maximum | Guarded maximum | Guarded mean absolute error | Persistence |
|---|---:|---:|---:|---:|---:|
| 1 | 930 | 181.14 | 129.10 | 34.89 | 117.89 |
| 2 | 663 | 376.56 | 134.31 | 35.28 | 124.48 |
| 3 | 692 | 360.91 | 140.91 | 35.05 | 124.71 |
| 4 | 1195 | 344.73 | 133.03 | 34.90 | 112.37 |
| 5 | 204 | 127.39 | 127.39 | 35.18 | 110.79 |
<!-- fin:reserves -->

The [conflict resolution mechanism](../science/model/d02-fenetre-conflit.md) activates six times per draw. Protected windows cover all available targets. This 100% coverage does not guarantee interval calibration. The five series modify phase and noise within the same synthetic family. Bias and interruptions remain at the same dates. The failure frequency does not transfer to a network. Variant D03 with an atypical day maintains a zero coverage.

For each draw, assign to `CLE_SCELLEE` the decimal seed from field `fixture.seed`, then the character `:` and phase `fixture.phase_minutes`. Preserve 64-bit integers without conversion to floating-point. The fingerprint of the five strings each ending with LF is `afa886fbc1537daeffae8db174a4cdda387d9c1a16419ff51ea82d85b2fbc384`. The sources of the test, the folder `gazflow-study/src`, and the Cargo lock have been checked before and after execution. The SHA-256 fingerprint of their record is `748133ea02bb21209ff6991704c491100d49080aa653b15f968ce07564809199`. The test reproduces the series locally in memory. The estimator code accesses only the replay of observations. These draws are now known.

The replay of December 24, 2026, with the corrected window by `n/(n − 2)` uses the five published keys, with fingerprint `afa886fb…` recovered. The table above remains unchanged: maxima, average errors, and persistence are identical, as are the rollback minutes and verdicts. Only the half-widths of the window increase. The p95 half-width increases from 2 699.117 to 2 717.755 Pa, from 2 743.553 to 2 758.229 Pa, from 2 701.102 to 2 722.043 Pa, from 2 711.614 to 2 728.708 Pa, and from 2 747.027 to 2 764.769 Pa, corresponding to +0.53% to +0.78%. The [complete logs](observation-prevision-r12-reserves.json) remain those from the execution after freezing, linked to the fingerprints of the sources at that time.

The memory test neither validates the persistent logging of the approved plan nor a minute cycle over three days. The model remains a horizontal isothermal quasi-steady pipe with an imposed analytical truth. Uncertainty D02 concerns the initial state and intervals D03 concern the hourly demand. Hydraulic forecast D04 has no probabilistic confidence interval.
