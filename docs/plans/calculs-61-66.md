# Computation and validation, work packages 61 to 66

## Decisions and criteria set before testing

The reference is commit `3c6fa3e8`. Use the [work package 60 results](qualification-60.md)
and the raw daily runs to check for regressions. Use at most two CPUs
per container and four in total. Observe the [project quotas](../testing/cpu-budget.md).
Retain rejections, violations and unfavorable timings. The time targets
are separate for D14 (2 s), a day on GasLib-4197 (300 s) and the setpoint
search (3 600 s).

| Work package | Implementation | Check |
|---|---|---|
| 61 | Cap the time step at startup and after abrupt control changes. Compare the 75 and 37.5 s grids with respective caps of 18.75 and 9.375 s over the first 300 seconds. Keep the benchmark controls and thresholds. | Compare hourly pressures at all nodes and readings from the eight probes at common times without interpolation. Target less than 5 Pa for each set. Check phase, amplitude, balance and hours without observations. Also measure the abrupt 20 s thermal startup without changing the settings. |
| 62 | At 23 h, keep the state and controller for the 75 s tuning run in memory. Reuse them only for compatible probes and proposals. | Reproduce all eight trajectories and decisions. Require a confirmation run from scratch and a fine-step check from scratch. Measure the actual number of steps saved and the full runtime. |
| 63 | Profile the combined day for nomination 1590 again with thermal relaxation. Measure mixing, movement, inventory and Newton solves. Test indexed traversal on the same scenario. | Compare outputs and balances, excluding time and memory, before interpreting any gain. |
| 64 | Rank pipes in the steady state by the product of absolute mass flow and absolute pressure difference. Keep the top percentile and the feeds that reach those pipes in less than 24 h. | Choose the exploratory rule on 1590 and freeze it before testing on 2476. Prescribe no pipe identifiers. Compare against fine classes, separating the effects of class width and time step. |
| 65 | Compare serial execution with bounded parallelism on independent columns. Keep one summation order for balances and retain a reference path. | Check the actual number of workers and verify that states are identical. Keep parallel execution optional if the gain is uncertain. |
| 66 | Reserve nomination 2476 for transfer testing. Add a branching junction with an analytical solution and flow reversal, and revisit independent experimental data. | Publish counterexamples. Agreement between two discretizations provides no measure of error against an instrumented pipeline. |

Probe 1758 shows a difference of 51.033 Pa at 75 s between the grids
from work package 60, compared with an hourly maximum of 3.793 Pa across
the network. The 5 Pa threshold is an internal numerical comparison
criterion. Failing it does not imply a violation of physical limits.

## Additional test decided after the 1590 pair

With the a priori selection of 270 pipes and the quarter-step cap, the
difference at the probes still reaches 11.007 Pa at 18.75 s and 6.439 Pa
at 37.5 s. The hourly maximum is 3.384 Pa. Before examining the 2476
pair, add a test at one sixteenth of the time step over the first
300 seconds, giving 4.6875 and 2.34375 s for both nominations.
Retain the quarter-step cap for comparison with uniform fine classes.
Keep both time refinement results and the 5 Pa threshold.

The scheme’s minimum step rules out all four tests at one sixteenth
of the time step on the 2 km mesh. With the quarter-step cap on 2476,
the only hourly violation occurs at 2 h. Two supplementary experiments
therefore address the questions separately. For the first 300 seconds,
recompute the steady state with 500 m cells and compare steps at one
sixteenth of the original values on that same discretization. For full
days with 2 km cells, keep the same initial step of 9.375 s for 300 s,
then halve the global caps until 2 h. Comparing these days does not
validate the shared startup. The 2 h window was chosen after examining 2476.

Comparing the 2 km and 500 m experiments gives differences of up to
84.47 Pa at the probes for 2476. To isolate sensitivity to spatial
discretization, fix the time step at 9.375 s and keep the list of local
classes selected at 500 m. Compare cell lengths of 2 km, 1 km, 500 m,
250 m and 125 m over 300 s. Distinguish the steady state, absolute
pressure, excursion from the initial value and changes in component
operating modes. Keep all 4 197 nodes.

## Results

| Work package | Decision |
|---|---|
| 61 | [Step caps and startup](../science/validation/transient/c05/calcul66/README.md). The 2 km mesh precludes steps at one sixteenth of the original values. Over 300 s with 500 m cells, both nominations pass the time refinement check at every node. A common initial pressure in the pocket without storage makes spatial differences decrease across all five grids. The [read cursor for thermal projection](../science/model/demarrage61.md) preserves all ten trajectories and reduces mean runtime by 10.66% on the pinned CPU. |
| 62 | [Linepack controller](../science/validation/transient/c05/reprise62/README.md). All eight observations are reproduced. The session saves 5 630 steps. Wall-clock times for the two campaigns are 4 785 and 2 258 s, respectively. Only the second finishes within the hour. |
| 63 | [Transport profile](../science/model/transport63.md). Movement and mixing account for 83% of the time spent advancing parcels. The gain from indexed traversal varies between pairs. Historical traversal remains the default. |
| 64 | [A priori selection](../science/validation/transient/c05/calcul66/README.md#daily-runs-with-fixed-controls). Differences from fine classes remain below 5 Pa on 1590 and 2476 for the grid tested. |
| 65 | The two transport blocks produce the same trajectories and take 12.9% longer in the comparison run. Internal parallelism remains optional. On [D14](../science/validation/benchmarks/d14-full-networks/pool66/README.md), 42 trajectories match and no run finishes in under 2 s. |
| 66 | [Branching junction](../science/validation/transient/independant66/README.md). Windows covering propagation pass the checks with 8.93% fewer stages. Reanalysis of 24 experimental delays in air confirms the discrepancies at the small orifice. |

The [matrix](../science/validation/README.md#work-packages-61-to-66) defines the scope of each piece of evidence. Thresholds
remain unchanged. No GasLib-4197 daily run in this campaign meets the 300 s target.
