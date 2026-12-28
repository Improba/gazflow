# B02 · C5 regulator slope discontinuities

The adaptive C5 case at 500 m reaches 14,400 s with two switches, values C2, and four rejections. Three are mode change detections. The fourth is a violation of the initial ramp descent estimate at 7,200 s. The fixed time step of 60 s retains four rejections and no step reduction. At 250 m, the adaptive case records five rejections with default pipe storage, the [thermal relaxation](../../model/02-pipe.md#thermal-relaxation-storage) since 25 December 2026 (three in isothermal storage, previously published value).

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_mode_hysteresis -- --nocapture

docker compose run --rm --no-deps back cargo test --locked -p gazflow-core \
  --test transient_mode_hysteresis c5_measures_the_trajectory -- --ignored --nocapture
```

The second control compares the trajectory at 500 m against fixed calculations at 125 m / 1 s and 62.5 m / 0.5 s over the window 3,600 to 3,630 s. The calculations use time steps exceeding their mesh Courant floor.

The model uses a horizontal pipe of 10 km length, 0.5 m diameter, perfect gas with `χ = RT = 150 000 m²/s²`, and a Darcy coefficient of 0.02. The regulator carries setpoints of 50 kg/s and 45 bar absolute. The downstream pressure imposed increases from 40 to 43 bar between 0 and 3,600 s, remains constant until 7,200 s, drops to 40 bar at 10,800 s, and stays constant until 14,400 s. The rupture instants are already scheduled in the calculation calendar. [Definition and C5 criteria](../../model/10-organes-pilotes.md#c5-transient-forward-and-backward-without-oscillation-common-acceptance-of-the-step)

At the end of the two stages, references are determined by `p_b² − p_c² = K q²`, with `K = χ λ L/(D A²)`. For `p_c = 4 300 000 Pa`, the pressure setpoint yields `p_b = 4 500 000 Pa` and `q = 33,628740252 kg/s`. For `p_c = 4 000 000 Pa`, the flow setpoint yields `q = 50 kg/s` and `p_b = 4 459 902,852 Pa`. The test tolerances are `10⁻⁴` in relative terms for flow and 50 Pa for pressure. The switches must be exactly two and occur within the corresponding ramps. These references describe the expected equilibria. The trajectory near ruptures remains a solver output.

## Estimated restart

The schedule provides the left and right slopes of the imposed pressure. The controller reduces the step before the node, reserving space for the last steps. At the node, the implicit Euler method targets its own admissible minimum, 0,645497870 s in C5. The actually attempted step also respects the bound on the ratio with the previous step. Outside recovery, TR-BDF2 retains its estimator and its usual lower bounds.

For a cell, let `y = (ρ̄, q̄)` be the average of the two ports. The discrete equations give `f₀ = ẏ(t₀)` at the beginning of the step. The Euler error measured against the trapezoidal quadrature is `d = (y₁ − y₀ − h f₀)/2`. This follows from `y₁ − y₀ = h f₁` for Euler, hence `d = h(f₁ − f₀)/2`. The assembly projects this error into the inertia and continuity lines, using their physical scales. The algebraic lines have a zero right-hand side, including the momentum equation of a quasi-steady-state cell.

The linear solution uses the exact implicit tangent at the final point, with the active set of Newton. This tangent applies the form filter `(I − h J₁)⁻¹` to the differential variables. It requires an additional factorization on each estimated restart. This factorization enters the counter of the accepted state. The stage and rejection counters cover the failed attempts, the number of factorizations not being published. The correction is reprojected into volumetric densities via the EOS derivative, and into average cell flow rates. The absolute bounds and relative tolerance come from the study controls. A normalized error exceeding a count is considered a rejection. The restart preserves the Euler state and its mass balance when it passes the check. The stiffness filtering principle is that studied by Hosea and Shampine for their TR-BDF2 estimator. Here, the error and tangent are those of implicit Euler. [Hosea and Shampine, 1996, §3](https://doi.org/10.1016/0168-9274(95)00115-8)

At 3 600 s, in the defect recording at the Euler floor, the largest contribution of flow decreases from 1.8354 raw to 0.8271 filtered. The on-board TR-BDF2 prototype remains above one at the floor of its single step (2,203867582 s), from 3.4440 raw to 1.6184 filtered. The on-board TR-BDF2 is therefore retained unchanged outside short restarts.

The discrepancies below compare pressures at common points, average flows at the same cell ends, and total inventory. The imposed series are linearly interpolated in time at accepted calculation instants at 500 m. Values with default storage (thermal relaxation), recalculated on December 25, 2026; in parentheses, those previously published with isothermal storage.

| Comparison | First step after 3 600 s, Pa / kg/s / kg | Maximum over 3 600 to 3 630 s, Pa / kg/s / kg |
|---|---:|---:|
| Adaptive 500 m and imposed 125 m / 1 s | 4.49 / 0.00080 / 0.0073 (2.57 / 0.00066 / 0.0114) | 30.41 / 0.01016 / 0.1978 (34.40 / 0.01385 / 0.2433) |
| Adaptive 500 m and imposed 62.5 m / 0.5 s | 1.92 / 0.00043 / 0.0114 (1.15 / 0.00048 / 0.0149) | 30.09 / 0.00967 / 0.1992 (34.94 / 0.01326 / 0.2436) |
| Imposed 125 m / 1 s and 62.5 m / 0.5 s | 5.17 / 0.00197 / 0.00024 (5.48 / 0.00195 / 0.00022) | 8.12 / 0.00317 / 0.00065 (8.25 / 0.00383 / 0.00092) |

The Euler floor defect recording above, along with the following variants and mesh sweeps, were obtained under isothermal storage using the controller of their era and have not been recalculated.

The first step actually retained after 3 600 s lasts 0,676485551 s, taking into account the ratio to the previous step before the node. The first flow deviation from the fine reference remains below the local scale of approximately 0.0034 kg/s. The maximum deviation over the window exceeds this scale. The window simultaneously measures temporal accumulation and mesh sensitivity. Both references use the GazFlow box scheme and test the calculation refinement, with limited independence regarding time step and mesh.

## Floor and prior stages on the original controller

With `Λ = √χ = 387,298335 m/s`, the floor of an implicit stage at 500 m is `Δx/(2Λ) = 0,645497224 s`. For TR-BDF2 with doubled step size, each half-step has two implicit stages of fraction `d = (2 − √2)/2`. The floor of the full step thus amounts to `2 × 0,645497224/d = 4,407730756 s` before numerical margin. The value of 4,407735164 s observed in the reproduction includes both controller and floating-point arithmetic margins. The acoustic transit time through the pipe is 25.82 s. The floor and relaxation time do not have the same meaning. [Analysis of the box scheme and inverse CFL](https://doi.org/10.1017/S0956792522000079) · [Time step control in GazFlow](../../model/07-numerics.md#schedule-and-time-step-control)

In the last rejected step at 3 600 s, the largest contribution comes from the average flow rate in cell 19 out of 20, located at 750 m downstream. The full step yields 33,407971771 kg/s and the two half-steps yield 33,418866680 kg/s. For a difference of 0,010894909 kg/s, the current normalization gives 1.086377 after division by `2² − 1`. The maximum density component is only 0.015937. The dominant discrepancy therefore concerns the momentum in the pipe, near the pressure point where the slope changes.

The variants were tested in a copy, preserving the profile, the 500 m mesh, and the test thresholds. The first restart step targets the method's proper floor. Variants using an estimator preserve the model tolerances. The Euler variant without estimation studies damping, using the same restart as that employed for declared jumps.

| Variant | Observation on C5 |
|---|---|
| TR-BDF2 doubled, last step shortened before the node | The last step lasts 11.697609 s and reaches exactly 3 600 s. The next step remains rejected at the step floor, with an error of 1.086379. |
| Euler implicit doubled from the node | At 3 600 s, error 1.083888 at the floor of the doubled step of 1,290995740 s. |
| Embedded TR-BDF2 with the derivative from the last stage preserved | At 3 600 s, error 3.443988 at the floor of the single step of 2,203867582 s. The Hosea and Shampine stiffness filtering is not applied. |
| Euler implicit, raw trapezoidal quadrature defect | At 3 600 s, error 1.835410 at 0,645497870 s. The defect is `(h/2)[f(t+h,y_h) − f(t,y_0)]`, evaluated on differential components and normalized as in the doubled step. |
| An Euler step at each slope change, without local control on this step | The horizon, values C2, and the two switches are recovered. Thirteen rejections are counted, eleven of which occur after the first mode change due to local error. |

The raw embedded estimate can amplify stiff components. The error bound for a filtered estimator remains undetermined in these tests. Case C2 checks the values after relaxation. A filtered restart test should also check local dynamics against either an independent reference or one resolved in space and time. [Hosea and Shampine, 1996, analysis of the TR-BDF2 estimator](https://doi.org/10.1016/0168-9274(95)00115-8)

## Mesh sensitivity

Sweeping with the original controller and the same profile. The indicated length is the maximum requested by the meshing module. For each reached horizon, the C2 checks and the two switches have been executed. The adaptive budget of four rejections remains a criterion of the original benchmark at 500 m.

| Maximum requested mesh size | Calculation mode | Accepted steps | Rejections or termination reasons |
|---:|---|---:|---|
| 500 m | Adaptive TR-BDF2 | Partial | Error 1.086377 at 3 600 s, floor 4,407735164 s |
| 475 m | Adaptive TR-BDF2 | Partial | Error 1.004353 to 3 600 s, floor 4,007031967 s |
| 450 m | Adaptive TR-BDF2 | 96 | 56 |
| 425 m | Adaptive TR-BDF2 | 94 | 56 |
| 400 m | Adaptive TR-BDF2 | 92 | 55 |
| 375 m | Adaptive TR-BDF2 | 89 | 51 |
| 350 m | Adaptive TR-BDF2 | 86 | 45 |
| 300 m | Adaptive TR-BDF2 | 86 | 47 |
| 250 m | Adaptive TR-BDF2 | 89 | 53 |
| 500 m | Fixed step of 60 s | 249 | 4, no step reduction |

On mesh elements tested between 450 and 250 m, a step can simultaneously satisfy both the error limit and the floor. The number of rejections remains between 45 and 56. The fixed step satisfies its own reference within documented tolerances. The fixed-step mode does not compute a local estimation.

Rejections following a regime change and the rejection at the slope node are two distinct observations. The results of this benchmark qualify the equilibrium of sheet C5 and the detection of switches under tested conditions. Regulatory margins and transient pressure trajectories still require an independent reference.
