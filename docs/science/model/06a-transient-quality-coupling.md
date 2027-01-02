# Transient quality hydraulic coupling

The [front path](../validation/transient/c05/colonnes45/README.md) associates each storage pipe with its column by identifier order. The engine verifies equality of key sets before forming the plan. Pipes with zero flow retain their position, and direct transfers do not create a column. The three front paths become linear in number of pipes. The cost of mixture computation remains distinct.

The hydraulic mesh describes a pipe by the pressures and flow rates at its nodes. The mass stream follows the matter along the pipe in its declared orientation and in mass coordinate. On each cell, the solver computes the average composition by integrating the molar concentrations of the parcels between its two mass bounds. For cell `j`, the mass interval starts at the sum of the hydraulic inventories of the preceding cells. The bounds are scaled to the total mass of the stream to account for the declared resolution gap. This scaling of the bounds does not affect any parcel.

## Mixture factorization at fixed flow rates

During a hydraulic interval, the passage of a front changes the known inflows at the nodes. For each constituent, the upstream balance matrix retains a unit diagonal prior to transfer. Each direct transfer from i to j subtracts, from row j and column i, the ratio between the received flow and the total incoming flow into node j, if node j is fed. An inactive node preserves its reference composition. A significant flow without an upstream reference always triggers a rejection.

The [transport](../../../back/crates/gazflow-core/src/quality/transport.rs) limits the reuse of the [LU factorization](../../../back/crates/gazflow-core/src/quality/mixing.rs) to an immutable flow pattern. Each new solution recalculates the nodes accessible from the inflows, prepares the right-hand sides, and solves the systems. A change to this set requires a new factorization. The pattern is destroyed at the end of the interval. No mixture solution is reused as the solution for the next pattern.

The [transport benchmark on 4 197 nodes](../validation/transient/c05/lu42/README.md) separately measures this work at snapshots of 150 s. Its gain does not apply to the hydraulic resolution time nor to the full day calculation.

### Conditions for mixture reuse

In the isothermal case without delivery audit, the plan fixes the flows, injections, constituents, and topology. The only variable input of the mixture is the composition at each port through which matter exits a pipe. The first calculation is mandatory. At each front, the engine compares the molar fractions at these ports before and after parcel displacement, including both ends of a pipe in de-stocking. The comparison is performed on floating-point bits, including the sign of zeros.

With identical inputs, the inflows and accessible nodes are identical. Nodes without inflows retain their composition. The equations and local constituent control have therefore already been evaluated on the same values. The solution remains valid for the next front or the last sample. As soon as a fraction changes, the entire mixture is recomputed. The merging of two parcels may alter a fraction without changing the number of parcels. Tests exercise this situation in both directions.

The exchange balances, flow defects, mass balances, and interval-end controls remain computed. Reuse stops at each new hydraulic advance. Thermal modes and provenance tracking recompute the mixture at each front. The [benchmark and piloted days](../validation/transient/c05/stabilite46/README.md) distinguish gains under imposed flows from the total scenario duration.

## Composition and hydraulic inventories

