# GazFlow, six calculation and validation projects

Schedule of 26 December 2026 established on `26714570`. The comparison covers public studies, independent reference calculations, and constructed cases. Previous performance does not validate current laws. This program completes [existing work packages](plan-implementation-simone.md). It does not modify already published thresholds.

## Order and responsibilities

1. Freeze reference cases, their sources, options, and expected outputs before selecting a variant. Identify prior documents by their storage and coupling conventions.
2. In parallel, isolate event processing (S1), prepare large-scale inputs (S2), instrument the calculation (S3), build thermal layers (S4), prepare refinement (S5), and write decision control (S6). One person per file. Reference tests and calculation monitoring are distinct from model selection.
3. Check modules individually, then their interactions. S2 compares the current solver against previous references. S5 provides S6 with discretization errors. S1 provides the time instants or intervals that are not resolved. S4 must be evaluated separately before any change to the current model. S3 preserves a reference path.
4. Re-read the diff, verify documentation, contracts, and reproducibility. Integrate only functions validated within their domain. Keep inconclusive experiments clearly identified, with a restart procedure and a rejection cause.

## S1. Discontinuities and regime changes

- Reproduce the defect on a flow rate jump at the start and distinguish it from a declared jump during computation. Compare against the exact integral of a piecewise constant flow rate. For 2 kg/s over 120 s, require 240 kg of material entering the model at the imposed boundary, regardless of the internal balance in the solver.
- Define values to the left and right of the rupture. Do not smooth the control signal to pass the test. Reconstruct the integrator's history after a law change. Check for double counting after restart and for flow rates of opposite sign.
- Handle solvable switches as close as possible to the boundary and bound the others by the actually computed interval. Examine Courant floor limits, Euler restart, delay, crossing, and pressure maintenance of an isolated segment. Preserve cases C1, C4, C5 and short pipes as counter-examples. Do not promise any finer localization without a reference case.

## S2. Qualification of large networks

- Start from the two public nominations 1590 and 2476 of GasLib-4197, commands and revisions described in [composition56](../science/validation/transient/c05/composition56/README.md). Verify that the files and the initial guess correspond to the commands. Keep the raw scenario and modified limits distinct.
- At identical service, command, mesh, and coupling, vary separately isothermal storage and relaxation, then maximum step size. Start at 300 s, compare at 150 s, then at 75 and 37.5 s when duration and transport capacity allow. Separate balances of conservation, actual storage variation, storage brought to common temperature if available, pressure, extrema, events, number of steps and parcels.
- Enforce the 86 400 s deadline, non-empty checks, and the reference benchmark thresholds. A single isolated pair isolates model sensitivity. Convergence requires at least three meshes, and isolated nodes must remain in the balance. Record fingerprints, version, parameters, duration, and memory. A stop does not validate the day. No control correction is applied during comparison.

## S3. Newton, TR-BDF2, and computational cost

- Measure on benchmark D14-135 the assembly times, factorizations, solution times, rejections, thermodynamic states, time, and memory. Compare separately algorithmic changes and exact computational optimizations. Study tangent updating by stage and repeated interpolation. Return to full computation in case of convergence loss or context change.
- Compare doubling the time step, reference, and embedded estimation on regular and stiff regimes. Control error against a refined trajectory and handle discontinuities. Retain the crude estimator counterexample and protect frontiers. The local estimator does not bound the global error.
- Replay reference cases without changing targets, outputs, or precision. Aim for a day under 5 s on two pipes, then under 2 s. Performance decisions require 20 alternating pairs after warm-up on dedicated host, median, p95, and memory. Shared node times remain exploratory. Measure SIMD interest after profiling and prefer prefix sharing for campaigns. No GPU without identifying a dominant kernel and demonstrating transfer gains.

## S4. Radial thermal behavior and experimental validation

- Preserve the historical model. Add an optional radial resolution of wall, coating, and ground by cylindrical finite volumes, with explicit capacity, contact resistances, and far-field conditions. Enforce conservation, uniform state, flow direction, exact steady-state resistance, and consistent restart. Evaluate a coarse discretization against a fine reference.
- Compare after stage to 1 h, 1 j, 7 j, and 30 j. Vary the mesh and time step independently. Document the assumptions, particularly the absence of humidity or stratification. Check the effect of uncertainty on exchanges.
- Search for open measurements with known geometry, initial conditions, and chronology. Record licenses and separate calibration from validation by full test. In the absence of suitable measurements, publish analytical and numerical comparisons and leave experimental qualification open. A tank test does not validate the soil.

## S5. Adaptation of space and time

- Distinguish the stability floor from the precision criterion. Detect pressure, composition gradient, front, and maneuver. Refine locally within a bounded budget while verifying temporal feasibility. Preserve imposed dates and business topology.
- Compare to a finer uniform mesh with common time steps. Verify mass conservation, lot origin, and energy in case of remapping. If the state cannot be transferred conservatively, recalculate from initial conditions. Preserve reference states and reject incompatible mesh histories.
- Test at rest, on a ramp, a front, and a short pipe. Report the indicator, exhausted budget, or termination reason. A spatial refinement without a new time step estimation does not validate a rapid maneuver.

