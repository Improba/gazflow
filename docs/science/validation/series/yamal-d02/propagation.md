# Causal reconstruction of a withdrawal between two readings

This [experimental variant](propagation-protocole.en.md) uses the seven authorized channels from the [initial test](README.md). The initial state is estimated from the first received line. Unlike the [conditioned counter-test](comparison.md), no complete external state or drawdown schedule is provided to the model.

The point to verify is the following. Two drawdowns with identical values at the ends of a 24-minute period can move significantly different masses. Do the pressure and flow rate readings received at the end of the period allow estimating this difference and recovering the hidden section flows? The calculation preserves the inventory of each volume and adjusts two parameters of the drawdown curve over the elapsed period.

The choice of method follows the first Yamal D02 annotation. The targets are already known to the evaluators. The results remain exploratory, even with file separation. The two previous verdicts are preserved without change.

## Reproduction

Use standard Python 3.12, a single process. Replay the variables `D`, `F`, `O`, the observations and the sealed predictions from the [first pass](README.md). Verify the sources and write the new flow into a separate file.

```sh
(cd "$D" && sha256sum --check frozen.sha256 && sha256sum --check propagation.sha256)
python3 -B -m unittest discover -s "$D" -p test_propagation.py -v
time python3 -B "$D/propagate.py" < "$F/observations.jsonl" > "$F/propagation.jsonl"
sha256sum "$F/propagation.jsonl"
```

Preserve the fingerprint obtained before opening the references by the grading program.

```sh
CHECK=b98430e299c66affb9d899d661fa59cb3eceedc3349900c170c8692a455cfb5b
python3 -B "$D/score_propagation.py" "$F" "$O" "$CHECK" > "$F/propagation-report.json"
```

The [single grading report](propagation-report.json) carries the SHA-256 fingerprint `3a568367f98b84a6e2c3c9294cf330f7f5c086141fb7d121acd9010bbafe06f8`. The [protocol and code fingerprints](propagation.sha256) were fixed prior to the calculation of the 60 dates. The estimator alone took 3.858 s on a single core under Linux with Python 3.12.3, including launch and writes.

## First result

**The six targets pass the criteria of this exploration.** The three flow rates progress on both ramps. Each common MAE compares the 56 identical dates while maintaining the last prior instantaneous result. The maxima and average half-widths concern the 58 restitutions.

| Target | MAE maintenance | MAE propagation | Absolute maximum | Maximum index | Half-width |
|---|---:|---:|---:|---:|---:|
| p20 (Pa) | 10 112 | 139.57 | 353.40 | 54 | 4 915 |
| p60 (Pa) | 33 701 | 116.45 | 424.35 | 0 | 4 927 |
| p101 (Pa) | 65 174 | 213.85 | 986.89 | 24 | 4 967 |
| q20 (kg/s) | 7.037 | 0.0679 | 0.2122 | 13 | 1.485 |
| q60 (kg/s) | 7.143 | 0.0333 | 0.1228 | 58 | 1.481 |
| q101 (kg/s) | 7.029 | 0.0589 | 0.2770 | 39 | 1.514 |

The initial detector, preserved without change, identified the fifteen correct channel shifts and no false alarms. The absence of pressure at index 24 explains the 1,440 s age of the anchor at the time of the largest pressure error. Restoration is suspended at 25 and 49. The largest absolute difference between inventory variation and integral of boundary flows amounts to 2.57 × 10⁻⁹ kg per published or propagated period. This is the model balance, without true inventory measurement.

### Mean absolute error per ramp in kg/s

| Target | Rise, old window | Rise, propagation | Fall, old window | Fall, propagation |
|---|---:|---:|---:|---:|
| q20 | 0.7012 | 0.0477 | 1.1768 | 0.0424 |
| q60 | 0.6661 | 0.0586 | 1.3322 | 0.0480 |
| q101 | 0.9915 | 0.0588 | 2.0578 | 0.1119 |

At q101, the reduction of error on the descending ramp is the largest. Inertia, state memory, and suction shape change simultaneously. This comparison therefore does not allow attributing the improvement to any single mechanism.

The intervals cover the 58 values of each of the six targets, with half-widths that greatly exceed observed errors. The smallest determining ratio of the squared difference between the two modes is approximately 0.000678. This low value suggests distinguishing output quality from internal curve identification. The two modes may be poorly separated, and regularization then influences the solution. Each ramp provides only three dates. An independent trajectory will be required to verify generalization and interval calibration.
