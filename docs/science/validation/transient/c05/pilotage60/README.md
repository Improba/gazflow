# GasLib-4197, local classes and automatic restoration

Two numerical tests start from the warm-up nomination 1590 during thermal relaxation. The [protocol](../../../../../plans/qualification-60.md) separates the effect of grouping under fixed commands from restitution under variable commands. The geometry and nomination are public. The initial state, setpoints, and daily profile are constructed. The deviations measure numerical sensitivity, without reference to field pressure.

## Composition front under fixed commands

The [previous series](../fenetre59/README.md) provides the benchmarks with class width 0.001 and 0.0001. The [selector](corridor.py) retains the eight nodes where the hourly deviation exceeds 5 Pa at 75 s. It reconstructs the steady-state flow rates in increasing transit time. The cost of a pipe is its initial mass estimated by the volume and the average volumetric densities of its cells, divided by the absolute mass flow rate. Connections without volume have zero cost. Zero flow rates are excluded. All pipes whose downstream end is reached before the selected duration are included. Subsequent inversions may shift the sensitive zone.

A first trial over a six-hour transit period retains 32 pipes out of 3,537. After four overshoots at 11 h with a step of 75 s, the selection is extended to a full day of transit, amounting to 120 pipes. The threshold remains unchanged. Among the selected pipes, the width is set to 0.0001. It remains at 0.001 elsewhere. The capacity of 8,192 parcels per pipe does not change. The selection is fixed prior to the new calculations and remains identical on both meshes. The results of the two reference cases were already known. There is no blind validation.

The [control](controle.py) reads the 24 outputs on 4,197 nodes per pair, including those at fixed pressure. It compares separately the classes with fixed steps and steps with fixed classes. The strict threshold of 5 Pa applies to the hourly maximum. A uniform width of 0.0001 preserves an unknown discretization error. Maxima between two observations may be larger.

<!-- chiffres:parcel-width -->
| Selection | Deviation from fine classes at 75 s (Pa) | At 37.5 s (Pa) | Deviation between steps (Pa) | Parcel peak at 37.5 s | Durations at 75 s and then at 37.5 s (s) |
|---|---:|---:|---:|---:|---:|
| [0.001 everywhere](../fenetre59/resultats.json) | 10.656 | 10.866 | 3.561 | 31 218 | 730 / 1 124 |
| [32 pipes](front-resultat.json) | 5.190 | 3.605 | 3.556 | 32 441 | 786 / 1 233 |
| [120 pipes](amont-resultat.json) | 1.874 | 1.940 | 3.387 | 44 638 | 1 074 / 1 579 |
| 0.0001 everywhere | Reference | Reference | 3.397 | 174 623 | 2 842 / 3 632 |

With uniform 0.001 bins, the largest hourly difference from the fine
reference occurs at `sink_704` at 14 h on the 75 s grid and
at `sink_704` at 14 h on the 37.5 s grid. Refining 120
pipes shifts that maximum to `sink_186` at 6 h on the 75 s grid and
17 h on the 37.5 s grid. The largest difference between the two refined
runs occurs at `innode_2099` at midnight. **All three hourly maxima for
the 120-pipe selection are below 5 Pa.** The [recorded comparisons](amont-resultat.json)
cover 100,728 node-time pairs each.
<!-- fin:parcel-width -->

At 37.5 s, the maximum number of parcels on the network decreases by 74.4% compared to uniform fine classes. These times are isolated measurements on a shared workstation. The uniform reference cases originate from the previous series. The gain in accuracy relative to the intermediate width increases the cost, and the objective of 300 s per day remains unattainable for these passages.

## End-of-day pressure at uniform classes

The [pilot](../../../../model/stock60.md) targets the initial inventory by modifying only the last pressure setpoint of `source_11`. All days employ a uniform width of 0.001. The first 23 hours must remain identical across the 75 s tests. The [launcher](regler.py) transmits each day to the Rust controller after re-reading. It requests the next test and provides no historical slope. The controller requires an identical replay of the retained proposal followed by another calculation at 37.5 s without further correction. Fingerprints are based on observations, excluding duration and memory.

The [shared control](../relaxation57/controler.py) checks inputs, the steady state, 23,284 initial controls, the schedule, imposed hours, and accepted steps. At each step, it re-reads the motor limit counters and five flow rates, and recalculates the mass balance. The 100,728 pressures are also compared against motor limits. The inventory variation is distinct from conservation defects. An incomplete day or an inconsistent proof interrupts the campaign.

The [eight-day log](stock.json) contains observations, proposals, and decisions. The initial inventory is 33,378,787.704621 kg. The two measured sensitivities are 1.296119 and 1.293256 kg/Pa, respectively.

| Step | Ceiling (s) | Pressure deviation from reference (Pa) | Inventory variation (kg) |
|---|---:|---:|---:|
| Reference case | 75 | −9 618.409962 | −1 330.794304 |
| Sensor | 75 | −9 608.791552 | −1 318.327701 |
| First proposal | 75 | −8 591.656666 | −1.451416 |
| Low sensor | 75 | −8 601.275076 | −13.890762 |
| High sensor | 75 | −8 582.038256 | +10.987371 |
| Second proposal | 75 | −8 590.534370 | −0.000011 |
| Confirmation | 75 | −8 590.534370 | −0.000011 |
| Final step verification | 37.5 | −8 590.534370 | −0.759551 |

