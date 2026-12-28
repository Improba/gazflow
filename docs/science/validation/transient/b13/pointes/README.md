# How reliable is a simulation with a maximum step of one hour?

**Key finding.** Checking a day only on the hour can hide a dip. At 1%, the fine-step calculation drops 139.64 kg below the neighboring readings. At 10%, both adaptive methods stop at noon with the benchmark settings.

[Measurements, diagnostics and fingerprints](mesures.json) · [Initial B13 test](../README.md) · [Numerical method](../../../../model/07-numerics.md)

The GasLib-135 network here has 29 stations in forced bypass. Withdrawals rise linearly until noon and then return to their initial value at midnight. Only the peak height varies. The test uses the engine published in f20088e with a local launcher derived from the [D14 benchmark](https://github.com/Improba/gazflow/blob/f20088ebd23ad72e844e9d8746efd49087753e98/back/crates/gazflow-io/benches/d14_full_networks.rs). This variant treats the multiplier for negative injections as a parameter. The three values are 1.0001, 1.01 and 1.10. The launcher computes result fingerprints outside the timed interval.

## Runtime with a 3,600 s step limit

Five measurements after warm-up, with two threads on a shared workstation and alternating method order. Process time includes initialization, export and checks, among other tasks. The 2 s threshold applies to simulation time. The times in this table do not apply to the 300 s reference case.

| Peak | Method | Median simulation time (s) | Range (s) | Under 2 s | Median process time (s) |
| --- | --- | ---: | ---: | ---: | ---: |
| 0.01% | Step doubling | 0.766 | 0.748 to 0.883 | 5/5 | 0.958 |
| 0.01% | Embedded | 0.278 | 0.274 to 0.293 | 5/5 | 0.461 |
| 1% | Step doubling | 2.280 | 2.157 to 2.385 | 0/5 | 2.526 |
| 1% | Embedded | 1.567 | 1.450 to 1.642 | 5/5 | 1.923 |

At 1%, only the embedded estimator keeps simulation time below 2 s in all five trials. The full process takes less than 2 s only three times out of five. Allowing 3,600 s does not force hour-long steps. Accepted steps range from 662 to 3,600 s for step doubling and from 149 to 2,400 s for the embedded method, rounded to the nearest second. Fingerprints of full trajectories, outputs and final states match across runs of each configuration.

## Accuracy at the 24 common hourly times

The [B13 numerical protocol](../README.md) requires a comparison without interpolation across 135 pressures, 170 flow rates and network gas inventory. Maximum absolute differences from the fixed 75 s step must stay within 100 Pa, 0.01 kg/s and 10 kg. The balance residual at 24 h must stay within 1 g. These criteria compare two discretizations. They do not measure accuracy against field data.

| Peak | Step limit (s) | Method | Accepted / rejected steps | Pressure (Pa) | Flow (kg/s) | Inventory (kg) | Balance (g) | Criteria met |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: | --- |
| 0.01% | 3600 | Step doubling | 24 / 0 | 0.0615 | 0.00000252 | 0.0403 | 0.0034 | yes |
| 0.01% | 3600 | Embedded | 24 / 0 | 0.3191 | 0.00001423 | 0.1514 | 0.0040 | yes |
| 0.01% | 300 | Step doubling | 288 / 0 | 0.0003 | 0.00000007 | 0.0002 | 0.0114 | yes |
| 0.01% | 300 | Embedded | 288 / 0 | 0.0015 | 0.00000010 | 0.0010 | 0.0070 | yes |
| 1% | 3600 | Step doubling | 40 / 6 | 0.5667 | 0.00003325 | 3.4860 | 0.0050 | yes |
| 1% | 3600 | Embedded | 60 / 9 | 1.2060 | 0.00004844 | 4.7260 | 0.0173 | yes |
| 1% | 300 | Step doubling | 288 / 0 | 0.0291 | 0.00000683 | 0.0209 | 0.0097 | yes |
| 1% | 300 | Embedded | 290 / 2 | 0.1218 | 0.00001200 | 0.1039 | 0.0040 | yes |
| 10% | 3600 | Step doubling | - | - | - | - | - | incomplete |
| 10% | 3600 | Embedded | - | - | - | - | - | incomplete |
| 10% | 300 | Step doubling | - | - | - | - | - | incomplete |
| 10% | 300 | Embedded | - | - | - | - | - | incomplete |

Both fixed-step references, 150 s and 75 s, must cover the entire day without step reduction and meet the balance criterion. Differences between them must stay within one quarter of each of the three thresholds. The same references apply to both step limits.

| Peak | Pressure (Pa) | Flow (kg/s) | Inventory (kg) | Reference adequate |
| --- | ---: | ---: | ---: | --- |
| 0.01% | 0.0003 | 0.00000007 | 0.0002 | yes |
| 1% | 0.0291 | 0.00000683 | 0.0209 | yes |
| 10% | 0.3100 | 0.00005865 | 0.2006 | yes |

## Why do the 10% calculations stop at noon?

At noon, the demand slope changes sign. In all four attempts, normalized local error exceeds 1 at the smallest step allowed by the benchmark, 60 s. It reaches 1.806 for step doubling and about 18.78 for the embedded estimator. The performance comparison excludes the runtime of interrupted simulations.

**Additional diagnostic chosen after these failures.** Only one parameter changes for the adaptive 10% calculations. The requested minimum step drops from 60 to 15 s. The mesh, tolerances, thresholds and both references stay the same. Each configuration runs once. The 60 s lower bound belongs to the D14 benchmark. The engine's [StepControl](../../../../../../back/crates/gazflow-core/src/options.rs) default is 0.1 s.

| Step limit (s) | Estimator | Runtime for 24 h (s) | Accepted / rejected steps | Maximum inventory difference (kg) | Decision |
| ---: | --- | ---: | ---: | ---: | --- |
| 300 | Step doubling | 21.923 | 314 / 12 | 0.178 | Numerical criteria met, budget exceeded |
| 3,600 | Step doubling | 6.346 | 81 / 20 | 11.585 | 10 kg threshold and budget exceeded |
| 300 | Embedded | - | - | - | Stopped at noon |
| 3,600 | Embedded | - | - | - | Stopped at noon |

For the embedded estimator, the [reserve for step doubling](../../../../model/07-numerics.md#inverse-courant-floor-and-reuse-of-factors) raises the effective minimum to 19.856 s. The normalized error there still reaches about 6.21 for both step limits. In this first series, the only 10% calculation that meets the numerical criteria uses step doubling with a limit of 300 s. It remains well above 2 s. These diagnostics leave both the first series' rejections and the default method unchanged.

The [21 December refinement](raffinement.md) adds limits of 900 and 1,800 s, a 37.5 s reference and a mesh sensitivity check. It retains the thresholds from the first series.

## What hourly values can hide

Using only the 75 s reference trajectory, we measure how far the minimum or maximum within each hour falls outside the range between the two hourly readings. The table shows the largest excursion for each quantity. The calculation covers 23 full hours from 1 h to 24 h because the record lacks the state at 0 h. No interpolation is used. Extrema lasting less than 75 s may also escape detection.

| Peak | Pressure (Pa) | Flow (kg/s) | Inventory (kg) |
| --- | ---: | ---: | ---: |
| 0.01% | 0.1327 | 0.00001839 | 1.4310 |
| 1% | 12.9797 | 0.00179425 | 139.6406 |
| 10% | 176.7771 | 0.01463734 | 1119.1857 |

![Inventory dip at the 1% peak between 21 h and 22 h](../../../../../assets/stock-horaire.svg)

At 21 h 38 min 45 s, the inventory on the 75 s trajectory falls 139.64 kg below the lower of the two hourly readings. This dip between 21 h and 22 h exceeds the differences of 3.49 and 4.73 kg measured between the methods and the reference at common hourly times on the same day.

These excursions quantify the information lost in an hourly display. They are calculated independently of each method's numerical error. A correct mass balance alone cannot guarantee accurate inventory at every instant.

## Reproducing the tests

The [measurements](mesures.json) identify the `f20088e` engine, input files, both launchers and trajectories. The shared workstation uses an Intel Core Ultra 7 155H, a two-CPU quota without affinity and two Rayon threads. The calculation uses fixed tabulated gas properties, 3,533 cells, 141 pipes and 29 forced bypasses. The demand curve was constructed for this benchmark. No SIMONE runtime under identical conditions is available.

1. Prepare a working copy of the measured revision and the dataset according to the [D14 protocol](../../../benchmarks/d14-full-networks/README.md). Keep this script directory separate. Apply the [launcher patch](lanceur.patch) only to `back/crates/gazflow-io/benches/d14_full_networks.rs` in the copy using `patch --fuzz=0 back/crates/gazflow-io/benches/d14_full_networks.rs < lanceur.patch`. The engine remains unchanged. Check the resulting file's SHA-256 against `launcher_60.overlay_sha256`.
2. In the development container, build from `back` with `cargo bench --locked -p gazflow-io --features nlp-ipopt --bench d14_full_networks --no-run`. Use the binary reported by Cargo. The benchmark requires `sha256sum`. The extra fingerprints are computed by streaming the data after simulation.
3. Run the calculations sequentially in a container limited to two CPUs. For each of the factors `1.0001`, `1.01` and `1.10`, run the nonadaptive references at 150 and then 75 s. Next run both adaptive estimators at 3,600 and then 300 s. Use a fresh directory per run and set the variables in the following block. The value `doubling` selects the default branch and `embedded` selects the embedded pair.

```sh
export RAYON_NUM_THREADS=2 GAZFLOW_D14_WORKERS=2
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
export GAZFLOW_D14_DATASET=GasLib-135 GAZFLOW_D14_STUDY=transient GAZFLOW_D14_SCENARIO=published
export GAZFLOW_D14_OUTPUT_EVERY=3600 GAZFLOW_D14_ON_DEMAND=0
GAZFLOW_D14_RAMP_FACTOR="$factor" GAZFLOW_D14_MAX_STEP="$step" \
GAZFLOW_D14_ADAPTIVE="$adaptive" GAZFLOW_D14_ESTIMATOR="$method" \
GAZFLOW_D14_DUMP="$dest/samples.json" "$D14_BINARY" --bench > "$dest/record.json"
```

Use `adaptive=0` for fixed steps and `adaptive=1` otherwise. Exit code 1 may indicate a runtime overrun or a solver error. Inspect `outcome` and check for the complete trajectory. Group the four variants by factor and step limit. The `compare` function in the [B13 reader](../audit.py) uses the keys `fine`, `coarse`, `default` and `embedded`. Pass it the samples at the 24 exact hourly times and the absolute end-of-day balance residuals. Retain incomplete variants in the diagnostics. The original single-thread launcher retains its own checks.

4. For each method that completed with a 3,600 s limit, discard one warm-up run and retain five repetitions in alternating order, starting with step doubling in the first measured pair. Simulation time is the `duration_ms` field. Process time runs from launch to executable termination. The first collection script skipped the repetitions and failed after writing the matrix. A separate command ran the missing repetitions. The trajectories, signatures and measurements in the original matrix were checked separately.
5. For the 10% diagnostic, in the modified launcher copy, replace only `min_seconds: 60.0,` with `min_seconds: 15.0,`. Check the `launcher_15.overlay_sha256` fingerprint, rebuild and rerun the four adaptive configurations. Keep the original references.
6. Run `python3 -B extrema.py /chemin/vers/samples.json` on the outputs of each 75 s reference. The [reader](extrema.py) checks the grid, IDs and finite values. It calculates differences using signed flow rates. The `--by-id` and `--windows fichier.csv` options provide details. Every strict difference counts, even rounding error. To check the reader, run `python3 -B -m unittest discover` in this directory.

The 24 comparison times and 23 observation intervals provide no information about changes faster than the fine step or margins on a network with active compression. The [maneuver failures](../README.md) also limit the use of the embedded estimator.
