# Flow reversal and wave reflection at a bifurcation

[Protocol defined before the runs](protocole.en.md) · [Rust test](../../../../../back/crates/gazflow-core/tests/transient_independant66.rs) · [Analytical solution and verdict](controle.py) · [Air measurements and search for synchronized series](laboratoire.md)

**Covering front propagation reduces the step count from 336 to 306** while preserving the same maximum errors across the six probes. Restricting fine steps to control changes gives a pressure error of 251.28 Pa at the pipe ends, versus 71.88 Pa on the fine grid. In both cases the total linepack error stays below 10⁻⁷ kg.

Source pressure starts changing at 2 s. The two closed-end branches receive 36% and 64% of the flow respectively, then reflect the pressure wave. The analytical solution predicts flow reversal at the junction at 11 s and a return to initial pressure at the ends at 19 s. Both ramps have an exact width of 1.6 s between 10% and 90% of their change.

## Combinations of cell length and time step

Maximum absolute errors relative to the analytical solution are recorded at the 84 common times. Flow is sampled at the downstream end of the trunk. Pressure errors at the two closed ends agree to the precision shown. The last column gives the maximum linepack error in kg over all step ends.

| Cell (m) | Time step (ms) | Junction (Pa) | Ends (Pa) | Flow rate (kg/s) | Inventory (kg) |
|---:|---:|---:|---:|---:|---:|
| 50 | 250 | 60.40 | 184.39 | 0.11860 | 3.93 × 10⁻⁹ |
| 25 | 250 | 77.94 | 249.09 | 0.15303 | 3.89 × 10⁻⁹ |
| 25 | 125 | 38.64 | 114.03 | 0.07588 | 4.42 × 10⁻⁹ |
| 12.5 | 250 | 81.87 | 244.11 | 0.16076 | 3.90 × 10⁻⁹ |
| 12.5 | 125 | 47.89 | 148.37 | 0.09404 | 4.42 × 10⁻⁹ |
| 12.5 | 62.5 | 24.65 | 71.88 | 0.04840 | 4.67 × 10⁻⁹ |

The TR-BDF2 step floor is 213.39 ms at 50 m and 106.69 ms at 25 m. The solver therefore rejects both steps below 250 ms at 50 m and the 62.5 ms step at 25 m as early as the first interval from 0 to 2 s.

All six errors decrease each time both step size and cell length are halved. At 12.5 m, time refinement alone also reduces errors. At a fixed step of 125 ms, however, spatial refinement alone increases the branch-end pressure error from 114.03 to 148.37 Pa. In this case, a good mass balance alone cannot establish which grid to use for the front.

On the finest grid, trunk flow crosses zero during the step from 11 to 11.0625 s. Interpolation gives 11.000068 s. Maximum flow errors at the two branch inlets are 0.01742 and 0.03098 kg/s respectively. Across the six probes and both fronts, interpolated phase bias never exceeds 0.555 ms. The minimum width is 1.57716 s at the ends. Each of the 36 crossings has a unique interval containing the analytical time. The interval width of 62.5 ms remains much larger than the interpolated bias.

## Refinement windows

The [windows based on travel times](arrivees.en.md) were defined after the test that limited refinement to control changes. Every row uses 12.5 m cells. Cost is expressed in accepted steps and implicit stages. Maxima cover the six probes at all step ends and are normalized by the amplitude of each signal.

| Fine-step coverage | Steps | Stages | Maximum error | Overshoot | Maximum absolute phase bias (ms) | Maximum width difference (ms) |
|---|---:|---:|---:|---:|---:|---:|
| Control changes | 204 | 408 | 12.564 % | 10.028 % | 20.794 | 89.434 |
| Wave arrivals | 288 | 576 | 5.980 % | 4.623 % | 6.587 | 25.302 |
| Propagation | 306 | 612 | 3.594 % | 2.997 % | 0.554 | 22.837 |
| Uniform | 336 | 672 | 3.594 % | 2.997 % | 0.554 | 22.837 |

* **Control changes.** The 62.5 ms cap expires at 10 s. The subsequent calculation at 250 ms exceeds the 5 % error threshold at all six probes. Overshoot beyond the physical extrema also exceeds 5 % at both ends. Phase and width criteria still pass.
* **Wave arrivals.** Both branches still miss the 5% target, with a maximum error of 119.61 Pa relative to an amplitude of 2 000 Pa. At 90% of both fronts at both ends, the intervals miss the analytical crossing time, accounting for four of 36 cases. On the rising front, the exact crossing at 15.8 s precedes the observed step from 15.8125 to 15.875 s.
* **Propagation.** Including the 1.5 s of travel between windows adds 18 steps. All six probes then meet the criteria, with 8.93 % fewer stages than the uniformly fine run. This saving in stage count does not predict run time.

An additional check compares each trajectory with the fine grid at common times without interpolation. Maximum pressure differences are 221.68 Pa for control changes, 97.11 Pa for wave arrivals and 2.42 Pa for propagation. The last difference occurs at 20.5 s, after returning to a 250 ms step. Identical maximum errors relative to the analytical solution can therefore occur on different trajectories.

