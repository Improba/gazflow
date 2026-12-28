# Calculation and validation on December 27, 2026

This work package adopts the boundaries from [December 26](calcul-validation-26.md). The tests use the same criteria as the reference cases. GasLib nominations are publicly available. The maneuvers, soil conditions, and hourly demand are constructed. These tests measure no discrepancy against field observations.

## Balance

| Site | Evidence obtained | Remaining limit |
|---|---|---|
| [Linepack pressure and refinement](../science/validation/transient/c05/convergence58/README.md) | The four series meet both criteria and the linepack no longer shows a backflow at zero flow. | The maximum of the last pair on 1590 during relaxation still reaches 20.731 Pa. |
| [Transport](../science/model/transport58.md) | The four reference cases at 300 s end between 279.90 and 296.52 s. | Native compilation and system loading occur within the measurement. |
| [Restitution](../science/validation/transient/c05/stock58/README.md) | The four settings at 300 s restore the linepack to less than 25 g, with unchanged prefixes. | The initial programs fail to meet this criterion and the setting does not cover the other grids. |
| [C4](../science/validation/transient/b13/README.md#switching-replay-on-27-december-2026) | The four variants respect the budget of four rejections. | The observed dating discrepancy reaches 60.84 s. |
| [Newton](../science/model/newton58.md) | The core exposes the prediction policy and retains the reference rollback. | The benefit of this option pertains to the hydraulic domain tested. |
| [Thermal](../science/model/radial58.md) | The network preserves and restores multi-layer profiles and verifies balances. | Adaptive startup in flow remains rejected on the counterexample and field qualification remains open. |

## Order and decision criteria

1. **Regulation and time step.** Distinguish the initial pressure of a stage from the Newton correction after gas adjustment. Reproduce on a pocket without storage both sides of the threshold and the equality to zero flow. Record pressures and flows on both sides of the regulators on pilot 2476. Re-evaluate the decision to isolate a zone only when the complete equations remain satisfied.
2. **Transport cost.** Profile the first hourly interval, preserving fronts and constituent balances. Exploit the order of connections without storage when it exists. Compare against a predetermined mixture and retain general resolution during recycling. Record duration, memory, rejections, and parcels. Instrumented profile measurements serve for diagnosis. The delay is evaluated over the entire day without these probes.
3. **Fixed-control mesh refinement.** Replay 2476 and 1590 in isothermal conditions with relaxation at 300, 150, 75, and 37.5 s. Check 86 400 s, limits, and balance of each step at 10⁻⁷ kg. Compare against common time periods the four meshes. Enforce strict decrease of the maximum value at all nodes, including fixed nodes, and of the root-mean-square value at movable nodes.
4. **Restoration at 300 s.** Fix controls up to 23 h and modify only the last source pressure at 11. Replay each trial from the reference case using the same executable. Verify the entire prefix, initial bounds, balances, and ensure a final inventory deviation strictly below 1 kg. Measure separately the delay at 300 s. Preserve failures and setpoints. None of these adjusted controls enter the fixed-control study.
5. **C4 and C5.** Verify both estimators under both laws for C4, then the C5 ramp. Maintain a ceiling of four rejections, monitor mode changes, estimation coverage, stages, and trajectories on distinct steps and meshes.
6. **Newton.** Make the choice explicit in the library. Verify factor compatibility, excluded cases, and reset procedures. Compare series with the reference without instrumentation. The D14 pairs on shared posts have exploratory value.
7. **Multilayer soil.** Couple the fixed radial profile to mobile parcels via a common exchange. Verify gas and layer energy, both flow directions, materials and initial conditions, local error, and restart capability. Separate analytical cases, internal balance, and network test cases with compression and mixing.

## Execution and publication

The [CPU budget](../testing/cpu-budget.md) limits the campaign to two parts of two CPUs, two Rayon threads per part, and one native library thread. Compiled tests use Docker. Large traces remain outside the repository. Reports include data and executable fingerprints. The [matrix](../science/validation/README.md) and [limits](../science/limitations.md) distinguish coverage and qualification.
