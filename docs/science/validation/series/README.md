# Compare a series against a public or constructed reference.

Tool A05 processes a predicted quantity by object on an exact grid. It completes the [validation matrix](../README.md) with checks on schedule and decisions. Its current scope covers absolute pressure, oriented mass flow rate, and linepack. The checks are performed on pre-announced common instants. The comparator rejects gaps rather than interpolating.

## Before simulation

1. Search for the **unspecified** quantity in a published or public repository, open the files and verify units, uncertainties, phase, closure assumptions, clock, resolution, and license. Preserve the links and rejection reasons. Consumption profiles from the [ODRÉ benchmark](../../../testing/corpus/synthetic/odre/README.md) describe solicitations but do not measure any local pressure.
2. In the absence of comparable data, establish expected results via an analytical law, enumeration, or another code. Have the independence of the calculation, its domain, and its limits reviewed. An earlier output from GazFlow is used for non-regression only and is never used to construct this reference.
3. Fix the conditions, the origin of time, the transformations, the comparison points, the expectations, and the justified criteria. The reference and normalized inputs are separate items. If publication combines solicitations and measurements in a single table, extract separately the inputs from the solver while preserving the origin of the full table. Record their fingerprints with the protocol version prior to computation. Do not loosen a threshold after observation.
4. Capture the observation from the calculation, verify its status and coverage. Preserve the report and source files, or their recovery recipe if redistribution is limited. Re-run the check after a deliberate error in a copy.

## Reserve measurements for validation

Review of December 16, 2026. None of the examined sources provided together a usable geometry and synchronized chronicles of pressure, flow rate, temperature, and controls with documented uncertainties and rights. This conclusion applies only to accessible and verified files.