Each implicit stage by default reads the composition of the cell [predicted at its own time](#predict-composition). Densities and conduit law coefficients are derived from this composition, temperature, and selected equation of state. A table is usable if the cell compositions belong to the declared source simplex. An algebraic element uses the upstream node composition based on the previous flow.

On an interface, two cells with different compositions share a common pressure and flow rate, and each has a cell density on its side. The hydraulic linepack of the cell is `A Δx (ρ_gauche + ρ_droite) / 2`. The two densities are preserved in the saved state. The next step retains these historical values in its continuity equation, even when using the new composition of the cell. The densities associated with interface points in view `pipes` are those of the cell preceding the point in the pipe direction. `pipe_cell_density_kg_m3` provides the two values for each cell.

Initialization from a steady-state solution carries over the compositions of pipes and nodes. For a homogeneous steady-state solution, it uses the steady-state composition for all initial parcels. This enables studying a recipe change starting from a pipe already in operation. For injections, an explicit recipe takes precedence over imported composition; otherwise, the resolved injection receives the reference composition from the calculation. Transient boundaries are specified in mass flow rate or pressure. Energy nominations belong to the steady-state coupling.

In `simulate`, the schedule accepts recipe ruptures `injection_composition_knots`. Each card completely replaces previous overloads. Omitted nodes use their base recipe, and an empty card restores all base recipes. The card remains constant until the next rupture, and the public value at the rupture date becomes the new recipe. The last step before the rupture uses the recipe on the left until its end. The first step after the rupture restarts in Euler with the recipe on the right. A finite impulse is thus described by a card containing the injection at the beginning, followed by an empty card at the end.

## Predict composition

Flow rates in a time step depend on the gas composition, which in turn depends on the flow rates. With `composition_coupling = "lagged"`, hydraulics reads the composition and temperature at the end of the previous time step. The pressure error is then proportional to the time step duration. After a sudden recipe change imposed at pressure, flow rates may also oscillate from one step to the next.

The default setting, `predicted`, solves both sets at each stage:

1. **Predict.** A copy of the parcels advances with the flow rates from the previous time step, up to `t + γΔt` then to `t + Δt`. The mass of a cell at this date comes from its two end flow rates, `m + τ (ṁ_entrée − ṁ_sortie)`.
2. **Solve** the stage with this composition.
3. **Correct.** The solved flow rates replace the assumed flow rates, and the stage is solved again. The loop stops when the [displacement indicator](coupling94.md) is at most 10⁻⁵. It estimates the effect of shifting a front using the ideal density contrast of parcels and nodes. Equal values of molar mass divided by temperature can mask both composition and thermal differences.

The loop accelerates convergence using the last two corrections (secant method), remaining within previously solved flow rates. After thirty corrections without agreement, the stage is rejected and the time step may be reduced. At an indicator of 0.02 or less, the correction updates cell stocks and tries to adjust only the masses of batches at the pipe ends. If that fails or the indicator is larger, all batches are advanced again. Over a [day at 4,197 nodes](../validation/transient/c05/composition56/README.md) lasting 300 s, this shortcut changes pressures by an average quadratic value of 0.9 Pa and up to 68 Pa in an isolated section.

**In thermal modeling**, the copy also carries the enthalpy of batches, walls, and ground. With [relaxed storage](05b-transient-thermal-coupling.md), the prediction advects the batches and the hydraulic stage accounts for pressure work and exchange. With isothermal storage the prediction uses the pressure variation rates from the last accepted step, preserved in the restart state.

The copy is then abandoned. **The accepted transport always starts from the batches of the last state, with solved flow rates and the same mass controls.** The TR-BDF2 scheme recovers second-order accuracy when the solution is smooth. A sharp front crossing a cell reduces this order. The adaptive time step control always assumes first-order accuracy for caution.

[Exact solutions](../validation/transient/couplage56/README.md) · [Refinement test](../../../back/crates/gazflow-core/tests/transient_composition_prediction.rs) · [Days at 4 197 nodes](../validation/transient/c05/composition56/README.md)

## Limitation on the number of batches

With `parcel_reduction`, an injected batch can only be merged with its neighbor if all molar fractions x belong to the same class ⌊x/Δx⌋ and if protected thresholds are respected. The new composition is formed from the summed moles per component. In thermal modeling, the moment m(h + gz) is added before enthalpy inversion. The restart history preserves the chosen policy. Insufficient capacity triggers an explicit rejection.

The class neither bounds the cumulative drift over a passage time after multiple mixings nor the local temperature error. The [front, inversion, and mixing benchmark](../validation/transient/c02-quality-memory/README.md) separately evaluates conservation, spreading, phase, and serialized volume. The absence of reduction remains the default behavior.

## Tracing of deliveries

The `delivery_audit` option simultaneously tracks two extensive quantities. For each lot, the moles of each constituent and the masses from each source, including the initial inventory, are summed. An external injection assigns the identity of the inlet node. A withdrawal removes the same proportion of each tracer from the encountered lot. The restored origin for a delivery is thus a mass distribution. Two sources with identical composition remain distinct.

The higher heating value of the delivery is the sum of the products of the number of moles and the molar specific heat of each constituent. Dividing this by the delivered mass yields the average mass-specific heat. The reference volume is integrated over transport subintervals. The extremes of the Wobbe index and the periods outside H₂ limits apply only to flow periods. H₂ bounds are inclusive and protected during reductions. Neither the chemical energy nor the origin replaces the thermal balance with pressure work. The [mixing and inversion benchmark](../validation/transient/c04-delivery/README.md) defines the combustion and metering references.

## Conservative quadrature and adaptive step

Euler transports the lots with the flow rates at the schema box ports at the end of the step during all `Δt`. For TR-BDF2, with `γ = 2 − √2`, `a = γ/2` and `β = −(1 − γ)²/[γ(2 − γ)]`, the flow rates at the three evaluated states are applied in the order `t`, `t + γΔt` and `t + Δt`, respectively during `(1 − β)aΔt`, `(1 − β)aΔt` and `aΔt`. These durations are the mass quadrature weights, in seconds. They preserve the signed integral of the endpoint flow for each pipe, including if the direction varies during the step. The same weights apply to organ flow rates, boundaries, and fuel. The three evaluated states are approximations of the flow rates during the step. A non-physical depletion of the inventory during this reconstruction leads to the rejection of the step.

The queue balance is compared to the hydraulic inventory of each pipe. The tolerated deviation arises from the cell continuity residual and floating-point rounding. The signed deviation appears in the result and the restart state. At restart, the queue, the cell-side densities, and previous flows are jointly controlled. The mole balance accumulates injections, withdrawals, and fuel over the accepted interval.

The controller compares the hydraulic state of a full step and two half-steps. Each half-step carries its own work package, and the second half-step follows the composition generated by the first. The accepted result accumulates both balances and retains the work packages from the second half-step. When composition varies, it assumes a first-order coupling, including with TR-BDF2 hydraulic integration. This is exact for `lagged` and conservative for `predicted`. If initial conditions and test results are uniform, the controller preserves the order of the hydraulic method. Rejected tests do not affect either the queue or the accepted state balance. [Transient coupling tests](../../../back/crates/gazflow-core/tests/transient_quality_coupling.rs)
