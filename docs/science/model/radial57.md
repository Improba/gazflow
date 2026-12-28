# Cylindrical conduction in the wall, coating, and ground.

The Rust [`thermal::multilayer`](../../../back/crates/gazflow-core/src/thermal/multilayer.rs) module computes exchanges around a meter of pipe. This sheet describes an isolated cross-section. Its [optional coupling to parcels](radial58.md) is available in the Rust kernel. Without this option, the network retains its global coefficient or its [two capacities per cell](../validation/transient/c03/README.md).

The [reference test](../validation/transient/radial57/README.md) measures spatial and temporal errors after a prescribed gas step. It neither evaluates ground conduction on site nor assesses the integration of this new discretization with parcels, hydraulics, and stations.

## Parameters and domain

`Input::build` receives the internal radius, the gas film $h$ in W/(m² K), followed by three successive coronas: wall, coating, and soil. Each `Annulus` sets the external radius in m, the conductivity $k$ in W/(m K), the volumetric capacity $c$ in J/(m³ K), and the number of cells. Radii are positive and strictly increasing. Properties are finite, strictly positive, and constant within each material. Contact resistances per unit surface $R''$ at the wall/coating and coating/soil interfaces are finite and non-negative in m² K/W. The number of cells is at least one per material and at most 512 in total. Rejection occurs before mesh construction.

The far-field temperature $T_f$ is imposed on the outer cylinder of the soil at each time step. Its radius is a model parameter and does not directly represent burial depth. The soil is homogeneous, isotropic, and unstratified. No humidity transfer, groundwater, freezing, free surface, axial conduction, or inter-pipe interaction is considered. The film is constant and does not depend on flow rate.

## Discretization and signs

Within each material, radial conduction without sources satisfies

$$ c \partial_t T = \frac{1}{r}\partial_r (r k \partial_r T), \qquad q = -2 \pi r k \partial_r T. $$

The heat flow $q$ in W/m is positive from gas to soil. The faces are logarithmically equally spaced with respect to radius within each material. Between faces $a$ and $b$, the representative temperature is placed at $\sqrt{ab}$. The capacity in J/(m K) and the resistance of each half-cell in m K/W are

$$ C = \pi (b^2-a^2)c, \qquad R_{1/2}=\frac{\ln(b/a)}{4\pi k}. $$

Between two centers, the two half-resistances are summed, and if the radius $r$ separates two materials, then $R''/(2\pi r)$. At the internal radius $r_i$, the film adds $1/(2\pi r_i h)$ to the first half-resistance. The external boundary traverses only the last half-cell. The sum $R$ of these face resistances is the exact cylindrical steady-state resistance, independent of meshing, up to rounding. `Model::steady` initializes the centers proportionally to the accumulated resistance between the gas and the considered point. Equal temperatures at both boundaries yield a uniform steady-state condition.

## Time step and restart

`Model::step` applies Euler implicit scheme over a positive duration $\Delta t$ in seconds. For cell $i$, with $R_i$ on the internal side,

$$ q_i = (T_{i-1}^{n+1}-T_i^{n+1})/R_i, \qquad C_i (T_i^{n+1}-T_i^n) = \Delta t (q_i-q_{i+1}). $$

The first boundary uses either `Gas::Prescribed` for a maintained temperature, or `Gas::Finite` for a homogeneous capacity load $C_g$ in J/(m·K). In the latter case, $C_g(T_g^{n+1}-T_g^n)=-\Delta t q_0$ adds a resistance $\Delta t/C_g$ in series to the calculation of $q_0$. This represents a purely sensible exchange, without advection, composition variation, pressure work, or enthalpy inversion.

The tridiagonal system is reduced from the distant field toward the gas. Each cell associates the conductance $C_i/\Delta t$ toward its previous temperature with the already reduced external conductance. Then, the solution is traced back from the gas to the distant field to compute the flows and new temperatures. The cost and memory are linear in the number of cells. Positive conductances yield weighted averages and preserve thermal bounds in exact arithmetic. The time step remains decisive for accuracy, particularly after a setpoint violation.

`Step` restores the solid state, the final gas temperature, and the four signed transfers in J/m. The inventory variations for the three materials use the pre-rounded increments at absolute temperature. The sum of the three variations equals the gas-to-wall transfer minus the solid-to-remote-field transfer. For a homogeneous length $L$ in m, multiply the energies by $L$ and discharge the gas once. The capacities and temperatures at centers are accessible for independently controlling the inventories.

The time step preserves its original state. The caller retains only the new state if the time step is accepted. Restart serializes the center temperatures in increasing radial order and a SHA-256 fingerprint of the model version and complete input, including mesh. The reader limits the profile size. The calculation rejects an incompatible fingerprint or size. The caller must also preserve the date, the gas state, the history of boundaries, and the slice identity. The local fingerprint does not cover these informations.
