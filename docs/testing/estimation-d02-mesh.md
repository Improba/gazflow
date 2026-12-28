# D02 · Acceptance test R12 on a synthetic transport mesh

The [multi-loop acceptance test](estimation-d02-multiloop.md) extends this case to shared pipes. The [independent dynamic calculation](../science/validation/series/d02-dynamic/README.md) examines inventory variations.

The [fixed protocol](estimation-d02-mesh-protocol.json) precedes implementation and testing. The test verifies its SHA-256 `387e562ebb82595f86edba9cf10f29ba92f31e149fdd4595af40d917cd74b71d`. This acceptance test completes the [single pipe case](estimation-d02.en.md) without altering its criteria. [Assumptions and calculation](../science/model/estimation-d02-mesh.md).

## Independent analytical truth

Gas enters at A, joins D via paths A-B-D and A-C-D, then proceeds to E via D-E. The lengths of the two parallel paths are 40 km and 90 km, respectively, and the terminal branch measures 22 km. The second path is declared in reverse direction. Two distinct withdrawals at D and E vary every five minutes over three identical daily periods of 288 instants.

The equivalent loss coefficients for the two parallel paths are 400 and 900 million Pa²/(kg/s)². Equal losses and the total flow impose fractions of 0.6 and 0.4. The resulting equivalent coefficient is 144 million. The test reference uses these fractions and the analytical reduction directly, independently of the tree and loop-closure solution. For `i = 0`, A is at 6 MPa absolute, withdrawals are 2 and 8 kg/s, and the branches carry 6 and 4 kg/s. The expected absolute pressures at D and E are 5 998 799.879976 and 5 997 626.197088 Pa, respectively. The input archive excludes pressures at D and E and flow rates in the five pipes.

## Replay and reference cases

The archive contains three pressures: A, B, and C, and two external injections: D and E. Pressures are perturbed by a deterministic pattern of ±20 Pa. Point C exhibits a bias of +900 Pa starting at index 432. Declared standard deviations are 30 Pa and 0.005 kg/s. Injections are exact when available. Pressure B is missing at 285, pressure C is out of service at 470, and all pressures are absent from 310 to 313. Injection E is missing at 600, and injection D is faulty at 601.

The replay compares the current robust instant with a retrospective window of 20 minutes, including the current instant, with a maximum age of 10 minutes and an additional uncertainty scale of 20 Pa/min. A half-width exceeding 1,000 Pa triggers a diagnosis. The most recent available instant result is used as a reference on common instants, excluding the first date with no prior data. A second reference case independently verifies that the 24-hour persistence of true pressures is accurate over the last two noise-free days, i.e., 1,152 values at D and E. This past truth remains inaccessible to estimators.

Fixed criteria include a maximum error below 250 Pa for instantaneous values and below 350 Pa for the window, a strictly common absolute mean error below the persistence level, a descriptive coverage of at least 90%, and exact dates of protocol rejection. Balance tolerances are 10⁻¹⁰ kg/s and 0.1 Pa². The unperturbed case additionally checks the five pressures at 10⁻⁵ Pa and the five flows at 10⁻¹⁰ kg/s, in both declaration orders of the pipes.

## Counter-tests and reproducibility

Removing C-A preserves a tree enabling reconstruction. Removing D-E isolates E and prevents publishing the entire network. Tests also exercise null flow, backflow, a negative radicand, the presence of a second parcel, an undeclared injection or a declared injection twice, an erroneous unit or location, aggregates, a late arrival, complete absence of pressure, and a missing injection.

In the development container, from `back` with the `docs` folder from the repository accessible, execute

```sh
cargo test --locked -p gazflow-study --test mesh_estimation -- --nocapture
cargo test --locked -p gazflow-study --test state_estimation
```

The line `D02-MESH` publishes the effectives, errors, coverage, widths, discrepancies, residuals, and wall time of the common loop between the two methods, including the progress of replay and the benchmark checks. This time excludes archive construction and compilation. It does not represent an industrial cycle budget.

## Results as of December 17, 2026

Six tests have succeeded. The [benchmark record](estimation-d02-mesh-results.json) preserves the figures before rounding and the protocol fingerprint. On the **1,714 common hidden pressures**, i.e. 857 time instants at nodes D and E, the instantaneous value yields the smallest average absolute error. Rejections and the first instant with no prior value are excluded from this single comparative calculation.

| Method | Common average absolute error, Pa |
| --- | ---: |
| Preservation of the last available instantaneous result | 548.503 |
| Robust instantaneous result | 13.117 |
| Causal window | 15.486 |

The following indicators pertain to **all results published** by each method. The instant indices start at zero.

| Indicator | Instantaneous value | Window |
| --- | ---: | ---: |
| Hidden pressures published on 1,728 | 1 716 | 1 720 |
| Rejected instants | 310 to 313, 600 and 601 | 312, 313, 600 and 601 |
| Average absolute error, Pa | 13.113 | 15.495 |
| Maximum absolute error, Pa | 36.831 | 50.331 |
| Average nominal half-width, Pa | 926.421 | 1 312.604 |
| Maximum nominal half-width, Pa | 1 817.329 | 2 591.176 |
| Observed coverage | 100 % | 100 % |
| Instants flagged in discrepancy | 429 | 430 |

The two half-widths of the causal window were recalculated by replay on December 24, 2026, after correction `n/(n − 2)` of the mean square residuals of the window. They were 1,305.965 Pa and 2,580.927 Pa, corresponding to +0.51% and +0.40%. The [benchmark record](estimation-d02-mesh-results.json) holds these two values and preserves the wall time from the first record. All other indicators are identical.

The window has reconstructed the indices 310 and 311 from anchors that are respectively five and ten minutes old. It has reported expired anchors at indices 312 and 313. Both methods have rejected replacing missing or faulty injections at indices 600 and 601. The distinct persistence check at 24 has recovered exactly the periodic pressures without noise.

Both methods have respected fixed thresholds. The common maximum residuals at both measurements amount to 1.78 × 10⁻¹⁵ kg/s at nodes and 0.02205 Pa² on pipes. The wall-clock time for the common loop has been 0.437 s in the Rust non-optimized profile, within a four-processor container, with a single test thread. Full coverage is accompanied by half-widths significantly exceeding observed errors, particularly in the presence of bias. It does not demonstrate a 95% calibration on real measurements.
