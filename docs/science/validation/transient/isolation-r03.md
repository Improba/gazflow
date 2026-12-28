# R03, pressure closure based on calculated pressure and isolated mass conservation

## Question and evidence status

The B05 reference case of `transient_wave_oracle.rs` compares the free wave to the characteristic method on three meshes. The B04 test of `the_crossing_is_bracketed_around_the_exact_instant_for_two_imposed_steps` records the date of a pressure threshold crossing. The B04 test of `a_day_with_a_conditional_maneuver_replays_and_the_trigger_time_survives_the_step` uses a calculated pressure and sets its threshold from a passage of the same engine. The active train B14 compares controls and trajectories between cells. This check adds an independent date for a threshold applied to a **calculated** pressure, a physical closure, and an analytically determined isolated mass. It does not use any reservoir R05.

## Physical reference and fixed criteria before execution

Reinitialize the acoustic domain B05. Horizontal pipe of length L = 1 600 m and diameter D = 0.8 m, cross-section A = πD²/4. Ideal gas isothermal at 320 K, R = 500 J/(kg K), c = √(RT) = 400 m/s. No friction, no convection, no thermal exchange. An ideal valve in open position connects the upstream pressure p₀ = 3 000 000 Pa absolute at inlet x = 0. The outlet flow rate at x = L remains zero. Initially q = 0 and the pressure is p₀ + Δp sin(kx), with Δp = 1 000 Pa and k = π/(2L).

The continuity and momentum equations are ∂ₜp = −c²/A ∂ₓq and ∂ₜq = −A ∂ₓp. Before closure, their solution simultaneously satisfies

* p(x,t) = p₀ + Δp sin(kx) cos(ωt), with ω = kc = π/8 rad/s.
* q(x,t) = −AΔp/c cos(kx) sin(ωt), positive in the upstream-to-downstream direction.
* M(t) = A L p₀/c² + 3.2 cos(ωt) kg, obtained by integrating A p/c².

At the first passage below p₀ + Δp cos(ω × 169/64), the upstream valve closes immediately. The first exact crossing is thus t★ = 169/64 = 2.640625 s. It is strictly within a time step on each of the three meshes, at mid-step on the finest mesh. The downstream pressure is monotonic until 4 s and is not imposed. After closure, both end flows are zero. The isolated mass must remain that of the closure. The effect of closure cannot reach the downstream end before t★ + L/c, beyond the 4 s test. Thus, the value of p(L,t) maintains the same reference until the end. A second threshold p₀ − 500 Pa must keep the valve open and the inlet flow negative until 4 s.

The three meshes inherit the time steps and cells from B05. The minimum time step of the controller is half the grid's ceiling, the maximum time step ratio is 2, and adaptive reductions are disabled. The inverse CFL and solver tolerances remain active. The requested localization equals the full time step of each grid. The expected bounds are directly derived from the position of t★ within the grid.

| Cells | Maximum time step (s) | Start of the curve (s) | Observation and closure (s) |
|---:|---:|---:|---:|
| 64 | 0.125 | 2.625 | 2.75 |
| 128 | 0.0625 | 2.625 | 2.6875 |
| 256 | 0.03125 | 2.625 | 2.65625 |

Require both full trajectories at each cell, no unresolved intervals, one event only on the first attempt and none on the second. Check pressure upstream and downstream of the threshold and Euler restart after closure. The valve flow rate and the flow rates on the two closed faces must then remain below 10⁻⁹ kg/s in magnitude. The downstream pressure, the upstream flow rate before closure, and the linepack at the actually observed time must remain within 1.25 % of their perturbation scale B05, respectively 1 000 Pa, AΔ p/c kg/s, and 3.2 kg. At the five common time instants between 0.5 and 2.5 s inclusive, the maximum error of each signal must decrease by at least a factor of 1/0.6 per refinement. The same criterion applies to the closure delay and the isolated mass error relative to M(t★).

Compare separately the retained mass against M(t★) and against M(t_action). The upper bound for the withdrawal delay is (AΔp/c) × (t_action − t★), in kg. The total error bound is this quantity plus 0.04 kg of discretization error. The mass must remain constant after closure to within 10⁻⁷ kg. The B04 balances remain required, with 10⁻¹² kg per time step and 10⁻¹¹ kg at the cumulative final inventory. Any failure remains a negative result. No adjustment of output tolerances is allowed.

## Execution

The [analytical test](../../../../back/crates/gazflow-core/tests/transient_r03_isolation.rs) uses the three grids. Starting from `/app/back` in the bounded container, launch the test independently.

```sh
cargo test --locked --release -p gazflow-core --test transient_r03_isolation \
  -- --test-threads=1 --nocapture
```

Preserve the real status and the log including lines `R03 `. The reference is evaluated in closed form within the test. No engine trajectory sets a threshold and no corpus file is required. The results neither validate industrial pressure losses nor the propagation of the closure front to the other end. They do not constitute a field-synchronized measurement validation.
