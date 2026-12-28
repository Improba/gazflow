> English translation. [Original evidence file](protocole.md) preserved verbatim.

# Test of rejection of characteristic transport

Protocol specific to the experiment, fixed prior to any calculation of shifted cases. None of these criteria replaces contract R03 or validates the engine.

## Imposed cases

Horizontal uniform pipe, length 1,600 m, diameter 0.8 m, ideal gas R = 500 J/(kg K) at 320 K, methane for viscosity, roughness 10⁻⁵ m, p₀ = 3 MPa, initial and downstream flow rates zero. Two ramp and closure shift scenarios will be tested with and without friction.

| Series | Start time a (s) | End time b (s) | Closure time f (s) |
| --- | ---: | ---: | ---: |
| A | 5/128 | 2 + 5/128 | 6 + 89/128 |
| B | 3/128 | 2 + 3/128 | 6 + 95/128 |

The upstream pressure increases linearly from p₀ to p₀ − 500 Pa over the interval from a to b, then remains constant until f. At f, the open state is published and then the system is closed. Cells N = 32, 64, 128, 256. The nominal time step is 1.5 Δx/c, truncated only at the transitions a, b, f and at the observations 8, 12, 16 s, then returned to the nominal time step. Speed c = 400 m/s. The closure reaches the downstream end at f + 4 s, then returns to the upstream end at f + 8 s. The first wave of the ramp also returns to the upstream end after 8 s. No event is shifted to align fronts.

## Announced criteria

* In the absence of friction, compare cell-averaged values to the exact acoustic reflection solution projection. With friction, compare two successive grids after averaging pairs of fine cells. This check only verifies self-convergence.
* For each of the two fields p and q, compute the spatial average of absolute errors and then the maximum over the three times 8, 12, and 16 s. At each doubling allowing comparison, require a ratio no greater than 1/√2, corresponding to order 1/2 in L¹ norm for a discontinuity front. Report each failure. Pointwise comparison of a discontinuity does not possess this property. Report separately the maximum pressure downstream deviation after 8 s without friction, using a left-trace convention for a jump, without including it in this criterion.
* At each step, require the relative mass deviation per cell and overall to be equal to 10⁻¹², reported against the corresponding initial inventory. Verify the final signed mass balance reported against the initial inventory at 10⁻¹¹, the mass drift after closure at 10⁻⁷ kg, and the wall flows at 10⁻⁹ kg/s. In the absence of friction, the two relative invariants must remain between −1 000 and 0 Pa, within 10⁻⁸ Pa for rounding.
* Independent check of the turbulent source term only. At ρ = p₀/c² and initial q of +1 then −1 kg/s, integrate for 20 s over 16, 32, 64, and 128 equal steps. Compare to q₀/(1 + λ |q₀| t/(2 D A ρ)), with λ from Nikuradse. The flow rate must preserve its sign and decrease in magnitude, pressure must remain unchanged, and the absolute error must decrease by at least a factor of two at each doubling.

A single failure is sufficient to invalidate the entire set of related checks. The experiment neither validates the network nor the closure decision based on calculated pressure.
