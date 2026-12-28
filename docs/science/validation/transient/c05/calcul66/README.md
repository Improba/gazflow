# GasLib-4197 time steps, composition bins and transport cost

## Protocol

The [plan](../../../../../plans/calculs-61-66.md) predates the tests. The [selection rule](../../../../model/raffinement61.md) uses only the steady state. Hot nomination 1590 was used to choose the rule. Nomination 2476 was held back to test whether the rule transfers. Both nominations were already known to the project and apply to the same public network. The controls, substitute gas compositions and ramps are study assumptions. These daily runs provide no field pressure measurements.

For each nomination, retain the original schedule from work package 55. Compare maximum time steps of 75 and 37.5 s using thermal relaxation storage. Cap the step at one quarter of its maximum for the first 300 seconds. Set the composition bin width to 0.001, refined to 0.0001 on selected pipes. Repeat the 75 s run with a width of 0.0001 everywhere. The cap remains 8,192 parcels per pipe. These comparisons isolate sensitivity to step size and bin width, respectively.

After the first pair of runs for 1590, the plan adds a second time refinement check with the cap set to one sixteenth of the maximum for the same 300 s. The report retains the original runs. The uniform bin check covers only the quarter-step cap.

The [verification script](campagne.py) checks fingerprints for the data, steady state and schedule. It reviews the 23,284 initial limit checks, step caps, hourly pressures at 4,197 nodes, five flows per step and the engine counters. It reconstructs the directed graph from the XML and transit times from volume, densities and flow. It checks the mass balance at every step against a threshold of 10⁻⁷ kg. The change from initial to final inventory includes boundary flows. Controls remain fixed throughout these days, with no setpoint search.

[Pressure differences](sondes.py) must remain strictly below 5 Pa across the 100,728 node-hour pairs and at the eight probes at exactly matching times. The report counts unmatched steps and gives the longest interval between observations. There is no interpolation. For probe 1758, it also records the signed excursion of greatest magnitude over 300 s and the first observed crossing of half the peak amplitude of the right-hand run. Subtracting the crossing intervals estimates the available time resolution, assuming a single crossing. Both grids can miss a peak shorter than a time step.

## Daily runs with fixed controls

The [full results](journees.json) distinguish three experiments. Each row gives the maximum absolute difference across nodes on the hour, then across probes at common times. The last column gives the longest gap between common probe times.

| Case | Parameter compared | Network on the hour, Pa | Probes, Pa | Common times | Longest gap, s |
|---|---|---:|---:|---:|---:|
| 1590 | Bin width at 75 s | 2.156 | 0.457 | 1 173 | 1 575 |
| 2476 | Bin width at 75 s | 1.064 | 1.983 | 1 137 | 1 950 |
| 1590 | Time step, quarter-step cap at startup | 3.384 | 11.007 | 337 | 3 600 |
| 2476 | Time step, quarter-step cap at startup | 7.757 | 11.663 | 472 | 3 600 |
| 1590 | Time step, shared start and 2 h window | 3.426 | 3.093 | 455 | 3 600 |
| 2476 | Time step, shared start and 2 h window | 1.280 | 3.434 | 670 | 3 600 |

On 1590, refining the 270 selected pipes takes 1 109 s and peaks at 528 856 KiB, versus 3 592 s and 927 812 KiB with fine bins everywhere. On 2476, refining the 268 selected pipes takes 1 064 s and peaks at 541 184 KiB, versus 2 845 s and 955 872 KiB. Timings come from individual single-threaded runs on different CPUs. No daily run meets the 300 s target. Local bin refinement meets the 5 Pa criterion in both comparisons. The initial time refinement test fails in both cases.

On 2476, the only hourly violation of the time refinement criterion occurs at 2 h, with the largest difference at node 633. The additional test on the 2 km mesh uses the same 9.375 s step for the first 300 seconds, then caps it at 37.5 or 18.75 s until 2 h. The overall caps of 75 s and 37.5 s apply thereafter. The first 32 steps are identical by construction. The largest probe discrepancies occur at 21,675 s and 18,075 s. The daily runs take 1,190 and 1,864 s on 1590 and 1,177 and 1,794 s on 2476. The window was chosen in response to an observation on 2476 and requires validation on other cases. This test establishes neither convergence during the first steps nor agreement with fine bins under the new settings.

The first four runs with automatic bin selection used the original transport selector, before CPU budget handling moved into the launcher. All four followed the same indexed serial path. All [performance measurements](performance.json) except the historical profile use explicit configuration.

## The first 300 seconds

In the reference case from work package 60, the pressure difference at probe 1758 reaches 51.033 Pa at 75 s, compared with a maximum of 3.793 Pa across the network at hourly output times. The two initial schedules with a quarter-step cap leave differences of 11.007 and 11.663 Pa respectively at 18.75 s at the same probe. All four starts with steps of 4.6875 and 2.34375 s fail on the 2 km mesh. Pipe 1002 imposes a minimum of approximately 2.532 s per implicit stage, equivalent to about 8.646 s for a TR-BDF2 step. The first Euler step of 4.6875 s is admissible, but the next step is rejected. At 2.34375 s, even the first step fails. The launcher process can exit normally while recording a rejection in the trace.

