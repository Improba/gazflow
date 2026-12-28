# What happens after the first week?

The [first week](grilles.md#a-continuous-week) ends with a deficit of 342 kg. Repeating its commands brings the total to **724 tonnes the next day**. The same total mass at the end of the week can correspond to very different gas distributions and pressure profiles within the pipes.

## Experiment

On GasLib-135, the 99 demands, the 29 branch stations, and the reference pressure of 53 bar absolute are preserved. Each trajectory starts from the same equilibrium and spans fourteen days without reinitialization. The [thresholds from the first week](pilotage/README.md) are retained. The mass at midnight must remain within a band of ±2 619 kg around its initial value. The service, numerical mass balance, nodal margins, pipe bounds, and station constraints are checked separately. These thresholds are not operational setpoints.

The [generator](quinzaine.py) compares three methods for determining the maximum supplement at 18 h for each of the four sources. The first method repeats the seven vertices. The second retains the seventh vertex. The third extrapolates the last three vertices from the first week. For vertices $a_5,a_6,a_7$, a single calculation of $r=(a_7-a_6)/(a_6-a_5)$ is performed, here approximately 0.54109, followed by $j=8,\ldots,14$.

$$ a_j=a_{j-1}+(a_7-a_6)r^{j-7}. $$

The rule imposes positive, decreasing increments for these three initial values. The vertex increases from 29.630332 kg/s at J7 to 29.789443 kg/s at J14. No result from the second week satisfies this empirical rule. The future demand shape is assumed to be known. This temporal extension remains an experiment on the same network and the same daily profile.

## Sensitivity and restart

In a fourth simulation, the noon peak at J8 increases from 10% to 10.1% above the base flow for the 99 outlets. The integrated additional demand over the triangle amounts to 34 092.95 kg. The free source pressure remains fixed, while its flow can vary. The deficit at midnight reaches 26 075 kg. Demand returns to the initial profile from J9 onward. The inventory remains off-target until J14 without intervention.

At 192 h, the [replanning](reprise.py) treats the following six days of calculation without intervention as a **projection** based on forecasted demand. The values originate from no future observations. The first six coefficients of the [impulse response](pilotage/README.md#method) are used to correct the six nodes by substitution within the same triangular system. The supplement to J9 increases from 29.744407 to 29.908896 kg/s per source. A new nonlinear calculation starts from the origin. The 1 248 final time steps up to and including the closure of J8 must be identical, field by field. The correction cannot erase the failure of J8.

## Results and limits

Deviations from initial inventory in kg. The pressure margin is the smallest distance to a nodal boundary among the end-of-step points of the fourteen days. The main mesh of 600 s is [tightened after slope changes](grilles.md#also-control-the-intervals).

| Strategy | J8 (kg) | J9 (kg) | J14 (kg) | Margin (bar) |
|---|---:|---:|---:|---:|
| Repetition of J1 to J7 | −724 403.8 | −793 178.3 | −295 302.2 | 0.06447 |
| Maintenance of J7 | −8 589.0 | −17 662.6 | −45 218.9 | 0.06442 |
| Extrapolation | −395.4 | −442.8 | −598.5 | 0.06096 |
| Unexpected peak, no restart | −26 074.6 | −18 451.7 | −5 849.9 | 0.06182 |
| Unexpected peak, with restart | −26 074.6 | −247.2 | −199.6 | 0.06046 |
| Extrapolation, time step of 150 s | −401.3 | −448.7 | −604.6 | 0.06097 |
| Restart, time step of 150 s | −26 080.5 | −253.2 | −205.7 | 0.06047 |

The [projection without intervention](quinzaine.json) fails seven consecutive nights. After [correction](reprise.json), both meshes reach the target at the six closures from J9 to J14. The 1,248 records up to and including J8 are identical between the two scenarios with unexpected peaks on the main mesh. The overall verdict remains negative over the fourteen days due to J8. Across the seven trajectories, the maximum deviation from requested flows remains below 10⁻⁹ kg/s and the signed cumulative balance defect remains below 0.001 kg in absolute value.

Both programs verified at 150 s each contain 8,064 time steps. At the 2,184 common end-of-step points, extrapolation without incident differs by at most 13.066 Pa, 0.002463 kg/s, and 6.879 kg. For restart, the maxima are 13.120 Pa, 0.002471 kg/s, and 6.880 kg, after rounding. The thresholds remain 100 Pa, 0.01 kg/s, and 10 kg. The control at 150 s reuses the computed setpoints on the main mesh without further adjustment. The other three trajectories are counterexamples on the main mesh.

This is a numerical test with an exact demand forecast after the incident. The state at J8 results from simulation. Field measurements, direct restart from an estimated state, and reception delays remain to be verified. The control does not cover the interval between two time steps nor a configuration with active compression. A margin of a few hundredths of bar is insufficient to establish an operational reserve.

## Reproduce the calculations

From `back/` in the [CLI container](grilles.md#replay-without-re-searching), use the public catalog and the network document [`net135.json`](../cli.md#reproduce-on-a-local-installation) from the same catalog, placed here in `/cli`. Reserve at least 1.5 GB of free space for outputs and several minutes of computation. The directory is new for each series.

```sh
set -eu
d=../docs/science/validation/transient/b13/pointes/campagne/stock
out=$(mktemp -d)
python3 -B "$d/quinzaine.py" dat "$out"
for essai in cycle600 maintien600 prevision600 prevision150 prevision_ecart600
do
  target/release/gazflow-back run "$out/$essai-in.json" > "$out/$essai-out.json"
done
python3 -B "$d/quinzaine.py" dat "$out" --audit /cli/net135.json
python3 -B "$d/reprise.py" dat "$out"
for essai in reprise600 reprise150
do
  target/release/gazflow-back run "$out/$essai-in.json" > "$out/$essai-out.json"
done
python3 -B "$d/reprise.py" dat "$out" --audit /cli/net135.json
python3 -B -m unittest discover -s "$d"
```

Unit tests recheck the deposit proofs. The two `--audit` commands control local trajectories. Calculation identifiers may alter the output files' fingerprints.

## Open the fourteen days in the browser.

The complete result `reprise600-out.json` occupies 100,589,943 bytes, exceeding the 64 Mio read limit. With the files from the same reproduction directory, request a second simulation. It publishes the hours and the six refinement instants following slope changes at 0, 12, and 18 o'clock each day.

```sh
python3 -B "$d/lecture.py" "$out"
target/release/gazflow-back run "$out/lecture-in.json" > "$out/lecture-out.json"
python3 -B "$d/lecture.py" "$out" --check
```

The [check](lecture.py) compares the 588 published states against the same dates on the 2,184 steps of the reference. Both simulations accept 2,184 steps. The read result occupies 27,109,429 bytes on this pass. The pressure boundary balance remains identical, and the accumulated mass defects remain below 0.001 kg. The absolute maximum differences are 1.12 × 10⁻⁷ Pa, 2.02 × 10⁻¹¹ kg/s, and 1.11 × 10⁻⁶ kg, rounded up. The schedule alters the boundary conditions' fingerprint. Keep the full reference for any step-by-step audit.

In **Read Results**, open `lecture-out.json` and enter `2619` kg as tolerance for the opening inventory. Verify the band output at J8 then the return to J9. The result covers the fourteen 24-hour intervals.

![Reading the inventory balance in GazFlow](../../../../../../../assets/stock-336h.png)
