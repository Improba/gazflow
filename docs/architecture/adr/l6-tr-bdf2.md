# L6. TR-BDF2 integrator

## Method

The second-order integrator uses TR-BDF2 with `γ = 2 − √2`. The first stage applies the trapezoidal rule at `t + γ Δt`. The second applies BDF2 at `t`, `t + γ Δt` and `t + Δt`. For this value of `γ`, the method is L-stable, the final stage gives the accepted state and both stages share the implicit coefficient `γ Δt/2`. Algebraic device laws and boundary conditions are imposed at each stage time. [Hosea and Shampine, §2 to 3](https://pages.mtu.edu/~struther/Courses/OLD/Other/LessOld/5628_11/TRBDF2_Hosea_AppNumMath_20_pp21-37_1996.pdf#page=4)

In the fitted momentum equation, the spatial contribution from the previous state is converted to a rate of change of flow before trapezoidal combination. The scaling coefficient in Pa² depends on the cell pressures. Time differences use the physical histories stored at each port.

## Mass identity

For net mass flow `F` into the inventory, accounting for fuel withdrawal from the network, the two stages satisfy

```text
Mγ − M0 = (γ Δt/2) (F0 + Fγ)
M1 − a Mγ − b M0 = (γ Δt/2) F1
a = 1/[γ (2 − γ)]
b = 1 − a
M1 − M0 = Δt [ (F0 + Fγ)/(2 (2 − γ)) + (γ/2) F1 ]
```

The report uses this identity for TR-BDF2 and the backward Euler identity for Euler. Accepted states store cumulative boundary mass and cumulative imbalance. The ramp regression test checks the absolute imbalance and final-stage port flows. The manufactured standing wave tests the temporal order of the full solve on the same mesh. [Balance tests](../../../back/crates/gazflow-core/tests/transient_network.rs) · [Acoustic tests](../../../back/crates/gazflow-core/tests/transient_acoustics.rs)
