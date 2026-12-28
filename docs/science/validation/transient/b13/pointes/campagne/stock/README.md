# Restoring linepack to 24 h, GasLib-135

[Replay fixed grids in CLI](grilles.md) · [Adjust injections over seven days](pilotage/README.md) · [Extend to fourteen days](quinzaine.md)

The triangular modulation applies to `source_2`, `source_4`, `source_5`, and `source_6`. It starts at zero, reaches **+23,188916463 kg/s per source at 18 h**, and returns to zero at 24 h. The imposed maximum flow rate is 154.720357 kg/s at each of these sources. `source_3` remains at 131.531441 kg/s, and the free source `source_1` maintains a setpoint of 53 bar absolute. The reference case at +10% loses 2 619.046 t during the day. This modulation brings the inventory deviation down to **−10.366 kg at fixed 75 s**, confirmed with **−7.576 kg in adaptive mode at 900 s**. With the same profiles, continuous replay loses **345.528 t on day two** and **1 719.014 t in total after seven days**.

[Setpoint at 53 bar](../consigne.md) · [Protocol fixed before calculations](protocole.md) · [Search and replay program](stock.py)

## First day

| Computation | Accepted steps | Final inventory minus initial inventory (kg) | Deviation at minimum observed (t) | Signed balance (kg) | CLI time (s) |
|---|---:|---:|---:|---:|---:|
| Adaptive 1 800/15 s | 94 | +0.002 | −519.788 | −7.31 × 10⁻⁸ | 15.846 |
| Adaptive 900/15 s | 123 | −7.576 | −519.787 | −6.35 × 10⁻⁶ | 19.759 |
| Fixed at 150 s | 576 | −10.167 | −519.787 | +9.14 × 10⁻⁶ | 27.372 |
| Fixed 75 s | 1 152 | −10.366 | −519.787 | +2.69 × 10⁻⁵ | 46.969 |

The initial inventory is 157 584.924 t. The minimum is observed at 14 h on all four grids. The two fixed time steps maintain B13 refinement thresholds at the 24 common dates. At 75 s, the adaptive calculation at 1 800 s reaches an inventory deviation of 10.369 kg at 24 h, against a 10 kg threshold. The complementary check at 900 s maintains the same amplitude, tolerances, and profiles. Hourly maxima reach 3.104 kg, 5.184 Pa, and 0.000948 kg/s, below B13 thresholds. The minimum inventory differs by −0.508 kg from that at 75 s at the common dates per grid.

The 99 demands represent 71,595.194 t delivered on each of the computed days. The nodal recomposition recovers the imposed flows with an error better than 10⁻¹² kg/s across all four grids. The triangle adds 4,007.045 t to the imposed injections. By balance, `source_1` injects approximately 1,387.999 t less than in the reference case. The injection values at `source_1` accumulate the service and inventory variation, corrected for the solver residual and adjusted for imposed injections, without quadrature of published flows.

The minimal nodal pressure margin remains at +0.24844 bar at `source_3`. On the 75 s grid, the smallest flow margin among the 105 nodes with bounds is 2,025.84 kg/s. The free source injects between 114.071 and 131.600 kg/s, with a catalog upper bound of 2,180.556 kg/s. The 170 components satisfy their flow bounds at both ends. The internal extrema provided by the solver across the 141 pipes maintain at least 119.235 bar below the common ceiling of 200 bar and 1,991.217 kg/s against common flow bounds. The 29 stations remain in derivation mode, with zero fuel and no crossing of the limits signaled in this mode. These observations pertain to the published instants and points. Continuous extrema, active machines, and F2 costs remain outside this scenario.

## Terminal state and aftermath

After one hour under maintained initial conditions, the published pressures and flows are identical at each time step, and the inventory varies by less than 3 × 10⁻⁸ kg. This reference case provides an observation of the initial equilibrium. At 24 hours on the 75 s grid, the pressure at `sink_95` has decreased by 2.509 bar, and the flow at the downstream end of `pipe_140` has increased by 11.416 kg/s, representing the largest deviations in their respective fields. The global inventory is recovered to within 10.366 kg, and the hydraulic state has changed.

