# GasLib-4197 in relaxation, nomination 1590

**Result of December 27, 2026.** On this benchmark, the maximum hourly deviations between 75 and 37.5 s decrease to **3.561 Pa** with composition classes of width 0.001. Both days meet the limits and the balance. The [full analysis](resultats.json) covers the 100,728 pressure values from each comparison. Sensitivity to parcel grouping remains above 5 Pa.

| Width | Maximum deviation (Pa) | Maximum at 19 h (Pa) | Duration 75 / 37.5 s (s) | Maximum parcels per pipe | Peak memory (Mio) |
|---|---:|---:|---|---|---|
| 0.01 | 20.545 | 20.545 | 558 / 878 | 238 / 274 | 391 / 407 |
| 0.001 | 3.561 | 1.290 | 730 / 1 124 | 978 / 1 569 | 451 / 475 |
| 0.0001 | 3.397 | 1.203 | 2 842 / 3 632 | 2 900 / 3 622 | 901 / 993 |

The three lines use the molar masses of sources and the fusion restart on molar inventories. The two finest lines reach their maximum at node 2099 at midnight. With a fixed time step, changing the width from 0.001 to 0.0001 results in a maximum deviation of **10.656 Pa at 75 s** and **10.866 Pa at 37.5 s**, at 14 h on output 704. The additional 77 minutes of computation on the fine pair yield a gain of 0.164 Pa on the temporal indicator. The width of 0.001 is retained as the compromise for this time step comparison. No global adjustment of GazFlow is required for this reason.

The six corrected days satisfy pressure, flow, and mass conservation controls. The recalculated maximum mass imbalance remains below 2.04 × 10⁻⁸ kg. The physical variation of the inventory ranges from −1,331.571 to −1,330.767 kg, under fixed setpoints. This is a separate study from the [automatic restitution](../../../planning/stock59/README.md).

## Diagnostic plan

The [global time step comparison](../convergence58/README.md) leaves a deviation of 20.731 Pa on the last pair, at 19 h at node `innode_1758`. The [temporal selection](../../../../model/fenetre59.md) relies solely on days at 150 and 75 s, with a fixed threshold of 5 Pa. The windows from 0 to 2 h, 17 to 19 h, and 23 to 24 h cover five hours. The setpoints remain those of the reference case with fixed controls, including the final ramp. No inventory correction is requested here.

The day test compares 75 and 37.5 s outside windows, 18.75 and 9.375 s inside. The maximum spans the 100,728 node-hour pairs. The complementary check starts from the same state at 17 h and integrates three hours with four uniform bounds. Local time is reset, daily mass accumulations are preserved. The new call resets the time step controller and the Newton history. The deviation from continuous calculation at 75 s is published separately.

## Results and history control

The day at 75 s exactly reproduces the archived 100,728 hourly values. At 19 h, a deviation of 20.731 Pa at node 1758 is also measured on output 704. At the inlet of pipe 2239, it has already reached 19.181 Pa. Thus, it cannot be attributed solely to the pressure drop in this pipe. The restart at 17 h itself alters the solution, even with an identical time step ceiling.

| Maximum deviation over the 4,197 nodes, in Pa | 18 h | 19 h | 20 h |
|---|---:|---:|---:|
| Day at 75 s and restart at 75 s | 7.775 | 0.928 | 0.774 |
| Restarts at 75 s and 37.5 s | 9.718 | 1.126 | 0.725 |
| Restarts at 37.5 s and 18.75 s | 2.968 | 1.208 | 1.320 |
| Restarts at 18.75 s and 9.375 s | 1.481 | 2.425 | 1.420 |

At the outlet of the pipe, the last two restarts yield 4 665 320.749 and 4 665 320.754 Pa at 19 h. The maximum of 2.425 Pa occurs then at node 246. The differences do not decrease at all hours. A limited check at outlet 704 or at a restart state identical to a previous one would mask sensitivity to the prior history.

For the two days refined over five hours, 22 hourly maxima remain below 2.5 Pa. At 19 h, the maximum falls from 20.731 to **15.789 Pa** at exit 704. At midnight it rises from 3.441 to **11.306 Pa** at node 2096. The 5 Pa target is therefore missed a second time. The 1 899 and 3 767 accepted steps took 916 and 1 790 s on the shared machine. Failure of the convergence check is distinct from solver rejection.

