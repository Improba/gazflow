# GasLib-4197: what portion of the result changes with storage?

The benchmark separates three questions. Is matter conserved at each step? Does the pipe recover its initial inventory? Does the calculated pressure stabilize when the step is reduced? **A day may conserve matter while ending with one ton less.** One must then examine the net flow at boundaries and the setpoints used.

## Replay perimeter

The two public nominations of [composition56](../composition56/README.md) are those of GasLib-4197, with 4 197 nodes, 4 466 links and 3 537 pipes. The daily demand profile is synthetic. The start applies the commands [isolement55](../isolement55/README.md) and the hourly actions [2476](../isolement55/2476act.json) or [1590](../isolement55/1590act.json). The XML limits remain unchanged. The commands deviate from the first CDF choice in 79 groups across 413. This benchmark thus distinguishes a **driven day** from the raw nomination and studies with modified bounds.

The [fingerprints and parameters](entrees.json) set the inputs, the command, the schedule, the model, and the precision. Only `pipe_storage` is changed to the given grid, and only the maximum time step is adjusted for each law. EOS Papay direct, mesh size up to 2 km, predicted and corrected composition, TR-BDF2 without error adaptation, relative tolerances of 2 × 10⁻¹³ and continuity tolerance of 10⁻¹⁴. Step reductions on rejection and alignment with the hour remain active. Maximum of 1,024 parcels per pipe and fusion width of 0.01. The final setpoint, adjusted isothermally, remains unchanged. The complete thermal model is deactivated. Relaxation acts on the storage volumetric mass, with its own gas-wall exchange.

## Corrected engine, revision 9293b12c

The [complete report](corrige.json) contains 16 days of 86 400 s. The 1 611 648 hourly pressures and 88 575 observed flows are within bounds. The largest accumulated defect recalculated amounts to 2.067 × 10⁻⁸ kg, below the threshold of 10⁻⁷ kg. The maximum reached is 825 parcels per pipe and 11 739 in total. The highest resident peak is 441.4 Mio. The binary release has the fingerprint `b2f79d5a812ec6ae269d88a58bfdf24ebbfc3c69b9d785a26c9290a9defc99ce`.

The three pressure differences are computed at 24-hour intervals for the pairs 300 / 150, 150 / 75, and 75 / 37.5. The four storage variations are provided at time steps of 300, 150, 75, and then 37.5 s.

| Nomination | Storage | Maximum over all nodes (Pa) | Root-mean-square deviation excluding fixed nodes (Pa) | Final storage minus initial storage (kg) |
|---|---|---|---|---|
| 2476 | Isothermal | 27.17 / 23.57 / 3.10 | 3.703 / 0.331 / 0.226 | −2.29 / 2.17 / 3.37 / 3.72 |
| 2476 | Relaxation | 26.12 / 66.14 / 69.38 | 3.301 / 1.018 / 0.128 | −1 161.29 / −1 154.35 / −1 152.44 / −1 151.71 |
| 1590 | Isothermal | 31.04 / 10.92 / 16.41 | 3.053 / 0.783 / 0.207 | −4.76 / −25.21 / −27.83 / −28.29 |
| 1590 | Relaxation | 93.60 / 21.84 / 24.07 | 2.933 / 0.855 / 0.217 | −1 322.31 / −1 329.46 / −1 331.60 / −1 332.16 |

**Only the 2476 isothermal curve passes both decay criteria.** On the other three series, the maximum of the last pair occurs at `innode_3133`. The root-mean-square deviations outside fixed nodes decrease across all four series. At 37.5 s, switching to relaxation changes the final inventory from −1 155.43 kg for 2476 to −1 303.87 kg for 1590. The difference between laws exceeds that of the last two steps. The final control setting was adjusted to isothermal conditions. This test does not determine which law best represents reality.

At 300 s, the measured durations for isothermal and relaxation modes reach 444.31 s and 434.96 s for 2476, and 440.36 s and 447.40 s for 1590. None of the four days meets the 300 s deadline or achieves a restitution below 1 kg. The twelve finer days also exceed both values. The overall verdict remains negative.

### Difference between engines with identical inputs and grid

The [trace alignment](comparaison.json) verifies file and initial state fingerprints. Inventory discrepancies are signed, motor-corrected minus reference. Maximum pressure values are taken in absolute terms. Each column follows the order 300, 150, 75, and 37.5 s.

