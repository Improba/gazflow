# Yamal D02, new reserved trajectory

The new test reuses the [fixed propagator](propagation-protocole.en.md) after its development on GasTranSim. The reference here is a synthetic GazFlow simulation. Independence pertains to the trajectory. The physical equations and pipeline characteristics remain common to both models. No field-based conclusions.

## Contract and separation

The generator submits to the private evaluator **only a JSON object** of the same structure as a line from the restart benchmark. The field `samples` contains 59 states of 2 880 to 86 400 inclusive, separated by 1 440 s. The reader also accepts 60 states and another non-negative origin. Each state contains `time_s` and two arrays of 122 strictly positive and finite values, `pressure_pa_abs` in Pa and `mass_flow_kg_s` in kg/s according to the orientation from 1 to 2. Section j is of j × 122/121 km. The evaluator rejects a calculation line in error. Numerical quality, geometry, direction, and origin of the reference remain to be controlled separately by the generator. No other metadata from the trajectory is communicated to the propagator.

Index 0 corresponds to the first provided state. The estimator's input clock starts at 1,440 s. The evaluator preserves the physical time of maxima. The [channels and disturbances](protocol.json) remain unchanged. Each input line includes `time_s` and `readings`, which contain only the available readings p0, p40, p81, p121, q0, q81, and q121. The six internal series within sections 20, 60, and 101 are masked from the first date onward. Thus, the initial state is not provided. The propagator receives neither command chronology nor reference profile.

The seed becomes `yamal-d02/holdout-01`. For index i and channel k, take the first 64 bits of the SHA-256 hash of `yamal-d02/holdout-01/i/k` in big-endian format, divided by 2⁶⁴. The centered uniform noise has a standard deviation of 250 Pa or 0.12 kg/s. Add 75 kPa to p40 values from 29 to 43 inclusive. All pressures are missing at 24 and 25, and all flows are missing at 49.

## Decision before notation

On 59 lines, require 57 restitutions per target, rejections at 25 and 49, correct age of the last pressure, fifteen p40 alarms without any other alarms, and a maximum propagator inventory error of 10⁻⁵ kg. On the 55 available dates across the three calculations, the MAE of each target must be strictly below the instantaneous estimation maintained strictly before the current date. On the 57 restitutions per target, require a maximum of 5,000 Pa or 0.5 kg/s and a minimum coverage of 90%. No ramp window from the initial case is imported. Maintain a negative verdict without reselecting a trajectory.

## Commands

Starting from the root, use standard Python 3.12 and replace example absolute paths. The [sealing](holdout.sha256) of the five sources has SHA-256 `13fbaadc9c1ae69d9c0563b2ab1a78efcfe799d228114dab3d0119a0925b9a81`. Create a new results folder. Save printed fingerprints at each phase outside this folder.

```sh
D=docs/science/validation/series/yamal-d02
F=/results/holdout
T=/private/trajectory.json
mkdir "$F"
(cd "$D" && sha256sum --check holdout.sha256)
python3 -B -m unittest discover -s "$D" -p test_holdout_yamal.py -v
MANIFEST=$(python3 -B "$D/holdout.py" prepare "$F" --trajectory "$T")
printf '%s\n' "$MANIFEST"
```

For the prediction phase, provide only `estimate.py`, `propagate.py`, and the observation flow. The manifest is not part of the estimator's inputs. Separate volumes if additional isolation proof is desired. The fingerprints verify file integrity but do not alone demonstrate this isolation.

```sh
time python3 -B "$D/propagate.py" < "$F/observations.jsonl" > "$F/propagation.jsonl"
COMMIT=$(python3 -B "$D/holdout.py" commit "$F" --manifest "$MANIFEST")
printf '%s\n' "$COMMIT"
```

The `commit` command takes no reference path. The evaluator then checks the seal, regenerates the observations, and compares the inputs byte by byte before the unique signature is issued.

```sh
python3 -B "$D/holdout.py" score "$F" --trajectory "$T" --commit "$COMMIT" > "$F/verdict.json"
```

Code 0 indicates success; code 1 with a report preserves a failure. A technical check interrupted without a report produces no verdict.

## Reference generation

Retrieve the [binary and first instantaneous snapshot](../../transient/yamal/README.md) from the container. Each trajectory has its own empty scoring folder and its own reference file. The second command is reserved for testing the [restart protocol](bridge-protocol.en.md). Check `sha256sum -c bridge.sha256` in the protocol folder before computation.

```sh
exe=target/release/examples/yamal_restart
initial=/results/original/yamal-europe-snapshot-0.json
RAYON_NUM_THREADS=1 "$exe" "$initial" --holdout > /results/charge-a.json
RAYON_NUM_THREADS=1 "$exe" "$initial" --recovery > /results/charge-b.json
```

The TR-BDF2 reference uses 121 cells and 16,992 time steps of 5 s without rejection. The maximum conservation error reaches 0.6379 g on A and 0.4878 g on B. Both values are below 1 g. Piecewise affine extractions are declared in `LOAD` and `RECOVERY`. Only the reference holds this information. The computation time in the reference file may cause variation in its replay fingerprint.

## Results from December 20

| Method and trajectory | Maximum in Pa | Maximum in kg/s | Minimum coverage | Accepted targets |
|---|---:|---:|---:|---:|
| [Loss maintenance, load A](holdout-report.json) | 30104.31 | 15.925637 | 84.21 % | 1/6 |
| [Correction, load A already studied](bridge-report.json) | 943.41 | 0.313482 | 100.00 % | 6/6 |
| [Correction, load B reserved](recovery-report.json) | 970.01 | 0.354720 | 100.00 % | 6/6 |

On A, the initial maximum at section 101 occurs at 74,880 s, i.e., at the first package following the flow cut. The last value is maintained for 1,440 s during a reduction in suction. The correction re-estimates a slope using still visible pressures. This variant was designed after the opening of A and fixed prior to the calculation of B.

The three ratios retain rejections at indices 25 and 49 and detect 15 biased readings. Each target is compared to 57 dates, of which 55 are shared with the previous maintenance. The test addresses only one flow loss on a locally affine ramp. The state covariance is not propagated and wide intervals may yield high coverage. A prolonged loss, an unknown slope change during the gap, or a reversed flow pipe require further tests. The development thresholds provide no field qualification.
