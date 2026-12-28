# R03, replay hydraulic comparison B09 and B10

[Analysis of Euler restart and new mesh](raffinement/README.md). The rejection of the initial series is preserved.

First read the [frozen protocol](README.md). The network is synthetic. The only operational decision for this reference case is the **rejection due to insufficient downstream pressure**. A successful computational run of the benchmark means that the negative decision and the values have been correctly reproduced.

## Execution

Use a disposable instance without authentication, an empty data space, the front-end and API of the same version, Chromium installed with Playwright and Python 3.10 or later. The acceptance test creates a network and modifies its downstream boundary. From the project root, adapt the addresses and, if necessary, set PLAYWRIGHT_MODULE to the installed Playwright module path, then execute the following commands.

```sh
b=docs/science/validation/transient/r03-web
out=$(mktemp -d)
echo "$out"
python3 -B -m unittest discover -s "$b" -p 'test_*.py'
R03_DIR="$out/essais" GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  node scripts/test-r03-hydraulic.cjs > "$out/replay.log" 2>&1
python3 -B "$b/check.py" "$out/essais" "$out/replay.log" > "$out/result.json"
```

Preserve the return code of each command, the fingerprints of the scripts, the binary, and the front-end, the revision, the log, and the 29 files. The last command alone is sufficient to reload these components. Return code 0 if all checks are satisfied, 1 if a requirement fails on complete items, 2 if an item or field is missing. In all cases, consult `missing`, `studies.*.failures`, and the margins. An incomplete state must never erase measured failures.

The pilot imports the geometry via the API and then opens the timeline. It sets the initial pressure to 30 bar, the duration to 8 s, the `end` suction to zero, and the ramp on the `source` side in absolute bar according to contract.json. It monitors `end`, closes `gate` at a low threshold with no delay, retains this study as a reference, then lowers only the threshold and computes a variant without closure. At each step, it selects the violation in B10, downloads the table at the time of minimum, examines the pipe on the map, and compares the two reports. Each of the six browser requests is also replayed in batch with a distinct identifier. The ce23221 pilot enters the model and solver into the advanced JSON field. It neither demonstrates full editing without JSON nor replay by another user. The `GAZFLOW_R03_GUIDED=1` option targets a front with guided input and requires its own acceptance test.

## First series, ce23221

The [R03 and F1 criteria](../../../../plans/plan-implementation-simone.md) require independent verification of dynamics. The four steady-state regimes in section 6, the [free wave](../b05/README.md), and the [closure on initial wave](../isolation-r03.md) remain distinct proofs. A signal of six values per minute yields 150 s in the sole interpolation control. This experiment links the calculated downstream pressure to commands and restorations on the same pipe.

Previous web tests of ce23221 particularly monitored the days of 23 h and 25 h and their signed integrals of −414 000 and −450 000 kg. For the imposed pressure reaching the threshold at 200 s, B09 indicated 208.333 s and an action at 50 s later. B10 retained an unresolved case at 201.294 s and a margin of −70 166.679 Pa. These reference cases are separately stored from the ramp of 8 s.

The first reader assumed equal time steps and a consistently published initial inventory. It returned code 2 without exploiting the six series. Re-reading the same files preserves the original criteria and returns code 2 for the missing initial inventory.

* The ce23221 service passes `None` to `TransientBalance::new` in `gazflow-study/src/transient.rs`. The initial uniform pressure of 3 MPa yields 15 079.644737 kg using the ideal EOS. This estimate is never counted as an observation of the initial inventory. A published observation must exactly cover the zero-time state and satisfy a relative error of 10⁻¹¹.
* Restart after command jump begins at half-step, then `fit_interval` connects the last interval to 8 s. The reader enforces the nominal mesh until the command, half-step, total number of steps, bounds, final time, and presence of all states. It examines each of the 899 states across the six trajectories, including Euler restarts. No declared reduction. For fine closure, two dates after the action fall within reference instants. The reference pressure is linearly interpolated between consecutive grid points at 512 cells. The deviations to the two neighboring points are separately controlled and remain below 5.040 Pa. Zero flow and preserved inventory after the action require no interpolation.
* The six equilibrium diagnostics are positive with initial residuals set to zero. The six batch outputs match the archived results in flow. The three comparative reports and the six CSV extractions yield identical controlled values. The sampled monitoring indicates no unresolved interval. Each curve starts at 6.625 s and contains the acoustic passage at 6.640625 s and the friction passage at 6.640824 s. No closure on reference case thresholds.