| Nomination | Storage | Maximum over all nodes (Pa) | Maximum outside fixed nodes (Pa) | Final inventory deviation (kg) |
|---|---|---|---|---|
| 2476 | Isothermal | 22.95 / 0.00 / 10.13 / 5.33 | 22.95 / 0.00 / 10.13 / 0.29 | 0.2158 / 0.0000 / 0.0433 / 0.0012 |
| 2476 | Relaxation | 81.73 / 386.42 / 0.00 / 0.29 | 24.01 / 5.74 / 0.00 / 0.29 | −0.0365 / 0.0169 / 0.0000 / −0.0001 |
| 1590 | Isothermal | 93.32 / 41.37 / 42.84 / 18.61 | 16.28 / 4.63 / 1.16 / 0.29 | −0.1025 / 0.0082 / −0.0762 / 0.0001 |
| 1590 | Relaxation | 54.29 / 16.44 / 32.88 / 21.19 | 18.39 / 16.44 / 1.16 / 21.19 | 0.0088 / 1.5129 / −0.0017 / −1.3900 |

The maximum of 386.42 Pa is observed at 20 h at node `innode_3133`. An effect also persists on mobile nodes. At 1590 during relaxation over 37.5 s, the deviation of 21.19 Pa is localized at `innode_1758` between 19 h. The [first step](#separate-diagnosis-of-the-first-step-and-c4-rejections) may differ between solvers. The durations on shared host do not allow attributing a speed gain to a method change.

## First reference pair, motor 26714570

Each day runs with a portion of two processors, featuring two Rayon threads and one OpenMP thread. At most, two portions execute in parallel on distinct cores. The times and memory peaks are those observed on the shared machine. Dates, pressures, indicators, inventories, and flow rates from all common steps are included in a trajectory fingerprint. Durations, memory usage, and the four new columns of pressure and parcel are removed prior to comparison. The identity of this fingerprint is tested only at identical start conditions, law by law. Comparison between grids never mixes two versions of the motor.

The [pair 2476 to 300 s](resultats.json) covers 86 400 s with the same initial inventory of 33 442 486.803 kg. Transition to relaxation reduces the final inventory by **1 158.753 kg** at identical setpoint. At 24-hour cycles, pressures differ by an average quadratic deviation of 111.81 Pa and a maximum of 615.06 Pa at `innode_1758` at 14 h. This pair shows sensitivity to the storage law. It does not allow selection of the most accurate law nor establishment of convergence.

| Law | Accepted / rejected steps | Maximum parcels per pipe / total at peak | Final storage minus initial storage (kg) | Maximum defect (kg) | Duration (s) | Peak (Mio) |
|---|---:|---:|---:|---:|---:|---:|
| Isothermal | 324 / 16 | 174 / 7 147 | −2.504 | 6.74 × 10⁻⁹ | 643.6 | 367.0 |
| Relaxation | 316 / 14 | 183 / 7 006 | −1 161.257 | 7.09 × 10⁻⁹ | 561.4 | 384.0 |

Both trajectories reproduce those of 25 on common fields. The 100 728 hourly pressures per day and the 3 200 cumulative control flows remain within their bounds. Inventory and duration miss their targets by 1 kg and 300 s for each law. The logs contain respectively four and five LU factorization diagnostics from faer. The [linear algebra layer](../../../../../../back/crates/gazflow-core/src/linalg.rs) intercepts these numerical failures. Both days have reached their end.

## Four grids from the reference engine

The [sixteen days](resultats.json) are complete. The eight trajectories from the first two grids overlap with the 25 archive on common fields. The 1 611 648 hourly pressures and 88 640 observed flows remain within bounds. The recalculated maximum accumulated defect is 2.35 × 10⁻⁸ kg in excess. The peak reaches 643 parcels per pipe and 10 964 in total. Durations range from 509 to 1 736 s, and the maximum resident peak reaches 568.2 Mio.

Pressure triplets compare 300 to 150 s, 150 to 75 s, then 75 to 37.5 s, at 24-hour cycles. Inventory quadruplets are given in order of four decreasing steps. Fixed nodes remain within the decisive maximum.

| Nomination | Storage | Maximum over all nodes (Pa) | Root-mean-square deviation excluding fixed nodes (Pa) | Final storage minus initial storage (kg) |
|---|---|---|---|---|
| 2476 | Isothermal | 15.69 / 24.75 / 8.04 | 0.899 / 0.450 / 0.133 | −2.50 / 2.17 / 3.33 / 3.72 |
| 2476 | Relaxation | 383.85 / 320.28 / 69.38 | 1.053 / 0.331 / 0.152 | −1 161.26 / −1 154.37 / −1 152.44 / −1 151.71 |
| 1590 | Isothermal | 53.69 / 10.92 / 42.01 | 1.641 / 0.401 / 0.130 | −4.65 / −25.22 / −27.76 / −28.29 |
| 1590 | Relaxation | 38.24 / 29.41 / 32.16 | 1.387 / 0.401 / 0.237 | −1 322.32 / −1 330.98 / −1 331.60 / −1 330.77 |

Only 2476 with relaxation satisfies both required decreases. On the last isothermal pair of 1590, the maximum drops from 42.01 to 3.74 Pa when fixed nodes are excluded. Node `innode_3133` determines the inclusive maximum. The difference between the two storage laws at 37.5 s remains at −1 155.43 kg for 2476 and −1 302.48 kg for 1590 at day end.

## Archive from 25 December, two grids

The [replay report](archive25.json) originates from **eight complete previous traces**. Its executable is identified by SHA-256, without proof of the exact Git revision. These traces are never combined with the engine outputs from December 26. Times are exploratory, recorded with three threads. Minima occur at the end of time steps, with the sign of the inventory minus the initial inventory.

| Nomination | Max step (s) | Law | Accepted steps | Minimum (kg) | End at 24 h (kg) | Time (s) | Peak (Mio) |
|---|---:|---|---:|---:|---:|---:|---:|
| 2476 | 300 | Isothermal | 324 | −164 882.73 | −2.50 | 303.9 | 367.5 |
| 2476 | 300 | Relaxation | 316 | −164 066.45 | −1 161.26 | 295.4 | 385.2 |
| 2476 | 150 | Isothermal | 609 | −164 884.43 | +2.17 | 385.3 | 369.5 |
| 2476 | 150 | Relaxation | 613 | −164 068.91 | −1 154.37 | 373.9 | 386.2 |
| 1590 | 300 | Isothermal | 325 | −165 497.57 | −4.65 | 299.7 | 366.2 |
| 1590 | 300 | Relaxation | 319 | −164 691.71 | −1 322.32 | 292.0 | 385.1 |
| 1590 | 150 | Isothermal | 601 | −165 494.29 | −25.22 | 394.5 | 370.9 |
| 1590 | 150 | Relaxation | 607 | −164 689.49 | −1 330.98 | 387.1 | 388.6 |

The eight days reach 86 400 s. No pressure or flow output is reported. The maximum defect reconstructed over all steps amounts to 1.29 × 10⁻⁸ kg. The inventory variation follows the net integral of boundary exchanges. The target for restitution below 1 kg fails already in the isothermal case at 300 s.

For trace 2476 at 300 s, the minima **at round hours** of −164 439.35 and −163 620.29 kg reproduce composition56. The two minima observed at the end of steps occur earlier, at 38 100 and 38 037.04 s. Thus, the observation cadence alters the value of the trough.

### Pressures at 24-hour round times

| Nomination | Comparison | Mean quadratic deviation (Pa) | Maximum over all nodes (Pa) | Maximum outside fixed nodes (Pa) |
|---|---|---:|---:|---:|
| 2476 | Laws at 300 s | 111.81 | 615.06 | 615.06 |
| 2476 | Laws at 150 s | 111.85 | 600.38 | 600.38 |
| 2476 | Isothermal, 300 / 150 s | 0.90 | 15.69 | 15.69 |
| 2476 | Relaxation, 300 / 150 s | 4.07 | **383.85** | 14.93 |
| 1590 | Laws at 300 s | 109.72 | 588.52 | 588.52 |
| 1590 | Laws at 150 s | 109.71 | 587.83 | 587.83 |
| 1590 | Isothermal, 300 / 150 s | 1.71 | 53.69 | 31.07 |
| 1590 | Relaxation, 300 / 150 s | 1.41 | 38.24 | 38.24 |

On trace 2476 during relaxation, `innode_3133` maintains a pressure of 5 484 535 Pa at 300 s and 5 484 919 Pa at 150 s between 20 h and 24 h. Pressures are also fixed from 4 h to 11 h. This diagnosis applies the definition of composition56, accurate to within 0.001 Pa between adjacent hours. The hourly trace provides neither the exact instant nor the cause of a closure. The maximum over **100 728 values**, including fixed nodes, remains the primary criterion. Two grids show no convergence trend.

### Why trace 1590 does not exactly recover composition56

Two Newton iterations correspond to the same control settings. Between their steady-state states, the maximum pressure deviation is 1.38 × 10⁻⁵ Pa, and the maximum flow rate deviation is 5.69 × 10⁻¹⁴ kg/s. Nevertheless, the initial linepack composition56 exceeds that of the 25 case by 769.441 kg. The [volume-based calculation XML and mesh densities](amorce.py) recovers this mass difference to within 2 × 10⁻⁹ kg. The pipes with zero flow `pipe_2146` and `pipe_2147` contribute +565.845 kg and +203.704 kg before the contributions from other elements. The [local detail](amorce1590.json) identifies the deviation without establishing its numerical origin. This calculation compares steady-state mass differences. It does not replace the integration of half-cells in the transient balance.

Each comparison of laws or time steps requires identical initial conditions, including density values. For case 1590, the controller does not compare end-of-day values to composition56 values. For case 2476, the initial guess and initial inventories coincide.

## Checks and limits

The [Python check](controler.py) reads the XML files and SI fields using functions from [sectors54](../secteurs54/verifier.py). It initially verifies 23,284 nodes, then recalculates nodal bounds at the 24-hour mark and at each time step (1, 80, 86, 91, and 110) for the five observed regulators. For other flow rates and intermediate pressures, it relies on the observer Rust's counters and lists of deviations. The measurement tolerances of the benchmark remain at 1 Pa and 10⁻⁸ kg/s. The balance is recalculated at each time step from the inventory, its initial value, and the accumulated net mass. The check requires an absolute error of at most 10⁻⁷ kg, coverage over 24 hours, and limits at each end of a time step. The longest unobserved duration is recorded. A deviation between time step ends remains possible.

The report separates historical criteria of [recovery and duration](../isolement55/controler.py) at 300 s from [temporal comparison](../pas55/critere.txt). Thresholds of 1 kg and 300 s are also displayed as indicative values at final time steps. The trend requires at least three complete grids and a strict decrease in the maximum node-wise value and the mean deviation outside fixed nodes. A broken, missing, or rejected day validates no pair. The archives do not contain the number of parcels actually reached. The new launcher measures this at each time step. Neither format provides the inventory adjusted to common temperature.

This involves a comparison of models and internal numerical control. Field accuracy, thermal exchange validity, and industrial parity remain open issues.

## Reproduce both campaigns.

Use two disposable copies of the backend with this validation folder, one at revision `267145707c10ac1e298268951f7de9a67536036b`, the other at revision `9293b12c58679ed3f3aa4d0b2daa658468002e2d`. In each copy, provision a separate results directory for each binary. Apply the [instrumentation correction](relaxation.patch) to this copy, without modifying the original example.

```bash
d=docs/science/validation/transient/c05/relaxation57
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/relaxation57.rs" "$e/echelle40.rs" < "$d/relaxation.patch"
python3 -B "$d/test_relaxation.py"
```

In Docker, use the [CPU budget](../../../../../testing/cpu-budget.md) and mount backend sources under `/app/back`, documentation under `/app/docs`, scripts under `/app/scripts`, the complete corpus read-only under `/archive`, a new output directory under `/out`, and a temporary, writable `dat` directory under `/app/back/dat`. Never write to the archive. If the controlled start exists already, also mount the corpus read-only under `/app/back/dat`, prepared inputs under `/out/isole`, then skip preparation.

```bash
cd /app/back
export OMP_NUM_THREADS=1 RAYON_NUM_THREADS=2 CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 GAZFLOW_MAX_THREADS=2
d=/app/docs/science/validation/transient/c05
b="$PWD/target/release/examples/relaxation57"
cargo build --locked --release -p gazflow-io --example relaxation57
sha256sum "$b"

# Préparation dans le dat temporaire vide uniquement
mkdir dat/Nominations-4197-v1-20220119 /out/isole
for f in GasLib-4197.net GasLib-4197.cs GasLib-4197-v1-20211129.cdf; do
  ln -s "/archive/$f" "dat/$f"
done
STOCKAGE=isothermal python3 -B "$d/secteurs54/preparer.py" /archive dat/Nominations-4197-v1-20220119 /out/cas "$b"
python3 -B "$d/isolement55/isoler.py" /out/cas /out/isole

# Première paire, puis extension en conservant les résultats et les refus
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/jours --code 2476 --grids 1
python3 -B "$d/relaxation57/rejouer.py" "$b" /archive /out/isole /out/jours
python3 -B "$d/relaxation57/controler.py" /archive /out/isole /out/jours > /out/resultats.json
```

The [launcher](rejouer.py) checks the fingerprints of the XML files, the initial guess, the program, and the commands. In case of discrepancy on the ramp-up phase, keep the initial guess separate. Only the nomination with a matching fingerprint can be replayed with `--code`. A new run on a different initial guess must identify its own start. A restart with the same binary resumes the missing days from their initial state. The controller returns 1 and prints the report if a criterion fails or remains unevaluated. For a partial selection, use the same options `--code` and `--grids` as for the launch.

Historical re-reading requires the original traces and the option `--archive-25 --grids 2`. The diagnostic `python3 -B amorce.py /archive /depart56 /depart25` uses the steady-state `i1590-res.json` of composition 56 and the trace `j1590-300-isothermal.json` of 25 together with their controls and initial guesses. GasLib data and raw traces are not versioned. The executable of 25 has the fingerprint `5d2ee37724a91846c5b3a1c6142a3fc8d585597a60a5845da04d06655c347ef9`. That of the reference engine of 26, compiled in release, has the fingerprint `c8aa27c876ed19e628a592f940eae20a4da0aa5343885c3d5b78010d52504c60`.

Both controls must apply to the same inputs. For the second engine, reuse the initial guesses from the first campaign and replace `/out/jours` with `/out/corrige`. Keep both reports even if the return code is 1. Then launch the [comparator](comparer.py) on the two complete directories. A zero return code from the comparator indicates that the pairs are comparable. The threshold verdicts are listed separately in each engine's report.

```bash
python3 -B "$d/relaxation57/comparer.py" /archive /out/isole /out/jours /out/corrige > /out/comparaison.json
```

### Separate diagnosis of the first step and C4 rejections

At 300 s on `9293b12c`, the [startup check](../../../../model/ruptures57.md) triggers an Euler restart in all four cases. The schedule has no declared jump at zero. The initial relative continuity residual is 3.92897 × 10⁻¹³ on 2476 and 3.93885 × 10⁻¹³ on 1590. The continuity tolerance for the day is 10⁻¹⁴. The group-level check detects a boundary imbalance at this precision. Both laws accept 300 s on the first step. The reference initially accepts 75 and 37.5 s on 2476, then 150 and 150 s on 1590, in isothermal and relaxation order. A change in the numerical trajectory therefore needs to be distinguished from a change in the forcing. The effects of the individual fixes remain combined in the version comparison.

In a third disposable copy of the corrected engine, prepare the same example and apply the [temporary diagnosis](diagnostic.patch) before compilation. The first mode stops at the first accepted step. Its outputs are reserved for diagnosis and must never be placed in the daily directories. The second mode records the attempts from the [C4 sentinel](../../b13/README.md#switching-checks-on-26-december-2026).

```bash
cd /app/back
d=/app/docs/science/validation/transient/c05
f=crates/gazflow-core/src/transient/step_control.rs
patch --fuzz=0 "$f" < "$d/relaxation57/diagnostic.patch"
cargo build --locked --release -p gazflow-io --example relaxation57
for n in 2476 1590
do
  for law in isothermal thermal_relaxation
  do
    FIRST_STEP_ONLY=1 STOCKAGE="$law" PAS_MAX=300 target/release/examples/relaxation57 \
      --nomination "nomination_hot_$n.scn" "/out/isole/i$n.json" "/out/isole/i$n-seed.json" \
      "/tmp/diag-$n-$law.json" - jour-strict "$d/isolement55/${n}act.json"
  done
done
TRACE_C4=1 cargo test --locked --release -p gazflow-core --test transient_station \
  b13_estimators_c4_station -- --ignored --nocapture --test-threads=1
```