Across the nine trajectories without a valve, the maximum linepack difference from the analytical solution is 8.38 × 10⁻⁸ kg. The maxima for the per-step balance defect and the absolute value of the signed cumulative defect are 2.84 × 10⁻¹¹ kg and 1.36 × 10⁻⁹ kg respectively. The maximum defect at the bifurcation is at most 4.45 × 10⁻¹⁶ kg/s. These results assume constant wave speed, known travel times and a horizon ending before the wave returns to the node. Networks with friction, convection, thermal relaxation storage or active stations require separate assessment.

## Valve with delayed closure

The [additional valve test](fermeture.en.md) introduces a delayed action triggered by the computed pressure at the bifurcation. The threshold is reached at exactly 7.0625 s, so ideal closure occurs at 8.5625 s. The last column compares the isolated inventory with the inventory expected at this ideal time.

| Maximum step (ms) | Tolerance (ms) | Observed interval (s) | Closure (s) | Inventory deviation (kg) |
|---:|---:|---|---:|---:|
| 250 | 250 | 7 to 7.25 | 8.75 | −0.36816 |
| 125 | 125 | 7 to 7.125 | 8.625 | −0.12272 |
| 125 | 10 | 7.0625 to 7.125, unresolved | 8.625 | −0.12272 |

In the last case, the 62.5 ms interval contains the analytical time but remains wider than the tolerance. The controller correctly marks it unresolved. Each run triggers exactly once. The actual delay between trigger and action is always 1.5 s. Valve flow is negative at the end of the preceding step and zero after the action. Flow at the bifurcation reverses between 9 and 12 s.

At each actual closure time, the inventory error stays below 6.5 × 10⁻¹⁰ kg. Delayed threshold detection accounts for the difference from the ideal inventory. Drift after closure never exceeds 1.5 × 10⁻¹¹ kg. The restart step cap applies for one second at startup and again from closure. Each window covers 8 or 16 steps depending on the setting. The step size increases after each window. All three runs of 92, 184 and 185 steps respect the prescribed times and the maximum step ratio of two.

## Interpreting the checks

The [Rust test](../../../../../back/crates/gazflow-core/tests/transient_independant66.rs) starts each grid from its own steady-state calculation. It checks rejections caused by the step floor, step sequence, flow signs before and after reversal, and balances. The `RunBudget` status marks normal completion of each independent single-grid run. The [Python check](controle.py) reconstructs all six signals and the inventory without calling the engine. It reads absolute pressures in Pa, mass flows in kg/s and inventories in kg.

For each probe, `max_si` gives maxima over all step ends. The `common_si` maxima cover only the 84 times common to the grids. Relative differences and overshoots use the amplitude of each wave as their reference, for example 2,000 Pa at an end. The midpoint of the exact plateau separates the rise and reversal at 9 s at the bifurcation and 17 s at the ends. Within each window, the script records crossings in the expected direction at 10%, 50% and 90%. Each triplet gives the left bound, right bound and interpolated time in seconds. Missing or multiple crossings leave phase and width indeterminate. The `ambiguous` count flags such cases and `outside` counts unique intervals that miss the analytical crossing. These probes control no equipment.

The `V66` lines contain the controller's observations and mass discrepancies at the two reference times. The `valves` block of the report indicates whether the time step bounds contain the analytical time. Satisfying a numerical tolerance does not guarantee this.

## Calculation options

The first run without a valve used a relative Newton tolerance of 10⁻¹². At 25 m and 125 ms, Newton failure forced two steps down to 106.694 ms at 6.125 and 18.125 s. This trajectory is therefore excluded from the prescribed-grid comparison. Replay uses the Newton settings from [reference case B05](../../../../../back/crates/gazflow-core/tests/transient_wave_oracle.rs) with a relative tolerance of 10⁻⁸. The physical criteria remain those of the protocol. Set `GAZFLOW_Y66_STRICT=1` to restore the initial setting and reproduce the rejection. Newton tolerance and control timing tolerance are independent.

## Reproduction

Start from the repository root with the backend image already available. Use the [CPU quota launcher](../../../../testing/cpu-budget.md), followed by Python 3.10 or later with its standard library.

```sh
out=$(mktemp -d)
python3 -B scripts/cpu/budget.py --workers 1 -- env GAZFLOW_Y66=1 \
  cargo test --locked --profile validation -p gazflow-core \
  --test transient_independant66 -- --nocapture > "$out/sortie.log"
cd docs/science/validation/transient/independant66
python3 -B -m unittest -v test_controle
python3 -B laboratoire.py > "$out/laboratoire.json"
python3 -B controle.py "$out/sortie.log" > "$out/rapport.json"
```

All three Rust tests and seven Python tests pass. The last command returns **1** because two variants fail the error thresholds. The check prints the complete JSON report, then returns 0 if all criteria pass or 1 if any criterion fails. An incomplete or inconsistent trace raises an exception. The `failures` list covers diagonal convergence and the finest grid. The `window_failures` field distinguishes the three window variants. The `versus_fine` field gives their differences from the fine grid. The [laboratory observations](laboratoire.md) are independent of these calculations.