## S6. Uncertainty and decision reliability

- Build a reproducible, documented offline control based on calculation results and sensitivity scenarios. Distinguish discretization errors observed, parameter variability, model alternatives, measurement precision, and coverage gaps. Compare units, network, horizon, and schedule. Preserve non-converged cases.
- Improve the decision by comparing each margin against a conservative envelope. Distinguish satisfaction across all test cases, systematic overreach, uncertain decision, and insufficient coverage. A minimum pressure of 42.31 bar for a 42 bar requirement, with 0.04 bar numerical and 0.35 bar parametric margins, is insufficient to confirm the margin. Do not announce a confidence interval without a law and calibration.
- Test unit conversion, sign, lower and upper bounds, missing dates, duplicates, rejected scenarios, and non-monotonic convergence. Provide a reproducible demonstration using public or constructed data, a machine-readable output, and the cases that define the extremes.

## Verification and delivery

The [CPU budget](../testing/cpu-budget.md) is shared across all campaigns. On the reference machine, at most two processor shares are allocated, for sequential Rust tests, native libraries running on a single thread, and Docker for compilation. Decisive performance measurements are isolated. Initial disk saturation led to cleaning out debug compilation artifacts from inactive volumes and temporary working copies. Preserve inputs, original traces, and validation proofs. Do not version the corpus.

For each lot, retain a negative test, the positive reference, observed limits, commands, and results. Verify targeted Rust tests, Python checks, scientific output consistency, and Clippy. Before integration, compare default options, historical study replay, and rejections. A decision on usage is valid only under the tested conditions.

## Execution and decisions of December 26

The initial engine is `26714570`. Paired measurements originate from `24633380`. Cross-checking led to `9293b12c` for the initial composition and Newton history, and to `8bc25bb1` for offline audit. The entries below provide reproduction commands and data sets. Doubling the time step, storage via relaxation, and meshing of existing studies remain reference settings.

| Lot | Result and proof | Limit and next steps |
|---|---|---|
| [S1](../science/model/ruptures57.md) | A setpoint of 2 kg/s for 120 s adds the expected 240 kg. A two-half-step verification after restart unlocks closure B13. | The [C4 sentinel](../science/validation/transient/b13/README.md#switching-checks-on-26-december-2026) exceeds four rejections in two configurations. On C10, the cumulative violation of the continuity tolerance of 10⁻¹² exceeds the complementary criterion of 10⁻⁷ kg. Retain both controls. |
| [S2](../science/validation/transient/c05/relaxation57/README.md) | 16 days on each engine, at the same starting points. The worst balance defect corrected reaches 2.067 × 10⁻⁸ kg. The 2476 isothermal case passes both decay tests. | Three series remain non-monotonic across all nodes included. The restitution targets of 1 kg and duration of 300 s are not achieved. Examine the closure instants and pressure deviation at 19 h on the 1590 prior to any re-tuning of controls. |
| [S3](../science/model/newton57.md) | Correction of the density cache. After heating, on 20 pairs per estimator, the prediction reduces the median duration of matched reports by 12.92% and 13.47% for identical samples. | Experimental option. The best median is 6.232 s, above target values of 5 and 2 s. Replicate on an isolated machine and on other operating regimes before modifying Newton by default. |
| [S4](../science/validation/transient/radial57/README.md) | Autonomous Rust module. The normalized maximum error of the step drops from 0.370% to 0.033% between 18 and 144 cells. On [Leeds](../science/validation/transient/radial57/leeds.md), the mean absolute error is 0.058 K for 756 observations. | Water in laboratory. Resolve the front, characterize the boundary flow and coupled gas-wall conservation before connecting to the network. |
| [S5](../science/model/adaptation57.md) | Bounded local refinement and new calculation from steady state. On the ramp, the flow rate error decreases from 0.781 to 0.795 kg/s when refining only the spatial grid, then to 0.544 kg/s when also halving the time step. | No state transfer during computation. Maintain rejection of temporally infeasible grids and examine the residual front width. |
| [S6](../science/validation/planning/fiabilite57/README.md) | Offline audit completes 30 GasLib-11 calculations. The three non-monotonic isothermal series result in an insufficient global response. | The margin between 12.23 and 14.50 kPa holds only for relaxation at the studied parameters. Extend the grids or measurement cases before drawing broader conclusions. |

Network tests use public geometries and nomenclatures with constructed loadings. A standalone instrumented gas network trajectory combining geometry, pressures, flows, temperatures, and synchronized controls is still missing. No industrial parity or relative performance conclusion with respect to SIMONE arises from these tests.

The [architecture control](../../back/crates/gazflow-core/tests/architecture.rs) detected an environment reading in experiment S3. The measurement bench now selects the policy and explicitly transmits it to each study. The kernel remains independent of the calling process. Verification includes isolation of two caches, two architecture tests, and reproduction of four computational fingerprints and D14 account records.

The [delivery test C11](../science/validation/planning/c11-service.md) revealed an outdated requirement after S1. Both customers now receive the previously planned 60 kg per minute. The opposing deficits of 35.355 g are retained as an independent counterexample for the delivery record.
