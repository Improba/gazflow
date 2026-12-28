# R17 · Two instrumented passages on a Delft air loop

**A velocity derived from flow rate allows here to predict arrival without using observed time.** The constant upstream pressure model predicts reception at 21.27 s after the first sensor, compared to approximately 19.79 s as read on the figure. The 1.48 s delay exceeds the retained reading sensitivity. The test invalidates this constant velocity approximation for reproducing both passages with the graph’s precision. It neither validates a natural gas trajectory nor a pre-launch forecast.

## Source and separation of measurements

The test comes from [Maurice Hendrix’s thesis at TU Delft](https://research.tudelft.nl/en/publications/experiments-and-modelling-for-by-pass-pigging-of-pipelines/), chapter 4. [Figure 4.7a, p. 76](https://pure.tudelft.nl/ws/files/68631556/Hendrix_Experiments_and_modelling_for_by_pass_pigging_of_pipelines.pdf#page=91) identifies the test for configuration 2 without bypass at 0.0089 kg/s. [Section 4.3](https://pure.tudelft.nl/ws/files/68631556/Hendrix_Experiments_and_modelling_for_by_pass_pigging_of_pipelines.pdf#page=87) describes the air-fed horizontal loop with an internal diameter of 52 mm. The downstream sensor is 41.5 m from the first sensor and the outlet is 62 m from that same first sensor. The [simplified model in section 4.2](https://pure.tudelft.nl/ws/files/68631556/Hendrix_Experiments_and_modelling_for_by_pass_pigging_of_pipelines.pdf#page=82) gives the reference air conditions of 101 kPa and 1.2 kg/m³ and the no-bypass limit in equations 4.3 and 4.6.

- The [input data](inputs.json) provide physical quantities. The [preparer](passage.py) accesses no date from the figure to write the two plans. It rejects any additional velocity or time field. The two plans represent the same test. The sensors divide the pipe into two segments of 41.5 m and 20.5 m. The zero elevation is relative and roughness does not affect kinematics. The 60 s digital horizon does not fix any arrival time.
- The [graphical readings](readings.json) are used solely to note the [Rust trace](report.json). The two target dates and their corresponding positions are correlated. The downstream sensor is not used to recalibrate the predicted output. No distance-over-time measurement provides velocity. The authors' derived average friction and velocity values from the full path are excluded from input.

## Two assumptions on the same installation

Without derivation, the [E02 tracking](../../model/pig-tracking-e02.md) is prescribed with a constant, slip-free air average velocity. The mass flow rate is divided by the volumetric density and by the internal cross-sectional area, resulting in `v = ṁ / (ρ π D²/4)`. The calculation at reference density neglects compression. The second calculation fixes the upstream density at `1,2 × (101 + 20) / 101` kg/m³. The 20 kPa are of the order of magnitude of the overpressure observed at the first sensor as indicated by the authors in section 4.4.1. Thus, the second calculation is conditional on this initial observation and on a maintained flow rate. Pressure then fluctuates. None of the calculations simulates pressure surges, friction, air accumulation, or mechanical motion.

The origin is the pressure front at the first sensor. The date offset equals calculation time minus reading time, and the position offset equals the calculated abscissa at the reading time minus the sensor abscissa. The integrator stops upon reception. The trajectory is not artificially extended beyond that point.

| Hypothesis | Imposed velocity | Passage at 41.5 m | Position offset at passage | Reception at 62 m |
|---|---:|---:|---:|---:|
| Approximate reading | | 13.50 s | | 19.79 s |
| Reference density | 3.492 m/s | 11.88 s | +5.66 m | 17.75 s |
| Upstream density | 2.915 m/s | 14.24 s | −2.14 m | 21.27 s |

## Reading and reproducibility

The text places the downstream rise around 16 s on the graph's clock. This value does not indicate the time elapsed since the upstream point. On page 91 of the PDF, a Poppler rendering with `pdftoppm -f 91 -l 91 -singlefile -scale-to 2400 -x 80 -y 700 -W 1490 -H 680 -png` shows a time axis from 0 to 25 s between columns 217 and 1,339 in the layout. The upstream and outlet vertical markers are centered at 339 and 1,227, respectively, and the downstream red front at 945. For each target, subtract the upstream column and multiply by 25/1,122 s. The consulted PDF has a SHA-256 hash of `12b1b190cceed3f39dc35e1c7c59d68aaf4e78b39e0fd110e3ad35f62a4cc708`.

A variation of five pixels in either direction on each of the two reference signals, over a given duration, results in a worst-case time deviation of 0.223 s at fixed scale. This graphical sensitivity does not quantify instrumental uncertainty, the time lag between physical events and pressure signals, nor the accuracy of flow rates. The time differences retain the same sign across both planes under this variation. The publication does not provide here a synchronized raw series of positions. This retrospective check on a known test serves as a discriminant reference and does not offer any performance statistics for reserved routes.

In the backend container, starting from `/app/back`, select a writable temporary directory for `PREUVE`. The Rust driver opens only the plans. The last calculation command then opens the readings. Tests re-read the published trace and include perturbations of truth, plan, and result.

```bash
D=../docs/science/validation/racleur-e02
python3 -B "$D/passage.py" > "$PREUVE/plans.json"
cargo run --offline --locked --quiet -p gazflow-study --example track_pig_e02 -- --r17 "$PREUVE/plans.json" > "$PREUVE/report.json"
cmp "$D/report.json" "$PREUVE/report.json"
python3 -B "$D/passage.py" --score "$PREUVE/report.json"
python3 -B -m unittest discover -s "$D"
```
