# Corrected exercise · When can a pressure echo be interpreted?

A compression impulse propagates through a four-branch junction on an air bench. Sensor 1 is located at the source side. The other three sensors are located at the outlets. Branch 4 is the shortest. All outlets are either fully open or fully closed. The setup and the initial time are known, but the boundary conditions are unknown.

For each line, choose **open**, **closed**, or **undetermined**. The values are simulated pressure variations in Pa relative to the initial state. An empty cell indicates unavailable measurement. The lines represent separate observations, not steps of a single operation.

| Case | Time (ms) | Sensor 1 | Sensor 2 | Sensor 3 | Sensor 4 |
|---|---:|---:|---:|---:|---:|
| A | 12.50 | −2 398 | 3 138 | 3 164 | 3 193 |
| B | 14.50 | −354 | 873 | 774 | |
| C | 14.50 | −354 | 873 | 774 | −2 294 |
| D | 14.50 | −354 | 873 | 774 | 3 650 |
| E | 17.00 | 1 401 | 1 619 | 1 636 | |
| F | 17.00 | −1 352 | −1 082 | −1 117 | |

<details> <summary> Show the solution and the delay calculations</summary>

**A and B are undetermined.** The first echo that distinguishes the two configurations reaches sensor 4 after a path of 3.10 + 2 × 0.845 − 0.43 = 4.36 m. At 337.37 m/s, this takes 12.92 ms. At 12.50 ms, all four traces are identical between configurations. At 14.50 ms, only sensor 4 can distinguish between them. Its absence in B makes both configurations compatible with the data.

**C corresponds to open outlets and D to closed outlets.** The reflected pressure changes sign at an open end. On this bench and at this instant, the variation is negative at sensor 4 in C and positive in D. The other three sensors still show identical values.

**E corresponds to closed outlets and F to open outlets.** The echo retraverses the junction and then travels 0.48 m toward sensors 1 and 3, or 0.52 m toward sensor 2. It reaches them between 15.62 and 15.74 ms. At 17 ms, the three available sensors distinguish the configurations.

</details>

## Reproduce the values

From this folder, using Python 3.10 or later, run the following code. The calculation employs the diffusion correction and an assumed diameter of 10 mm. Figures 6 and 7 correspond to the two setups in the [comparison with measurements](README.md#echo-from-the-short-arm).

```sh
python3 -B - <<'PYTHON'
from trajets import diffusion, echelons, pression, tube

for figure in (6, 7):
    traces = [echelons(signal, beta=diffusion(0.010)) for signal in tube(figure)]
    for t in (12.5, 14.5, 17.0):
        print(figure, t, [round(pression(trace, t)) for trace in traces])
PYTHON
```

The [acoustic calculation](trajets.py) explains the signal propagation. On the published benchmark, the echo calculated at sensor 4 arrives too late and has an insufficient amplitude with the retained diameter. The sign at a given date depends on the setup. This exercise neither qualifies a method for leak detection nor a [failure on a transport network](../README.md).