The [500 m benchmark](maillage.json) recomputes steady state over 10,493 cells and checks the momentum equation in each. Both time grids reach 300 s in 64 and 128 steps respectively, with no rejections. The [check](maillage.py) compares all 4,197 pressures at 64 common times, giving 268,608 pressure pairs per nomination.

| Nomination | Maximum network difference | Maximum difference across the eight probes | Difference in peak excursions at probe 1758 |
|---|---:|---:|---:|
| 1590 | 2.786 Pa | 1.597 Pa | 0.00475 Pa |
| 2476 | 2.793 Pa | 1.689 Pa | 0.00454 Pa |

In both cases the largest network difference occurs at sink 98 at 84.375 s. The difference in half-amplitude crossing times at probe 1758 lies between −2.344 and +4.688 s. This precision does not transfer directly to 2 km cells. Across the eight probes, comparing the runs with the finest time resolution on each mesh gives differences of up to 4.811 and 84.467 Pa in absolute pressure and 5.198 and 37.483 Pa in excursion from each mesh's own steady state. The steady state, local pipe selection, time step and mesh all vary together in this last check.

## Spatial sensitivity and pocket pressure

Over the first 300 seconds, impose 32 steps of 9.375 s with the same pipe selection as on the 500 m mesh. Recompute the steady state on each mesh, ranging from 4,292 to 35,307 cells. Compare all 4,197 nodes at each step. The first series uses [initial conditions from each steady state](espace.json). In the second, the [launcher](poche.patch) sets nodes 4 and 3133 to the [initial pocket pressure](poche.json) obtained on the 2 km mesh, namely 5,522,808.490 Pa for nomination 1590 and 5,533,612.772 Pa for nomination 2476. All other initial pressures retain their mesh-specific values.

The [check](espace.py) verifies that the steady state before this change and the initial mass remain unchanged at each resolution. The [pocket](../convergence58/README.md) has no storage. Its two nodes are connected by a resistance and supply two regulators at zero flow. Their common initial pressure lies below both opening thresholds and within nodal bounds. At each step, verify zero flow, equal pressures, no pressure increase and compliance with the bound derived from downstream pressures. The `modes_changed` column compares the steady-state operating modes before intervention.

| Case | Cell lengths compared, m | Original absolute pressure difference, Pa | Absolute pressure difference with common pocket pressure, Pa | Excursion difference with common pocket pressure, Pa |
|---|---|---:|---:|---:|
| 1590 | 2 000 and 1 000 | 57.419 | 57.419 | 2.840 |
| 1590 | 1 000 and 500 | 6.369 | 6.369 | 0.764 |
| 1590 | 500 and 250 | 12.733 | 4.854 | 0.664 |
| 1590 | 250 and 125 | 10.980 | 2.592 | 0.165 |
| 2476 | 2 000 and 1 000 | 84.670 | 46.292 | 2.983 |
| 2476 | 1 000 and 500 | 6.510 | 6.510 | 0.822 |
| 2476 | 500 and 250 | 100.418 | 4.993 | 0.610 |
| 2476 | 250 and 125 | 2.525 | 0.911 | 0.152 |

With the same initial pressure retained in the pocket, the maxima decrease across these five grids without excluding any nodes. For 500 versus 250 m, the second case still has a margin below 0.01 Pa. This choice of initial condition is a sensitivity experiment. The actual pressure in such a pocket depends on its history and remains unknown here. Ordinary studies do not use this setting.

## Performance reference case

This test uses a different control schedule. Reuse the final pressure tuned in work package 60, the explicit selection of 120 pipes and the maximum step of 75 s without a startup cap. The [check](performance.py) requires the daily fingerprint to match the archive, excluding run time and memory. The detailed profile covers engine revision `3c6fa3e8`. The other runs use the same executable with three [transport](../../../../model/transport63.md) options. Phase timings include nested calls. For example, `mix` includes `forward`, and `advance` covers calls outside `transport`. Profiling times include instrumentation overhead.

## Reproduce the tests