For the second pair of days, the [selector](indicateurs.py) retains the initial windows and reports each deviation above the threshold over the six preceding hourly intervals. This depth is a trial choice set after the first pair. It does not represent a measured transit time. The merged intervals span from 0 to 2 h and from 12 to 24 h. The exit times, thresholds, and ceilings remain unchanged. This extension requires two new simulations from the beginning.

This pair yields **15.717 Pa at 19 h and 11.965 Pa at midnight**. The cost increases to 1 266 and 2 683 s for 3 180 and 6 352 steps, which are not accepted. The six-hour extension therefore does not justify this additional cost given the threshold of 5 Pa. A final benchmark applies the same fine limits from the outset and during the 24 h. The step can be reduced by rejections, mode changes, and imposed dates. The qualifier "uniform" refers exclusively to the limit.

The uniform limits of 18.75 and 9.375 result in 1.476 Pa at 18 h, 1.662 Pa at 19 h, and 1.055 Pa at 20 h. The maximum of **12.530 Pa** occurs at midnight at node 2096. The other 23 hours are below 3 Pa. The two simulations respectively require 4 621 and 9 223 steps, which are not accepted in 1 727 and 3 775 s. Thus, the sole time refinement does not allow concluding to 5 Pa throughout the day.

## Pipe-based transport and sensitivity

During the paired run over fourteen hours, at 19 h, the signed differences in pressure drop upstream and downstream of the branch are very different. As we traverse the pipes 2244, 2243, 2235, 2241, 2240 and 2239, the pressure difference between the two grids passes through the following values.

| Node | 2100 | 2099 | Output 705 | 2098 | 2096 | 2095 | Output 704 |
|---|---:|---:|---:|---:|---:|---:|---:|
| Deviation in Pa | −0.032 | 1.760 | 7.108 | 12.056 | 13.444 | 14.520 | 15.717 |

A single parcel occupies pipe 2239 in both runs at 19 h. The mole fractions in slot 2 are 0.228512 and 0.226673. The merging rule uses bins of width 0.01 and can homogenize two batches before they physically exit. Mass conservation alone cannot rule out a shift in arrival time.

To evaluate this hypothesis, a test with unchanged hydraulic grid uses width classes of 0.0001. The resource ceiling increases from 1,024 to 8,192 parcels per pipe for this test only. This ceiling causes a rejection when space is insufficient. It does not trigger fusion. The benchmark checks the capacity of each series at each step and maintains the same physical and numerical thresholds.

In the first test's engine, the sum of the calculated molar fractions during a fusion exceeds the tolerance of 10⁻¹². The last accepted step reaches 28,527.396 s at 75 s (`pipe_409`) and 23,428.125 s at 37.5 s (`pipe_853`). These halts are preserved as counterexamples. The [new fusion calculation](../../../../model/sensibilite59.md) then re-evaluates the mixture based on molar quantities. The user-provided data maintains the same inlet conditions.

A second factor concerns the [molar masses of sources](../../../../model/sensibilite59.md) in the composition correction criterion. The last series crosses the two widths and the two steps 75 and 37.5 after this correction, with hourly observations of parcels in the branch. The historical series retains the old criterion and the original fusion. Both solvers use the same setpoints, initial composition, schedule, and tolerances. The intermediate width of 0.001, with the same capacity of 8 192, has been added to evaluate the cost after the first final run at 75 s. This is an exploratory comparison.

The [test sequence](../pilotage60/README.md) measures the effect of fine classes limited to the sensitive branch and separately checks the inventory.

## Reproduce

The [manifest](lanceurs.json) identifies the four executables. The initial pilot starts from `6854413b` with the current window controller under development and the Newton reference policy. The six corrected days use the calculation logic of `64e4b77b`. The intermediate option was added to the launcher after compilation of the other two widths. The commands below reconstruct the two scientific variants from published sources. The binary fingerprints depend on compilation.

The logs contain 46 LU sparse pivot failures, three of which occur for the six corrected days. The two fusion rejections of the pilot are distinct simulation failures. A zero exit code from the launcher does not alone establish 24-hour coverage.

