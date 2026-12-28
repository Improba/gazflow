# Effect of manometers on corrected flows

This exploration resumes targets after their opening. The [separate protocol](conditional.en.md) and both programs have been [frozen](conditional.sha256) prior to reading the new calculation profiles. The initial inversion has not been modified. The three experiments do not share the same information.

| Experiment | Authorized information | Role |
|---|---|---|
| Instantaneous and window | Noisy readings received up to the calculation date, excluding the six targets, even at the first date | [Protected D02 test](README.md) |
| Raw GazFlow | Full initial state of GasTranSim, exact boundary path until ramps | Conditional comparison between numerical methods |
| Corrected GazFlow | Same full initial state and same path, plus the current flow and flow and pressure readings used in D02 | Additional effect of measurements, with identical initial information |

The cost of producing a complete initial state and the risk of a software error are not simulated. Starting at equilibrium remains another experiment. No corrected profile is re-injected into the simulation. A local correction does not guarantee the conservation of the entire field over time. The intervals come from linearized covariance and do not describe systematic errors common to both simulators.

## Reproduction

Preserve the folder from the [first run](README.md) and the variables `D`, `F`, and `O`. Reproduce the [four calculations](../../transient/yamal/README.md) to obtain `runs.jsonl`. The initial termination due to identifier 1 shared by a node and a pipe provided no profile. The corrected calculation names the pipe p1 in GazFlow.

```sh
(cd "$D" && sha256sum --check conditional.sha256)
python3 -B "$D/conditional.py" "$F/observations.jsonl" /results/runs.jsonl > "$F/conditional.jsonl"
sha256sum "$F/conditional.jsonl"
```

The first program reads no new reference value. Preserve the fingerprint of the predictions before moving to notation.

```sh
CHECK=2d21b856ba356f78d0ddeb3a1070db310c003b08b6712b5a24209e6ec3544567
python3 -B "$D/score_conditional.py" "$F" "$O" "$CHECK" > "$F/combined.json"
```

The output code 1 with report preserves the negative result. SHA-256 of the first complete report, which includes both protected methods and three conditioned variants, on common dates and by ramp, `e96ec0bc422a73b9363f22ca02cc5d756b8ff77cd26738217a32ce2e8efa8052`.

## Correction result

The addition of pressures beats both conditional references in five out of six flow rate comparisons. The [criterion](conditional.en.md) requires all six. Each absolute average error in kg/s covers three dates, at indices 15 to 17 for the ascent and 37 to 39 for the descent. The window column recalls the protected result, which has less information.

| Ramp | Flow rate | Window | Raw GazFlow | Flow rates only | Flow rates and pressures |
|---|---|---:|---:|---:|---:|
| Ascent | q20 | 0.701 | 0.116 | 0.141 | 0.043 |
| Ascent | q60 | 0.666 | 0.195 | 0.197 | 0.102 |
| Ascent | q101 | 0.992 | 0.392 | 0.125 | 0.021 |
| Descent | q20 | 1.177 | 0.052 | 0.132 | 0.150 |
| Descent | q60 | 1.332 | 0.126 | 0.154 | 0.071 |
| Descent | q101 | 2.058 | 0.397 | 0.238 | 0.041 |

On pipe q20 downstream, the signed errors from the raw calculation are +0.051, +0.012 and −0.094 kg/s. The combined correction adds respectively −0.149, −0.152 and −0.119 kg/s. It exceeds the correction needed at the first two time steps and worsens the third. Filtering removes p40. The first pressure still available after the inlet is p81. Pressure measurements then constrain an integrated pressure drop over more than 81 km, with little local information on q20. At index 37, the only innovation p81 contributes a value of −0.109 kg/s to the correction of q20. To recover this term, keep the model and the weight matrix of `conditional.update` and set all other innovations to zero without removing the sensors. This linear decomposition explains the correction at the first time step without isolating a causal effect of the removal of p40 on the entire ramp.

The six maxima respect the upper bounds on the 56 common dates. Two coverages remain below 90%, on p101 and q60.

| Target | Combined MAE | Absolute maximum | Mean half-width | Coverage |
|---|---:|---:|---:|---:|
| p20 (Pa) | 182.06 | 430.91 | 406.33 | 55/56 |
| p60 (Pa) | 148.39 | 491.85 | 417.69 | 56/56 |
| p101 (Pa) | 191.22 | 730.28 | 367.05 | 48/56 |
| q20 (kg/s) | 0.0813 | 0.2366 | 0.2039 | 53/56 |
| q60 (kg/s) | 0.0677 | 0.2143 | 0.1254 | 50/56 |
| q101 (kg/s) | 0.0538 | 0.1762 | 0.1725 | 56/56 |

The observed gain on q101 during descent justifies studying a new trajectory with independent initialization. The number of ramps, the known initial state, and coverage defects exclude validating this correction on the sole existing benchmark.
