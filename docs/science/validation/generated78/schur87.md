# Nodal reduction of the linear acoustic boxes

## Prediction and scope

This separate control follows the [conditioning analysis](../../model/scaling87.md).
We know the similarity failures from 78. Before solving the reduced
system, fix the [24 inputs](inputs.jsonl), 25 m cells, 0.125 s steps,
TR-BDF2 and the same acoustic assumptions as [78](protocol.md).
Compare against the two numerical policies in [88](protocol88.md).
The hypothesis is that a large part of the observed discrepancy against
continuous delays survives exact solution of the *discrete* system.
A smaller algebraic error need not resolve an under-sampled wave.

## Derivation

Let x be pressure relative to the common rest pressure in Pa. On each
cell from i to j use through-flows q and r in kg/s, both positive from i
to j. Put Z = A/c (mass-flow admittance), θ = Δx/(2ch), with h the
implicit stage coefficient in seconds. With no drag, gravity or convection
and constant isothermal sound speed c, divide the momentum equation by
the positive sum of absolute pressures. In SI units the two rows become

```text
q − r = Z θ (x_i + x_j) + b
q + r = Z/θ (x_i − x_j) + a.
```

For the trapezoid, b = −Zθ(x_i⁰ + x_j⁰) − (q⁰ − r⁰)
and a = q⁰ + r⁰ + Z/θ (x_i⁰ − x_j⁰).
For BDF, b = −Zθ(x_i* + x_j*) and a = q* + r*, where
* denotes α times the old state plus (1 − α) times the trapezoid
state, α = −(1 − γ)²/[γ(2 − γ)], γ = 2 − √2. Both stages use
h = γ Δt/2 and the physical boundary values at the stage time.

Summing the outgoing flows q and −r at the corresponding nodes gives
a pressure system. The cell's symmetric block has diagonal
d = Z(θ + 1/θ)/2 and off-diagonal e = Z(θ − 1/θ)/2. Its eigenvalues
are Zθ and Z/θ. Both are positive. Assembling by addition and fixing
the source pressure preserves positive definiteness on incident free
nodes. For D the assembled diagonal, every eigenvalue of
D⁻¹ᐟ² K D⁻¹ᐟ² lies in [1 − ρ, 1 + ρ] by the row discs of D⁻¹ K,
where ρ = max |θ² − 1|/(θ² + 1) over cells. Thus the scaled spectral
condition number is at most (1 + ρ)/(1 − ρ), independent of topology
and area ratios at fixed θ. This bound applies to the reduced matrix
in these coordinates only. Long steps with θ near zero lose the bound
in the limit. The result gives no such guarantee for active devices
or variable thermodynamic properties.

## Checks fixed before the reduced solve

Use diagonal Jacobi updates from rest with a 64-iteration cap. Require
the maximum diagonal-scaled residual at the returned iterate to be at
most 10⁻⁹ Pa and both original flow equations and nodal balance within
10⁻¹⁰ kg/s at every stage. Report the maximum fixed-point residual and
the exact-arithmetic bound obtained by dividing it by 1 − ρ.
Cross-check nonzero flows of either sign on a single cell by direct
elimination and check one network under sign and length transformations.

Score all 81 endpoint dates for each baseline against the original
delay solution. Use the same free probes and thresholds. Report how
many signals exceed 5% or the overshoot criterion, and how many cases
exceed 1 g inventory error. Compare each available Rust trajectory
to the reduced one using the original 0.001 Pa, 10⁻⁸ kg/s and 10⁻⁷ kg
budgets. Keep missing cases and all negative verdicts. The analytical
comparison and agreement with the discrete solution are separate.
Do not infer production runtime from this Python reference.
