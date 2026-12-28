# Multilayer conduction in the transient network

The Rust kernel can now follow, for each hydraulic cell of a selected pipe, a radial wall, coating, and soil profile. The [geometries, capacities and resistances of the cylindrical model](radial57.md) remain those of the isolated benchmark. The gas is carried by [network parcels](05b-transient-thermal-coupling.md) that move, may mix at nodes, and can reverse direction. Solids remain attached to the physical positions of the pipe.

## Activation and restart

In `ThermalInput.dynamic`, populate in Rust the `DynamicThermalInput.multilayer` table by pipe identifier with a `thermal::multilayer::Input`. The inner radius must equal the hydraulic diameter half. Conductivities, capacities, two contact resistances, the film coefficient, the mesh, and the external boundary temperature are explicit. These values come from `pipe_ground_temperature_k` or `ground_temperature_k`. The solver rejects an unknown identifier, an incompatible profile, or two radial models on the same pipe. The potential overall coefficient of this pipe adds no parallel exchange. All other pipes retain their declared law.

This option is not open in the study JSON. A JSON request containing this key is rejected. The model used can be serialized for traceability. Restart re-reads `TransientState` with the separate Rust configuration provided. In the absence of this option, new empty fields are omitted and previous restart points remain readable.

At steady state, the internal surface coefficient is $U=1/(\pi D\sum_i R_i)$, including film. At transient initialization, each cell's profile is that of steady-state conduction between its gas and the external boundary. This initialization also applies to an isothermal hydraulic start. It does not guarantee global equilibrium when switching models at startup.

The restart point contains `quality.transport.multilayer_cells` per pipe and per cell in the recorded orientation, radially increasing. The restart checks the topology, hydraulic inventory, identifiers, number of cells, and fingerprints of radial data within each profile. An incomplete restart fails without implicit reinitialization. The chronology and external conditions are provided by the scenario supplied by the caller. The material fingerprints alone do not authenticate the data.

## Simultaneous exchange

Each interval separated by a parcel boundary has two half-intervals of sources, before and after transport. The pressure work is applied to each parcel's enthalpy according to the existing scheme. The parcel's temperature $T_p^*$ and capacity $C_p=m_p c_p$ are then evaluated at this pressure. This capacity is frozen during the thermal solution.

The cell length is $L$. The fraction $f_{pj}$ of the cell $j$ occupied by parcel $p$ is measured on the same mass coordinate used for the pressure work. The resistance $R_0$ per meter associates the film and the first half-cell of the wall. Over a duration $d$, the positive gas transfer toward the wall center $j,0$ is

$$ Q_{pj}=d\frac{L f_{pj}}{R_0} (\widehat T_p-T_{j,0}^{+}),\qquad C_p(\widehat T_p-T_p^*)=-\sum_j Q_{pj}. $$

Each profile receives $\sum_p Q_{pj}$ from the gas side. All radial cells follow Euler implicit scheme over the same duration. Mass summation involves only one gas temperature per parcel and one profile per cell, even when the two discretizations overlap. A parcel spanning two cells retains only one enthalpy.

The [solution](../../../back/crates/gazflow-core/src/thermal/multilayer/contacts.rs) first eliminates solids from the outer boundary. The two ordered discretizations of the pipe form a cycle-free graph. At each subsequent intersection, a new cell, a new parcel, or both appear. These branches are eliminated in reverse order, and each flow is then computed by traversing the contacts in original order. The cost is linear in the number of solid cells and contacts. The gas subsequently receives $-\sum_j Q_{pj}/m_p$ in its specific enthalpy, inverted via the equation of state. With variable $c_p$, the final temperature may thus differ by $\widehat T_p$.

With `thermal_relaxation`, the hydraulic stages use the first wall temperature at the start of the time step and $1/(\pi D R_0)$. They do not advance accepted profiles. Transport re-establishes exchanges with the work and flow rates previously computed. A rejected trial does not modify the origin. When the check compares a full time step and two half-steps, it includes each layer's temperature with the existing thermal baseline.

## Balances and proof domain

The `thermal.balance.multilayer` result, in joules, provides the linepack at the origin and at the end, referenced to 273.15 K, and the temperature variations before rounding. The three tables follow the order wall, coating, soil. The four integrated flows are oriented toward increasing radial directions. For each material, variations and inventory differences are separately verified against $\Delta E_i=Q_i-Q_{i+1}$. The gas carries $-Q_0$ and the remaining term at the external boundary of the system is $-Q_3$. The residue `coupled_internal_energy_residual_j` accumulates defects from the gas and all active solid models. Adjacent balances retain the first and last inventory values, cumulating the transfers.

The [Rust tests](../../../back/crates/gazflow-core/tests/transient_multilayer.rs) distinguish the following checks.

