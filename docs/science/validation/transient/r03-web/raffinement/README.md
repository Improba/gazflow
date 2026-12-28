# R03 · Closure diffusion and mesh selection

**The six tests at 160, 176, and 256 cells pass the hydraulic online controls. The six physical decisions remain rejections due to insufficient downstream pressure.** The acceptance thresholds remain unchanged. This other mesh series is exploratory.

The [initial test](../reproduction.md) fails on two distinct controls. The pressure defect at 8 s increases after closure. The refinement defect at 6 s already exists before command, even with the valve fully open.

## Why the first test fails

The [box scheme](../../../../../../back/crates/gazflow-core/src/transient/pipe.rs) requires an implicit time step greater than half the length of a cell. For 64 cells, this limit is 0.03125 s. The implicit weight [TR-BDF2](../../../../../../back/crates/gazflow-core/src/transient/integrator.rs) is 1 − 1/√2. The imposed time step must therefore exceed 0.106694 s. A time step of 0.0625 s at unchanged mesh would violate this constraint, even if the user-specified minimum is reduced.

At closure, the [controller](../../../../../../back/crates/gazflow-core/src/transient/step_control.rs) reverts to implicit Euler and remains in this mode during detection of a steep front. At 64 cells, the eleven steps after 6.75 s follow this regime until 8 s. Physically, closure cannot reach the downstream end before 10.75 s. The upstream slope discontinuity at 4 s, however, reaches the downstream end at 8 s. Numerical diffusion from the reactivation scheme also affects this ramp.

To isolate this effect, the [linear calculation](linear.py) neglects friction and unfolds the forward and return paths over a line of length 2L. The transported quantity is the characteristic pressure drop, in Pa. At the inlet, it equals twice the imposed drop minus the return magnitude before closure, then the return magnitude after closure. The downstream pressure equals the initial pressure minus the value at the midpoint of this line. Each step solves the box scheme recursively with the return condition. The accepted dates and command originate from the 64-cell trajectory.

| Computation | Deviation at 6 s (Pa) | Deviation at 8 s (Pa) |
|---|---:|---:|
| Linear scheme, eleven Euler steps | −4.830 | −18.923 |
| Same calculation, one Euler step | −4.830 | −5.386 |

With eleven steps, the maximum deviation between the linear calculation and the engine remains below 0.17 Pa throughout the entire trajectory. This experiment explains the order of magnitude of the defect at 8 s. It neither proves the safety of a shortened restart for the internal front nor demonstrates a correction of the defect at 6 s. The engine retains its restart logic.

## Product comparison

The [reader](verifier.py) installs the synthetic network of the [navigator pilot](../../../../../../scripts/test-r03-hydraulic.cjs) into a temporary directory in local catalog format. The name `GasLib-3` is used solely for this loading. The imposed network fingerprint is that of the guided campaign. The input files of the product are generated from the [contract R03](../contract.json). The two thresholds, the ramp, the study boundary, the three steps, the minimum step at half the maximum, the cadence, and the calculation options remain identical.

The [initial comparator](../check.py) checks each state against characteristics and acoustics, balances, hooks, and reports on common dates. The series differ only in the maximum mesh length. Identical simulations are replayed once. The lot-based test does not re-evaluate the navigator, the flow, or the CSV files.

| Cells | Time step (s) | Euler restarts after closure | Maximum deviation with closure (Pa) | Deviation against common dates (Pa) | Ratio of this latter deviation |
|---:|---:|---:|---:|---:|---:|
| 64 | 0.125 | 11 | 18.9064 | 4.8287 | |
| 128 | 0.0625 | 14 | 11.3169 | 3.0807 | 0.6380 |
| 256 | 0.03125 | 14 | 5.7052 | 1.9559 | 0.6349 |
| 160 | 0.125 | 4 | 11.7725 | 6.0429 | |
| 176 | 0.0625 | 9 | 9.0589 | 3.5519 | 0.5878 |
| 256 | 0.03125 | 14 | 5.7052 | 1.9559 | 0.5507 |

The deviations are calculated against characteristics including friction. Common dates, every 0.5 s up to 6.5 s, precede closure. Their maximum is also the maximum of the entire trajectory for the open valve. The two series close at 6.75 s, 6.6875 s, and 6.65625 s respectively according to the step size. There is no closure on the second threshold. The [ratio](comparaison.json) also preserves the flow rate, inventory, balance, and negative pressure margin deviations from each test.

**Scope of the result.** The mesh selection is based on exploratory acoustic tests. Increasing the number of cells reduces the number of Euler restarts for a given time step. The maximum occurs at 8 under 12.5 Pa. However, the error at common time instances increases on the first two meshes, which facilitates relative decay. The fine mesh remains unchanged. The Courant number evolves from 5 to 2.75 and then to 2, instead of remaining at 2. Thus, one cannot deduce a convergence order or a general improvement of the scheme.

A control with 192 cells instead of 176 improves accuracy, achieving a first pressure ratio of 0.599821 against a ceiling of 0.6. The rejection of the original meshes remains. No closure wave, branched network, or daily cycle is qualified here.

## Replay

Use Python 3.10 or later and the server binary with the [local command](../../../../../../back/crates/gazflow-server/src/main.rs). From the root of the validation container, after checking the [CPU budget](../../../../../testing/cpu-budget.md), define `GAZFLOW_BIN` with the binary path. Complete inputs and outputs are not versioned. The reader creates their own temporary catalog. It executes twelve distinct trajectories for the three series.

```sh
set -eu
D=docs/science/validation/transient/r03-web/raffinement
out=$(mktemp)
python3 -B "$D/verifier.py" "$GAZFLOW_BIN" > "$out"
cmp "$D/comparaison.json" "$out"
python3 -B -m unittest discover -s "$D" -v
```

The report includes the binary fingerprint. The byte-by-byte comparison assumes the same executable and the same numerical environment. Autonomous tests verify the recorded report, mesh variations, and simplified acoustic calculations.
