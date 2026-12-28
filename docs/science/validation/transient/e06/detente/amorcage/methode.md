# R21 · Restart the calculation after a centered expansion

At the very beginning of opening, a fraction of the first cell contains accelerated gas, the rest remains at rest. A conservative average of this volume can already induce a subpressure if treated as a uniform state to compute the sonic flow. The [independent perfect gas calculation](ideal.md) isolates this error already at the second stage of the first time step. Here we test the restart of the calculation when the fan is better resolved. The frictionless case has a similarity solution up to the first contact with the bottom. This allows evaluation of the exit pressure and the balances during startup.

## Project the three conserved quantities

We restart the [equations and conventions of the pipe](../paroi_reelle/README.md). The exit is at x = 0 and x increases toward the bottom. In this section, ξ = x/t is a velocity in m/s. The reduced radius in perfect gas flow thus equals ξ/c₀. For t > 0, the state depends only on ξ. In the absence of source, Euler's equation gives

```text
U = (ρ, ρv, E)          F = (ρv, ρv²+p, (E+p)v)
dF/dξ = ξ dU/dξ         d(ξ U − F)/dξ = U
G(x,t) = x U(x/t) − t F(x/t)
moyenne de U sur [a,b] = [G(b,t) − G(a,t)] / (b − a).
```

The head is continuous. The same formula covers a cell crossed by the head, even if its derivative changes within it. Starting from x = c₀t, we use the rest state. Within the fan region, we seek v + c = ξ on the initial isentrope. In the radius frame, the initial velocity is −ξ and the sought velocity is −c. This allows reusing the [sonic expansion](../paroi_reelle/tube.cpp) with a shifted initial velocity, followed by adding ξ to the velocity before forming the conserved quantities and the flow in the pipe frame. The projection is exact for the centered wave, at the precision of the table, the isentropic integration, and floating-point calculations.

The internal face contributions cancel out in the sum of integrals. Before contact with the bottom, the total evolution per unit cross-section is thus written as t (F★ − F₀), where F★ is the initial sonic flow and F₀ = (0, p₀, 0) is the flow of the rest gas. The program accounts for this contribution immediately upon opening and accumulates numerical flows after the relay. The cell pressure is evaluated on the conservative average. It may differ from the average of the point pressures.

## Locate the relay and the minimum

The [protocol](protocole.en.md) sets the relay at the first integer step k such that c₀ k Δt ≥ 32 Δx₁. The mesh is non-uniform. The distance traveled by the wavehead is approximately 32 times the initial width of the first cell. The number of cells involved may be less than 32. This numerical convention depends on no measurement. For a fixed number of crossings, the duration of the initialization tends to zero as Δx₁ decreases, but the resolution of the relay fan remains comparable. A residual error on the minimum may therefore persist during refinement.

The [C++ complement](eventail.hpp) exposes the pressures at the two stages of step i. Before step k, both values are the analytical outlet pressure evaluated using the table. Starting from i = k, the first stage uses the state at time i Δt after the optional half-step braking. The second stage uses the predictor at (i + 1) Δt. No minimum is clipped. The outlet pressure re-evaluated on the last accepted state is recorded separately. The requested profiles are those of the first accepted state at each milestone. An initialization pass does not provide any independent scheme control after restart.

The historical case uses k = 0. A positive initialization with friction is rejected because the centered wave no longer solves the source-containing equations. Rejection E06 remains in force. This extension of the benchmark does not modify the network engine nor the R21 archives.

## Technical checks

The [Python pilot](amorce.py) verifies the tube.cpp fingerprint and adds two modes to a temporary compilation copy. The [tests](test_amorce.py) compare, over a short duration, the probe trajectories, balances, and outlet minima for the three laws, both with and without friction. They also verify the conservation of projection, initial and final profiles, restart instant, and rejections.

From this directory, with the same [computation environment](../paroi_reelle/README.md#replay), launch `python3 -B -m unittest -v test_amorce.py test_initial.py`.