| Public track | Retained usage and missing component |
|---|---|
| [TRR154](https://www.trr154.fau.de/transient-data/) and [GasLib](https://gaslib.zib.de/) | Initial states, geometries, and boundary conditions for B05. The prescribed points are not validation measurements |
| [Experiment on parallel pipes, section 3](https://www.mdpi.com/2311-5521/8/2/45) and [state estimation study](https://arxiv.org/abs/1912.05644) | The publications analyze SCADA measurements. We have not found a complete, synchronized, and redistributable archive to reproduce them |
| [National Gas](https://www.nationalgas.com/our-businesses/operational-data/gas-data-portal) and [publication cadences](https://data.nationalgas.com/about) | System flow rates and aggregated linepack evolution every twelve minutes for this one. The linkage to local controls and sensors of the same model is missing |
| [H₂-SimNet V2, Senese et al.](https://zenodo.org/records/17871393) | Simscape pressure and flow data, noise, labels, CC BY 4.0. [Controlled import and replay R12](h2-simnet/README.md) of 210,000 values on `down`. Two masked channels. Temperatures disabled, controls incomplete, and gases to be confirmed. The R14 scenarios remain distinct |

The [acceptance check](check_holdout.py) requires two closed, ordered, and disjoint time windows. Define the bounds, criteria, and possible buffer zones prior to tuning. Preserve imposed inputs and the hidden reference in separate files. No interpolation, missing point substitution, or late correction is allowed on this strict grid. A degraded replay constitutes a distinct experiment.

```sh
python3 -B -m unittest discover -s docs/science/validation/series
python3 docs/science/validation/series/check_holdout.py contrat.json geometrie.json signaux.json separation
```

The [reference case built](test_holdout.py) illustrates the `gazflow-network-holdout/1` format. Provide an HTTPS URL, the version, the rights, `kind` (`constructed` or `instrumented_network`), the origin in UTC to the second, the integer time step and the second bounds, as well as the SHA-256 of the files. The channels are identified by object and quantity, with unit, role, and documented positive uncertainty in the channel's unit. The signal is a JSON list of readings `t_s`, `object_id`, `quantity`, `value`, `quality`. Declare at least one imposed command and one absolute pressure, a signed flow rate, and an absolute temperature that is not imposed. Also document the volume bases, the clock uncertainties, and the port locations in the test sheet.

The acceptance officer retains `withheld.json` and the raw table separately. It distributes only `calibration.json` for tuning and then `validation_inputs.json` for replay, after freezing parameters and their fingerprints. Separation fingerprints enable restoration verification. Reserve a new window if tuning is modified after reviewing discrepancies. The automatic check verifies the declared separation. The review must establish origin, effective geometry, port direction, window independence, and uncertainty relevance. The physical status remains pending this review.

## Interface

From the repository root, with Python 3.10+ and its standard library.

```sh
python3 docs/science/validation/series/test_series.py
python3 docs/science/validation/series/check_odre.py /tmp/odre-a02.json
python3 docs/science/validation/series/compare_series.py reference.json observation.json source.csv entrees.json
```

The second command uses the report from the [full campaign](../../../testing/corpus/synthetic/odre/README.md#full-campaign) with the four holdpoints. It compares ten downstream pressures and ten inlet flows per holdpoint. The decision thresholds for this exercise are upstream pressure and zero flow. These test only comparison, without safety values or tuning. The third command accepts any source file whose fingerprint matches the declared one. Exit codes are 0 for technical success, 1 for a discrepancy or different decision, and 2 for incompatible or incomplete data.

The [test suite](test_series.py) provides examples of JSON pairs. Both files use the following fields.

| Field | Definition |
|---|---|
| case_id, object_id | Stable identifiers for the scenario and the observed point, inclusive of endpoints |
| input_sha256 | SHA-256 hashes of the input directory or its manifest bytes, with temporal origin and conditions |
| role | predicted only. A prescribed input is rejected |
| quantity, unit | pressure_pa_abs and Pa_abs, mass_flow_kg_s and kg/s, or linepack_kg and kg |
| times_s, values | Increasing numerical timestamps from the same origin, no duplicates, and finite values of equal length |

The precise observation of `engine_revision` (full SHA Git). The reference adds the following fields.

- `kind` equals `measurement`, `independent_solver`, or `constructed`. In `source`, specify `name`, `version`, `license`, `method`, `sha256`, and a public HTTPS URL in `url`. For a constructed case, the URL may be null and the source is the independent calculation file. The checker verifies file fingerprints. The replayer examines the real origin, permissions, and method.
- `criteria` contains `absolute` in the series unit, `relative` dimensionless, `limit` in the series unit, and `justification`. As in the core, tolerance is the maximum of the absolute threshold and the relative threshold multiplied by the absolute value of the reference. At zero, the absolute threshold applies without division.

## Interpret the report

Bias is the mean of observed values minus predicted values. The p95 refers to absolute deviations, at the upper rank. The decision is true if the value reaches or exceeds `limit`. A single decision disagreement causes the check to fail, even if all deviations are within tolerances.

A built case or a third-party simulation preserves `physical_validation: not_assessed`. A measurement preserves `review_required`, even if all numerical tests pass. Physical validation requires particularly comparing deviations against uncertainties within the actually covered domain. The comparator does not certify the declared origin nor equivalence with a third-party product.

## Reserved measurements and transfer conditions

* On the [Compressed Air Network EnG2S](eng2s-d02/README.md), the other three sampling points improve masked flow on 867 lines. Peaks and physical synchronization remain to be controlled.
* On the [compressor MetroPT2](metropt2-d02/README.md), the published excerpts allow pressure testing. The flow meter shows the same value across the eight blocks. A zero flow error therefore evaluates no dynamics.
* On the [air supply PRONTO](pronto-d02/README.md), the three masked sensors vary. The downstream pressure observed exceeds the adjustment domain over the entire test. The dynamic estimator fails all three checks. These two devices provide no qualification on transmission network performance.
* For the [two GTS outputs](entsog-d03/README.md), the exercise focuses on daily energy forecasting. The revised data published after the decision time remain inaccessible to the predictor. The median calendar error exceeds the holding error.

## Reconstruction of missing measurements on a pipe

The [benchmark Yamal D02](yamal-d02/README.md) masks three pressures and three flows throughout the day. The three flows exceed the fixed threshold. The [comparison with initial complete state](yamal-d02/comparison.md) isolates the effect of pressure measurements. The success of the [direct calculation](../transient/yamal/README.md) does not transfer to the state reconstruction.