The replay continues at 1 800/15 preserves the first day's identical conditions. The imposed demands and injections resume at the same phase. On the second day, `source_1` injects 345.528 t less than on the first day, and the inventory decreases by the same amount. The smallest margin remains positive, +0.20093 bar, observed at `source_3` at 2 h 30 on the second day. Between 24 and 48 h, `sink_95` loses an additional 1.234 bar, and the flow rates at the ends vary by up to 1.573 kg/s. The signed balances remain below 0.028 g in absolute value for each of the two days. The results log provides the locations of the differences. The state comparison focuses on nodal pressures and terminal flow rates. It leaves open the terminal distribution cell by cell.

## Seven days without reinitialization

| Day | Daily inventory variation (t) | Cumulative inventory variation (t) | Daily minimum margin (bar) | Midnight margin (bar) | Midnight pressure deviation (bar) | Midnight flow deviation (kg/s) |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | +0.000002 | +0.000002 | 0.24844 | 0.25630 | 2.50889 | 11.41645 |
| 2 | −345.528 | −345.528 | 0.20093 | 0.26221 | 1.23400 | 1.57332 |
| 3 | −376.102 | −721.630 | 0.21253 | 0.30063 | 0.84885 | 0.78556 |
| 4 | −329.695 | −1 051.325 | 0.25144 | 0.34095 | 0.64829 | 0.66386 |
| 5 | −271.780 | −1 323.106 | 0.29122 | 0.37584 | 0.51792 | 0.65263 |
| 6 | −219.589 | −1 542.695 | 0.32525 | 0.40439 | 0.42147 | 0.55516 |
| 7 | −176.320 | −1 719.014 | 0.35299 | 0.42733 | 0.34518 | 0.45192 |

The deviations at midnight compare each end-of-day value to the previous day, or to the initial equilibrium for day 1. The replay at 1 800/15 is exactly reproduced in the first two days. The 580 steps do not satisfy the nodal pressure, the flow rates at the ends, the observed pipe margins, and the signaled branch limits. The 99 demands are served every day. The signed balance reaches a total of +0.186 g. The daily loss decreases from day 3 to day 7. At equal hourly phases, the deviations between days 6 and 7 remain at most 0.41642 bar, 0.55034 kg/s, and 217.599 t. At midnight on day 7, `sink_95` has lost 6.525 bar compared to the initial state, and the maximum flow deviation is 10.197 kg/s at the downstream side of `pipe_140`. A daily cycle with constant inventory is not achieved over these seven days. The calculation reports the observed drift and leaves the long-term limit open. [Daily report for seven days](cycle7.json)

A [control strategy variant over seven days](pilotage/README.md) selects a different peak each day and checks the inventory deviation at midnight.

## Study duration

The 11 search calls take 164.506 s, including checks, starting from an already computed reference case. The amplitude-selected calculation repeats identically the last trial, excluding the result identifier. This repetition takes 15.846 s. The initial entire run takes 285.562 s until the report is assembled, including two fixed meshes, a 48-h replay, and the equilibrium reference. Reading trajectories then takes 2.881 s, and the 900 s check takes 20.554 s, including verification. The seven-day replay takes 90.830 s for CLI and 91.530 s with checks. CLI times include catalog loading and JSON writing. These isolated measurements on a shared workstation exclude container startup and reference case preparation at 53 bar.

[Search report and meshes](resultats.json) · [Balance and margin checks](controle.json) · [900 s check](plafond900.json)

## Reproduction

Use the CLI release from revision `64264ff` and a local GasLib-135 catalog with the same fingerprint as the reference. Files `r10-53.json`, `r10-53-out.json`, and `net135.json` originate from the [53 bar campaign](../consigne.md#reproduce-the-variants). The report preserves the fingerprints of the three files and the executable. Raw inputs and trajectories remain outside the repository.

In the [CLI reproduction container](../cli.md#reproduce-on-a-local-installation), mount the reference case and `fast` as read-only under `/cli`. Mount an empty, writable directory under `/stock`. Use a two-CPU quota without affinity. Programs run from the same container.

```sh
support=/app/docs/science/validation/transient/b13/pointes/campagne/stock
python3 -B "$support/stock.py" /cli /stock /cli/fast
python3 -B "$support/test_stock.py"
python3 -B "$support/relire.py" /cli /stock
python3 -B "$support/plafond900.py" /cli /stock /cli/fast
python3 -B "$support/cycle.py" /cli /stock /cli/fast
```

The programs create files in exclusive mode to protect original reports. The check reconstructs inputs from amplitude and verifies that modulation and mesh change affect only the intended parameters.

`python3 -B test_stock.py` verifies profile transformations, connections, tolerance preservation, and searches using synthetic data, from this directory without a GasLib file or raw export.