Prepare the two instrumented examples in a disposable copy as for [convergence58](../convergence58/README.md#reproduce). From the root, add the sensor for pipe 2239 and the restart at 17 h.

```bash
d=docs/science/validation/transient/c05
e=back/crates/gazflow-io/examples
patch --fuzz=0 --output="$e/fenetre59.rs" "$e/convergence58.rs" < "$d/fenetre59/fenetre.patch"
patch --fuzz=0 --output="$e/classes59.rs" "$e/fenetre59.rs" < "$d/fenetre59/classes.patch"
patch --fuzz=0 --output="$e/sources59.rs" "$e/fenetre59.rs" < "$d/fenetre59/sources.patch"
```

In the backend container, mount the corpus under `/app/back/dat`, the initial guess and control files under `/evidence/reference/s2/inputs`. The archive of the work package 58 reference case must contain the two days under `stock/temoins`. The fingerprints of these days are checked before use. Respect the [CPU budget](../../../../../testing/cpu-budget.md).

```bash
set -eu
cd /app/back
d=/app/docs/science/validation/transient/c05
out=/evidence
in=$out/reference/s2/inputs
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2
export RUSTFLAGS="-C target-cpu=native"
cargo build --locked --release -p gazflow-io --example sources59
cp target/release/examples/sources59 "$out/sources59"
# Les exemples historiques reprennent la sensibilité et les fusions de 6854413b.
# Dans la copie jetable uniquement, restaurer les fichiers avant compilation.
for f in transient/quality/prediction.rs transient/study/coupling.rs quality/batches.rs
do
  src=crates/gazflow-core/src/$f
  git show "6854413b:back/$src" > /tmp/ancien59.rs
  cp /tmp/ancien59.rs "$src"
done
cargo build --locked --release -p gazflow-io --example fenetre59 --example classes59
b=target/release/examples/fenetre59
python3 -B "$d/fenetre59/indicateurs.py" /archive/traces-gazflow-5a9a71d8.tar.gz "$out"
rejouer1590() {
  STOCKAGE=thermal_relaxation PAS_MAX=$1 "$b" --nomination nomination_hot_1590.scn \
    "$in/i1590.json" "$in/i1590-seed.json" "$out/$2.json" - jour-strict "$d/isolement55/1590act.json"
}
SAUVEGARDE=$out/etat17.json rejouer1590 75 jour75
for h in 75 37.5 18.75 9.375
do
  REPRISE=$out/etat17.json rejouer1590 "$h" "tranche$h"
done
INDICATEURS=$out/ind_jour.json PAS_LOCAL=18.75 rejouer1590 75 local75
INDICATEURS=$out/ind_jour.json PAS_LOCAL=9.375 rejouer1590 37.5 local37.5
python3 -B "$d/fenetre59/indicateurs.py" /archive/traces-gazflow-5a9a71d8.tar.gz "$out" --memoire
INDICATEURS=$out/ind_memoire.json PAS_LOCAL=18.75 rejouer1590 75 memoire75
INDICATEURS=$out/ind_memoire.json PAS_LOCAL=9.375 rejouer1590 37.5 memoire37.5
rejouer1590 18.75 uniforme18.75
rejouer1590 9.375 uniforme9.375
b=target/release/examples/classes59
rejouer1590 75 classes75
rejouer1590 37.5 classes37.5
b=$out/sources59
for h in 75 37.5
do
  CLASSES=temoin rejouer1590 "$h" "temoin$h"
  CLASSES=intermediaire rejouer1590 "$h" "milieu$h"
  CLASSES=fines rejouer1590 "$h" "fines$h"
done
python3 -B "$d/fenetre59/relecture59.py" dat "$out" > "$out/rapport.json"
```

The [replay](relecture59.py) separately checks pairs over five hours, fourteen hours, and the full day, followed by class comparisons. The seven verdicts are recorded in `under_5_pa`. An incomplete historical pair has the value `null`, with rejection stored in `runs`. The exit code is zero if the last comparison meets the threshold and all boundary and balance checks pass. The timing measurements cover integration and instrumentation, excluding the steady-state start and final write. These are discretization comparisons performed on a day built from GasLib. Synchronized field measurements are missing to estimate physical error on this network.