- A three-parcel antisymmetric mode on two cells has an analytical discrete solution. Opposing gases leave solids immobile. A uniform state verifies equilibrium. The symmetric mode is compared to the isolated module with finite capacity, which shares the conduction equations.
- A closed pipe of 100 m in length and operating at 3 MPa initially contains a perfect gas at 310 K. The ambient field is at 286 K. A cell per material enables separate Runge-Kutta RK4 integration of the four capacities, with $m c_v$ for the constant-volume gas and $p/T$ for the invariant property. This reference case measures the temporal error of the mesh-fixed coupling. Euler steps of 120, 60, and 30 cover one hour. The reference step size is 0.25 s. At each halving of the step size, the test requires a reduction exceeding 20 % in the maximum pressure and temperature deviations across the four temperatures. At the finest step, the pressure and temperature bounds are set at 2 kPa and 0.2 K, respectively, for the gas.
- A pressure inversion with hydrogen mixture injection at 50% molar concentration verifies pressure work, constituent balances, and identical JSON restart. Another test checks the inventory chaining at adaptive time steps TR-BDF2. The three-pipe network verifies external balance with a global coefficient, using simultaneously the two-capacity model and the multilayer model. These checks are internal to the software.
- The [reference case C02/C03/C04](../validation/transient/c04-delivery/README.md#active-compressor-inversion-and-expansion) is replayed in multilayer with two wall cells, two coating cells, and sixteen soil cells. It includes an electric compression control, an expansion, variable hydrogen injections, and a reversed flow rate. The independent constituent reference uses the port flow rates as inputs. It thus does not constitute a pressure or flow rate reference.

## Numerical measurements from December 27, 2026

The maximum deviations from the reference RK4 for the closed pipe are evaluated over the time steps during the first hour. The specific heat capacity at constant pressure is 2 200 J/(kg K), and the specific heat capacity is 500 J/(kg K). The geometry and properties are those of the [reference cross-section](../validation/transient/radial57/protocole.md).

| Step | Pressure (Pa) | Gas (K) | Wall (K) | Coating (K) | Soil (K) | Maximum combined defect per time step (J) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 120 s | 944.43 | 0.10814 | 0.009737 | 0.010091 | 0.00006384 | 0.00006277 |
| 60 s | 508.79 | 0.05552 | 0.004937 | 0.005123 | 0.00003199 | 0.00006543 |
| 30 s | 264.65 | 0.02812 | 0.002485 | 0.002580 | 0.00001601 | 0.00007609 |

The five deviations decrease with mesh refinement. The conservation defect, computed with rounded inventory values, remains below 0.001 J per time step without monotonic decrease. A single cell per material is sufficient to verify this temporal coupling against the same capacities. On the isolated cross-section level, this mesh yields up to 23.56% normalized deviation from the continuous reference. It therefore does not resolve diffusion profiles.

On the [network with compressor](../../../back/crates/gazflow-core/tests/transient_delivery_coupled.rs), the 12 mm wall is coated with a 4 mm layer featuring the properties and contacts of the insulated benchmark. The external radius of the soil is 0.9 m. Over 24 time steps of 2 s, the largest discrepancy in the delivered constituent quantities is 1.364 × 10⁻¹² mol, and the gas and solid defect reaches a maximum of 2.942 × 10⁻⁶ J per time step. At the mode transition, the pressure work is −374 573.15 J and the inlet flow rate is −2.472 kg/s. The twelve steps following restart are identical to the continuous calculation. Since the motor is electric, this reference case experiences no withdrawal of combustible gas.

## Adaptive startup limit observed

On the closed pipe, TR-BDF2 advances 20 s per adaptive step and maintains contiguous balances. The test starts from the same gas at 310 K and the same boundary at 286 K as in the convergence case, with 2, 2, and 16 radial cells. It monitors the solid states transmitted from one accepted step to the next.

Another isothermal start of a 100 m pipe, with an upstream pressure imposed and a gas withdrawal of 0.1 kg/s, activates exchanges from the first step. The same adaptive control refuses to start.

| Axial cell | Cause of the rejection observed at 0 s |
| ---: | --- |
| 100 m | A stage receives 0,111639456 s while the inverse CFL requires more than 0,111639968 s. |
| 10 m | The normalized local error reaches 41.869625 at the minimum study time of 0.1 s. The maximum allowed value is 1. |

Test `adaptive_flow_startup_respects_the_floor_or_earns_every_step` retains these two attempts. It requires an explicit rejection at the lower bound, or, if the solver advances, acceptable estimates and verified balances throughout the entire path. Passing the test validates no flow trajectory in either rejection case. Axial refinement alone does not resolve this startup phase.

## Limits

The implicit discretization of solids is first-order in time. The film remains constant. The assumptions of a dry, homogeneous solid, without water transport, stratification, or axial conduction, apply. Conservation does not measure the phase error of a thermal front. The [Leeds comparison](../validation/transient/radial57/leeds.md) is conducted on water in the laboratory. None of these tests experimentally qualifies the thermal behavior of an underground gas network.

## Reproduction

Starting from the deposit root, execute the cut-only, coupling, two-capacity model, and delivery scenario tests.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test radial_multilayer --test transient_multilayer \
  --test transient_dynamic_thermal --test transient_delivery_coupled -- --nocapture
```
