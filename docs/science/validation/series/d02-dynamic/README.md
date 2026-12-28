# R12 and D02 · Hidden pressure and flow on one or two dynamic loops

This experiment measures the error of a steady-state estimator when a portion of the gas stored in the pipes actually varies over time. The [first draw protocol](https://github.com/Improba/gazflow/blob/2561f0a009eef719dece1eccf5f79a5ad3d50fae/docs/science/validation/series/d02-dynamic/protocol.json) carries the SHA-256 fingerprint `74437153b6f4ba95337585fe439e2e97b8a2ffd666e46b6dfd9138305de771e1`. The inversion sources and criteria were fixed prior to the reference calculation. The test uses new synthetic excitations.

## Replay after extension to coupled loops

The [replay protocol](protocol.json) carries the SHA-256 fingerprint `c368a7fc8b8e23332e09ad74bf3098877bb6bab8689322aace9577a7d43a7563`. Only the fingerprints of the two Rust sources of the estimator have changed. The Python reader and the Rust example verify this new fingerprint. The criteria, case, reference, and expected rejections remain unchanged. To reproduce the first version identically, use the revision `2561f0a` of the repository along with its protocol.

The replay of December 20 on the visible archive fingerprint `e5d6305f9e360c96e9a2580d1718945b55c94a48de4c379263f3d164e38b0393` compares tables `snapshot` and `window` against the calculation from December 17. The 289 reports from each of the two methods, including rejections, match entirely. The duration and fingerprint of the protocol are beyond comparison. This non-regression check applies to a single loop. The [new analytical attempt](../../../../testing/estimation-d02-multiloop.md) examines loops sharing pipes.

## Revision of December 24, 2026: correction of the estimator.

Re-examination of the studies from December 24, 2026, led to three corrections of the estimator, decided by the protocol author. The causal window width now corrects the mean square residuals of the line by `n/(n − 2)`, as the line consumes two degrees of freedom. A measured injection without declared standard deviation is excluded, as is a pressure. Calibration of a probe offset now requires ten coincidences instead of three. Only the first correction applies to this series: injections in it declare 0.08 kg/s and no calibration is used.

The [single-loop protocol](protocol.json) now carries fingerprint `b6c7923138ab51f04af0c8a139cabda2131ae864e9dd817524767b45d28dd83b`, and the [two-loop protocol](coupled.json) carries `c52c21031bfb09dda4e28fffeced4977f292894ba089e6ccc84f09c40223f3aa`. Only the fingerprints `mesh_sha256` and `d02_sha256` from the two Rust sources of the estimator have changed. The [source check](frozen.py) and the Rust example verify these new fingerprints. The criteria, cases, reference, and expected rejections remain unchanged. To reproduce the previous version identically, use revision `0560cddf` of the repository.

Both runs have been regenerated from their public `nonce`. Observations recover their published fingerprints: `e5d6305f…` for a single loop and `ca948162…` for two loops. The `0560cddf` estimator, recompiled separately, reproduces exactly the fingerprints of folders `661d63a3…` and `67f0512b…` in the table below. The revised estimator changes only the window method:

| Magnitude, window method | One loop, before | One loop, after | Two loops, before | Two loops, after |
|---|---:|---:|---:|---:|
| Average half-width in pressure, Pa | 4 635.88 | 4 675.90 (+0.86 %) | 4 606.60 | 4 642.32 (+0.78 %) |
| Maximum half-width in pressure, Pa | 9 248.32 | 9 303.71 (+0.60 %) | 9 498.76 | 9 554.69 (+0.59 %) |
| Frame variation, median / maximum | | +0.86 % / +5.09 % | | +0.81 % / +8.42 % |
| Frames with `wide_interval` | 277 | 278 | 274 | 280 |

The `n/(n − 2)` factor is larger when the window has few anchor points, leading to an increase up to 8.4% over a frame. Out of 285 frames published by the window, 281 show an increase in half-pressure widths. Seven frames exceed the `wide_interval` diagnostic threshold of 1,000 Pa: index 89 for one loop, indices 49, 102, 104, 140, 142, and 143 for two loops. The half-flow widths, errors, rejections, coverage, and instantaneous methods are identical. All four comparisons pass all criteria. The verdicts remain unchanged.

| Draw | SHA-256 common of the `[snapshot, window]` folders after review |
|---|---|
| One loop | `7cfb4e270ee2c47bc02f63bb49b7917c92201ad0d8d4802b5cbc60557fe49306` |
| Two coupled loops | `b1012d04eb5ed02fb47a398f2c200448e0ee3d93964dbcb10aec49653951de7c` |

The [report for two loops](coupled-result.json) is that of this replay. This replay is a non-regression on public seeds, not a new blind draw. The reference was generated on the host, using a local Python environment with identical versions (Python 3.12.3, NumPy 2.4.3, SciPy 1.17.1) and a computation thread. It was not generated within the isolated container prescribed by the procedure. Its physical checks and target fingerprints match the December 20 report. The estimates were computed within the backend container, based solely on observations.

## Two coupled loops, draw from December 20, 2026

**What do we gain by preserving the latest pressure measurements?** The window provides two additional estimates, at indices 76 and 77, with pressure data dating back at most ten minutes. At common timestamps, the instantaneous estimate is slightly more accurate in pressure. Both methods reduce error compared to retaining the last available instantaneous estimate prior to each timestamp.

<!-- chiffres:coupled -->
| Quantity | Method | Mean absolute error (282 shared timestamps) | Persistence | Maximum | Coverage |
|---|---|---:|---:|---:|---:|
| Pressure (Pa) | Snapshot | 246.13 | 1645.13 | 938.00 | 283/283 |
| Pressure (Pa) | Window | 252.94 | 1645.13 | 1041.34 | 285/285 |
| Mass flow (kg/s) | Snapshot | 0.03137 | 0.23551 | 0.06912 | 283/283 |
| Mass flow (kg/s) | Window | 0.03137 | 0.23551 | 0.06912 | 285/285 |
<!-- fin:coupled -->

The [two-loop protocol](coupled.json), fixed prior to sampling, adds a 6 km pipe from B to C with a diameter of 0.4 m. The periods of demand variations are halved, with linear interpolation every quarter hour. The pressure at D and the flow rate at the inlet of pipe DC remain masked. A single sampling run was performed. Predictions were sealed prior to annotation, stored in separate containers without network connectivity, using a single computational thread. The [complete report](coupled-result.json), replayed on December 24th with the revised estimator, preserves the sampling run, versions, fingerprints, rejections, and errors both before and after the 2,500 Pa bias applied to pressure at C.

The dynamic reference increases from 18 to 36 cells. The maximum differences between the two resolutions are 3.55 Pa and 0.000025 kg/s, rounded up. The linepack varies by 580 kg. All four comparisons pass the initial criteria. The 100% coverage is accompanied by average half-widths of 3,481 and 4,642 Pa in pressure (4,607 Pa for the window prior to the revision on December 24). It therefore does not demonstrate good calibration of 95% confidence intervals. This synthetic passive network does not resolve the [observed overshoot on H₂-SimNet](../h2-simnet-transfert/README.md).

To reproduce this test, define `D02_CASE=coupled` in **each** container of the [procedure](#reproduce-without-revealing-targets-to-the-estimator). Use `--replay-seed` with a JSON file containing the field `nonce` set to `4462f3ce6775e5c481338f13e4d0e35f`. Without this environment variable, the procedure uses the initial loop described below. The computation duration is part of the serialized predictions and may alter their fingerprint.

## Choice of reference

The [two H₂-SimNet failures](../h2-simnet-d02/results.md) remain recorded. They provide no calibration or validation data for this test. At the time of the first study, the [inventory D01](../h2-simnet/README.md) did not allow certain localization of the `center` and `up` model channels. The number of sensors does not match the number of columns. The [subsequent audit of raw exports](../h2-simnet-transfert/README.md) identified PS1 and MFS3. The [series TRR154](../../transient/b05/README.md) document boundaries and initial conditions. The [digitized points of the triangle](../../transient/osiadacz_triangle/README.md) provide pressure values. The examined components therefore do not yield a new dated trajectory linked to the two targets located on a passive loop.

The [independent method B05](../../transient/b05/reseaux-passifs.md) computes an initial state in pressure squared and flow rate, then advances the trajectory using volume-finite differencing with shifted cells and Radau IIA integration. It preserves local linepack and inertia. The [reconstruction D02](../../../model/estimation-d02-mesh.md) employs steady-state continuity and loop closure by dichotomy, followed by a robust anchoring. Both codes share physical parameters. The temporal computation, its discretization, and circulation calculation are distinct. No GazFlow trajectory provides the setpoints.

## Cases and measurements

On the initial loop, paths A-B-D and A-C-D total 12 and 18 km, respectively. The declared direction of conduit `dc` is from D to C. Node A is fixed at 5 MPa absolute. Nodes B and D withdraw according to three phase-shifted harmonics, linearly interpolated between nodes spaced every 30 minutes. Three phases are determined by a single sealed draw prior to the first resolution. No phase is selected after examination of the result. The ideal gas isotherm has a wave speed of 400 m/s. The Darcy factor is 0.012 on each of the four horizontal pipes of 0.4 m diameter. D02 uses coefficient `K = λ c² L / (D S²)` with S as cross-sectional area. The geometric file roughness does not affect this imposed closure.

The reference reproduces 289 time points spaced by 300 s, including the daily bounds. Both meshes-initially 2 km cells, then 1 km cells-with maximum time steps of 60 s and then 30 s-must fully cover the day. The maximum difference between meshes must remain no more than 100 Pa for the hidden pressure and 0.02 kg/s for the hidden flow. The Mach number ceiling is 0.20, the maximum linepack deficiency is 0.01 kg. The linepack amplitude must reach 1 kg, and the difference between `dc` inlet flows at ports must reach 0.001 kg/s. These checks exclude a reference case without resolved accumulation.

The targets are the **absolute pressure at node D** and the **signed flow rate at the inlet of dc**, on the fine mesh, side D. A pipe that can fill or empty means the port choice matters. D02's steady-state flow is compared to this port. Archive D01 contains only pressures at nodes A, B, and C, and external injections at nodes B and D, with negative signs for withdrawals. The external flow at D differs from the internal flow of `dc`. No pipe flow data is available for inversion. The UTC clock starts at the fictitious Unix origin. Measurement reception.

The [generator](prepare.py) uses the first 64 bits of SHA-256, in big-endian order, divided by 2⁶⁴. The phase keys are the draw and the letters a, b, and c, separated by a slash. For noise, the key is `0/nom-indice`. The centered uniform noise has a nominal standard deviation of 100 Pa or 0.08 kg/s. It is a benchmark perturbation. C introduces a bias of +2,500 Pa starting at index 144. Isolated measurements are missing or suspect. Three pressure values are missing at indices 76 to 79. An injection is missing at 155, and another is invalid at 156.

## Decision before opening targets

The [Rust example](../../../../../back/crates/gazflow-study/examples/estimate_d02_dynamic.rs) advances D01 chronologically and compares the robust snapshot to the causal window of 20 minutes. Freshness and dispersion choices come from the [analytical benchmark](../../../../testing/estimation-d02-mesh.md). No calibration is performed on this day. The snapshot must reject the six instants without essential measurements. The window must retrieve 76 and 77 with ages of 5 and 10 minutes, respectively, and then reject 78 and 79 for age and 155 and 156 for lack of exploitable injection. Internal residuals must remain at most 10⁻¹⁰ kg/s and 0.1 Pa².

The [reader](score.py) compares the four method-target pairs under the same requirements. At the 282 common dates, the mean absolute error must be strictly less than that of maintaining the last available instantaneous result **before** the current date. On all dates published by each method, including historical anchors, the nominal intervals must cover at least 90% of the values. The maximum absolute error must remain at most 5,000 Pa or 0.5 kg/s, limits inherited from benchmark B05. Scores before and after bias appearance remain descriptive. Excessive uncertainty, discrepancies, coverage losses, and rejections remain visible. The intervals of D02 do not model the error due to inertia or linepack. Their observed rate is insufficient to demonstrate calibration.

## Re-read after adding mass unit

The [integrated monitoring](../../../../testing/surveillance40.md) adds `Kg` to the enumeration of D01 units. For a new pass, the [source check](frozen.py) verifies the exact fingerprint of the current file and reconstructs in memory the previous source by removing this single entry. The fingerprint of this reconstruction must match that of the initial protocol. The new manifest identifies the files actually used. The [historical report](coupled-result.json) preserves its own manifest, including versions of D01 and the validator. The [tests](test_dynamic.py) verify both versions and reject any additional modifications.

The replay of December 21 uses only the observations from the two-loop draw. The fingerprint of the original prediction file matches the published report. The 289 instantaneous folders and the 289 windowed folders, including rejections, remain identical after JSON decoding. Only `elapsed_ns` changes. This is a regression-free verification on the same draw.

## Re-reading after reconstruction of missing injections

The [reconstruction of missing injections](../../estimation54/README.md) generalizes the `mesh.rs` tree to multiple fixed pressures. The ordinary calculation retains a single root and closed loops. The fingerprint of the protocol continues to designate the original estimator, and the [source check](frozen.py) names separately the current version.

The replay of December 22 regenerates both draws from their `nonce`. The fingerprints of the observations match those already published. The revisions `9686cb1` and `f7700d6` of the engine, compiled separately, produce the same 289 instantaneous folders and 289 windowed folders for each draw, including rejections, after JSON decoding. Only `elapsed_ns` changes. This regression check provides no additional validation and does not cover the new reconstruction.

| Draw | SHA-256 common of folders `[snapshot, window]`, sorted keys, no spaces |
|---|---|
| One loop | `661d63a3952198ad2a830a984248f5ff0a995896b17885c8059bb4125cd52c15` |
| Two coupled loops | `67f0512bec53398c7c307a62e64105fe1030b1b957bac14fb6ba7ca052dafc2e` |

## Reproduce without revealing targets to the estimator

Use bounded temporary containers, a single computation thread, without network access during the test. Mount the deposit as read-only at `/app` and a new evaluator directory at `/evidence`. The first container requires Python 3.12, NumPy 2.4.3, and SciPy 1.17.1. Set OpenBLAS, MKL, OpenMP, and Rayon to single-threaded mode. Keep fingerprints outside working directories. The protocol checks its sources in [frozen.py](frozen.py).

```bash
D=/app/docs/science/validation/series/d02-dynamic
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/prepare.py" /evidence
```

The generator writes `reserved/seed.json` before any computation. Preserve this file, including after a shutdown. For replaying an existing run, add `--replay-seed /chemin/seed.json` using a new directory. The value of `nonce` is sufficient. Retrieve `manifest_sha256`.

For prediction, use the backend container without access to the evaluator's directory. Mount only the subdirectory `measurements` as read-only at `/measurements` and an empty directory `predictions` at `/predictions`, in addition to the project and its build volumes. From `/app/back`, execute

```bash
cargo build --locked -p gazflow-study --example estimate_d02_dynamic
target/debug/examples/estimate_d02_dynamic < /measurements/observations.json > /predictions/estimate.json
```

Upon returning to the evaluator, provide the retrieved fingerprint as `MANIFEST`. The first command opens no hidden values. Report its `commit_sha256` to `COMMIT` before the second step.

```bash
D=/app/docs/science/validation/series/d02-dynamic
python3 -B "$D/score.py" commit /evidence "$MANIFEST"
python3 -B "$D/score.py" score /evidence "$COMMIT"
```

The verdict written to `verdict.json` includes physical checks, fingerprints, scores, and the draw for reproducibility. A status 1 with a negative verdict preserves failure. Without a verdict, a preliminary check or technical step has failed. Fingerprints detect changes between phases if their values have been preserved separately. They do not alone prove volume isolation. This test neither qualifies field measurements, an active network, mixing, nor an operational installation.

## First draw on December 17, 2026

The reference generation and prediction calculations occurred in separate containers without network access. The Rust calculation had access only to observations, not to reference results. The four comparisons pass the predefined numerical conditions before target opening. This first execution used four CPU cores and Rayon set to four, with matrix calculation libraries limited to single-threaded mode. The reproducibility protocol specifies a single thread for the entire computation.

| Quantity | Method | Mean absolute error at the 282 common instants | Preservation of the last instantaneous value | Maximum over all predictions | Covered values |
|---|---|---:|---:|---:|---:|
| Pressure (Pa) | Instantaneous value | 250.27 | 863.50 | 875.47 | 283/283 |
| Pressure (Pa) | Window | 258.99 | 863.50 | 811.23 | 285/285 |
| Flow rate (kg/s) | Instantaneous value | 0.03354 | 0.11895 | 0.08604 | 283/283 |
| Flow rate (kg/s) | Window | 0.03354 | 0.11895 | 0.08604 | 285/285 |

The window retrieves indices 76 and 77, then rejects 78, 79, 155, and
156. Its pressure interval has an average half-width of 4 636 Pa, compared to 3 495 Pa for the instantaneous case. A 100% coverage is compatible with overly wide intervals. The negative results from the [statistical reconstruction on H₂-SimNet](../h2-simnet-d02/results.md) remain unchanged.

| Object | Value |
|---|---|
| Drawn after annotation, field `nonce` | `eba60c9e0e03271184df1d7dedece61e` |
| SHA-256 of the manifest | `715bbed7dde01937c0aeb4aaa5911b6ffac2030ddf0f583b55eaf42de6b18865` |
| SHA-256 of the seal | `256fffb10b6448152d40e7f3b6bc498707bee4826fa5b2ffa3475a29f5f2b618` |
| SHA-256 of the report | `c35c22f545b784d93806efb9ac1632367962c0dd50670170f8134eeadfb9beae` |
