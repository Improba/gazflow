# R12 · Physical relation-based reconstruction on H₂-SimNet

The PS2 reconstruction satisfies both criteria on the `down` scenario. The MFS4 reconstruction improves the mean error but fails the 90% coverage threshold. The scenario had already been evaluated with model D02. This development experiment qualifies neither of the two sensors on an independent series or on a real network.

| Channel | MAE | Maintenance MAE | Coverage | Median half-width | Half-width p95 | Development verdict |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| PS2 | 401.57 Pa | 39 736.07 Pa | 99.40 % | 1 354.94 Pa | 1 354.94 Pa | Two criteria satisfied |
| MFS4 | 0.40121 kg/s | 0.82408 kg/s | 89.81 % | 0.79164 kg/s | 2.01431 kg/s | Insufficient coverage |

The pressure model applies to PS7 the difference imposed by the nominal source in Simscape. Block identifiers allow tracing the path in `simulink/systems/system_root.xml`. Sensor 51 is located at the inlet of source 239, and sensor 318 is at its outlet. Ramp 241 controls the source. Blocks 57 and 319, tags S2 and S7, subsystem 462, and `save_model_data_down.m` connect these two sensors to the CSV columns. The PS7 pressure during the test remains within the calibration-measured range. The ramp extends beyond the calibration range over the 15,000 time instants. The test thus involves a fixed command extrapolation scheme. The MAE of PS2 is close to that expected from PS7 noise alone.

For MFS4, block 196, its converter 199, tag M4, subsystem 462 and the export script link the measurement to the inlet of pipe P6. The two flow predictors use the pressure loss in P6 (block 108, PS10 and PS5) and in the upstream chain P4 + P7 (blocks 106 and 221, PS3/PS12 and PS4/PS9), respectively. Observed losses fall outside the calibration regime's range at all 15 000 times. Mean half-width increases from 0.730 to 1.592 kg/s after the regime change at 17 000 s. Coverage falls from 100 % to 49.03 % and bias shifts from −0.034 to −1.581 kg/s. In total, 13 471 of 15 000 times are covered, 29 short of the threshold. The p95 absolute error reaches 2.203 kg/s. The uncertainty estimated from calibration is insufficient for the reservoir pressure drop beginning at 17 000 s. The diagram places this change in the ramp of block 439 in subsystem 12. It is absent from the flow model inputs. The result and threshold remain as originally set.

## Schema reading correction after annotation

The sealed protocol groups PS4 and PS9 at the same node. Schema verification shows that restriction 172 separates these two sensors. Their average remains an empirical approximation. PS3 and PS12 correctly share the same node. The original protocol, predictions, and verdict are preserved without modification. The [balance check](bilan/README.md) specifies which additional measurements would be required to determine MFS4.

## Supplementary time series available in the local archive

`center` and `up` remain disconnected. Their models contain only ten pressure and three flow pathways, while the CSV files indicate twelve and four, respectively. The required correspondence for MFS4 is missing. [Control D01](../../h2-simnet/README.md).

The archive contains perturbation series `anom_gestdown`, including `constant_segment/leakG3.csv` and `constant_segment/startdelayC1.csv`. Model `Anomalous_HNetwork_gest_down.slx` preserves the relevant connections from the pressure and flow models, as well as the values of ramp 241. The data of each case remains to be linked to the model and to the actually applied controls. These cases have been identified in the archive without opening their targets. They could serve as transfer tests with operating mode modification once provenance is established, provided that targets are reserved prior to development and that both nominal and actually perturbed segments are separately controlled. The noisy and clean versions of a single simulation constitute only one realization. No other series has been classified or noted here.

The [provenance verification](provenance/README.md) examines models, scripts, and the archive directory without reading the targets. The generic schema shows command G3 at 1 s and the start of C1 at 10 s. The link between these commands and the two files is missing. The scenarios remain unqualified independently.

## Reproduction

Use Python 3.10+ with the standard library. The code inherits the D02 controls for inputs, the UTC mesh, units, and notation. Follow the [conversion D01](../../h2-simnet/README.md) to prepare the authorized files and the evaluator-reserved file. From the root of the repository, replace `out` with the conversion directory.

```sh
export OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
case_dir=docs/science/validation/series/h2-simnet-d02
physique="$case_dir/physique"
python3 -B -m unittest discover -s "$physique" -v
python3 -B "$physique/predict.py" "$out/down/calibration.json" \
  "$out/down/observations.json" "$out/physique" "$case_dir/predict.py"
cmp "$out/physique/seal.json" "$physique/seal.json"
python3 -B "$physique/evaluate.py" "$out/physique" \
  "$out/down/withheld.json" "$case_dir/score.py" > "$out/verdict-physique.json"
cmp "$out/verdict-physique.json" "$physique/verdict.json"
```

Two executions produced identical predictions, model, sealed and verdict byte-by-byte. A CSV modification was rejected before opening the targets. The five targeted tests pass. The [protocol](protocole.en.md) and the [seal](seal.json) were fixed prior to notation. The [numerical verdict](verdict.json) covers the 15,000 integer instants, independently of extrapolation status.
