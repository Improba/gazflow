# Yamal D02, six internal series masked

**Negative verdict.** The three pressure values exceed the thresholds for both methods. The three flow rates surpass the error ceiling of 0.5 kg/s. The maximum flow reaches 3.33 kg/s during the suction descent. The twelve average errors are below those observed in the steady state. No result allows any conclusion regarding the operation of Yamal, the H₂-SimNet campaigns, or real sensor uncertainties.

The [60 snapshots](../../transient/yamal/README.md) come from the [public case GasTranSim.jl](https://github.com/kaarthiksundar/GasTranSim.jl/tree/3b638762e4b43992e4df5ce744aaa87f14221080/examples/output/solution). This is a 24-hour simulation on an ideal 122 km pipe. This public dataset has also been studied for solver comparison. The present Python benchmark does not modify any computation performed by the solver. It investigates the inversion of a reduced model, without new calibration. The pressure, flow, and coverage thresholds originate from [D02 dynamic](../d02-dynamic/README.md).

## Data separation

The [protocol](protocol.json), the [inversion](estimate.py) and the [evaluator](audit.py) have been [frozen](frozen.sha256) prior to grading. The evaluator checks the 66 fingerprints and outputs only seven channels. The line i time step is (i + 1) × 1 440 s, immediate reception. Pressure is absolute in Pa and signed mass flow rate of 1 to 2 is in kg/s. The section indices j provide the distance j × 122/121 km from the inlet.

| Role | Pressures | Flows |
|---|---|---|
| Measured values | 0, 40, 81, 121 | 0, 81, 121 |
| Hidden at 60 dates | 20, 60, 101 | 20, 60, 101 |

Observations receive a reproducible uniform noise centered at standard deviation 250 Pa or 0.12 kg/s. The evaluator adds 75 kPa to pressure 40 at indices 29 to 43 inclusive. All pressures are missing at indices 24 and 25, all flows at index 49. The boundary program, the complete initial state, the defect schedule, and the targets remain outside the estimator's input stream, including at index 0. A test replaces each target at all dates and verifies the identity of the inputs.

The estimator processes one line at a time, without algorithmic access to subsequent readings. The first pass separated processes via separate files and standard streams on the same host. Fingerprints allow detecting changes between phases if they are preserved separately. They neither demonstrate security isolation nor corpus secrecy.

## Physical inversion

With x in [0.1], section A, isothermal speed of sound squared is c² = RT and K = λ c² L / (D A²); the five unknowns are the upstream pressure divided by 10 000 Pa and the four positive coefficients b of flow. The base B is that of Bernstein of degree 3. Continuity associates to this flow a quadratic temporal variation of pressure in space.

    q(x) = B(x) b
    ∂p/∂t = −c² ∂q/∂x / (A L)
    p(x)² = p(0)² − K ∫₀ˣ q(u)² du

The gas and the pipe follow the [reference case parameters](../../transient/yamal/protocole.md). The third equation neglects inertia and convection. The degree-six polynomial is integrated exactly by quadrature of Gauss with four points, rounded to nearest value. Positive flow rate excludes flow reversal. Three flow meters alone do not determine four coefficients. Pressures contribute to identify the flow shape via pressure loss. The hidden values are the outputs of the calibrated model.

* **Instantaneous.** Weighted least squares with Gauss-Newton weighting. The effective scales of 2 kPa and 0.2 kg/s leave a modeling margin. Successively remove one pressure and normalize its innovation by the combined standard deviation of prediction and measurement. Exclude at most one pressure, the one with the largest absolute score if that score exceeds 8. Re-adjust the model on the retained measurements.
* **Window.** Only on two consecutive dates, re-estimate the two sets of unknowns using the same filtered measurements and three mass balances. On each third, compute the average pressure by Simpson’s rule. Add to its variation between dates c² Δt / (A L/3) times the average net outflow computed by trapezoidal temporal integration. The desired residual is zero, with a discretization error scale of 30 kPa. Only the current state is published. Without a complete previous date, revert to instantaneous mode if the current date is complete.
* **Observability.** Four pressures alone do not identify five unknowns. Without pressure, the absolute anchoring is free and the flow rate matrix has at most rank three. The instantaneous solution rejects these two cases. With three fresh flow rates and a previous complete time step, the window can add the three balances. It requires at least one complete time step and prudently rejects the loss of all current flow meters, even if a more constrained dynamics could provide additional information. The local rank is controlled at each inversion by partial pivoting, with a threshold of 10⁻¹² times the largest absolute coefficient in the normal equations. An unexpected singularity stops the computation. This does not prove global uniqueness nor observability of the continuous field.
* **Uncertainty.** Propagate the inverse of the normal equations through the gradient of each output. Add a variance floor of 2,500 Pa or 0.75 kg/s, then multiply the total standard deviation by 1.96. Nominal intervals assume independent residuals and neglect the sensor exclusion effect. Each estimate carries the label `uncertain`. Noise, weights, and floors are benchmark assumptions, without statistical calibration.

## Results

The [complete report](verdict.json) includes the mean bias, the root mean square error, the 95% quantile, maximum errors, and periods with and without bias. The MAE compares the 56 common dates during the maintenance of the last available instantaneous estimate strictly before the current date. Maximum, coverage, and average half-width apply to all published estimates: 57 for the instantaneous case, 58 for the window. The double columns are read as instantaneous first, then window.

| Target | MAE maintenance | MAE | Absolute maximum | Coverage | Half-width |
|---|---:|---:|---:|---:|---:|
| p20 (Pa) | 10 112 | 218 / 216 | 820 / 816 | 100 / 100 % | 5 751 / 6 395 |
| p60 (Pa) | 33 701 | 243 / 241 | 1 611 / 1 555 | 100 / 100 % | 5 460 / 5 949 |
| p101 (Pa) | 65 174 | 266 / 266 | 2 408 / 2 330 | 100 / 100 % | 5 581 / 6 211 |
| q20 (kg/s) | 7.037 | 0.194 / 0.193 | 1.316 / 1.316 | 100 / 100 % | 2.011 / 2.185 |
| q60 (kg/s) | 7.143 | 0.204 / 0.203 | 1.987 / 1.977 | 98.25 / 98.28 % | 1.696 / 1.799 |
| q101 (kg/s) | 7.029 | 0.277 / 0.276 | 3.335 / 3.330 | 96.49 / 96.55 % | 1.596 / 1.642 |

The wide intervals partly explain the good coverage. At indices 37 and 38, the 24-minute spaced balances and the pressure drop without inertia are insufficient to meet the flow rate ceiling. The biased period covers the descending ramp. Thus, the difference between periods does not isolate the causal effect of the bias. Pressure 40 is detected at the fifteen expected timestamps, with no additional alarm. The maximum absolute score outside the bias is 1.05, compared to a minimum of 31.36 on the faulty pressure.

The instantaneous test rejects 24, 25, and 49. The window recovers 24 using an anchor that is 1,440 seconds old, then rejects 25 and 49. At timestamp 24, the half-width reaches 43.4 kPa on p20 and 12.37 kg/s on q20. This uncertainty deserves to be signaled even though the central value is close to the reference.

## Reproduction of the protected verdict

Starting from the root, prepare the [verified originals](../../transient/yamal/README.md) in an external directory and use Python 3.12. Replace example paths with absolute paths in a new results directory.

```sh
D=docs/science/validation/series/yamal-d02
F=/results/yamal-d02
O=/results/original
mkdir "$F"
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/audit.py" prepare "$F" --original "$O"
time python3 -B -I "$D/estimate.py" < "$F/observations.jsonl" > "$F/predictions.jsonl"
python3 -B "$D/audit.py" commit "$F"
```

Preserve the displayed seal before grading. The first calculation took 0.389 s for the 60 timestamps, including Python 3.12.3 startup and output writes, on Linux x86-64. This is indicative of a single pass duration.

```sh
SEAL=9763fa9ccd3b24307853d25e8d949393982da247c622b8e28015c11def942129
python3 -B "$D/audit.py" score "$F" --original "$O" --seal "$SEAL" > "$F/verdict.json"
```

The exit code 1 accompanied by the verdict is expected for this negative result. A reading or sealing error produces no verdict. The SHA-256 fingerprint of the first-pass report is `9f0915e202165e729cfe1b74812f37da2e3680161bf14ab2fadab4148676ef0e`.

The [conditional counter-test](conditional.en.md) is a separate exploratory experiment with a complete initial state and known program. The [detailed comparison of corrections](comparison.md) provides its inputs and reproduction.

## After opening the targets

The [propagation-based reconstruction](propagation.md) estimates the recent history of the withdrawal using only authorized sensors. It reduces the maximum error to 0.277 kg/s on this already studied trajectory. Coverage is 100% with wide intervals. Preserve the initial verdict and distinguish exploration from independent evaluation.

On a [new trajectory](holdout.md), maintaining flow during a cut leaves a maximum error of 15.93 kg/s. The report distinguishes the first rejection, the replay after pressure-based correction, and the test on a second reserved load.
