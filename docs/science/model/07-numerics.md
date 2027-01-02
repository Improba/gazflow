# Steady state and transient numerical solution

The [core defaults](../../../back/crates/gazflow-core/src/options.rs) and
[study configuration](../../../back/crates/gazflow-study/src/config.rs)
use implicit Euler with step doubling for adaptive error estimation.
Step doubling compares one full step with two half steps. Set
`integrator = "tr_bdf2"` for TR-BDF2. Both integrators use the same
[pipe equations](02-pipe.md). See the [serialized options](00-conventions.md#serialized-options)
for defaults and tolerances.

For [pressure waves](../README.md#pressure-waves-in-gas-networks), distinguish
the implicit solver from the separate linear characteristic calculation.
The latter requires a constant wave speed and exact alignment of delays
and boundary knots. It is not a third value of `integrator`.

The steady-state result records the equation of state, gas composition
and ideal-gas or pseudo-critical parameters used in the calculation.
The solver checks the fingerprint against the evaluator. A property
table must use the same equation and parameters as the direct reference.
The `steady_eos_stamp` test covers an incorrect GERG label and two ideal
gas models with different specific gas constants.

## State and assembly

The L4 model covers a homogeneous isothermal gas, pipes, resistances, short pipes, and valves at given state. Temperature, friction law, and EOS evaluation mode are fixed throughout the solution. An initial call requires a prescribed pressure per passing component. The flow rate at nodes with prescribed pressure is derived from the balance. At other nodes, prescribed injection is positive toward the network and zero by default. Pressures are absolute.

Nodes connected by lossless components share a common pressure unknown. All other unknowns are the internal pressure of meshed pipes and a mass flow rate per mesh or resistance. By default, a pipe uses one mesh. A maximum length divides each pipe into meshes of equal length and equal altitude differential. After solution, the balance equations reconstruct the flows through contracted components in a spanning tree. If a group fixes a pressure, its anchor node is the root of the tree. Otherwise, the root is the node whose sum of the absolute values of external flows and prescribed injection is largest. The identifier separates the equalities. Thus, the group balance residual remains at a node participating in transport, and the connection of a terminal at rest preserves its zero flow. The indeterminate circulation carried by each lossless link is set to zero and reported.

Check valves, in-service regulators, and Cv-open valves each add a mass flow rate and a local equation. A forced closure removes the link from the graph and imposes a zero flow. An ideal bypass declared contracted contracts its two nodes; then, its directional endpoints are verified against the reconstructed flow. An active component whose ports are already in the same group carries a zero flow and is reported. [Local laws of components](03-elements.md)

A shutdown station removes the link from the graph and cancels the two boundary flows. The native bypass retains a directional check valve. The open valve from the GasLib catalog enforces pressure equality and allows signed flow rates at the link endpoints and in the direction selected by the CDF. A hydraulic state exceeding these bounds is marked `OutsideEnvelope`. Both passages remain in the system to restore their flow rates and verify flow splits. The control command of a retained station occupies the inlet line of its flow. The internal unknowns and equations of the configuration are numbered after the network flows. Their CSC structure remains fixed when the branch law changes. Local derivatives are computed using dual blocks of eight pathways. The suction balance accounts for the inlet flow, while the discharge balance accounts for the outlet flow. When fuel is supplied to a third node, its flow is counted at that node. The reconstruction of contracted flows uses the same contributions. The published flows in the link table remain oriented and correspond to the inlet port of a station. Its report details both ports and the fuel type. An external path without loss that places the ports in the same group rejects an active compression or an undefined flow bypass. If the prescribed pressure on this group triggers automatic shutdown of a station without an internal bypass, the flow passes through the external path. The final Jacobian in steady state form is verified before returning a point with a station. A check of the allowed variation directions, as defined by check valves and open valves at the station, detects circulating flows involving a bypass under equal pressures, including when all calculated flows are zero at the boundary between two modes. [Station controls and balances](04-station-control.md)

The pressure reference is the highest prescribed pressure. The flow reference is the largest injection magnitude among contracted groups, with a minimum of 1 kg/s. Pressures and flows are divided by these references. Hydraulic line lengths are divided by the square of the pressure reference. Resistance lines are divided by the pressure reference, and balances are divided by the flow reference.

The structure uses an equation-unknown matching prior to factorization. The Jacobian is stored in column-compressed format. Hydraulic derivatives employ three local dual variables: origin pressure, destination pressure, and flow rate. Linear balances use their exact incidence coefficients. The request selects either a sequential or parallel assembly by default. Parallel mesh evaluation writes contributions to individual locations, followed by summation in the same order for all threads. The symbolic COLAMD analysis of the LU sparse structure is reused by the initializer, Newton, and continuation. A new solution currently reconstructs the structure and performs its analysis.

In steady state, `TimeTerm::Steady` omits the temporal term from the equations. In transient mode, `TimeTerm::Implicit` provides each mesh with historical contributions for the current stage. [Assembly](../../../back/crates/gazflow-core/src/assembly/system.rs) [Pipes and friction](02-pipe.md)

## Initialization, Newton, and continuation

Cold initialization linearizes the pressure loss equations around a reference pressure using a squared pressure variable. The flow resistance is derived from a symmetric secant between opposite reference flows, with a minimal dimensionless slope of `1e-8`. It remains defined for strictly quadratic laws or fixed losses. For fixed losses, the secant is centered at the origin so that the zero-flow, equal-pressure initializer imposes no arbitrary sign. Newton then evaluates the exact signed loss law. A negative pressure-squared estimate brings the variable back to the reference pressure. Neighboring study pressures and flows can be provided by identifier. Missing data reverts to the cold state, and prescribed pressures remain prioritized. A failed warm attempt triggers a cold restart within the available iteration budget. With active components, pseudo-transient continuation is attempted on the warm state prior to the cold restart, allowing a temporarily blocked zone to switch operating mode.

Newton seeks a step to reduce `½‖F‖²₂` in the scaled equations. The Armijo line search employs the coefficient `1e-4` and halves the step size up to 32 times. A pressure-decreasing step maintains a 1% margin before the floor. This floor equals one-tenth of the minimum between 10 Pa and the smallest prescribed pressure. Evaluations that fall outside the gas domain are rejected by the linear search.

For active components, Newton uses Fischer–Burmeister far from equilibrium and the minimum form, or projection, near the solution. The threshold `ncp_switch_residual` applies to the maximum of the relative norms of the residual and balance, with a default value of `1e-4`. A numerical singularity triggers a test of the other generalized derivative at the same state. The form change preserves the CSC structure and symbolic analysis. Any publication rechecks the minimum form equations, including if a wider tolerance would already allow termination on Fischer–Burmeister.

Newton uses the iteration budget from the request. A failed linear search or three consecutive steps that reduce the squared residual norm by less than 0.1% triggers continuation if the budget permits.

On an implicit step with continuity required at 64 epsilon or less, the residual and balance may already satisfy their tolerances while the last Newton step remains too large. The linear search no longer compares rounded values. Newton takes the full step if the residual and balance remain within their tolerances after it, then recomputes a direction. **The three termination criteria remain unchanged**: this step is never accepted as a solution, and three steps with no progress always terminate the calculation.

The continuation adds a fictitious storage `(p* − p*ancien) / Δτ` to the node-free balances, with normalized pressure `p*` and numerical step `Δτ`. The initial step size is 1. A successful iteration that reduces the steady-state residual multiplies the step size by four and triggers a new attempt without storage. With active components, a sub-step may also be accepted if pressure actually moves and the steady-state residual remains constant to rounding. Thus, a loaded zone downstream of a temporarily closed regulator may reach opening before the steady-state residual decreases. A rejection restores the previous state and divides the step size by four. Eight consecutive rejections or exhaustion of the global budget terminate the continuation. Only equations without fictitious storage certify the published state. [Newton](../../../back/crates/gazflow-core/src/steady/newton.rs) [Pseudo-transient continuation](../../../back/crates/gazflow-core/src/steady/ptc.rs)

## Criteria and diagnostics

The default Rust policy is `Auto`. For passive implicit stages,
[Verify](verify98.md) checks the full direction with the current
Jacobian before accepting a state with a small nonzero residual.
[Refine](scaling87.md)
uses fresh directions and may try an additional correction. Both are
optional. The [comparison on generated networks](../validation/transfer98.md#additional-cost-and-transfer-study)
reports the numerical work and the remaining wave errors.

The fingerprint contains tolerances, the model, and the EOS operating mode. The result closure record stores composition, temperature, effective friction, prescribed viscosity if applicable, mesh setting, warning speed threshold, assembly mode, and parameters of the used table.

- The scaled hydraulic residual maximum defaults to `1e-8`.
- A node-free balance is reported relative to the sum of its injection magnitude and the magnitudes of the incident flows, with a floor at `1e-3` of the reference flow. Its maximum defaults to `1e-12`.
- The default step tolerance is `1e-8`. For scaled coordinates `x` and direction `δx`, the full step norm is `maxᵢ (|δxᵢ| / max(1, |xᵢ|))`. At the initial iterate, the solver normally checks the full direction even when both residual tests already pass. There is one shortcut in [Newton](../../../back/crates/gazflow-core/src/steady/newton.rs). If both reported residual norms are exactly zero in floating point in the minimum formulation, the solver can return a zero step without solving for a direction. Separate station rank checks still apply.

**Known deviation (December 2026).** After an update, the solver can declare convergence based on the previous full step norm multiplied by the accepted line search factor. The next full direction could be larger. Requiring that direction to pass failed two tight-tolerance attempts (`transient_filling_exact`, `1e-11`, and `transient_mass_carry`, `2e-13`). Residuals were at `1e-14`, but a full correction remained at about `1.2e-11`, above `1e-11`, while the line search reduced it to `1e-15`. The choice between a strict full step test and an explicit rounding floor remains open.

**Effect of factor reuse.** Even before any damping, the direction can come from an earlier numerical factorization. Assembling the current Jacobian to verify residuals does not force a new factorization. The [one-cell impulse test](../../../back/crates/gazflow-core/tests/transient_tangent_review.rs) compares continuation in the same stepper with a new stepper starting from the same accepted state. It uses two direct Euler calls, outside the adaptive controller.

The horizontal cell has length 25 m, diameter 0.8 m, ideal isothermal gas with `p/ρ = 150000 m²/s²`, no friction and no convection. From rest at 3 MPa, impose equal and opposite pressure offsets of 5 × 10⁻⁶ Pa at the ports and hold them. Repeat with signs reversed. The sum of the pressures is constant, so the two port flows remain equal. Cancelling the positive pressure sum in the discrete momentum row gives the exact increment at either port,

```text
Δq = A h (p_left − p_right) / L.
```

With the actual binary64 pressures, the increment magnitudes are 8.04216 × 10⁻⁹ kg/s at 0.04 s and 1.20632 × 10⁻⁸ kg/s at 0.06 s. Both durations exceed the inverse Courant floor of 0.032275 s. The step ratio of 1.5 permits reuse. With a flow scale of 1 kg/s, these increments straddle the default step tolerance. At unchanged flow the scaled momentum residual is only 6.66641 × 10⁻¹², and continuity is exact.

In both directions, `Auto` returned zero flow on the first step. On the second step the retained LU gave the same scaled correction of 8.04216 × 10⁻⁹. The solver again left the flow unchanged. Restarting from the first accepted state with a fresh LU recovered the second increment within 1.66 × 10⁻²⁴ kg/s. This restart does not recover the first missed increment. [Refine](scaling87.md) recovered both increments to the same accuracy, including on restart. The test checks the fresh and refined increments to 10⁻¹⁵ kg/s and allows improvements to `Auto`.

This counterexample isolates the effect of reuse on the **second** step. The reported step can satisfy its tolerance while the current tangent would call for a larger correction. A closed mass balance does not detect this error in through-flow. This is a local comparison with the discrete box equations at very small excitation. It supplies no estimate of the error on a full network.

`IllPosed` identifies incompatible data or objects (e.g., a pipe whose elevation difference between its nodes exceeds its length, field `elevation_m`), initially pressureless components, and structural rank defects. `NotConverged` provides the reason, the number of iterations, and the name of the worst evaluated equation. When a residual is available, the report gives its signed value with its unit and its dimensionless magnitude. A physical balance remains in kg/s even when its line is occupied by a pressure anchor. The residual of this anchor is then a distinct quantity in Pa. At the time of factorization failure, the diagnosis distinguishes between structural rank defects in non-zero inputs and numerical pivot failure. Only a verified solution exposes pressures and flows. The result includes the reference volumetric flow rate and velocity indicators-Reynolds, Darcy, and Mach-per cell.

After an explicit topology change, a newly isolated zone with no injection may retain the last pressure at one of its nodes. A continuation call records the anchors and signals the affected zones. The initial solver always requires a prescribed pressure by component of the declared topology.

During Newton iterations, the pressure dependency graph is reconstructed at accepted iterations based on local derivatives. One equation linking two pressures is derived, while another equation involving a single pressure provides a reference for that side. A zone without reference, without injection, and with negligible flow crossing its boundary maintains the pressure from the previous iteration. The anchoring replaces a solver line and the original mass balance remains verified before publication. It is removed if the zone regains a reference. A zone with demand that temporarily closes may reopen during Newton iterations or continuation.

Device operating modes are read from the obtained state. Two regulators on the same contracted points and at the same setpoint without deadband have an indeterminate sharing if one can supply flow and the other receive it while pressures remain unchanged. This control applies also when a pipe feeds their upstream side. The diagnostic identifies the branches. Flow limits that set individual flow values remain acceptable. A technical limit violated at a point that satisfies its setpoint remains visible in the mode and the device warning.

The tests compare the complete Jacobian to finite differences, verify the positivity of the step, the residual after continuation, parallel reproducibility, orientation invariance, and the balance of 1 000 small meshed networks. [Steady-state tests](../../../back/crates/gazflow-core/tests/steady_l4.rs)

## GasLib benchmarks

The `steady_gaslib` benchmark loads topologies prior to measurement and times the complete solution process, including structural preparation, symbolic analysis, and diagnostic generation. It compares a cold run with a neighboring run featuring 1% increased outlet flows and a cold state at initialization. The temperature is 288.15 K. The gas is pure methane evaluated either directly via GERG or via a pressure-based table constructed off-measurement, spanning from 1 to 250 bar absolute with 121 nodes. Friction is modeled using the Colebrook-White equation in both regimes. The performance benchmark thus uses its own closures for GasLib-135, reusing its reduced topology and case V4 conditions.

For GasLib-582, the benchmark preserves passive components and imposes 60 bar absolute per component. Each unanchored outlet extracts 0.02 kg/s. The benchmark GasLib-4197 loads [a separately verified passive scenario](../validation/benchmarks/gaslib4197-passive/README.md) that imposes a single pressure per component, retains the six fixed losses traversed, and enforces the published limits. The three benchmarks select the parallel assembly with four Rayon lines, as specified in the script CI. The measurements below are performed locally on an Intel Core Ultra 7 155H (x86-64), using Rust 1.88 within Docker.

```sh
RAYON_NUM_THREADS=4 cargo bench --locked --offline -p gazflow-io --bench steady_gaslib -- \
  --noplot --warm-up-time 0.1 --measurement-time 0.5 --sample-size 10
```

| Network | GERG direct cold / hot | GERG tabulated cold / hot | Iterations cold / hot |
|---|---:|---:|---:|
| GasLib-135 | 6.49 / 3.97 ms | 5.20 / 2.22 ms | 6 / 2 |
| GasLib-582 | 12.38 / 7.13 ms | 7.38 / 4.96 ms | 5 / 2 |
| GasLib-4197 | 77.46 / 51.24 ms | 41.67 / 42.83 ms | 4 / 2 |

Cold evaluation times in direct and tabulated modes are below the targets of 10, 50, and 300 ms for the three scenarios measured. On the same machine with eight physical cores (six P, two E, no SMT sibling selected), GasLib-4197 achieves 76.10 / 42.00 ms in direct and 46.92 / 36.98 ms in tabulated mode, at cold and then hot conditions. These medians characterize two local configurations. For GasLib-135 in GERG direct, comparing one and 32 equal cells per pipe yields a maximum relative pressure deviation of `2,2364e-6` and a maximum absolute flow deviation of `2,6854e-4 kg/s` at pipe outlet discharges. The one-cell mesh thus maintains the required accuracy in this steady-state isothermal scenario.

The initial synthetic scenario of GasLib-4197 is retained as a rejected case. Its anchoring of the isolated node `sink_178` at 60 bar absolute contradicts the published upper bound of 47.01325 bar absolute. Unit verification of this bound thus demonstrates incompatibility between the full scenario and the declared limits. On the sole hydraulic equations, nominal computation stagnates at a maximum residual of `5,234e-4`, despite a relative balance below `7,2e-15`, both in direct and tabulated modes.

The separate hydraulic diagnosis scans demand factors of 0, 0.01, 0.1, 0.25, 0.5, and 1. The entire network fails at all these points. The component `pipe_1708`, whose equation exhibits the largest global residual at full load, comprises 886 nodes and 905 links. Isolated with the same boundary and same withdrawals, it converges at all six points. At full load, both regimes achieve pressures between 59.32 and 60.86 bar absolute in six iterations at cold conditions.

In the `resistor_20` component (776 nodes, 826 links), the 64 oriented pressure branches converge into an auxiliary preparation. All obtained points violate the flow direction of at least one resistance and one nodal ceiling. The search does not demonstrate hydraulic infeasibility of the component. [Certificate and results of the 64 branches](../validation/diagnostics/gaslib4197-fixed-loss-branches/README.md)

To reproduce the diagnosis, add `GAZFLOW_L4_STEADY_DIAGNOSTIC=4197` to the benchmark environment within Docker. The values `4197-pipe` and `4197-resistor` limit this diagnosis to each component. The normal measurement command uses the bounded conditions of the new benchmark and preserves all passive elements.

[GasLib-135 reduced case](../validation/cases/v4_pandapipes_gaslib135/README.md) [Benchmark procedure and cases](../../../back/crates/gazflow-io/benches/steady_gaslib.rs)

## Pressure and linepack at end of time step

For each bounded node and each accepted end of time step, the [engine balance](../../../back/crates/gazflow-core/src/transient/balance.rs) evaluates available margins in pascals. The low margin is $p-p_{min}$ and the high margin is $p_{max}-p$, expressed in absolute pressure. The smallest value across all bounds is preserved with the node, the bound, the pressure, and the time instant. It may occur on a node different from the node with the lowest network pressure.

A strictly negative margin counts as a gross violation. Multiple simultaneous violations count as only one time step. The balance also retains the worst margin from the first step in violation. In case of equality, the earliest date prevails, followed by the lexicographical node identifier and the lower bound. Decision thresholds specific to an acceptance test remain distinct. Coverage counts complete, partial, and missing end-of-time-step events only on nodes with at least one bound. Without a bound, coverage is unavailable. The number of bounded nodes is provided separately.

The initial state, rejected trials, and internal steps are excluded. An accepted but unpublished time step contributes to the balance. No continuous crossing is identified by this mechanism. A positive margin on an interrupted horizon does not provide information about the subsequent evolution. Previous results without this balance remain readable. Linepack is tracked independently in kg. The interface records the dip below the published minimum only if inventory coverage is complete and outputs are available.

The [comparative test](../../../back/crates/gazflow-server/tests/api_v2/extended.rs) imposes a pressure of 50 to 49.4 then 50 bar abs over 120 s. With a lower bound of 49.7 bar abs, the five time steps from 40 to 80 s are in overshoot, with −0.30 bar at 60 s. A readout at 120 s is sufficient to update the balance. [CLI check on GasLib-11](../../quickstart.md#run-calculations-from-the-command-line) · [Effect of schedule on minima](../validation/transient/b13/pointes/minima.md).

## Budget D14 on complete networks

The [transient service](../../../back/crates/gazflow-study/src/transient.rs) accepts the pressure table from the benchmark by explicit choice. The closure is isothermal and composition is constant. The 121 pressure nodes cover pressures from 0.1 to 25 MPa abs. The same table is used for hydraulic initialization and transient simulation. Normal conditions and automatic mesh selection preserve direct evaluation. The study fingerprint includes the mesh. Outside the mesh, the tangent extends the curve. [Comparison of direct calculation and table on CLI](../validation/transient/b13/pointes/campagne/cli.md).

On December 21, a simulation within 5 to 10 s is sufficient for the calm day from 135 to 300 s with time steps. A budget of 2 s is preserved as a historical reference for optimization. On the same mesh, the [series with temporal regulation](../validation/transient/b13/pointes/campagne/README.md) checks deviations at common hours. The [minima on different meshes](../validation/transient/b13/pointes/minima.md) require separate control.

The table compiles historical records. Each result depends on the scenario, version, and station. The [most recent timings](../validation/benchmarks/d14-full-networks/README.md) separately document comparisons with unchanged scenario and time step.

The initial campaign uses an Intel Core Ultra 7 155H (x86-64), six performance cores and two efficient cores pinned, Rust 1.88 in Docker and IPOPT 3.11.9 for NoVa. The benchmark controls inventory of complete GasLib files before and after conversion. Steady-state durations are medians of five cold starts. They include preparation and solution, with import and construction of the unmeasured table. Rejection times are used solely for diagnostics. Measurements on passive or reduced variants are reported in the previous section. [Protocol, commands, inventories, and D14 records](../validation/benchmarks/d14-full-networks/README.md)

| Target of §5.3 | Nodes / arcs | Budget | Boundary and result |
|---|---:|---:|---|
| Isothermal steady-state GasLib-135 | 135 / 170 | < 10 ms | Public announcement issued, 29 stations in bypass. 6.660 ms at first passage, 18.870 and 28.537 ms at restarts under heavy load. |
| Isothermal steady-state GasLib-582 | 582 / 609 | < 50 ms | Public announcement issued, five stations in service. Failure, structural rank 574/575 after 178 ms. Full synthetic with distinct controls, 29.417 ms at first passage and 107.773 ms during restart under load. |
| Isothermal steady-state GasLib-4197 | 4 197 / 4 466 | < 300 ms | Prior run without accounting for fixed valve losses without reference flow. Public announcement issued, CDF controls imposed. Initialization failure due to missing reference flow for terminal losses of valves (data absent from GasLib format, common density declared by benchmark but not published), 151 ms at rejection. Synthetic run with declared loss data, convergence failure after 4.118 s. |
| Isothermal steady state and quality GasLib-582 | 582 / 609 | < 500 ms | Two acceptance tests, exchange with the ground, stations in service. Hydraulic cold calculation failure, 552 ms until rejection. Full synthetic completed after correction of flow recovery, five converged solutions, median 28.619 s. Budget exceeded. |
| 24-hour controlled transient GasLib-135 | 135 / 170 | < 2 s | Public announcement issued, 3,533 cells, 288 accepted steps without rejection. First passage at 81.077 s with 5,184 factorizations. Contraction of branchings reduces this number to two. Budget exceeded during this campaign. |
| 24-hour controlled transient GasLib-582 | 582 / 609 | < 10 s | Public announcement issued, steady-state initialization failure after 663 ms, structural rank 1,810/1,811. Full synthetic completes 24 hours in 189.532 s with 896 cells. Budget exceeded. |
| 24-hour controlled transient GasLib-4197 | 4 197 / 4 466 | < 120 s | Prior run without accounting for fixed valve losses without reference flow. Public announcement issued, same CDF controls. Initialization rejected due to missing reference flow for valve losses, after 126 ms. Synthetic variant, initializer convergence failure after 10.042 s. |
| N−1 complete, GasLib-582 | 582 / 609 | < 20 is hot-start | Publication of nomination. The nominal fails and prevents the hot start campaign. All 641 cases have a result, including 96 isolations, 8 proven impossibilities, and 537 unresolved cases. Cold diagnostic campaign: 42.450 s on eight threads under load, 59.761 s on four threads. Hot synthetic run: 22.803 s with 259 isolations and 382 unresolved cases. |
| NoVa, GasLib-135 | 135 / 170 | < 5 s | Publication of nomination, physical conditions of benchmark D14, one configuration examined, feasible point replayed. The reference nomination study, at perfect gas and with anchor covering the fuel, remains `not_found` ([complete nominations](../validation/nominations/README.md)). 3.892 s on four threads, then 6.564 s on eight threads under heavy load. Target not confirmed. |
| Tabulated gas state, Z and derivatives | EOS object | < 0,2 µs | 0.111 µs in pressure, 0.088 µs in single-source pressure-temperature, 0.058 to 0.130 µs for local isothermal splines. Binary thermal: 0.151 then 0.304 µs, target not confirmed. Public ternary thermal: 0.874 and 0.898 µs at last runs, outside budget. GERG direct complete: 1.585 / 5.364 / 14.302 µs for 1, 5, and 21 constituents. Measurements on a core from the same node. |

The transient simulations in this table use TR-BDF2 with adaptive control between 60 and 300 s and mesh sizes up to 2 km. The initial profile of the complete GasLib-135 identifies an inclusive cost of 48.1% for local closure at assembly and 11.9% for numerical LU factorization. Heavy-load restarts reveal local node dispersion. [Profile 135](../validation/benchmarks/d14-full-networks/README.md#full-gaslib-135-transient-profile) · [EOS Measurements](01-gas.md#evaluation-cost) · [Details of thermal tables](01-gas.md#local-thermal-tables-with-multiple-sources)

The following tests on 135 address two distinct questions.

* At a maximum step size of 300 s with doubling, the [direct comparison D14](../validation/benchmarks/d14-full-networks/README.md) measures the combined effect of the prepared table and reuse of working tables between `16bf133` and `fe2a512` on two threads. The 42 executions preserve 288 steps, 1,728 stages, and result fingerprints. The 2 s budget is exceeded. The two previous campaigns isolate each modification on the same shared node. Their gains do not add up.
* The [temporal tests B13](../validation/transient/b13/README.md) modify the controller or its maximum step. The ceiling of 3 600 is set on the calm day, bringing the calculation back to 24 steps. The comparison with the imposed steps of 150 and 75 is made on common 24 dates. It does not control intermediate extrema and does not qualify the campaign budget at 300 s.

## First transient Euler step

The implicit Euler step uses the same mesh as the steady-state state. It associates a flow rate to each pipe node and reuses the algebraic laws of components. Continuity equations at internal points belong to the cells. Those at network ports account for signed inflow and outflow rates. A boundary pressure is imposed at the current step. The previous volumetric densities remain those of the accepted state. After closing a valve, the volume of an isolated pipe provides the pressure reference through its mass balance.

A zone without pipe and without imposed pressure may become isolated by closed components. If it carries no suction, its balances no longer fix its pressure level. The solver retains the initial step pressure `pⁿ` within the bounds imposed by the inlet and outlet component openings. It replaces a single-node balance with `p = pⁿ + δ`. Since zero-flow laws are linear in pressure, the solver deduces the correction `δ` from their opening limits at each iteration. Before publication, it still verifies the physical balance of the anchored node. Anchoring creates no mass.

In the presence of a suction downstream of a closed regulator, the current active system admits no solution. On the "zero Jacobian column" diagnosis, the step attempts pseudo-transient continuation. The accepted state satisfies implicit equations without fictitious storage. [Regulation contract](../../../back/crates/gazflow-core/tests/regulation_contract.rs) · [Newton](../../../back/crates/gazflow-core/src/steady/newton.rs)

The [calculation of `TransientState::linepack_kg`](../../../back/crates/gazflow-core/src/transient/study.rs) evaluates the initial inventory using the densities from the starting profile. On each pipe of cross-section A and length L divided into N uniform cells, the contribution of a cell is A (L/N) (ρ_left + ρ_right) / 2. The density at a given point may differ depending on the side of the cell during the transport of mixtures or heat. The sum covers all pipes, including isolated ones. A missing profile renders the total unavailable. The [initial inventory test](../../../back/crates/gazflow-core/src/transient/balance/tests.rs) checks interfaces with distinct densities. The balance calculation does not re-evaluate the gas and does not modify either the equations or the acceptance criteria.

The initial and each-step published inventory [at each time step](../../../back/crates/gazflow-core/src/assembly/system/transient.rs) uses the same compensated sum of Neumaier. At each addition, a second accumulator conserves the rounding loss. This loss is added once at the end of the route. Thus, in the [steady-state test](../../../back/crates/gazflow-core/tests/transient_network.rs), subdividing the uniform pipe into 128 parcels preserves the single parcel inventory to the bit. The division by 128 is exact in this test. On the [reference mesh trajectory](../../../back/crates/gazflow-core/tests/transient_reference.rs), the test conserves the three historical readings by summing the cell masses in the original pipe order. To verify the published inventories at 33 time instances, it multiplies each already rounded cell mass by 2⁵². In this example, the 31 values are between 1 kg inclusive and 2²⁰ kg exclusive. After multiplication, each value is therefore an integer. Their exact sum fits in 77 bits. The test rounds this total once in double precision and then restores the unit by dividing by 2⁵². It requires exact equality with the published inventory, both sequentially and in parallel.

The [check on 4,197 nodes](../validation/transient/c05/pilotage42/README.md#inventory-published) recomposes the balance by difference between two inventories and the cumulative exchanges. It verifies the exported result using a distinct arithmetic. It remains dependent on the densities and exchanges computed by the solver.

The step provides the variation in linepack, the mass crossing the boundaries after deducting fuel and the defect of their discrete identity. The ratio also controls the cell continuity residual with the balance tolerance. Its relative scale uses the two linepacks divided by the step and the magnitudes of the port flows. The dimensional defect remains available in kg/s. The assembly preserves the original sparse columns and adds an outlet flow per pipe. The two cell residuals are obtained using four automatic derivation paths.

For an inertial cell, the time step must exceed `Δx/(2 Λ)`, where `Λ` is the smallest magnitude of the characteristic speeds at the two ports. For the isothermal Euler equations with convective transport, `Λ = c − |v|` at the port, with `c² = (∂p/∂ρ)_T`. The alternatives are `c² = dp/dρ_s` along each port’s isentrope with `pipe_storage: isentropic`, or the adiabatic sound speed `c_s(p, T_réf)` from the EOS, the fastest possible, with `pipe_storage: thermal_relaxation` (the subsonic check `|v| < c` then retains `c_T`, the slowest) ([thermal relaxation storage](02-pipe.md#thermal-relaxation-storage)). In the latter case the minimum step decreases by a factor of `c_T/c_s`, a reduction of about 20 % for methane at 70 bar. The initial equilibrium check already evaluates it using the starting values for the first step. Without convective transport, the model characteristics are `±c`. The comparison takes place before the solve and on the candidate state. The scalar limit corresponds to the upstream coefficient `(C − 1/2)/(C + 1/2)` of the box scheme with frozen speed, where `C = Λ Δt / Δx`. For the nonlinear system, this mesh check applies in the subsonic regime. [Fokken et al., §3.2](https://www.cambridge.org/core/journals/european-journal-of-applied-mathematics/article/efficient-simulation-of-coupled-gas-and-power-networks-under-uncertain-demands/ED11027369F0BD1F57CC41D2BA680CF0) · [Kolb, Lang and Bales, scalar analysis](https://link.springer.com/article/10.1007/s11075-009-9287-y) · [Transient network tests](../../../back/crates/gazflow-core/tests/transient_network.rs)

### Precision close to rounding

Two numerical precautions use the same work threshold `64 ε`, where `ε = 2⁻⁵²` is the spacing just above 1 in double precision. This threshold reserves additional work for demands located at most six powers of two above this spacing. It does not bound the network error. Scales, equations, and convergence criteria remain unchanged. Default settings deactivate both precautions.

| Operation | Condition |
|---|---|
| Last correction without active component preserved | `relative_tolerance ≤ 64 ε` |
| Last correction with active component preserved | `continuity_tolerance ≤ 64 ε` |
| Compensated summation of exchanges, in both cases | `relative_tolerance ≤ 64 ε` or `continuity_tolerance ≤ 64 ε` |

1. When the complete direction from [Newton](../../../back/crates/gazflow-core/src/steady/newton.rs) has confirmed convergence in the minimum form of an implicit stage outside pseudo-time, the solver may still attempt this direction once. The feedback prior to direction computation remains unchanged. The iteration budget must allow for this. Pressure maintains its margin at the lower bound. The maximum norm between the proposed step and the actually represented step must satisfy the tolerance. If the state changes, an additional full assembly verifies the residuals and the Jacobian, without re-factorization for this trial. The square of the initial residual norm must be a strictly positive normal number. That of the candidate must be finite and at most equal to `(1 − 2 × 10⁻⁴)` times the previous one. In the presence of active organs, the solver recomputes the pressure anchors of the candidate and requires their exact equality. It also re-reads both states, computing the publication modes, including reconstructed flows for contracted links. The modes, the station equations, and the active constraint lists at station must remain identical. Any reading error or discrepancy, even on a coincidence boundary, rejects the correction. If all checks pass, the report counts one iteration and describes the new state. Otherwise, the solver retains the already converged state and its report. Standard checks for rank, Courant, and partitioning remain applicable thereafter.
2. For the [mass balance](../../../back/crates/gazflow-core/src/transient/study.rs), Neumaier's compensated summation retains terms of low amplitude when injections and withdrawals cancel each other. It covers nodal injections and fuel counted negatively. For TR-BDF2, it also sums the signed flow rates at the start and the three weighted terms of the step. The cost is linear in the number of terms with two scalar accumulators. The inventory variation is always computed separately from densities. The accumulations add at each step the net mass thus obtained and the signed deficiency, in double precision, including after a restart.

The [balance on 278 pipes](../validation/planning/bilan52/README.md) isolates the case where only the continuity tolerance requires this treatment. Revision `be49148` compensated exchanges only on a relative criterion. The previous cumulative values remain those from the backup. Therefore, the balances of the new steps and the journal fingerprints may change, even for identical hydraulic states. A perfect restart requires the same executable. This reduction does not restore the terms already lost during the formation of each nodal flow.

The [replication R08](../validation/transient/replication/README.md) controls the effect of consistent rounding across numerous pipes. The [network tests](../../../back/crates/gazflow-core/tests/transient_network.rs) also verify the TR-BDF2 balance of a drawdown ramp with friction and elevation, at relative tolerances of 10⁻⁸ and 10⁻¹⁴.

### Distinguish a sum error from a residual that repeats.

On the [prospective maintenance of GasLib-582](../validation/planning/replan49/README.md), the external balance is controlled from injections and fuel inputs. A [second calculation](../validation/planning/replan49/diagnostic.py) decomposes the daily defect into two terms. For each pipe, it takes the mass variation between the two ends of the interval and subtracts the integral of net flows at its ports. At nodes, it compares this integral to net external exchanges. Density and flow values along the trajectory are re-read in decimal arithmetic with 75 digits.

On variant C, summing the J2 defects in decimal changes the result by approximately 5 × 10⁻²³ kg. Conversely, the cumulative contribution of the single pipe `pipe_1` amounts to 8.93 × 10⁻⁸ kg. The last 36 steps leave densities unchanged. A very small flow discrepancy between the two ends is then sufficient to cause the defect to grow over time.

The [experimental variant E](../validation/planning/replan49/newton.patch) attempts on a solver copy the final direction already available with active components and tolerances from C. It requires the same convergence and residual reduction controls as the procedure above. The modes are then compared step by step. In the [general solver](../validation/planning/newton50/README.md), the continuity tolerance selects this work on active networks, since the observed defect pertains to the local balance. This allows demanding this precision without imposing the same tolerance on other residuals. A global merit reduction does not guarantee a reduction in the accumulated mass defect.

## TR-BDF2 and continuity diagnosis

For a time step duration `h`, TR-BDF2 evaluates the boundaries at times `t`, `t + γh` and `t + h`. The [kernel coefficients](../../../back/crates/gazflow-core/src/transient/integrator.rs) are `γ = 2 − √2`, `d = γ/2` and `w = 1/(2√2)`. The two implicit stages use the same coefficient `dh`. For the inventory `M` of a parcel and the net inflow `Q = ṁ₁ − ṁ₂`, the discrete form is

```text
M_γ   − M_n = d h (Q_n + Q_γ)
M_fin − M_γ = β (M_n − M_γ) + d h Q_fin
β = −(1 − γ)² / [γ (2 − γ)]
M_fin − M_n = h [w (Q_n + Q_γ) + d Q_fin]
```

The [history calculation](../../../back/crates/gazflow-core/src/transient/pipe.rs) forms the BDF correction by the difference between the initial and intermediate stage values, multiplied by `INITIAL_BDF_WEIGHT = β`. The first stage uses the initial flow and the initial momentum rate. The boundary mass and the defect are accumulated at each accepted state. The ratio also provides the maximum continuity defect in kg/s and its ratio to inventory and flow variations. [Integrator ADR and balance identity](../../architecture/adr/l6-tr-bdf2.md)

The [mass control of service C11](../validation/planning/c11-service.md) uses the same weights for each outlet. Letting `q` denote the positive withdrawal in kg/s and `h` the accepted time step in seconds, the delivered mass is `h q_fin` with Euler and `h [(q_début + q_γ)/(2√2) + (1 − 1/√2) q_fin]` with TR-BDF2. At the beginning of the step, the sum of the flows of the pipes arriving at the customer minus those departing uses the accepted profiles in their storage orientation. A verified diverter station also contributes its signed flow without storage or fuel. The sign is positive at arrival and negative at departure. The hydraulic ratio must provide the same flow at both ports and confirm with the state the diverter mode and its pressure equation. At departure, the motor re-reads the steady-state solution only if the balance and its modes have been verified and if the measurement is requested. For a subsequent step, it inherits the ratio from the accepted state. The second half of an adaptive test uses that of the first half. A rejection leaves no ratio stored. In the presence of a port without attributable history, the TR-BDF2 delivery remains unknown at this outlet. Masses are summed in kg per customer and time slot, only for retained steps, including both halves of the adaptive control if retained together. This record is disabled in ordinary transient studies.

On the scalar equation with frozen velocity, the lower bound `Δt_étage > Δx/(2Λ)` ensures a positive upstream coefficient for the implicit Euler scheme. This local criterion does not guarantee monotonicity of the complete nonlinear system. For TR-BDF2, the first trapezoidal stage is non-monotonic, and the solution may exceed the Joukowsky level behind a stiff front, above the floor. Test `tr_bdf2_closure_front_overshoot_is_measured_and_bounded` characterizes this behavior without excluding it. It immediately closes the downstream end of a 1,000 m pipe discharging 2 kg/s (without friction, ideal EOS) and measures the total variation of `p` along the pipe before the reflected wave returns, normalized to the exact Joukowsky jump `ρ c Δv`. At the wall, the last measured jump deviates by less than 1% from this reference. The maximum overshoot of `p` above the floor and the total variation, as a function of the Courant number `c Δt/Δx` of the full time step, are listed below.

| Mesh | Current | Euler, variation / jump | TR-BDF2, overshoot | TR-BDF2, variation / jump |
|---|---|---|---|---|
| 120 cells | 1.77 | 1.0000 | 14 % | 1.40 |
| 60 cells | 2.4 | 1.0000 | 15 % | 1.48 |
| 60 cells | 3.0 | 1.0000 | 15 % | 1.51 |

The Euler test `implicit_euler_closure_front_has_no_cell_to_cell_overshoot` requires a total variation of at most 1.001 times the jump, i.e., the monotonic value at Newton residual precision. A linear independent replay yielded a persistent overshoot of 16–21% and a total variation of 1.46–1.78 times the jump for Courant numbers ranging from 1.8 to 3. The values in the network above are of this order of magnitude, slightly lower. This table measures TR-BDF2 alone, at the imposed time step, with a single Euler step at the jump. The transient study (`simulate`) adds the smooth restart described in [Restart after discontinuity](#restart-after-discontinuity). A 20% jump overshoot threshold and a total variation ratio of 1.6 bracket these three TR-BDF2 tests. They do not guarantee performance on another mesh or another closure speed. [Acoustic tests](../../../back/crates/gazflow-core/tests/transient_acoustics.rs)

The convergence criterion for a cell checks the norm relative to the linepacks and the defect relative to the dynamic terms after an eight-fold rounding margin `ε × inventory scale`. Both measures maintain the same balance tolerance. The ideal EOS directly evaluates the isothermal variation via `Δp/(Rₛ T)` when historical pressure is available. The history correction preserves the effectively stored density value. The raw dimensional and relative ratios remain available.

A `TransientStepper` reuses the symbolic analysis of a CSC pattern of identical structure. On passive branches, it retains a numerical factorization as long as the step ratio remains between `1/1,5` and `1,5`, the scale ratios are within `1/1,25` and `1,25`, and the residual norm decreases by at least half. The control applies these ratios to the last real factorization. A linear search failure triggers a refactorization. Explicitly opened bypass GasLibs have an affine line and benefit from the same reuse, with invalidation if the list of stations or the commanded direction changes. For other retained organs, the solver factorizes the current branch's Jacobian. The result indicates the number of numerical factorizations. The passive ramp test imposes fewer than twelve out of forty steps. [Reuse Sentinel](../../../back/crates/gazflow-core/tests/transient_network.rs)

### Contraction of bypass GasLibs under forced opening

Solving transient inertial stages without convection can eliminate the `p_amont = p_aval` and `m_amont = m_aval` equalities at GasLib bypasses under forced opening. Contraction is reserved for configurations without quasi-steady-state pipe option and whose only retained elements are pipes. The bypasses must form a forest after contraction of connections without loss. No fused group may contain two imposed pressures. Each component must contain an imposed pressure or a pipe with inventory. If these conditions fail, the stations remain explicit, with their rank and circulation controls. The steady-state solution and the initial state equilibrium control also preserve the explicit stations.

The continuity of a fused group is the sum of the nodal balances prior to contraction. The calculation restores signed flows on the tree via the balances of its subtrees. Station ratios use these flows for bounds, direction, and mode stamp. A bypass has zero fuel.

To check the rank after contraction, write `(u, v, r, s)` for the normalized derivatives of the cell momentum equation with respect to the inlet and outlet pressures followed by the inlet and outlet flows. For the homogeneous tangent system, linearized continuity gives `δq_out = δq_in − a δp_in − b δp_out`. Eliminating both flows gives the following local pressure block for outward flows `(δq_in, −δq_out)`.

```text
       1     [ −(u − s a)   −(v − s b) ]
K = ───────  [                         ]
     r + s   [   u + r a      v + r b  ]
```

Its column sums are `a` and `b`. The check requires `r + s < 0`, two strictly negative off-diagonal entries and two strictly positive column sums, with a margin of `64 ε` relative to the numerator sizes. Adding incident blocks, identifying common pressures and deleting prescribed pressure rows and columns preserves strict column diagonal dominance on the remaining incident points. This proves nonsingularity in exact arithmetic. It gives no condition number bound for the full Newton system. If a cell fails the sufficient check, the solver attempts a fresh LU factorization of the assembled Jacobian of the contracted network, including the flow variables.

`contracted_station_bypass_matches_the_explicit_transient_equations` compares pressures, flow rates, and the bypass flow ratio to those of the explicit system and checks the rejection of two anchor points. `forced_open_station_bypasses_preserve_balance_when_contracted` controls the balance over forty time steps, the change in direction, and the rejection of an undefined parallel branch. `sufficient_rank_test_rejects_a_positive_pressure_off_diagonal` verifies that the criterion rejects a positive off-diagonal coefficient. [Comparison of formulations](../../../back/crates/gazflow-core/src/assembly/system/tests.rs) · [Network sentinel](../../../back/crates/gazflow-core/tests/transient_network.rs) · [Rank criterion](../../../back/crates/gazflow-core/src/assembly/system/transient.rs)

## Schedule and time step control

The schedule provides the states at break points and indicates, for each interval, whether the previous setpoint was maintained or whether it transitions to the next setpoint via a ramp. A ramp can interpolate imposed pressures and flows, regulator setpoints, the actual valve opening, or a setpoint from a station of the same type. It preserves identifiers, bypass direction, and station configurations. For a discrete-state valve, the schedule applies opening or closing at the end of the prescribed maneuver duration. A ramp describing the effective coefficient captures the continuous operation of a valve equipped with this law.

The solver terminates at the date of each rupture with the left boundary. After a jump, it resumes with an implicit Euler step without error estimation and resets the factors. The restart step targets the previous step divided by the maximum allowed ratio. A mode change detected between the solved states of a trial triggers an implicit Euler restart on a reduced interval. A change is counted when neither set of active constraints (per component, including active limits at a station) contains the other, or when a station changes class. Boundary sliding is not counted, but a direct jump is (see [piloted organs](10-organes-pilotes.md), section 4.1). A bypass that exits the flow rate bounds of its link (`OutsideEnvelope` on the bypass equation) does not change class. Its law and Jacobian are those of the bypass on both sides of the bound. The saved state indicates the last equations of the components and the active limits of the stations (optional field), enabling this comparison at the first restart.

With `step_doubling`, the [controller](../../../back/crates/gazflow-core/src/transient/step_control/error.rs) compares one full step with two half steps. It uses the mean density at **both ports** of each cell and, when inertia is included, the mean of their signed flows. Thermal modeling adds gas temperatures and, where applicable, wall and ground temperatures. Species fractions do not enter the norm directly. For each component, `a` is the full-step value, `b` the value after two half steps and `atol` its absolute scale.

```text
E = max |a − b| / [(2^r − 1) (atol + rtol max(|a|, |b|))]
```

The order `r` is two for TR-BDF2 without delayed transport and one for Euler, thermal model, or transport of a non-uniform composition. If `E > 1`, the controller rejects the trial solutions. Otherwise, it retains the two half-steps and adds their balances. Each implicit stage, including that of a half-step, must exceed the Courant inverse floor. The calculation signals a failure if the minimal step, the floor, or a dated rupture prevents reducing the step while remaining admissible.

After a rejection due to an error, the step can be reduced again without a lower ratio bound, down to the minimal step of the study and the Courant inverse floor, which remain in effect. The maximum ratio limits only the first attempt of a step (`last accepted step / ratio`) and the subsequent growth. Previously, only a single level of reduction was possible, and the study would stop at `IllPosed` when the error exceeded one, even though the step could still be reduced. A prescribed pressure slope break remains a calendar stop point; it may release the acoustic lag from the ramp. The adaptive isothermal controller prepares the node by geometrically decreasing the steps and then uses an implicit Euler method with an error estimation during recovery. The quadrature defect is half the difference between the Euler increment and the step multiplied by the initial derivative of each cell. The final tangent filters the defect on the differential continuity and momentum balance lines. Algebraic lines maintain a zero right-hand side. The result is normalized using the study's absolute and relative tolerances. The step respects the Euler floor, and the initial attempts continue to respect the ratio bound. TR-BDF2 resumes when the proposed step provides the required reduction margin above its floor. [Diagnostic C5 and refinement](../validation/transient/b02-c5-pressure-slope.md)

When TR-BDF2 is adaptive, without composition or heat transport, with an inverse Courant floor and a maximum step ratio `R > 1`, the controller retains the final date `u` of the rejected trial for mode change. Starting from the last accepted state at `t`, it caps the proposed Euler step at `(u − t)/R` before applying the usual bounds on step ratio, schedule, and floor. These bounds may lead to reaching or exceeding `u`. Each resolution redetermines the active equations and events. If the operating mode remains unchanged, the filtered Euler defect must remain less than or equal to one. This control adds a factorization. On the step where the operating mode changes, the defect is undefined and the series retains an absent estimate. The memorized date is discarded at the actual change, at maturity, at a jump, during a new conditional action, or upon a logical station closure modification. If the change does not recur, `u` remains fixed and the strictly positive minimum step interrupts the geometric decay. The restart ends as soon as `t ≥ u`. An inability to satisfy the bounds or to advance in floating-point remains an error. The date `u` is used to propose steps and certifies no physical crossing. See the [replay C4 and C5](../validation/transient/b13/README.md#switching-replay-on-27-december-2026).

After a confirmed switch verified by the Euler restart step, the first adaptive trial follows TR-BDF2 with its ratio bound. If this trial fails the local control, it is counted among the rejections. The new trial may start at the minimum admissible Euler step, with the same filtered defect. The imposed step and handling of declared jumps retain their operation. [Diagnostic C4](../validation/transient/b03-c4-station-restart.md) If the final time rounding consumes a grid margin, the controller advances the cut by a floating-point value as long as both steps still satisfy the floor and imposed ratio. Only the last stage of the published state constructs the complete result (mesh diagnostics, warnings, normal flows). The other stages and trials perform the same potentially failing calculations in the same order and fulfill only the fields required by step control, balances, and checks. With parcel tracking, all stages retain the complete result. The published result remains unchanged bit by bit (test `transient_reference`). [Network sentinels](../../../back/crates/gazflow-core/tests/transient_network.rs)

### Restart after discontinuity

At a declared calendar step, the controller resets the factors and sets an initial implicit Euler step equal to the previous step divided by the maximum ratio. After this single step, TR-BDF2 still exceeded the 15–20% plateau in the following tests. The controller thus extends the restart as long as at least one pipe presents a stiff front.

For a pipe of at least 21 cells, `N` is the number of points, `Δᵢ = pᵢ(t) − pᵢ(before the jump)` and `p̄` are the current pressure averages. The function `front_is_steep` requires simultaneously

```text
V = Σ |Δᵢ₊₁ − Δᵢ| > 10⁻⁵ p̄
max |Δᵢ₊₁ − Δᵢ| > max(0.05, 3/(N−1)) V
```

The term `3/(N−1)` avoids considering a smooth variation on a sparsely meshed pipe as stiff. The counter `TransientSeries::restart_euler_steps` counts accepted restart steps. Each restart is limited to 64 steps. Euler steps that smooth a declared discontinuity remain without local estimation. They grow at most according to the maximum ratio and the requested ceiling, subject to the calendar and the Courant floor. An internal mode-only switch does not trigger this front tracking.

The [restart tests](../../../back/crates/gazflow-core/tests/transient_restart.rs) follow an instantaneous closure until 97% of transit time. The table compares results before and after restart extension, with 4 to 23 Euler steps in the relevant tests.

| Case | Overshoot | Variation / jump | Accepted steps |
|---|---|---|---|
| imposed step, 120 cells, 68 steps / transit | 17.8 % → < 0.01 % | 1.52 → 1.0001 | 77 → 77 |
| imposed step, 60 cells, 25 steps | 20.0 % → 0.02 % | 1.67 → 1.0004 | 35 → 35 |
| imposed step, 60 cells, 20 step | 20.5 % → 0.22 % | 1.72 → 1.0049 | 30 → 30 |
| doubled, 120 cells, max transit/20 | 17.5 % → 1.8 % | 1.66 → 1.047 | 30 → 30 |
| doubled, 60 cells, max transit/10 | 14.7 % → 0.5 % | 1.49 → 1.013 | 20 → 20 |

These doubled-restart tests use a relative tolerance of 10 to observe the effect of the floor on an unresolved front. During restart, integration is first-order in time and spreads the front over approximately 20 cells. The wall jump is preserved in this case. The ramp test `transient_reference` remains unchanged to the octet.

### Optional acoustic front diagnostic

The [one-step forecast](../../../back/crates/gazflow-core/src/transient/step_control/front.rs)
uses the signed mass flow and pressure increments relative to a pre-jump
state. It is defined on a uniform horizontal frictionless pipe with
constant area A and isothermal sound speed c, neglecting convection.
For each direction it transports the pressure component
`(Δp ± c Δq/A)/2` at speed ±c. It holds the incoming characteristic fixed
at the current endpoint and lets the outgoing one leave freely. Each
direction therefore has a scalar box recurrence, even for one cell.

For a nominal step h, the diagnostic requires `d c h / Δx > 1/2`
where `d = 1 − 1/√2`. Let E be implicit Euler over time d h on this
scalar problem. The [TR-BDF2 stability function](../validation/front90/protocol.md)
gives the forecast `E² + √2 (E² − E)` without solving a coupled system.
The Rust function `transient::front::Screen::assess` reports excess above
and below the current range of each characteristic in Pa. Its
`at_risk()` flag uses 5% of that range and ignores components whose range
is at most 10⁻⁵ times mean absolute pressure. This diagnostic has no effect
on production stepping. A clear flag cannot guarantee subsequent accuracy
when the step changes, reflections or new forcing arrive, or errors
accumulate. See the [front experiments](../validation/front90/README.md)
for pressure, flow, timing and numerical diffusion results.

### Fixed-step operation mode

With `step_control.adaptive = false`, the transient calculation targets the maximum step size. Excluding restarts and additional trials, a backward Euler step requires one stage solve and a TR-BDF2 step requires two. The `normalized_error` field remains absent. Schedule breakpoints can shorten the step. If Newton fails, including during an Euler restart, the controller halves the step subject to the minimum step and inverse Courant lower bound. It then increases the step at the maximum ratio until it reaches the requested size. Reductions are counted in `rejected_steps` and logged in `step_reductions` with `time_s`, `failed_seconds` and `retried_seconds`. Failure at the minimum step stops the study. In fixed-step mode, discretization error must be checked by refinement.

On the meshed network of `transient_reference` (demand ramp, 1 200 s, cell of 1 km), with an imposed time step of 40 s against doubling (relative tolerance 0.01, time step from 1 to 40 s), the maximum norm deviation at seven common time instances amounts to 55.85 Pa on nodal pressures (1.1 × 10⁻⁵ from anchoring at 5 MPa) and 0.04798 kg/s on flow rates at pipe nodes. The test `imposed_step_stays_within_the_measured_gap_of_the_adaptive_reference` sets 56 Pa and 0.048 kg/s as bounds. The test `a_newton_failure_halves_the_imposed_step_then_returns_to_it` limits Newton's method to eight iterations to trigger failures and verifies the reduction followed by recovery.

### Conditional events (step 4B)

An event reads a computed quantity at the end of each accepted step: a node pressure (Pa) or an element inlet flow rate (kg/s, positive from `from` to `to`), re-read in `TransientState`. It carries a threshold, a direction (`above` or `below`), an optional hysteresis rearm threshold on the safe side of the threshold, a time tolerance `time_tolerance_s`, an optional delay `delay_s`, and an action. Actions are existing programmed commands (`open`, `close`, `regulate`), including station commands, such as shutdown. Their effect is that of `Event::apply` in API v2.

**Arming.** The triggering condition is strict. A value equal to the threshold does not trigger. At the first state, the event is armed if this condition is false. It de-arms after a trigger. At the end of an accepted step, it re-arms upon reaching or exceeding the rearm threshold on the safe side. Equality suffices for re-arming. A missing observation leaves the event de-armed until a safe-side return is detected. In the absence of a distinct threshold, the triggering threshold also serves as the rearm threshold.

**Location.** When the resolved end of a test lies on the triggered side of an armed event, the controller searches for a shorter interval by subdivision, until the time tolerance is reached. Subdivision tests contribute to the stage counter. They keep the count separate from integration rejections. The triggering and value remain those of the first accepted state on the triggered side. No interpolated state commands a component.

Each test reduction must yield a strictly representable end date strictly between the start and end of the current test. The controller adjusts the subdivision to the schedule with the same reserve as during the next attempt, then accounts for the rounded date. After a jump, the available duration must allow Euler restart, and if time remains, return to the integrator. Without an admissible subdivision, location signals its limit. In case of Newton failure, the engine returns the failure on the interval. The [restart case B04](../validation/transient/b04-conditional-events.md#restart-after-a-jump) checks that the same subdivision does not repeat.

The controller also examines the intermediate stage of TR-BDF2, and when it accepts both half-steps, it records their connection point and intermediate stages. If the endpoints of a step remain on the safe side while an intermediate stage indicates a possible crossing, it attempts to place an endpoint earlier. A standalone stage marker executes no action.

**Action Order.** Events observed on the same state all read that state before the first action. Triggers are listed by instant, then by declaration order at the same instant. The action takes effect at the trigger instant plus the delay. At the same action instant, the scheduled calendar is applied first, followed by conditional actions in declaration order, including if their delays differ. If multiple actions write the same component command, the last one in this order prevails. The sample at the action instant carries the left boundary. An effective command change follows the restart of discontinuities. An action at the end of the horizon or after it remains published without modifying the calculation.

**Unresolved intervals.** The time step remains above the minimum of the study and the inverse Courant limit of the method. If a crossing between endpoints cannot be bounded within the tolerance, the engine publishes the event with `tolerance_met: false`, applies the control action based on the accepted observation, and signals the interval `time_tolerance`. If an internal reference case persists on a time step that the controller can no longer shorten, the interval is `interior_witness` and no action is applied for this single reference case. The absence of an endpoint value gives the reason `missing_observation`. Each of these reasons makes `conditional_monitoring.status` equal to `unresolved`. The status `sampled` indicates the absence of any signaled interval on the available observations. A complete crossing between examined states may go unnoticed. No status establishes continuous compliance with limits.

**Modes.** The [B04 tests](../validation/transient/b04-conditional-events.md) take the imposed time step as reference. In adaptive mode, test `the_adaptive_controller_brackets_the_crossing_too` bounds the crossing with an action having no effect. A maneuver that modifies the flow rate may still lead to a shutdown `IllPosed` if the local error exceeds the floor tolerance. [Limits](../limitations.md)

The [controller tests](../../../back/crates/gazflow-core/tests/transient_events.rs) replay a day of 24 h with three maneuvers, at the imposed time steps of 300 and 150 s. They require a single trigger within a maximum interval of 10 s and a difference of at most 10 s between the two trigger dates. The flow rate through the closed valve must be zero. The balance thresholds are `1e-12` of stored mass per time step and `1e-11` in cumulative terms. Other cases cover a known crossing ramp, hysteresis, delay, flow rate thresholds, simultaneous controls, an internal excursion, and an initial observation absence.

### Full day on GasLib-582 (work package 2C)

The [24-hour test](../../../back/crates/gazflow-io/tests/transient_day_582.rs) uses the synthetic low-flow scenario from benchmark D14. Each outlet draws 0.02 kg/s before modulation, and a second inlet injects 0.02 kg/s of pure methane. The pressure anchor absorbs the balance. The [hourly profile](../../../back/crates/gazflow-io/tests/support/day_profile.rs) modulates the withdrawals according to `1 + 0,1·sin(2πt/86 400)` with linear interpolation. TR-BDF2 uses an imposed time step of 300 s, mesh elements of at most 2 km, and detailed outputs at round hours.

The December 6, 2026, record shows 896 parcels, 313 accepted steps including 24 detailed ones, 18 rejections, and no recorded reductions. The accumulated mass defect amounts to `4,65e-8 kg` for a tolerance of `1e-7 kg`. The maximum per step, `1,28e-8 kg`, is published for descriptive purposes. The threshold of `1e-8 kg` for small networks remains specific to those networks. This day differs from the [load benchmark at 12 h](../validation/benchmarks/temoin-582/README.md) and from the published nomination `nomination_mild_618`, whose initialization failed in the historical campaign.

### Results on demand

With `TransientConfig::retain_outputs_only`, the series retains only the grid samples and the last one (which holds the cumulative balances). `TransientSeries::accepted_steps` includes all steps. By default, all steps are preserved.

`TransientConfig::output_times_s` defines the output grid (breaks in the schedule, which API v2 already adds for `output_times_s`). Outside the grid and at the final instant, the last stage of each step does not build the detailed result (`TimedSample::detailed` false). The state, the chaining of cumulative balances, and the sequence of steps remain identical, and the grid samples match bit-for-bit with those from a calculation without the demand (test `results_at_the_output_instants_do_not_depend_on_computing_on_demand`). Parcel tracking and thermal transport preserve the complete result at each stage.

The [API v2](../../architecture/api-v2.md#transient-calculations-over-http-and-websocket) publishes by default each accepted step via the observer, without preserving internal state history. With `output_mode: requested`, it activates hydraulic-only results on demand. In thermal or quality modes, it filters outputs after each step calculation. At identical schedule and settings, the selection preserves values published at common instants. Adding new instants may alter step partitioning and profile interpolation. A comparison between the two modes thus conserves `output_times_s` and only varies `output_mode`. The [24-hour test](../validation/README.md#on-demand-transient-output) separately measures the number of accepted steps and the archive volume.

The memory allocated to outputs depends on the number of published results and the network size. The server retains these results until archiving and also keeps the current flow frames for late connections. Reducing outputs does not limit the growth of transport parcels.

For a given initial state, the series reports the box residuals by setting temporal derivatives to zero. It also measures the differences between connection pressures and stored pressures, and between stored densities and those from the EOS. A physically inconsistent history may serve as an initial condition, with its diagnostic. At the start of a steady state, the [machine control](../validation/transient/b14/equilibre-initial.md) reevaluates its local unknowns in SI using the zero-time commands.

### On-board estimator (option `error_estimator: "embedded"`)

For TR-BDF2 without restart or rejection, doubling the time step incurs six implicit stages per accepted step. The option `solver_options.step_control.error_estimator = "embedded"` replaces this with the on-board TR-BDF2 estimator (Hosea and Shampine, *Appl. Numer. Math.* 20, 1996 and Bank et al., 1985), which incurs only two stages. The default mode remains `step_doubling` (the stamp value is omitted).

The deposit formulation (trapezoidal stage with weight `d·h`, then BDF2 stage with weight `d·h` and `INITIAL_BDF_WEIGHT`) is equivalent to `y_{n+γ} = y_n + d·z₁ + d·z₂` and `y_{n+1} = y_n + w·z₁ + w·z₂ + d·z₃`, with `γ = 2 − √2`, `d = γ/2`, `w = √2/4` and `z_i = h·f(Y_i)` in the differential formulation. Test `derivative_history_does_not_need_the_previous_derivative` verifies that reconstructed `z₃` equals `h·f(y_{n+1})` on a linear problem. The third-order weights `b̂ = ((1−w)/3, (3w+1)/3, d/3)` satisfy `Σb̂ = 1`, `Σb̂c = 1/2`, `Σb̂c² = 1/3` and `b̂ᵀAc = 1/6` for `c = (0, γ, 1)`. The rows of the stage matrix `A` are `(0, 0, 0)`, `(d, d, 0)` and `(w, w, d)`. Here, `Ac = c²/2` is component by component. Test `embedded_weights_satisfy_the_order_conditions` verifies the four equalities. Estimation `(b − b̂)·z = ((4w−1)/3)·z₁ − z₂/3 + (2d/3)·z₃` estimates the local error of `y_{n+1}` without a guaranteed upper bound.

In the algebraic-differential system, the controller reconstructs increments from stage states, `z₂ = (y_{n+γ} − y_n)/d − z₁` and `z₃ = (y_{n+1} − y_n − w·z₁ − w·z₂)/d`. The latter does not depend on `z₁` (`z₃ = (y_{n+1} − y_n − (w/d)(y_{n+γ} − y_n))/d`), which gives the FSAL property without deriving the system. The term `z₁` of the next time step is the `z₃` of the previous time step, multiplied by the ratio of time steps (the `z` equal `h·f`). The estimation applies only to the differential components of the norm of the two-step doubling (mean cell densities and mean cell flow rates with inertia), with the same absolute tolerances; the relative tolerance applies to `|y_{n+1}|`. At the first time step, after Euler, a restart, a mode change, or a Newton failure, `z₁` is missing. The controller falls back on the two-step doubling, whose last half-step provides the `z₃` of the next step. Transport of parcels with non-uniform composition or thermal properties (delayed coupling, order one) preserves the two-step doubling. Before any Euler restart, an onboard rejection conserves the `z₃` from the initial state for the new trial. After at least one Euler restart during the simulation, a rejection by the onboard pair triggers an independent verification at the same time step. The derivative and factors are reset. The doubling recalculates the full step and both half-steps with the same tolerances. Only the solution of the two half-steps can be accepted. If this also fails, the step must be reduced or the calculation stops at the minimum step size. A rejection by doubling cannot trigger the same independent verification in a loop.

The kernel counts each rejection in `rejected_steps` and each verification in `embedded_rechecks`. The restart criterion is based on the history of the current simulation. Its effect may therefore last beyond the first front. The [closure trials](ruptures57.md) measure the overshoot, the variation, and the number of steps, independently of the local norm.

The order for `resize_factor` remains two, i.e., the exponent `−1/3`. The estimation is a `O(h³)` (local error of a second-order solution), as the doubling difference divided by `2² − 1`. The order test (`embedded_estimate_follows_the_true_local_error`, `y' = −y + sin t`) gives a ratio of estimation/true error between 0.7 and 1.5 for `h` ranging from 0.4 to 0.05, and a division by 6 to 10 at each half-step.

With the on-board controller, the full time step is published. The doubling preserves the solution of both half-steps without extrapolation. In asymptotic second-order regime, the local error of the full step can reach approximately four times that of the two half-steps over the same interval. The theoretical reduction factor of the step is then close to `4^(1/3) ≈ 1,6` at equal tolerance. The on-board error estimate remains crude, without Hosea and Shampine's stiffness filter, and may overestimate the errors of stiff modes.

#### Analytical control on a stiff decay

On `y′ = λy` with `y₀ = 1` and `z = hλ`, the intermediate stage equals `(1 + dz)/(1 − dz)`. When this is substituted into the two weight combinations, the advanced value `R` and the raw signed estimate `E` are obtained.

* `R(z) = [1 + (1 − 2d)z] / (1 − dz)²`
* `E(z) = (3√2 − 4)z³ / [6(1 − dz)²]`

Near zero, `R(z) − exp(z)` and `E(z)` have the same dominant term of order three. When `z` tends toward negative infinity along the real axis, the true error tends toward zero while `E(z) ∼ √2 z / 3`. At `z = −100`, the error is approximately −0.04406 and the estimate is −44.08. Test `raw_embedded_estimate_overstates_the_error_of_a_stiff_decay` compares the algorithm against rational expressions with four values of `z`.

This estimator's limit is studied by [Hosea and Shampi ne, 1996](https://www.sciencedirect.com/science/article/pii/0168927495001158). The scalar case neither allows assigning a rejection on the network to a specific mode nor enables concluding about third-order behavior across all algebraic variables.

The [benchmark B13](../validation/transient/b13/README.md) shows the practical limit of this choice. On the 200-cell pipe, doubling integrates 120 seconds and respects the comparison thresholds at the final step. The on-board version stops at 30 seconds during the slope change of the drawdown. Both estimators complete the calm day of 135. These results justify distinguishing the estimator choice from cost comparisons using identical methods.

#### Previous tests on filtering and reuse

The December 2026 test is a prototype that has been withdrawn. Its code is not in the repository, and the following figures (41 steps, 11 rejections, 4.413 s, 20 factorizations) are not reproducible since the repository was last updated. It projected the raw error of cell averages in the normalized Newton dynamic lines and solved the system using the LU factor from the last stage, with implicit time duration and identical scales. The algebraic lines had a null right-hand side. The filter then reprojected pressure and flow rate corrections to the ports toward the cell averages, via the derivative of the EOS for volumetric density. It required an additional factorization when the solver cache represented a different step or a different normalization.

On the `transient_estimator` meshed network, the filtered prototype rejects 5 steps at a relative tolerance of 0.03, compared to 0 for the doubling. At 0.01, the embedded raw error reaches a normalized error of 1.112456 at the minimal step of 8.81546 s, at 88.383 s. The filtered prototype fails first at the connection at 1,200 s because the remaining duration is below 4.62 × 10⁻¹⁴ s compared to the minimum derived from the step ratio, while the physical floor of 8.81546 s is respected. The rounding correction allows both bounds to be respected and completes the run without modifying the fingerprints of `transient_reference`. With this correction, the filtered prototype achieves 41 accepted steps and 11 rejections, compared to 33 and 4 for the doubling. At common time instances, the largest deviation on the sensors is 0.120 times the required relative tolerance.

On GasLib-135 (D14, 24 h, maximum step 300 s, 8 Rayon threads), the medians of three runs are 12.217 s for the doubling (1,728 stages, 2 factorizations), 3.982 s for the embedded raw (580 stages, 2 factorizations), and 4.413 s for the filtered prototype (580 stages, 20 factorizations). All three variants complete without rejection. The additional rejections of the prototype on the meshed network, and the times remaining above the D14 target of 2 s, have led to retaining the default doubling step and the embedded raw as an optional choice.

### Inverse Courant floor and reuse of factors

The inverse Courant floor retains the doubling step bound (half-step stage), which is more conservative than the on-board estimator bound. The first step and restarts require half-steps during return to doubling. For a minimum stage duration `F`, the adaptive TR-BDF2 step bound with margin equals `2F/d`. This bound remains valid even if the history allows an on-board estimation over the full step. At noon on the [10% peak](../validation/transient/b13/pointes/README.md), `F ≈ 2,907896 s` yields 19.856 s with margin, above the required 15 s. The calculation `F/d ≈ 9,928 s` for a single full step would not cover the return to doubling. This variant has not been validated.

The controller uses the inverse Courant floor from the last accepted state to select the next step. It takes into account the smallest implicit duration used by the estimator. Within each step, the bound is also re-evaluated before Newton and after convergence.

When gas is homogeneous with a fixed pressure table, the [mesh sweeping](../validation/benchmarks/d14-full-networks/courant.md) can reuse the last evaluation of `ρ` and `√(1 / (∂ρ/∂p)ₜ)` at absolute pressure identical to the bit. Sonic speed and subsonic character are separately verified at each end. Reuse does not cross a state change nor a parallel task boundary.

The bound may increase between the start and end of a step. The [controller](../../../back/crates/gazflow-core/src/transient/step_control.rs) applies five rules.

1. It places a step at the floor with a relative margin of `10⁻⁶` and an absolute rounding margin linked to absolute time.
2. If a stage rejects a step due to its new bound, it attempts once `step × (floor / actual stage duration)` with the same margin.
3. The physical floor takes precedence over the growth limit upon return from an Euler restart.
4. Before a break, it reserves space for the next step using the integrator's floor from the study. The floor of an Euler restart step may be too low to guarantee return to TR-BDF2.
5. The reserve takes into account the growth ceiling of the next time step, `ratio × step`, which yields only at the floor of that next step. A remainder longer than this span but shorter than two floors cannot be covered. The step is then extended to `remaining time / (1 + ratio)` so that the next step reaches the calendar stop, or shortened to leave two floors. With thermal relaxation (adiabatic wave speed), a bisection of the Euler floor event at 1.09 s left 8.41 s before end, beyond `max(4 × 1.09, 7.45)` s, and the study stops. The step is now 1.9 s (`a_restart_bisection_leaves_a_tail_that_the_next_tr_step_reaches`). For a ratio of at least two and a reserve equal to the floor of the step, the rule is never applied.

Tests `a_step_set_on_the_floor_clears_a_floor_that_grew_by_8e_9` and `a_refusal_on_the_candidate_state_redoes_the_step_above_the_candidate_floor` control the margin and restart on an increased bound.

Full-step and half-step tests retain their factors separately. Each series thus remains within the neighborhood of the step that determined its factorization, including at a ratio of two for doubling the step. A change in mode or topology invalidates both caches.

When a compatible factor is available and the assembly contains no active component, Newton computes the direction using only the residual. After an accepted step from linear search, it reuses the residual of that trial. It assembles the current Jacobian as soon as the factor is no longer sufficient, to check convergence and to establish rank diagnostics. The active laws preserve the differentiated assembly at each iteration.

Before campaigns with prepared tables on D14 GasLib-135, an instrumented doubling-step passage counted 4,943 differentiated assemblies (4.643 s), 3,215 linear searches (2.107 s), 3,456 triangular resolutions (0.589 s), and 2 factorizations (0.007 s). After residual reuse, the median of three passages decreased from 12.217 to 11.492 s (about 6%), with 1,728 stages and the same bit-by-bit trajectory. On a test step with an available factor, the solver assembles only one Jacobian and does not refactor.

[The first 24-hour measurements on the three GasLib networks](../validation/transient/l6-gaslib-performance.md) provide the estimator parameters, execution times, mass drift, and number of factorizations.

### Default transient mesh via API

When the request does not provide `max_cell_length_m`, the [transient study](../../../back/crates/gazflow-study/src/transient.rs) deduces a maximum length before computing the initial state. The explicit value from the caller remains prioritized. The primitive `PipeMesh::new` maintains one parcel per pipe without limit. The study calls [`default_max_cell_length_m`](../../../back/crates/gazflow-core/src/transient/mesh.rs) with the base imposed pressures and, for a given state, its nodal pressures. The calculation of wave speed directly uses the EOS, the reference temperature, and the reference composition of the hydraulic configuration.

The `Δx = 2·c·f·Δt` rule aims to keep the `Δx/(2Λ)/f` floor below the maximum step. `f` is the smallest implicit fraction of a stage (1 for Euler, 0.293 for TR-BDF2, halved in adaptive mode). `Δt` is half the maximum step, leaving room for the maximum step ratio and for steps shortened by discontinuities. `c` is the lowest sound speed under the storage law at the pressures declared for the initial state, multiplied by 0.8. This is the isothermal sound speed `√(dp/dρ)_T` with `pipe_storage: isothermal`. Otherwise, and by default, it is the adiabatic sound speed `c_s` at those pressures and the reference temperature (`default_max_cell_length_m_for_storage`). The default cell length increases by the ratio `c_s/c_T`, or 1.26 for methane at 70 bar, and the floor stays below the maximum step. This margin is intended to cover real-gas variation and the convective term `c − |v|` at typical pipe velocities. For a minimum sound speed of 380 m/s before the margin, `c = 304 m/s`. With a maximum step of 300 s in adaptive mode, the target is 45.6 km for Euler and approximately 13.36 km for TR-BDF2.

The default maximum length is increased if necessary at `L_max/1000`, where `L_max` is the length of the longest pipe. This choice limits meshing to 1,000 cells per pipe, and the study may then explicitly fail ("cannot fit a step") rather than constructing an excessively large system. Pipes shorter than `Δx` retain a single cell. The retained length and its origin (`declared` or `default`) are published in the `mesh` field of the response, and the length enters the fingerprint of the boundary stamp. A pipe profile provided with the initial state must therefore cover the mesh points thus deduced.
