# Implicit hydraulic stages

A physical step in [study.rs](../../back/crates/gazflow-core/src/transient/study.rs)
uses one Euler stage or two TR-BDF2 stages. [Composition coupling](../../back/crates/gazflow-core/src/transient/study/coupling.rs)
can repeat a stage with a corrected gas field. Only the completed step
advances the accepted parcels and cumulative mass balances.

## Stage lifetime

In [stage.rs](../../back/crates/gazflow-core/src/transient/study/stage.rs),
`TransientStepper::solve_stage` anchors the storage law and prepares the
topology and system. `StageEquations` borrows them for a single solve.
The stepper retains the layout, factors and retry diagnostics.

| Timing scope | Work and ordering |
| --- | --- |
| `preparation` | Build topology and equations after storage anchoring. |
| `history` | Seed from the physical history. A composition correction changes only the guess. Check its inverse Courant floor before computing the forcing. For BDF, the intermediate state supplies hydraulic history while coupled wall exchange uses the transport span's origin. |
| `newton_total` | Solve with the selected linearization history. Newton reads modes through the same hydraulic reconstruction as the final stage checks, including contracted links. |
| `results` | Recheck the floor on the solution, reconstruct hydraulics, then check station bypass circulation and parallel sharing. Parcel transport requires full hydraulic detail even between outputs. |
| `state` | Reconstruct the restart state, linepack and change, then carry forward the isentropic reference pressures. |

The optional Euler error estimate, signed boundary flow including station
fuel, and transport snapshot follow these scopes. A mode change suppresses
the Euler estimate.

The [stage tests](../../back/crates/gazflow-core/src/transient/study/tests.rs)
distinguish an invalid initial guess (`IllPosed`) from a converged state
that violates the floor (`NotConverged`). Both refusals expose the required
ratio once to the [controller](transient76.md). The [campaign plan](../plans/precision-82-85.md)
specifies the trajectory and timing comparisons.
