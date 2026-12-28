# Break benchmark · domain and method

[Return to results](README.md) · [Initial plan](protocole.en.md) · [Table restriction](complement.en.md) · [Shortened reference case](temoin.md)

## Imposed conditions

Pure gas and metal are initially at rest and at 283.15 K. The gas is at 5.13 MPa absolute. The instantaneous rupture creates two full-section exits facing a backpressure of 0.10 MPa. The free jets do not meet in the model. Each side has a trunk with an internal diameter of 40.8 mm and perpendicular nozzles of the same diameter. All bottoms are closed. The abscissa of each trunk starts at its lip. The axis of the parallel arms extends from the tee to the bottom. The two sides no longer exchange any quantity. The solver advances them separately and returns the same 121 time points, even when internal steps differ. The first sample provides the flow rate and sonic pressure at 0⁺ and intact linepacks.

## Equations and properties

The [solver](reseau.cpp) reuses without modification the general laws of [paroi_reelle](../detente/paroi_reelle/README.md) and the two [half-source steps](../detente/thermique40/README.md) of tube49. Noting ρ as volumetric density, u as axial velocity, e as specific internal energy, and E = ρ(e + u²/2), the conserved vector and its flux are

```text
U = (ρ, ρu, E)
F = (ρu, ρu² + p, u(E + p))
∂U/∂t + ∂F/∂x = (0, −fρu|u|/(2D), 4q/D)
```

The surface flux q is positive when the gas receives energy. Braking retains the total energy within the gas. The Haaland law uses an assumed roughness of 0.25 µm with a connection to laminar flow regime. In steel mode, the Colburn convection remains deactivated for Re ≤ 10 000. Beyond this, the recovery temperature includes 0.89 u²/(2 cp). The 3.75 mm wall is insulated externally. Radial conduction is solved within annular shells of equal thickness. Energy exchange at each half-step removes from the metal what the gas has supplied. The established flow regime conditions near tees and rupture points remain uncertain. The law does not solve transient boundary layers, natural convection, or axial heat transfer in the wall.

[CoolProp HEOS for methane](https://coolprop.org/fluid_properties/fluids/Methane.html) uses the Setzmann and Wagner equation of state. The [tables](tables.py) provide p(ρ,e) by bicubic Hermite interpolation and T, μ, cp and Pr by bilinear interpolation. Sound speed uses derivatives of the same polynomial as pressure, c² = ∂p/∂ρ at fixed e + p/ρ² times ∂p/∂e at fixed ρ. Each gas has 64 × 128 rectangles. Nitrogen retains the tube49 domain, 2 to 70 kg/m³ and 110 to 245 kJ/kg. Methane stays between 2 and 42 kg/m³ and between 535 and 740 kJ/kg under the energy convention of CoolProp 8.1.0. The vertices and the 8 192 centers for each gas must be gaseous or supercritical. Below the critical temperature for methane, ρ must remain below 90 % of the saturated vapor density at that temperature. This sampled check of the table provides neither a continuous proof nor detection of condensation in the actual network or jet.

The outlet recovers the local isentropic state from the neighboring cell by integrating d(ρ,u,e)/d ln ρ = (ρ,c,p/ρ) until u + c = 0. The independent control starts from rest and searches via dichotomy for a pressure such that the integral of 1/(ρ c) between this pressure and the initial pressure, at constant entropy, equals the final wave speed. This Gauss-Legendre quadrature with 32 points directly interrogates CoolProp. It controls discretization and interpolation, using the same physical law.

## Flow and junctions

Each pipe has uniform cells. Minmod reconstruction of (ρ, u, e), with zero slopes at boundaries, Rusanov fluxes, mirror images at ends, and two stages of Heun. Each tee is treated at both stages using interpolated primitives between the two centers surrounding the spike. The lateral state of the trunk is constructed as (ρ, 0, e), with normal velocity set to zero prior to flux computation. As in [branches50](../branches50/methode.md), the flow between this state and the first cell of the branch uses local Rusanov waves.

For a lateral flow Fᵦ directed towards the branch, the integrated variation of the branch contains +A Fᵦ. The two cells of the trunk together receive −A (Fᵦ₁, 0, Fᵦ₃), distributed according to interpolation weights. The component A Fᵦ₂ is the transverse reaction of the tee on the gas. It includes the static thrust and persists even at rest. The impulses from the trunk and the branch are not added as scalars along the same axis. The model imposes a velocity projection and ignores connection losses, vortices, and structural constraints. It does not enforce a common pressure among three Riemann traces. Grid error reduction does not demonstrate the physical validity of this closure.

At each time step, the Courant criterion uses the largest |u|+c over faces, including exits. The upper bound is multiplied by 1.5 for a trunk with spikes, resulting in three possible faces per cell. The supports of two tees must be disjoint. The time step is rounded down to meet all sampling times. Rejection occurs at the first state outside table bounds, at an interior non-supersonic cell evaluated by the integrator, at a sonic exit inconsistent with the atmosphere, at a CFL exceeding 0.45, or at radial step instability.

The balances use the integrated fluxes from the two stages of Heun and the sources from both half-steps. In each trunk segment, the inventory variation must equal input minus bottom minus lateral withdrawals plus wall source. Additional side-by-side checks are performed on tee exchanges, gas storage with metal, momentum on both axes, and joint reactions. Residual scales are defined in the [plan](protocole.en.md). Tests inject particularly two errors that cancel at the global level.

## Experimental interface

[Complete scenario](methane.json). The JSON format rejects unknown or duplicate keys and limits the file to 16 KiB. Pressures, temperature, diameter, roughness, and steel type are fixed.

| Field | Sens and limits |
|---|---|
| `gas` | `Methane` or `Nitrogen` only |
| `wall` | `free` without source, `adiabatic` with friction, `steel` with friction and steel |
| `layers` | 8, 16, or 32 for steel; 0 otherwise |
| `cells_per_l` | N among 128, 256, 512, 1 024, for L = 61.654 m |
| `duration_s` | 0.01 to 0.35 s, subject to validity across all time steps |
| `left`, `right` | Two independent sides, each with the three fields below |
| `length_m` | Trunk length between L/4 and 2L. Cumulative length per side at most 4L |
| `branches` | 0 to 20 `position_m` objects increasing along the trunk, with at least 3L/N spacing between neighbors and boundaries; `length_m` from 2 m to L |
| `sensors_m` | 0 to 16 increasing positions along the trunk, endpoints allowed |

The number of cells per trunk is the nearest integer to N times its length divided by L. Physical lengths remain exact. Sensors interpolate pressures between centers and extend the outermost cell to the boundary. A sensor at zero and `lip_pa` thus yield two distinct values. On grids of 128 and 256 cells, PT201 is in the first half-cell. At 512 cells, it lies between centers.

The JSON ratio includes the scenario and property checks. Each side provides `frames` (absolute pressure in Pa, outlet flow rate in kg/s, cumulative mass in kg), `pipes` (trunk followed by branches in declared order), the minimum of outlet pressures at internal stages, and stability and conservation controls. Within each trunk, `initial`, `stock`, `inlet`, `end`, `lateral`, and `wall` are integrated triplets in kg, N·s, and J. `inlet` is oriented along the pipe. At the lip, its mass is negative. At the tee, the branch mass is negative if it feeds the trunk. The energies of the two gases do not originate from the same source. The metal temperature variation is given in K for the first ring, at the extremes of all cells and all time steps. A failure interrupts the calculation before JSON emission.