The maximum deviations below cover all published states compared to the friction-based characteristic method. Flow is measured upstream and pressure downstream. The minimum pressure occurs at 8 s in all six studies.

| Cells | Closure (s) | Pressure deviation (Pa) | Flow deviation (kg/s) | Mass deviation (kg) | Drop of 100 Pa passage (s) | Downstream margin (Pa) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 64 | 6.75 | 18.9064 | 3.414 × 10⁻⁸ | 1.997 × 10⁻⁷ | 5.599434 | −318.758 |
| 64 | none | 4.8287 | 0.003868 | 0.0004963 | 5.599434 | −304.677 |
| 128 | 6.6875 | 11.3169 | 7.003 × 10⁻⁹ | 4.529 × 10⁻⁸ | 5.600094 | −311.168 |
| 128 | none | 3.0807 | 0.002456 | 0.0001994 | 5.600094 | −302.931 |
| 256 | 6.65625 | 5.7052 | 7.895 × 10⁻¹⁰ | 9.916 × 10⁻⁹ | 5.600106 | −305.556 |
| 256 | none | 1.9559 | 0.001555 | 0.0000799 | 5.600106 | −301.806 |

The independent reference at 100 Pa is at 5.600106 s with friction. The analytical front at 4 s is not measured by this reference. The flow rate after isolation is zero, the linepack drift remains below 2.01 × 10⁻¹¹ kg, and the relative balance error per time step is 3.39 × 10⁻¹⁵. The signed absolute cumulative is below 1.34 × 10⁻⁹ kg.

**Two numerical rejections persist.** With a mesh of 64 cells, the error at 8 s is 18.758 Pa against the acoustic limit and 18.906 Pa against the dissipative reference, exceeding 12.5 Pa. At common time points, the maximum pressure error occurs at 6 s in both series, decreasing from 4.828675 to 3.080715 and then to 1.955882 Pa. The ratios 0.6380 and 0.6349 exceed 0.6. Neither the coarse mesh nor the refinements can be removed. Therefore, a correction to the initial publication would not suffice to accept this campaign. This short reference case neither establishes compliance with TRR154, nor a full day with stations, nor qualifies as F1.

SHA-256 fingerprints of the first campaign, to be retained with the artifacts.

| Piece | Fingerprint |
| --- | --- |
| Debug binary | ade24ee646a670364a441ad7dae13268cb02445c528bc9536777f9b33d4d03bb |
| Old logs B09 and B10 | 817433263108ff260be28902f6bbb8dcbde7656f6dafb3828fc5d72d346dc3cc |
| Logs of the six studies | 086350595aee864c75f39fe360cab2ea6936dada840099936ec26f41b8744559 |
| First reader | 746431b3d3a411f1ed93ed3b2a8f6c85370aea098161a3ae45471ab3a6dc8a6a |
| First incomplete output | 91d14a78eda2ba33ed6fd628fa7c83338c05ba47da9adc07b0bcd8634cb1dd01 |
| Re-read. | 3fbe33c7aad70042b63a3693a1e16aa23aca0623ed95846941f40c3d6a0654cc |

## Guided input and initial inventory as of December 19, 2026

To test the guided input, add `GAZFLOW_R03_GUIDED=1` to the browser command environment above. The new reading checks the six initial values and their balance coverage. The reference case gives 15,079.644737 kg at zero time. The six balances are complete at this instant and conform to the reference to within 10⁻¹¹ in relative error. The schedules and six decisions are preserved.

The reader returns code 1. The pressure defect on 64 cells and the refinement ratios remain outside tolerance. This finding is distinct from code 2 obtained with the incomplete initial publication. The criteria and propagation equations remain unchanged.

The SHA-256 of the work copy report is `f9c34b37dd0d5c1bbfc1991e50b01dfaaea0e93ba52864eeb5168e3e2ca23c8c`.
