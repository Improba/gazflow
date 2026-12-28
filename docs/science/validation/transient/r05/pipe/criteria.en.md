> English translation. [Original evidence file](criteria.md) preserved verbatim.

# R05 · Benchmarks for pipe with accumulation

These values are defined prior to coupling test. They extend the [benchmarks without volume](../criteres.md). No motor threshold is modified.

## Analytical reference

The reservoir contains 18 000 kg, between the bounds 7 200 and 20 000 kg. Its volume V is 1 000 m³. Both ports are limited to 10 kg/s. The horizontal pipe of length L = 10 000 m and cross-section S = 0.05 m² initially contains 9 000 kg. For both devices, the gas is ideal and isothermal, with c² = RT = 150 000 J/kg at 300 K. Pressures are absolute. Local inertia is preserved. Friction, convection, gravity, thermal exchanges, and mixing are excluded.

With the positive flow rate q from the reservoir to the load and the reduced position u = x/L, the equations to be satisfied are

```text
∂p/∂t + c²/S ∂q/∂x = 0
∂q/∂t + S ∂p/∂x = 0
m = V p(0,t)/c²
dm/dt = 2 − q(0,t)
q(L,t) = 5
```

The pre-prepared solution during discharge is p = 2 700 000 − 300 t in Pa, q = 4 + u in kg/s. The initial profile is already in discharge regime. The reservoir delivers 2 kg/s net and the pipe delivers 1 kg/s. External injection supplies the remaining 2 kg/s.

| t (s) | Reservoir (kg) | Pipe (kg) | Pressure (Pa) | Injected (kg) | Transferred (kg) | Delivered (kg) |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 18 000 | 9 000 | 2 700 000 | 0 | 0 | 0 |
| 3 600 | 10 800 | 5 400 | 1 620 000 | 7 200 | 14 400 | 18 000 |
| 5 400 | 7 200 | 3 600 | 1 080 000 | 10 800 | 21 600 | 27 000 |

Compare three pairs of time steps in seconds and number of cells per pipe: (300, 4), (150, 8), (75, 16). Check each point of the profile and the masses at each step. For this affine solution, no convergence order is inferred from rounding errors. The first constraint must be the minimal mass constraint. Its interval width, at most 0.1 s, must contain 5 400 s to the nearest second. No subsequent state can be accepted when demand remains unchanged on this benchmark. With both supply and demand equal to 5 kg/s and an initial uniform profile of 5 kg/s, both inventories must remain constant.

**Counterexample.** Delivering 5 kg/s to the reservoir would result in 7 200 kg at 3 600 s. With the 5 400 kg present in the pipe, this would leave 12 600 kg, against the 16 200 kg required by the global balance. The signed deficiency of −3 600 kg must be rejected.

## Control wave

Superimpose on the first solution the proper mode of amplitude H = 1 500 Pa

```text
p' = H cos(z(1 − u)) sin(ωt)
q' = S H/c sin(z(1 − u)) cos(ωt)
ω = cz/L
sin(z) + 2z cos(z) = 0, π/2 < z < π
```

The condition on z is mass conservation at the reservoir. It gives z ≈ 1, 8365972031521256. The pipe inventory perturbation is SLH sin(z) sin(ωt)/(c² z). The total balance remains 27 000 − 3t kg.

| t (s) | Reservoir pressure (Pa) | Downstream pressure (Pa) | Upstream flow rate (kg/s) | Reservoir (kg) | Pipe (kg) |
|---:|---:|---:|---:|---:|---:|
| 0 | 2 700 000 | 2 700 000 | 4.186848680 | 18 000 | 9 000 |
| 8 | 2 697 387.688103 | 2 698 408.246521 | 4.157403921 | 17 982.584587 | 8 993.415413 |
| 16 | 2 694 842.291025 | 2 696 561.756169 | 4.078349814 | 17 965.615273 | 8 986.384727 |

Compare up to 16 the pairs (1, 16), (0.5, 32), (0.25, 64). The maximum absolute errors on pressures and flow rates at all points and on each of the two inventories must decrease at each halving of the time step and of the cell length. The ratio of fine error to previous error must not exceed 0.60. At the final refinement, the maximum pointwise errors must be at most 1.25 % of H and of SH/c, and each inventory error must be at most 0.1 kg. The Euler implicit scheme is expected to be of first order for this family. The phase and amplitude checks over a period of the [benchmark B05](../../b05/README.md) remain independent.

## Balances and rejections

For all time series, separately require an absolute error per time step and in cumulative form strictly below 10⁻⁶ kg for the reservoir, transfer, and global balance. The pipe residual must remain at most 10⁻⁸ kg per time step and 10⁻⁷ kg in cumulative form. Require agreement of inlet flow rates to 10⁻⁹ kg/s, upstream pressures to 0.001 Pa, and integrated linepacks on cells to 10⁻⁶ kg. For profiles without waves, also impose 10⁻⁶ kg for cumulative inventory and transfer errors relative to the exact solution, 0.001 Pa for pressures, and 10⁻⁹ kg/s for flows. Discretization errors of waves do not affect any balance criterion.

Any absence of an admissible solution before a time step, any requested reservoir reflux, unresolved saturation, internal contact, or resolution failure must prevent acceptance of that time step. The bench stops at the first contact without computing post-saturation service.
