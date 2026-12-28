> English translation. [Original evidence file](protocole.md) preserved verbatim.

# R21 · Fixed numerical protocol prior to the first calculation

The search domain is limited to the ideal gas in the [tube E06](../detente/paroi/README.md), without friction, without heat exchange, and initially at rest. Two full sections are opened instantaneously at t = 0. One section faces a tube of length L. The other opens onto a trunk of length L/2, which splits into two parallel half-sections of lengths L/4 and 3L/4. All three ends are closed. Each side initially contains the same inventory. We define τ = t c₀/L. The horizon is τ = 2.5. If a lip exits the sonic-compatible regime, stop and record this result.

1. Start from uniform states at τ = 0. Retain startup defects, particularly the minimum pressure at the lip before reflection.
2. Take N = 64, 128, 256, 512 cells per L, Δτ = 0.2/N. Check positivity, CFL ≤ 0.45, and mass, momentum, and energy balances per segment and per side. Set a threshold on each absolute residual, 10⁻⁹ of the reference magnitude on L and full cross-section, with p₀/c₀² for density and c₀ for velocities.
3. At τ = 5/8, the expansion has crossed the bifurcation without reaching any bottom in the exact solution. Compare pressure profiles to conservative average analytical solutions, check mass loss via the integral of sonic flow rate, and record observed orders. Require strict decay of L¹ errors in pressure and mass loss per side.
4. Replace each branch length with L/2 at N = 128. Verify that the pressure in each of the two paths recovers the straight pipe value to within 10⁻¹⁰ p₀, including after reflection.
5. On the asymmetric case, compare at τ = 2.5 the pressures using conservative two-to-two restriction between successive grids. Require strict reduction of L¹ differences per side. Also compare mass losses, pressures at both lips, bottoms, and trunk over time. No exact reference profile after reflection is assumed.
6. On the right pipe only, restart at 5.13 MPa the nitrogen delay data from [test 11](../detente/trajet/README.md), 11 paths, 5 thresholds, with same repositioning by PT201 and same culling. Previous failures are known. Examine the two grids N = 1 024 and 2 048 to ensure PT201 lies between centers. Retain the failures without adjustment.

These are internal checks within this study. No observation covers the bifurcation, bilateral rejection, or simulated wave reflections here. Neither these thresholds nor numerical convergence qualifies the product.
