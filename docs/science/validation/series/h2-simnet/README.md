# H₂-SimNet V2, preparation and replay R12

The [publication by Senese et al.](https://doi.org/10.5281/zenodo.17871393) provides MATLAB/Simscape simulations under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The archive of 509,236,976 octets remains outside the deposit. [The protocol](protocol.json) defines the SHA-256 fingerprint of the download and the MD5 published on Zenodo. Controls are applied to the nominal scenario `down` and its noisy and noiseless variants.

## Acceptance

The reader inspects the model XML files without executing MATLAB or scripts. The nominal models `center` and `up` each include ten pressure sensors and three flow sensors, compared to twelve and four columns in their CSV files. Scenario `down` contains twelve active pressure channels in [absolute mode](https://www.mathworks.com/help/simscape/ref/pressuretemperaturesensorg.html), four mass flow channels, seven pipes, and three pressure source blocks. Numerical consistency does not guarantee the physical location of each channel. The twelve temperature outputs are disabled. The nominal CSV files do not contain the complete history of commands.

In the [Gas Properties](https://www.mathworks.com/help/simscape/ref/gaspropertiesg.html) block of each of the three models, the value recorded for the specific mass constant is 0.287 kJ/(kg K). Using the NIST values for the [molar constant](https://physics.nist.gov/cgi-bin/cuu/Value?r=) and the [molar mass of hydrogen](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1333740&Mask=1), we obtain approximately 4.124 kJ/(kg K) for pure H₂. The file does not provide sufficient information to identify the composition or the actually activated parameters at runtime. No assumption of pure gas or hydrogen content is derived from the dataset name. R12 uses these data for series processing. This benchmark neither validates an EOS CH₄/H₂ nor the physics of an instrumented network.

## Series separation

The mesh imposes one line per second, from 0 to 19,999 s inclusive, with all nominal labels set to zero. The reader multiplies pressures in MPa by 10⁶, preserves signed flow rates in kg/s, and discards labels. The Unix origin is arbitrary and reception is simultaneous with measurement. The uncertainty of each channel is estimated by the sample standard deviation of noise over the sole calibration period. It is not a metrological uncertainty.

| Period, exclusive end | Product | Content |
|---|---|---|
| 0 to 4 000 s | `calibration.json` | 64,000 noisy values from 16 sensors |
| 4 000 to 5 000 s | None | Gap between the two periods |
| 5 000 to 20 000 s | `observations.json` | 210,000 noisy values, PS2 and MFS4 masked |
| 5 000 to 20 000 s | `withheld.json` | 240,000 genuine values reserved for the evaluator, outside of computation |
| Set | `manifest.json` | Fingerprints of sources and transformed files, model metadata |

## Reproduce

Starting from the repository root, having access to the original archive and executing the following commands. The Python reader uses only the standard library. The replay container receives only the observation file.

```sh
out="$(mktemp -d)"
case_dir=docs/science/validation/series/h2-simnet
python3 -B "$case_dir/test_import.py"
python3 -B "$case_dir/simnet.py" "$HOME/Downloads/H2-SimNet-Dataset.zip" "$out/down"
docker compose run --rm --no-deps -T -v "$out/down/observations.json:/observations.json:ro" back \
  cargo run --locked -p gazflow-study --example replay_simnet -- /observations.json
```

Two conversions have produced three identical data files at the byte level. The [replay D01](../../../../testing/replay-d01.md) has read 210,000 values continuously and reconstructed them after restarting from a serialized checkpoint at 12,500 s. The mesh, units, readings, and full log are consistent. The [fingerprints and verdict](evidence.json) pertain solely to the replay. The [independent notation for two masked sensors](../h2-simnet-d02/results.md) preserves both failures of the frozen statistical model.
