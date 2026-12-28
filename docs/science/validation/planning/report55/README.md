# GasLib-582: report a mass defect from one step to the next

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**The mass defect of J2 decreases from 103.74 to 0.85 µg in the program previously rejected, with the same threshold of 100 µg.** Both programs pass all checks on grids at 100 s and 90 s, and their classification is identical on both. Prices, sensors, and demand remain fictitious.

| Cumulative defect J2, in µg | Before, 100 s | After, 100 s | Before, 90 s | After, 90 s |
|---|---:|---:|---:|---:|
| Maintenance | 89.22 | −1.21 | **106.73** | −1.12 |
| Rise | **103.74** | −0.85 | **113.67** | −1.50 |

The check that recomputes mass from pipe densities yields the same values to within 0.001 µg. Over 48 hours, the defect amounts to approximately −22 µg and originates from J1, which was not recomputed.

## Cause and correction

The previous [replay](../regimes54/README.md) accumulated rounding errors of the same sign along the pipe continuity, 377 negative on 581. Each step respected its tolerance, but the sum exceeded the threshold.

Each cell now retains the defect left by its published values. The next step adds this defect to its continuity equation. The accumulated defect of a cell is thus reduced to that of its last step. No mass is corrected after solution. [Equation](../../../model/02-pipe.md#mass-defect-reporting)

Reporting is active only if continuity is requested at 64 machine epsilon or less, without tracking gas composition. With default settings, the solved equation remains unchanged. The 4,197-node days follow composition and thus do not benefit from it.

## Criterion, as written before modification

The [criterion](critere.txt) imposes four conditions on the two meshes.

| Condition | Limit | Result |
|---|---:|---:|
| J1, J2, and 48-hour balances, each with three checks | 100 µg | At most 23.6 µg |
| Dates, restarts, and switches | Identical | Identical |
| Pressure deviation from previous replay | 0.01 Pa | 1.3 × 10⁻⁸ Pa |
| Flow rate deviation from previous replay | 10⁻⁶ kg/s | 1.1 × 10⁻¹¹ kg/s |
| Service, final inventory, and options | Regime controls 54 | Conformant |

The [controller](controler.py) reuses the regime reader 54 without modifying its thresholds. It replaces only the fingerprint of the first three hours, which depends on the last bit of each value, with a comparison of all steps. The [results](resultats.json) preserve the fingerprints of the logs.

## The classification becomes readable

| Increase between 3 and 9 h | Preferred program | Advantage: 100 s | Advantage: 90 s |
|---|---|---:|---:|
| 0 €/kg | Rise | 37.63 € | 37.64 € |
| 0.02 €/kg | Maintenance | 2.99 € | 2.98 € |
| 0.018616 €/kg | Maintenance | 0.18 € | 0.17 € |

The three options announced at midnight are confirmed. The third tariff is near the switching point. At the two final tariffs, no program dominates the other across the ±0.002 €/kg band.

## Core checks

The [Rust test](../../../../../back/crates/gazflow-core/tests/transient_mass_carry.rs) runs on a pipe over 600 steps. The largest defect decreases from 12.3 to 2.2 µg with implicit Euler and from 17.6 to 1.5 µg with TR-BDF2. A state with a defective size or a non-finite value is rejected. Default settings publish no defects.

The report has no measurable overhead. Three alternating runs of the rise to 100 s, two processors each, take 91, 86 and 85 s before and 88, 84 and 83 s after, for 583 stages in both cases. The difference is of the order of shared machine dispersion and does not establish any gain.

With the report alone, an [existing test](../../../../../back/crates/gazflow-core/tests/transient_active_refinement.rs) failed at a relative tolerance of 2 × 10⁻¹³: at a valve closure, the residual was already at rounding and linear search could no longer reduce it. Newton can now complete this step, [with the same convergence criteria](../../../model/07-numerics.md). The test and its tolerances have not changed. The logs published here are identical to this final version.

## Reproduce

Build the benchmark `replan54` with [the regimes54 procedure](../regimes54/README.md#reproduce), on the core version containing this directory. Store the logs of the old and new core in `AVANT/100`, `AVANT/90`, `APRES/100` and `APRES/90`. `ARCHIVE` and `STEADY` are the inputs to this procedure.

```sh
cd docs/science/validation/planning/report55
python3 -B controler.py AVANT APRES ARCHIVE STEADY ../../../../../back/dat
python3 -B -m unittest discover -v
```

## Limits

- J1, the midnight archive, and the decision are not recomputed.
- The test compares two programs on a nomination. It does not search for the best possible program.
- The report eliminates accumulated round-off errors. It does not reduce temporal or spatial discretization errors.
- No comparison to SIMONE or operational measurements.
