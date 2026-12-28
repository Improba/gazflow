# Calculation and control, follow-up of December 27, 2026

The [previous balance](calcul-validation-27.md) sets the reference cases. The six lots share the same local budget of two CPU shares. Each trial retains its inputs, the engine version, its horizon, and any rejections. Time measurements on a shared workstation remain indicative.

## Balance of the six lots

| Lot | Implementation and verification | Main limitation |
|---|---|---|
| 1 | [Windows and Study 1590](../science/validation/transient/c05/fenetre59/README.md), [molar masses and fusion](../science/model/sensibilite59.md). Maximum temporal deviation: 3.561 Pa with classes of 0.001. | Temporal refinement alone failed. The grouping of parcels must still be characterized on other networks. |
| 2 | [Thermal start-up](../science/model/demarrage59.md). Both starts reach 20 s with remeshing and explicit initial proposal. | 311 rejections for abrupt startup. |
| 3 | [Newton Auto](../science/model/newton59.md). The 80 measured pairs maintain the reference trajectory in each configuration. | Qualified library option on this passive case only. |
| 4 | [Inventory control](../science/validation/planning/stock59/README.md). Initial or absolute setpoint, cold verification followed by finer time steps. | Rejection maintained on an Euler reference case. |
| 5 | [SDIRK2](../science/model/radial59.md) with substeps, balance, restart, and rollback at stiff contacts. | Second-order refers to the radial subsystem under imposed conditions. |
| 6 | [Multisource control](../science/model/pilotage59.md). Local sensitivities, saturation, physical limits, and forecast revision. | Accelerated reuse of the prefix remains limited to admissible studies C12. |

The control tests use independent analytical references. Industrial qualification on an instrumented network and automatic restitution of trajectory 1590 with the new pilot remain open.

## 1. Pressure on GasLib-4197

Reproduce day 1590 in relaxation with a maximum time step of 75 s. Observe around 19 h the pipe 2239 and the node group connected to outlet 704. Keep the commands, pressure, flow rate, and mass controls, and both previous benchmark laws. The new diagnosis focuses solely on the 1590 series in relaxation that still exceeded 5 Pa on the last pair.

Compare the 4,197 hourly pressure trajectories at 150 and 75 s. Identify intervals where the maximum exceeds 5 Pa. Refine these intervals while preserving the boundary law and true command instants. Perform a full day simulation and separately assess the effect of history by restarting from the same state at 17 h. Over a three-hour window, compare time steps of 75, 37.5, 18.75, and 9.375 s, subject to CFL. Use finer results as checks, without deducing an exact solution or shifting output instants to reduce the difference.

## 2. Thermal startup

Reproduce rejections at 100 and 10 m. Distinguish between abrupt startup and gradual thermal equilibrium. Recalculate the steady state on each new mesh, verify balances and each estimate up to 20 s. Explicitly state the costs and limits of refinement. A rejection does not validate a trajectory and no error tolerance should be relaxed.

## 3. Automatic Newton

Compare reference, prediction, and automatic selection. Separate stage and step histories, verify contraction loss, restarts, excluded contexts, and optimization deactivation. On D14, alternate reference and automatic mode after heating, at two wires, on both laws and both estimators. Compare samples, balances, steps, and costs. Retain the reference for unqualified uses and preserve negative results.

## 4. Automatic restitution of linepack

Allow setting a target in kg, a horizon, and a tolerance. Distinguish between inventory variation and conservation residue. Measure sensitivities on the studied network, verify the prefix and constraints at each rejection. Confirm the fixed control from the origin and on a finer step. Preserve cases where the finer step invalidates an admissible proposal at the tuning step.

## 5. Multilayer conduction

Add an implicit higher-order integration and a choice of thermal sub-steps. Demonstrate order by a reference independent of the method. Verify inertia, gas and solid balances, stiffness, and restart. Distinguish radial subsystem accuracy from hydraulic coupling accuracy. Preserve the historical model.

## 6. Multisource allocation and replanning

Weight corrections by declared capacities, control source saturation and network bounds, reject an unrealizable request. Compare against a predetermined allocation case, then modify the demand. Verify command accessibility from the command line, its diagnostics, exit codes, and preservation of previously made decisions. The qualification of an operational policy remains tied to validated data and scenarios.
