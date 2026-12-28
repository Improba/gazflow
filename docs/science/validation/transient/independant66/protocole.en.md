> English translation. [Original evidence file](protocole.md) preserved verbatim.

# Work package 66 protocol defined before computation

**Type of evidence.** Analytical solution and convergence study on a synthetic bifurcation. The schedule, network and thresholds were chosen independently of the 4197 nominations and the controller's decisions. The reference comes from the linear equations without fitting to an engine trajectory.

## Problem

The gas in all three horizontal pipes is initially at rest at 3 MPa. Assume an ideal gas with R = 500 J/(kg K), T = 320 K, isothermal storage and no friction or convection. Wave speed c is 400 m/s. The trunk is 1,600 m long and 1 m in diameter. The two branches are each 3,200 m long, with diameters of 0.6 m and 0.8 m respectively and zero flow at their ends. The prescribed source pressure differs from its initial value by 1,000 u(t) Pa, where u is piecewise linear.

| t (s) | 0 | 2 | 4 | 6 | 8 | 21 |
|---|---:|---:|---:|---:|---:|---:|
| u | 0 | 0 | 1 | 1 | -1 | -1 |

Each forward pressure wave p' carries a mass flow of A p'/c. The downstream cross sections sum to the trunk area A, so pressure is continuous and flows add without reflection at the bifurcation. The closed ends reflect pressure with unchanged amplitude and sign. The first reflected wave originates there at 14 s and reaches the bifurcation only at 22 s. Over the simulated 21 s, with u zero before startup, the solution is

* at the bifurcation, p' = 1,000 u(t − 4), q = 1,000 A u(t − 4)/c, split between the two branches at 36% and 64%,
* at the terminations, p' = 2,000 u(t − 12),
* throughout the network, M = 4,800 A p₀/c² + (1,000 A/c) ∫₀ᵗ u(s) ds.

## Grids and decisions

Use TR-BDF2 with a prescribed time step. Combine cell lengths of 50, 25 and 12.5 m with steps of 250, 125 and 62.5 ms. The three pairs below the floor Δx/(2 c (1 − 1/√2)) must be rejected during the first interval [0, 2] s. For the other six, check every step and also compare the 84 common times spaced 250 ms apart. On each trajectory, check per-step and signed cumulative mass balances to 10⁻⁷ kg and nodal continuity to 10⁻⁸ kg/s. Do not substitute steps or change integrators.

The following accuracy criteria apply to the finest mesh.

* At each step, the maximum deviation from the exact solution must not exceed 5% of the amplitude of each free pressure and each flow rate at the bifurcation. The inventory deviation must not exceed 0.001 kg.
* At the same probes, limit overshoot beyond the physical envelope ±1 to 5 % of the amplitude. For both rise and reversal, monitor the 10, 50 and 90 % levels of each change. Require one crossing in the expected direction per level and front, retaining the bounds of the step containing it. Use linear interpolation only for descriptive purposes. Target a midpoint bias ≤ 62.5 ms and a 10 to 90 % width error ≤ 125 ms relative to the exact width of 1.6 s. During reversal, the 50 % level corresponds to zero flow.
* Measure changes in error separately at fixed step size and fixed cell length. For each of the six pressure and flow signals, aim for a strict decrease in the maximum error at common times with each simultaneous halving of step size and cell length along the diagonal. Assume no monotonicity on either axis separately.

Report failed criteria without changing the selection or raising thresholds. Probe crossings serve only as diagnostics and have no effect on the calculation. A crossing interval gives no information about extrema within it or multiple crossings missed by sampling.

## Window test

On the 12.5 m mesh, cap steps at 62.5 ms for 2 s starting at zero and at each slope discontinuity (2, 4, 6, 8 s). Retain the 250 ms cap elsewhere. Check the schedule and balance. Compare with both uniform steps, particularly after the last window. Report the same physical criteria separately for this variant, along with the step count. A window at the source cannot guarantee accurate tracking of the downstream front.