The final pressure increases from 5,576,706.590 to 5,577,734.466 Pa absolute. The mass balance defect remains below 1.35 × 10⁻⁸ kg. The inventory variation at the final step respects the 1 kg threshold. The eight integrations cumulatively take 7,729.7 s, excluding steady state, writing, and reading. The 300 s daily delay is never reached. This grid transition does not demonstrate the feasibility of a ramp on a real source. The search adapter is shared with the multi-source pilot. The benchmark uses a dedicated executable for initialization and instrumentation.

## Reproduce

The [manifest](lanceurs.json) identifies the binaries used. The inventory simulator `sources59` is built on `f8748cbd`. The variant `front60` extends this base by adding the transport file of work package 60 and the local launcher selection. This isolation maintains the same engine for both old and new classes. The pilot `stock60` is compiled with the profile `validation` of work package 60. It has recomputed the decisions from existing days identically. The following commands use the consolidated code of work package 60. The default Newton policy is Auto, with rollback referenced to this benchmark. The fingerprints of the binaries depend on the compilation.

In a disposable copy, prepare `sources59.rs` as in the [previous recipe](../fenetre59/README.md#reproduce), then add local instrumentation at the root of the repository.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/front60.rs" "$e/sources59.rs" < "$d/pilotage60/front.patch"
```

In the backend container under the [CPU budget](../../../../../testing/cpu-budget.md), mount the data under `/app/back/dat`, the two inputs `i1590.json` and `i1590-seed.json` under `/evidence/reference/s2/inputs`. For the classes, place the four reference cases `milieu75.json`, `milieu37.5.json`, `fines75.json`, `fines37.5.json` under `/evidence`. They can be re-computed according to the recipe from work package 59. Trajectory fingerprints then require the same numerical result, excluding time and memory.

```bash
set -eu
cd /app/back
d=/app/docs/science/validation/transient/c05
out=/evidence
in=$out/reference/s2/inputs
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2
export RUSTFLAGS="-C target-cpu=native"
cargo build --release --locked -p gazflow-io --example sources59 --example front60
cargo build --release --locked -p gazflow-study --example stock60
b=target/release/examples
python3 -B "$d/pilotage60/regler.py" dat "$out" "$b/stock60" --simulate "$b/sources59" > "$out/stock.json"
for depth in 6 24
do
  if [ "$depth" = 6 ]; then prefix=front; selection=choix; else prefix=amont; selection=amont; fi
  python3 -B "$d/pilotage60/corridor.py" dat "$out" "$out/$selection.json" "$depth"
  for h in 75 37.5
  do
    SELECTION=$out/$selection.json CLASSES=intermediaire STOCKAGE=thermal_relaxation PAS_MAX=$h \
      "$b/front60" --nomination nomination_hot_1590.scn "$in/i1590.json" "$in/i1590-seed.json" \
      "$out/$prefix$h.json" - jour-strict "$d/isolement55/1590act.json"
  done
  python3 -B "$d/pilotage60/controle.py" dat "$out" --hours "$depth" > "$out/$prefix-resultat.json" || {
    test "$depth" = 6
    python3 -c 'import json,sys; sys.exit(json.load(sys.stdin)["passed"] is not False)' < "$out/$prefix-resultat.json"
  }
done
```

Without `--simulate`, the inventory launcher only re-reads existing days and recomputes decisions. Use a blank results directory to test another executable. The scripts do not infer success from the simulator's exit code alone. The six-hour check must produce a negative report. The inventory daily journal at 75 s signals a null pivot in the sparse factorization after 11,475 s simulated. The [kernel](../../../../../../back/crates/gazflow-core/src/linalg.rs) intercepts this failure attempt. The checks pertain to accepted steps up to 86,400 s.

## Cross-check without new correction.

After the campaign with uniform classes, enforce the retained command on the 120 refined conduits, at two steps. The [control](combiner.py) requires an unchanged history up to 23 h compared to the reference case with the same classes and the same grid. It retains thresholds of 0.05 and 1 kg, as well as 5 Pa between the two temporal grids. The field `width_effect` quantifies the deviation from the uniform classes of 0.001, which are coarser. It is not part of the verdict. This experiment does not re-trigger pressure regulation.

The [combined result](combine.json) yields −0.041814 kg at 75 s and −0.809424 kg at 37.5 s. The maximum pressure difference between the two time steps reaches 3.793 Pa at node 2099 at midnight. The two previous histories prior to the ramp are preserved. The deviations relative to the **coarser setting** remain at 10.635 and 10.844 Pa at 14 h, i.e., before the setpoint modification. Comparisons to the fine reference are based on the initial program. The two combined days require 1,169 s and then 1,556 s. The last replay at 75 s (`frontfinal`, same launcher sources as `front60`) also includes Newton and thermal modifications. It reproduces the steady state and the complete fingerprint of the day identically, except for time and memory usage.

```bash
python3 -B -c 'import json,sys; print(json.dumps(json.load(sys.stdin)["day"]["actions"]))' \
  < "$out/05-proposal.json" > "$out/act-retenu.json"
for h in 75 37.5
do
  SELECTION=$out/amont.json CLASSES=intermediaire STOCKAGE=thermal_relaxation PAS_MAX=$h \
    "$b/front60" --nomination nomination_hot_1590.scn "$in/i1590.json" "$in/i1590-seed.json" \
    "$out/combine$h.json" - jour-strict "$out/act-retenu.json"
done
python3 -B "$d/pilotage60/combiner.py" dat "$out" > "$out/combine.json"
```
