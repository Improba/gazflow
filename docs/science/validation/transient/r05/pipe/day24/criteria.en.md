> English translation. [Original evidence file](criteria.md) preserved verbatim.

# R05, restart protocol over 24 h

This extension of the [initial benchmark](../criteria.en.md) preserves both volumes, capacities, and pressure, flow, and friction laws. It applies only to the case of drawdown without an initial added wave. The reservoir initially contains 18,000 kg, the pipe 9,000 kg. The three meshes are fixed prior to integration.

| Time step in s | Cells | Steps over 24 h | Reservoir pressure at the first step after contact, Pa | Transfer flow rate at this step, kg/s |
|---:|---:|---:|---:|---:|
| 300 | 4 | 288 | 1 170 145.530158 | 5.996765996494 |
| 150 | 8 | 576 | 1 125 292.650917 | 5.986993292575 |
| 75 | 16 | 1 152 | 1 103 072.461014 | 5.949114576516 |

These three forecasts of the [discrete benchmark](characteristics.py) refer to different times. Demand remains at 5 kg/s. External supply is 2 kg/s for 5,400 s, then 8 kg/s for 5,400 s, then 5 kg/s until the end of the day. The control changes immediately after the end of the relevant step, without resetting the pipe or the reservoir.

| End of phase, s | Cumulative supply, kg | Cumulative delivery, kg | Total inventory, kg |
|---:|---:|---:|---:|
| 5 400 | 10 800 | 27 000 | 10 800 |
| 10 800 | 54 000 | 54 000 | 27 000 |
| 86 400 | 432 000 | 432 000 | 27 000 |

## Admissibility of the continuous control

At 5 400 s, the reservoir must reach 7 200 kg and the pipe must contain 3 600 kg at an absolute pressure of 1 080 000 Pa. The pipe flow rate at this instant is 4 + u kg/s with u = x/L. Stopping the simulation here does not allow concluding on the effect of a refill. Maintaining a 2 kg/s flow rate must remain rejected. A restart profile that restores the daily balance may also miss gas between two output time steps.

**Counterexample.** A constant inflow of 5.2 kg/s after the contact results in exactly 432 000 kg over 24 hours. Let s be the time elapsed since the contact, k = Sc/V, and τ = 2L/c = 1/k be the acoustic round-trip time. Before the second return, the variation of reservoir mass above its minimum in the free solution under inflow F is

```text
z = max(0, ks − 1)
Δm = (F − 2) / k × [1 − exp(−ks) + 2(1 − (1 + z) exp(−z))] − 2s.
```

Indeed, compared to continued depleting, the additional mass y = Δm + 2s modifies the pipe inlet flow rate by k y before the return. The reflected wave, with fixed outlet flow, then subtracts 2k y(s − τ) from this flow rate. Integrating y′ + k y = F − 2, followed by y′ + k y = F − 2 + 2k y(s − τ), yields the previous expression. At s = 1.15/k, i.e., 59.385745 s, with F = 5.2, Δm = −2.481207 kg. Thus, the unsaturated model cannot serve as an admissible reference in this case.

**Control retained.** With F = 8, the affine particular solution after the contact has a flow rate of 6 − u kg/s, a uniform pressure increasing at 300 Pa/s, and a reservoir mass increasing at 2 kg/s. With F = 5, it has a flow rate of 5 kg/s and a constant uniform pressure. At each control change, the full solution preserves its state and can be decomposed into this particular solution and free waves.

An initial flow deviation of a(1 − u) without pressure deviation generates a free wave of zero total mass. Let m, ρ, q be the perturbations of reservoir mass, volumetric density, and pipe flow rate, respectively. The quadratic energy

```text
E = m²/V + S ∫ ρ² dx + (1/(c² S)) ∫ q² dx
```

is preserved by the two linear equations. Integration by parts cancels the boundary terms since m = Vρ(0), m′ = −q(0), and q(L) = 0. As S ∫ρ dx = −m, Cauchy-Schwarz yields m² (1/V + 1/(SL)) ≤ E = a² L/(3 c² S), so |m| ≤ 12.172 |a| in kg for a expressed in kg/s. Applied to the time derivative of this wave, the same estimate gives |m′| ≤ |a|. Indeed, initially m′ = −a, ρ′ = a/(SL) in the pipe, and q′ = 0. Any possible jump in derivatives at the junction does not contribute pointwise mass or energy.

The first wave has amplitude a = −2. The transfer from the reservoir to the pipe thus remains between 4 and 8 kg/s during charging. The reservoir mass increases from the outset and does not decrease during this phase. The second change adds a = 1, resulting in a transfer between 2 and 8 kg/s during steady operation. The maximum deviation from the linear mass profile remains below 36.52 kg, which is much smaller than the upper margin of 2,000 kg. These bounds use ideal acoustics without dissipation. They do not prove the admissibility of a real installation.

## Numerical reference and rejection

The [independent calculation](characteristics.py) solves the discrete equations directly in the variables w± = q ± Sp/c. For time step h and length Δx, set b = 1/(1 + 2ch/Δx) and A = 1 − 2b. The new downstream value of w+ in each cell equals A times its new upstream value plus b times the sum of its two old values. The direction is reversed for w−. The prescribed outlet flow **and** the reservoir balance close both recurrences through a linear equation in upstream flow. The reference case starts solely from the analytical contact profile. The Rust calculation retains its bracketed flow search with at most sixteen evaluations. This comparison checks the solution of the scheme’s equations. It distinguishes Euler damping from damping in a real pipe.

The [initial criteria](../criteria.en.md) remain applicable at each time step and cumulatively, including during mode changes. Connection error up to 10⁻¹¹ kg/s. Port flows and profiles at 10⁻⁹ kg/s, pressures at 0.001 Pa, inventories and cumulative masses at 10⁻⁶ kg compared to the discrete reference case. Pipe residual up to 10⁻⁸ kg per time step and 10⁻⁷ kg cumulatively. Residuals of the reservoir, transfer, and overall strictly below 10⁻⁶ kg per time step and cumulatively. No mass shall leave the boundaries. Reject any service loss or unauthorized supply exceeding 10⁻⁹ kg per time step. Only one initial contact is allowed at 5 400 s, bounded by 0.1 s. B07 must exactly recover this initial contact at the start of the restart time step, followed by a strict increase in inventory without any second contact. Any other contact or replacement of the initial profile leads to rejection.
