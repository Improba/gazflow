# A day with recharge in less than ten seconds

The [reference day](README.md) increases by 10 % at noon and receives an additional injection at four entry points. The network is initialized at 53 bar absolute on `source_1`. The 29 stations are forced in parallel. The [generator](journee.py) retrieves the measured request to the nearest byte from the network and from the original nomination. It uses the GERG isothermal table and a maximum of 600 s, with additional stops near slope changes. The time steps of this benchmark are predefined. The solver retains its usual settings for other studies.

## Replay without re-searching

In the [local calculation container](../../../../../../../quickstart.md#run-calculations-from-the-command-line), starting from `back/`, with GasLib-135 files installed in `dat/`, Python 3.11 or later, and the solver release built, execute

```sh
d=../docs/science/validation/transient/b13/pointes/campagne/stock
out=$(mktemp -d)
python3 -B "$d/journee.py" dat "$out/etude.json"
target/release/gazflow-back run "$out/etude.json" > "$out/resultat.json"
python3 -B "$d/journee.py" dat "$out/semaine.json" --semaine
target/release/gazflow-back run "$out/semaine.json" > "$out/resultat-semaine.json"
echo "$out"
```

The command checks the network revision. The SHA-256 fingerprint of the generated study file is `fef10c34133f299d61bf20a9668f1b0bb22400213e7c25c2e24ba0dbef47d1e8`. To verify the result, open the JSON in **Transient Study**. On the day, check 156 accepted steps, an inventory variation of −6.314 kg at 24 h, and no step ending beyond nodal pressure limits. The signed mass defect is +0,00000119 kg. This value measures the balance closure, independently of the physical inventory variation.

## Grid cost and error at uniform time steps

The option `--uniforme` returns the reference case at 600 s without additional stops.

The error columns show the absolute maxima over the 24 common hours with the calculation at 75 s, for 135 pressures, the two ends of 170 facilities, and inventory. The comparison thresholds at the final step remain 100 Pa, 0.01 kg/s, and 10 kg. The distinct refinement control between 150 and 75 s retains one quarter of these thresholds.

<!-- chiffres:recharge -->
| Step (s) | CLI runtime (s) | Pressure (Pa) | Inlet flow (kg/s) | Outlet flow (kg/s) | Linepack (kg) |
|---:|---:|---:|---:|---:|---:|
| 300 | 12.239 | 3.390 | 0.000619 | 0.000499 | 1.238 |
| 360 | 12.641 | 4.989 | 0.000911 | 0.000736 | 1.822 |
| 450 | 9.534 | 7.944 | 0.001453 | 0.001172 | 2.897 |
| 600 | 6.077 | 14.366 | 0.002629 | 0.002122 | 5.229 |

The median CLI runtime over three confirmation runs at 600 s was **6.178 s**.
<!-- fin:recharge -->

The [series](grilles.json) includes the four tests in this order, followed by repetitions of the largest feasible step among these four, chosen without using durations. The three confirmations last 6.028, 6.277, and 6.178 s. The outputs are identical except for the calculation identifier. Timing includes command, loading, integration, and JSON writing, excluding input construction, Docker startup, and verification. Measured on a shared workstation, two CPUs, two threads, no affinity, binary of the [recharge protocol](README.md#reproduction).

The fixed mode avoids the two half-steps of error control by doubling. In return, the step choice must be verified at every profile change. This measure does not apply to rapid controls or networks with active compression. The step selection is not applied by default. The [seven-day control](README.md#seven-days-without-reinitialization) uses a different mesh and highlights the limitation of a 24-hour decision.

## Also control the intervals

The [additional control](intervalles.json) adopts the hourly thresholds for all common time steps. Time steps of 300, 450 and 600 that are divisible by 75 are directly comparable without interpolation. At the outlet of the works, the worst deviation reaches respectively 0.01123, 0.01987 and 0.02721 kg/s. **The three exceed 0.01 kg/s.** The peaks occur at the first step after the peak injection times of 18 h. The uniform step of 600 s notably misses the outlet flow of `pipe_98` at 18 h 10.

The [local grid](pentes.py) retains the 144 scheduled times at 600 s intervals. After startup, noon and 18 h, it adds four times at +150, +300, +450 and +900 s. Physical profiles remain strictly identical. The additional output times force integration stops. Removing these outputs therefore changes the calculation.

| Maxima against 75 s | 600 s uniform | Tightened steps |
|---|---:|---:|
| End-of-step comparisons | 144 | 156 |
| Node pressure (Pa) | 35.336 | 10.614 |
| Upstream flow rate (kg/s) | 0.023994 | 0.002824 |
| Downstream flow rate (kg/s) | 0.027215 | 0.003527 |
| Inventory (kg) | 5.362 | 4.606 |

The [three measurements after heating](pentes.json) yield 6.526, 6.478 and 6.376 s. The median of **6.478 s** includes the complete result production. The four trajectories coincide outside the identifier. The minimum inventory at 14 h differs by 1.93 kg from the fine mesh minimum. This exploratory check was defined after identifying discrepancies. It does not guarantee accuracy between time steps nor that of another control action.

## A continuous week

The [seven-amplitude program](pilotage/README.md) is applied without re-adjustment or network restart. The weekly request on the local mesh generates the SHA-256 `880cd5b3dd9bcf5c120d4211012342988e9fe9e4204a3c7efa0ee5d23ea5125c`.

| Replay | CLI duration per passage | Step | Inventory deviation at departure at 168 h |
|---|---:|---:|---:|
| [150 s uniform](semaine.json) | 158.75 s | 4 032 | −347.905 kg |
| [600 s uniform](semaine.json) | 38.41 s | 1 008 | −341.817 kg |
| [600 s with additional stops](semaine-pentes.json) | 37.25 s | 1 092 | −342.098 kg |

Regarding 150 s, the uniform step of 600 s respects the thresholds at 168 hours but deviates by up to 0.03478 kg/s on the outlet flow rates over its 1 008 steps. Local tightening keeps discrepancies below **13 Pa, 0.00245 kg/s and 6.59 kg** at the common 1 092 intervals. Reference to 150 s is itself numerical. The week involves the same demand profiles as the first trial, with different injections. It does not constitute an independent sample of configurations. Isolated durations are insufficient to rank the two fastest meshes.

The tightened replay keeps all 99 demands within the continuity tolerance of the benchmark. The accumulated mass imbalance signed is +0.0188 g. The smallest nodal margin reaches **0.06745 bar** below the upper bound of `source_3` on day seven at 2 h. The [table in Chromium](../../../../../../../assets/stock-168h.png) displays the seven daily variations. The accumulated linepack deviation remains within the ±2,619 kg band at every midnight. The [following week](quinzaine.md) requires new setpoints. This calculation does not demonstrate sufficient operational margin.

## Reproduce the comparison.

After identifying and generating the 75 s reference, also create an empty results folder under `/chrono` and execute within the same environment.

```sh
support=/app/docs/science/validation/transient/b13/pointes/campagne/stock
python3 -B "$support/chronometrer.py" /cli/fast /cli/net135.json /stock /chrono
python3 -B "$support/intervalles.py" /stock /chrono
python3 -B "$support/pentes.py" /cli/fast /cli/net135.json /stock /chrono
```

After the [replay of control](pilotage/README.md#reproduction), proceed with the trajectories obtained under `/stock/pilotage`. A time step of 150 s generates approximately 186 Mo of output. Allow weekly controls to complete before the final comparison.

```sh
python3 -B "$support/semaine.py" /cli/fast /cli/net135.json /stock/pilotage /chrono
python3 -B "$support/semaine_pentes.py" /chrono --engine /cli/fast --network /cli/net135.json
python3 -B "$support/semaine_pentes.py" /chrono
```
