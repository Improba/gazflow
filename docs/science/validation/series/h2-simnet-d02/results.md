# H₂-SimNet, evaluation on two masked sensors

The [frozen protocol](README.en.md) and the [fingerprints](seal.json) precede the eigenvalue opening. The channel-wise statistical regression is distinct from the [hydraulic estimator on pipe](../../../../testing/estimation-d02-results.md). It exploits fourteen other sensors at the same instant. The reconstruction of the present scenario is evaluated on the simulated scenario `down`. The reference preserves the noisy measurement at 3 999 s until the end of the test.

| Channel | Size | MAE | Reference MAE | Coverage | Verdict |
|---|---:|---:|---:|---:|---|
| PS2 | 15 000 | 107 649.84 Pa | 39 736.07 Pa | 0 % | Failure of both criteria |
| MFS4 | 15 000 | 0.55868 kg/s | 0.82408 kg/s | 82.01 % | Coverage below 90% |

The [numerical report](verdict.json) distinguishes the 2,979 marked instants from extrapolation of the other 12,021. For PS2, the interval misses all pressures, even in this second group. For MFS4, it covers all values of the second group and only 9.40% of the first. Both channels fail the joint criteria. Preserve this period for non-regression. Any new validation attempt requires an independent, pre-reserved dataset.

## Reproduction of the verdict

Follow the [D01 conversion](../h2-simnet/README.md) to create `$out/down`. Distinguish visible inputs to the calculation and the reference accessible to the evaluator. Scripts use only Python's standard library. Verification requires exact fingerprints of the code, inputs, model, and predictions before assessing the reserved truth and scores.

```sh
case_dir=docs/science/validation/series/h2-simnet-d02
python3 -B "$case_dir/predict.py" "$out/down/calibration.json" "$out/down/observations.json" "$out/predictions"
python3 -B "$case_dir/verify.py" "$out/down" "$out/predictions"
```

Two executions reproduced the predictions bit-by-bit and both failure verdicts.
