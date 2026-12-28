# R08 · Change the network demand to 4,197 nodes

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**The initial day setting is not applied to any of the three new nominations.** The closest one can still be simulated over 24 hours after a pressure correction. The starting point, trajectory, linepack, and balance error respond to four distinct questions.

[Pre-selection](protocole.en.md) · [Retained data](selection.json) · [Initial results](resultats.json) · [Pressure search](pression.json)

## Is the starting point admissible?

On [GasLib-4197 v1](https://gaslib.zib.de/data.html), the [reference case](../echelle40/README.md) uses nomination `hot_2476`. The [selection](selection.py) checks the manifest of the 2,859 nomination files. It classifies the other 451 hot nominations whose flow rates differ from the reference case. The distance is the sum of absolute volume deviations at inputs and outputs, divided by the sum of absolute values of the reference case. Ranks 1, 226, and 451 are selected prior to pressure calculation. These three points yield no success frequency.

| Nomination | Distance | Modified flows | Original boundaries violated | Study boundaries are violated | Start-up diagnosis |
|---|---:|---:|---:|---:|---|
| 2476 | 0 % | 0 | 39 | 0 | Reference |
| 1590 | 10.02 % | 746 | 39 | 6 | Overpressure, up to 0.129 bar at outlet 677 |
| 0685 | 55.65 % | 776 | 41 | 2 | Insufficient pressure of 11.41 bar at outlets 298 and 704 |
| 2596 | 86.90 % | 790 | 43 | 19 | 15 setpoints and 4 regulator flows, in addition to the deviation from source 11 |

The [benchmark Rust](../../../../../../back/crates/gazflow-io/examples/echelle40.rs) reads another nomination from the same archive with `--nomination`. If the source injecting the most changes, it retains the imposed pressure at source 11 and restores the flow rate of the other source. The [audit](audit50.py) re-reads the XML input and hydraulic fields. On 2596, the actual flow rate at source 11 deviates from nomination 1.11 × 10⁻⁹ kg/s in absolute value. The threshold is 6.20 × 10⁻¹⁰ kg/s. The service control stops here.

Tests retain the 4,292 cells, Papay's law, the [setpoints](../echelle40/commandes.json), source 11 at 56.01325 bar absolute, and the [39 boundary modifications](../echelle40/bornes.json). Observed decisions differ from the initial choice of 85 groups in the decision file. The [strict reading obstacles](../echelle40/README.md#strict-data-reading) remain applicable. A result below study boundaries does not constitute compliance with the published network.

## Why restart a rejected calculation?

With the same initial guess, the three direct solutions lose a pressure reference during the search process. The indicated regulators are 72, 73, and 74 for 1590, 96 for 0685, and 31 for 2596. This does not prove that the system of equations is unsolvable.

The [continuation](continuation.py) starts from the reference case solution. Each flow rate is varied linearly between its reference value and its target. The first increment is 1/8. After a success, the increment is doubled using the calculated pressures and flows as an initial guess. After a rejection, we return to the last resolved state and halve the distance to the rejected attempt. The fraction is discretized into 1 024 units, with termination after 22 attempts or if the increment vanishes. The final file must be identical to the original, and all boundary conditions must recover those from the direct run. 4, 17, and 4 additional resolutions are required. Intermediate states are numerical initial guesses and have no temporal or contractual significance.

## Can the start-up be corrected with a single setpoint?

The [pressure test](pression.py) is exploratory and conducted after classification. For 0685, an increase of 3 bar leaves both pressure shortages and creates 38 pressure overlimits. An increase of 6 or 9 bar eliminates both shortages while preserving the 38 overlimits. This survey does not prove the impossibility of a solution under other settings.

For 1590, the smallest tested reduction, 15,000 Pa, is sufficient. Source 11 reaches 55.86325 bar absolute. The margin of outlet 677 below its 53 bar ceiling is initially 2,310 Pa. The search involves reductions from 15 to 50 kPa in steps of 2.5 kPa, with a single test at 100 kPa. The six previous mixer rejections are retained in the results file. The [handling of single-input loops](../melange50/README.md) enables solving the 16 operating regimes with the corrected engine. The first 15 regimes satisfy the study limits. At −100 kPa, six pressures fall below the minimum, including outlet 309 at 49.73212 bar absolute. This selection already uses results from case 1590.

![Pressures at outlets 309 and 677 and inventory variation during the day](pression.svg)

The graph shows an hourly recording with the [pilotage42](../pilotage42/commandes.json) control program unchanged from the new start. Outlet 309 pressure is referenced to its minimum of 50.01325 bar absolute. Controls are applied to the 320 end-of-step points. The original 38 ceilings and the regulator 1’s minimum flow limit remain exceeded at each of these times. No end-of-step point exceeds the study pressures. The minimum between two steps is not guaranteed.

Under two shared cores, the TR-BDF2 integration took **180.5 s** excluding preparation. The inventory variation is **−2,450.002 kg**. The balance defect is the inventory variation minus the net cumulative inflow. The recalculated difference using rational arithmetic from published values is +1.1745 × 10⁻⁷ kg, compared to +1.1838 × 10⁻⁷ kg in the internal balance. **The day is rejected at the 10⁻⁷ kg threshold.** The independent check exceeds the threshold at seven end-of-step points, including the last one.

## Accuracy and inventory reconstruction

The [precision control](precision.py) maintains the same steady state, the same load, the same integrator, and the same controls for the first two lines. The [enhanced tuning](../../../planning/newton50/README.md) sets the relative and continuity tolerances to 2, ×, 10⁻¹³, and 10⁻¹⁴. It also modifies some step times. On the common 294 dates, the inventory deviation reaches 8.59 kg. The two followed pressures differ by at most 15.17 Pa at outlet 309 and by 6.61 Pa at outlet 677. The balance change cannot be attributed solely to the final refinement.

| Continuous replay | Accepted / rejected steps | Internal defect at 24 h (kg) | Recalculated defect at 24 h (kg) | Inventory variation at 24 h (kg) | Integration time (s) |
|---|---:|---:|---:|---:|---:|
| Service | 320 / 20 | 1.184 × 10⁻⁷ | 1.174 × 10⁻⁷ | −2 450.002 | 180.50 |
| Enhanced precision | 324 / 23 | −3.162 × 10⁻¹⁰ | 2.546 × 10⁻⁹ | −2 450.052 | 194.27 |
| Enhanced precision with last setpoint modified | 324 / 23 | −1.008 × 10⁻⁹ | 8.313 × 10⁻¹⁰ | −1.401 × 10⁻⁶ | 185.35 |

**Only the last line modifies the control.** Starting from 23 h, four secant trials lasting 57.58 s suggest increasing the final source 11 pressure by 1,870.37 Pa. The deviation from the initial pressure at this time step becomes -3763.04 Pa. The [ratio of the two enhanced replays](precision.json) checks each time step, the same initial state, tolerances, and program. In both cases, recalculated defects remain below 10⁻⁷ kg at each step end, the studied pressures are respected, and the 39 original boundary deviations persist. Integration time excludes the search for setpoint and initialization. The full calibration required several simulations.

The inventory return refers to a total simulated mass, without spatial distribution guarantee, identical energy content, or continuity to the next day. Temporal checks focus on node pressures, pipe upper bounds, and the lower bound of regulator 1. They do not reverify all other technical constraints of the steady state at each instant.

The [replay with compensated exchanges](../../../planning/bilan52/README.md) restarts the last line with the same program. The three lines in the table above remain those from the version prior to this modification.

## Calculation reproduction

Read the [protocol](protocole.en.md) and download [GasLib-4197](https://gaslib.zib.de/data.html) and its nominations separately into `back/dat`. The original dataset is mounted read-only under `/archive`. Continuation requires an **empty** nominations directory in the container to try intermediate flows. The [launcher](rejouer.sh) checks that the directories are empty and that the starting file matches the fingerprint of the intermediate initial state. Derived files and large logs stay outside the repository.

From the root of the repository, prepare two user-accessible directories. Published results use two Rayon threads under a two-CPU ceiling.

```bash
./scripts/fetch_gaslib.sh GasLib-4197
OUT=$(mktemp -d)
SCRATCH=$(mktemp -d)
docker compose run --rm --no-deps -T \
  -e RAYON_NUM_THREADS=2 -e CARGO_BUILD_JOBS=2 \
  -v "$PWD/back/dat:/archive:ro" -v "$OUT:/out" \
  -v "$SCRATCH:/app/back/dat/Nominations-4197-v1-20220119" back bash -ec '
  d=/app/docs/science/validation/transient/c05/nomination50
  cargo test --locked -p gazflow-io --example echelle40
  cargo build --locked --release -p gazflow-io --example echelle40
  bin=target/release/examples/echelle40
  bash "$d/rejouer.sh" "$bin" /out
  python3 -B "$d/pression.py" day /archive /out "$bin"
  python3 -B "$d/pression.py" report /archive /out > /out/rapport.json
'
```

The two initialization steps reproduce all historical numerical values. The sorted binary vector of pressures and flows has fingerprint `f48c60dfdfed34512949fe86bdf11c1e5ed9322cf9c8d0c199568df87adbf957`. The compact JSON of the initialization has a distinct fingerprint from the JSON with spaces from the first campaign. The 55 bar relative calculation can display an internal diagnosis of the sparse factorization of faer. The launcher requires both the result and its fingerprint before proceeding.

The file `pression.json` preserves the historical result prior to mixture correction. The [mixture replay](../melange50/README.md#reproduction) explains how to obtain the two executables and the probe. To reproduce historical rejections, also launch `rejouer.sh` with the historical reference case in two new directories. Keep this result separate for comparative analysis between the two versions. The [corrected report](../melange50/resultats.json) covers the 1590 grid. The hydraulic results of the ten already solved points, including the 24-hour calculation start, remain identical. The precision campaign uses the corrected engine.

The [quick check](test_nomination.py) does not require any GasLib files or a compiler. Launch `python3 -B -m unittest discover -s docs/science/validation/transient/c05/nomination50` from the root. The [SVG generator](figure.py) reads archived hourly records. It performs no hydraulic interpolation.

To verify the precision setting and the search for the initial inventory, keep both directories. The enhanced precision program recovers the same steady-state state and the same pressure controls. The mode `jour-strict` modifies only the transient tolerances. The option `ajuster` searches for a one-hour lag using the secant method. The calculation of the last block of an hour provides a proposal. Only the new continuous replay starting from the beginning determines the final balance.

```bash
docker compose run --rm --no-deps -T -e RAYON_NUM_THREADS=2 \
  -v "$OUT:/out" back bash -ec '
  p=/app/docs/science/validation/transient/c05
  d=$p/nomination50
  a=$p/echelle40
  bin=target/release/examples/echelle40
  "$bin" --nomination nomination_hot_1590.scn /out/1590_-15000.json \
      /out/seed1590.json /out/strict.json "$a/bornes.json" \
      jour-strict "$p/pilotage42/commandes.json" ajuster
  python3 -B "$d/precision.py" /out --proposal > /out/ajustement.json
  "$bin" --nomination nomination_hot_1590.scn /out/1590_-15000.json \
      /out/seed1590.json /out/adjusted.json "$a/bornes.json" \
      jour-strict /out/ajustement.json
  python3 -B "$d/precision.py" /out > /out/precision.json
'
```