In two disposable working copies, prepare `front60.rs` following the [previous acceptance test](../pilotage60/README.md#reproduce). Use `3c6fa3e8` for the detailed profile. From the root of that copy, apply the historical patch, then rename the launcher if necessary.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 -p1 < "$recettes/calcul66/profil.patch"
test -f "$e/profil63.rs" || mv "$e/front60.rs" "$e/profil63.rs"
```

In the current copy, prepare the launchers for the three modes.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/calcul66.rs" "$e/front60.rs" < "$d/calcul66/calcul.patch"
chmod 644 "$e/calcul66.rs"
patch --fuzz=0 --output="$e/maille66.rs" "$e/calcul66.rs" < "$d/calcul66/maille.patch"
chmod 644 "$e/maille66.rs"
patch --fuzz=0 --output="$e/poche66.rs" "$e/maille66.rs" < "$d/calcul66/poche.patch"
chmod 644 "$e/poche66.rs"
```

The path `recettes` denotes the current `c05` directory containing the two patches. From `/app/back` in each validation container, build with `nom=profil63`, `nom=calcul66`, `nom=maille66` or `nom=poche66`. Respect the [CPU budget](../../../../../testing/cpu-budget.md) and mount the GasLib data in `dat`. The directory `/evidence/historique` contains the daily runs from work package 60, the reference cases `milieu75` and `fines75`, `amont.json` and `act-retenu.json`. The inputs and initial guesses for both nominations come from the [manifest](../relaxation57/entrees.json).

```bash
RUSTFLAGS="-C target-cpu=native" cargo build --release --locked -j 1 \
  -p gazflow-io --features d14-timings --example "$nom"
cp "target/release/examples/$nom" /evidence/
```

In the current container, run the daily simulations from `/app/back`. The function takes the output name, launcher, step size, bin settings, pipe selection and control file.

```bash
set -eu
d=/app/docs/science/validation/transient/c05
out=/evidence
in=$out/reference/s2/inputs
jour() {
  SELECTION="$5" CLASSES="$4" STOCKAGE=thermal_relaxation PAS_MAX="$3" \
    "$out/$2" --nomination "nomination_hot_$code.scn" "$in/i$code.json" \
    "$in/i$code-seed.json" "$out/$1.json" - jour-strict "$6" > "$out/$1.log" 2>&1
}
export GAZFLOW_TRANSPORT=serial RAYON_NUM_THREADS=1 GAZFLOW_MAX_THREADS=1
for code in 1590 2476
do
  act=$d/isolement55/${code}act.json
  PLAFOND=18.75 jour "auto$code-75" calcul66 75 intermediaire auto "$act"
  PLAFOND=9.375 jour "auto$code-37.5" calcul66 37.5 intermediaire auto "$act"
  PLAFOND=18.75 jour "fines$code-75" calcul66 75 fines uniforme "$act"
  PLAFOND=4.6875 jour "depart$code-75" calcul66 75 intermediaire auto "$act"
  PLAFOND=2.34375 jour "depart$code-37.5" calcul66 37.5 intermediaire auto "$act"
  MAILLE=500 ZOOM=1 PLAFOND=4.6875 jour "maillage500-$code-75" maille66 75 intermediaire auto "$act"
  MAILLE=500 ZOOM=1 PLAFOND=2.34375 jour "maillage500-$code-37.5" maille66 37.5 intermediaire auto "$act"
  for h in 75 37.5
  do
    MAILLE=2000 PLAFOND=9.375 jour "debut$code-$h" maille66 "$h" intermediaire auto "$act"
  done
  python3 -B -c 'import json,sys; print(json.dumps(json.load(sys.stdin)["day"]["refinement"]))' \
    < "$out/maillage500-$code-75.json" > "$out/selection$code.json"
  for m in 2000 1000 500 250 125
  do
    ZOOM=1 MAILLE=$m PLAFOND=9.375 jour "espace$m-$code" maille66 75 intermediaire "$out/selection$code.json" "$act"
  done
  p=$(python3 -B -c 'import json,sys; print(json.load(sys.stdin)["result"]["p"]["innode_4"])' \
    < "$out/espace2000-$code.json")
  for m in 2000 1000 500 250 125
  do
    POCHE=$p ZOOM=1 MAILLE=$m PLAFOND=9.375 jour "poche$m-$code" poche66 75 intermediaire "$out/selection$code.json" "$act"
  done
done
python3 -B "$d/calcul66/campagne.py" dat "$out" > "$out/journees.json"
python3 -B "$d/calcul66/maillage.py" dat "$out" > "$out/maillage.json"
python3 -B "$d/calcul66/espace.py" dat "$out" > "$out/espace.json"
python3 -B "$d/calcul66/espace.py" dat "$out" --poche > "$out/poche.json"
```

For performance measurements, use a container allocated two CPUs and retain the `jour` function and paths above. Declare actual host capacity through the project launcher. Block counters identify the code path used.

```bash
code=1590
export RAYON_NUM_THREADS=2 GAZFLOW_MAX_THREADS=2
export GAZFLOW_CPU_QUOTA=2 GAZFLOW_MAX_CONCURRENT_SIMULATIONS=1
mesure() {
  GAZFLOW_TRANSPORT="$3" jour "$1" "$2" 75 intermediaire \
    "$out/historique/amont.json" "$out/historique/act-retenu.json"
}
mesure profil profil63 reference
mesure serie calcul66 serial
mesure parallele calcul66 parallel
mesure reference calcul66 reference
python3 -B "$d/calcul66/performance.py" dat "$out" > "$out/performance.json"
```

For the second check, pin all four daily runs to the same permitted CPU. Set the container shell's CPU affinity before running these commands.

```bash
export RAYON_NUM_THREADS=1 GAZFLOW_MAX_THREADS=1
mesure A1 calcul66 reference
mesure B1 calcul66 serial
mesure B2 calcul66 serial
mesure A2 calcul66 reference
python3 -B "$d/calcul66/performance.py" dat "$out" --abba > "$out/abba.json"
```
