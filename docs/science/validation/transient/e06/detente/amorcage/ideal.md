# First step: why an exact average may lead to an unrealistically low pressure

During a sonic discharge, the first cell contains both accelerated gas and gas still at rest. The solver preserves an average. Interpreting this average as a uniform state, then performing an isentropic expansion to the outlet, modifies the calculated pressure at that face. This effect can be isolated without sensor data.

## An independent analytical reference

We use the [Riemann invariants for Euler](https://www.clawpack.org/riemann_book/html/Euler.html) and the definitions of [volume finite averages](https://www.clawpack.org/riemann_book/html/Approximate_solvers.html) by Ketcheson, LeVeque, and del Razo. The perfect gas is at rest before the instantaneous opening, with no source or reflection. Its ratio of specific heats is 7/5. The abscissa increases toward the closed end. Pressure is measured in units of the initial pressure p₀; velocities in units of the initial speed of sound c₀; densities in units of p₀/c₀². Energy per unit volume is measured in units of p₀.

For ξ = x/(c₀t) between 0 and 1, the velocity v and the speed of sound c satisfy v + c = ξ and v − 5c = −5. We deduce c = (5 + ξ)/6, v = 5(c − 1), ρ = 1.4 c⁵, and p = c⁷. Beyond 1, the gas remains at rest. At the sonic face, p★ = (5/6)⁷. The solution applies only to the interior of the pipe.

The [direct integration](initial.py) computes averages of the three conserved quantities by polynomial integration. On a fractional cell within the domain, if A and B denote the wave speeds at the two ends, the average of cᵏ is given by the sum of AⁱBᵏ⁻ⁱ for i from 0 to k, divided by k + 1. This formula does not require subtracting adjacent powers. The three polynomials are 1.4 c⁵, 7(c⁶ − c⁵), and 20c⁷ − 35c⁶ + 17.5c⁵. A cell crossed by the expansion shock is subdivided at radius ξ = 1, and the two averages are weighted by their respective lengths.

## What fraction comes from the first stage?

Let λ = c₀ Δt / Δx₁, with Δx₁ being the length of the first cell. At the first Heun stage, the output provides the exact sonic flow of the initial gas, and the internal face receives the flow of gas at rest. These two flows remain constant during Δt if λ < 1. Without a wall term, the Euler predictor thus obtained represents **exactly the conservative average** of the first volume at time Δt, up to rounding and boundary resolution errors.

The historical calculation then reconstructs the primitive variables from this average. It outputs the local pressure p [(5c − v)/(6c)]⁷. For the second stage, the slopes limited on both sides of the first internal face are zero because the second and third cells are still identical. The Rusanov flux can thus be computed directly, the first Heun step can be completed, and the output can be reevaluated on the accepted state.

| λ | Error at the boundary on the predictor | Error at the boundary on the first accepted state |
|---:|---:|---:|
| 0.225 | −1.2400 % | −1.1186 % |
| 0.1125 | −0.6517 % | −0.6185 % |
| 0.05625 | −0.3333 % | −0.3246 % |

These errors are relative to p★. The first column of results measures the boundary used for the second stage, the next one measures the boundary re-evaluated at the beginning of the following step. Both refer to the same physical time Δt. The minimum over all stages is not necessarily achieved by the accepted states. At fixed λ, refining the spatial grid reduces the initial defect duration but leaves these two relative errors unchanged. These values neither give the minimum over the entire trajectory nor the actual error in nitrogen.

From this directory, `python3 -B initial.py` reproduces the table using the standard library. The [cross-check](test_initial.py) compares the integral to the numerical projection onto cells fully or partially within the domain and verifies the first stages of the benchmark.
