# Adaptive startup of the multilayer model

The [flow case 27 December](radial58.md#adaptive-startup-limit-observed) starts from a horizontal pipe of 100 m length, internal diameter 0.6 m, upstream pressure 3 MPa, and downstream withdrawal 0.1 kg/s. The perfect gas has specific constants $R=500$ and $c_p=2\,200$ J/(kg K). The injected gas is at 310 K and the outer boundary at 286 K. The 2 wall cells, 2 coating cells, and 16 soil cells, along with the film and radial Euler implicit scheme, remain those of the reference case.

## Why original meshes fail

An isothermal calculation establishes the initial flow rate. Heat exchanges start abruptly at $t=0$. TR-BDF2 compares a full step to two half-steps, with a minimum study duration of 0.1 s and a maximum of 4 s. The gas cooling varies the wave speed during the step.

| Axial cell | First historical rejection | Current result at the smallest admissible step |
| --- | --- | --- |
| 100 m | A stage receives 0,111639456 s while it should exceed 0,111639968 s. | Normalized error 518.927284 at 0,762326150 s. |
| 10 m | Normalized error 41.869625. | Normalized error 41.869625 at 0.1 s. |

The [controller](../../../back/crates/gazflow-core/src/transient/step_control.rs) recalculates the step from the ratio between the rejected stage floor and the received duration. In adaptive thermal mode, it retains this bound for subsequent tests originating from the same state. It allows up to six CFL iterations for TR-BDF2 and three for Euler. Each new stage still verifies the inverse CFL condition. At 100 m, the calculation thus achieves local error measurement. On the two fixed meshes, the rejection at 0 s remains justified.

## Explicit choices in the Rust library

The method [RefinementStudy::thermal_start_grid](../../../back/crates/gazflow-core/src/transient/adaptation.rs) calculates before any simulation the number of cells per pipe based on the declared minimal duration. For an adaptive step $h_{\min}$, the target length is

$$ \Delta x_\mathrm{cible}=2\times0{,}8\times c_{\min}\times f\times h_{\min}, \qquad f=\frac{1-1/\sqrt{2}}{2}\quad\text{pour TR-BDF2}. $$

For Euler, $f=1/2$. The minimum celerity is that of the reference gas at the imposed pressures in the steady state, with the chosen storage law. The estimation requires at least one imposed pressure. The factor 0.8 is that of the [usual mesh](../../../back/crates/gazflow-core/src/transient/mesh.rs). This projection preserves a requested finer discretization and pipes with algebraic momentum on a single cell. It neither guarantees the accuracy nor the admissibility of all steps.

`RefinementStudy::thermal_start(departure, max_cells, max_steps)` performs a single replay with this mesh. It recalculates the steady state at the left boundary of the schedule and initializes masses, parcels, and radial profiles on the retained grid. The fingerprint includes the mesh, the start type, and the first proposed time step. The benchmark budgets are 512 axial cells in total and 2,000 accepted steps. A breach interrupts the calculation. The complete replay retains the state of each step, including radial profiles, which increases memory requirements.

- `ThermalDeparture::Coupled` solves the steady state with the same exchange as the transient. Gas temperatures decrease toward the downstream direction. The test compares the initial downstream temperature to $286+24\exp[-100/(0{,}1 c_p R_{\rm th})]=289{,}2822$ K with an accuracy of 0.01 K. The transition from cell averages to moving parcels may still excite small oscillations.
- `ThermalDeparture::Isothermal` preserves the sudden start. The gas is at 310 K everywhere at the origin. In both cases, each initial radial profile corresponds to steady-state conduction between the local gas and the outer boundary.

Both resolutions use `TransientConfig.initial_step_s` to propose from the outset the minimal duration fixed in `solver.step_control.min_seconds`. The first setting is optional and the default proposal remains the maximum of the study. A value outside declared bounds is rejected. The solver never reduces the minimal study duration on its own. With the same duration choice, both initial discretizations (100 m and 10 m) lead to an identical grid. The test verifies this equality before executing each replay.

## Measurements and checks

The normalized error ceiling remains 1. The relative tolerance is set to $10^{-4}$. Absolute thresholds remain at $10^{-6}$ kg/m³, $10^{-6}$ kg/s, and $10^{-3}$ K. Each accepted step includes an estimate, including the first. Tests check mass per step, cumulative mass, and inventory discrepancy between parcels and hydraulic storage at $10^{-7}$ kg, enthalpy and internal energy of the gas at $10^{-4}$ J, per material, and total gas and solid at $10^{-3}$ J. Solid inventories are contiguous.

| Start at 20 s | Minimum declared | Cells | Accepted steps / rejections | Stages | Maximum error | Maximum mass defect per step | Maximum gas and solid defect per step |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Coupled | 0.01 s | 96 | 47 / 11 | 348 | 0.993514 | 4.59 × 10⁻¹² kg | 1.86 × 10⁻⁵ J |
| Abrupt | 0.002 s | 477 | 1 321 / 311 | 9 792 | 0.998763 | 5.76 × 10⁻¹² kg | 6.01 × 10⁻⁴ J |

The CFL floor reduced to the full time step reaches respectively 0.008220 s and 0.001599 s at the accepted time points. Compared to the initial state, the maximum pressure downstream and upstream flow rate variations amount to 0.0912 Pa and 0,0000720 kg/s for the coupled start, 24.15 Pa and 0.03052 kg/s for the abrupt start. The first calculation retains a small perturbation. These two starts correspond to different initial inventories and profiles. Their difference therefore does not measure a discretization error.

For the abrupt start, we also monitor the first 20 ms, before the downstream arrival of the wave emitted upstream. At this instant, the linearized acoustic solution with uniform heat source gives, to first order in time,

$$ \dot p_\mathrm{aval}=-\frac{R(310-286)}{(c_p-R)A R_{\rm th}}, \qquad \dot q_\mathrm{amont}=-\frac{A}{c}\dot p_\mathrm{aval}. $$

With a cross-section of $A=\pi(0{,}3)^2$ m², a total resistance per meter of $R_{\rm th}=0{,}22847$ m K/W and an adiabatic wave speed of $c=447{,}87$ m/s, the slopes are −109.27 Pa/s and +0.068985 kg/s². The test requires less than 5% relative deviation on both variations at each date within this short window. At 20 ms, a calculation stopped at this time gives −2.18543 Pa and +0,00137961 kg/s. This local analytical verification and internal balances do not measure the global error over 20 s. No network gas instrumented measurement is involved in the reference case.

## Cost and reproducibility

The long run took 90.57 s excluding compilation on a shared host, with a Docker quota of two CPUs and only one test running. After 77 s of computation, the observed resident memory reached 675,488 Kio. This snapshot does not capture the peak during the entire execution. The nine short tests in the file took together 0.90 s. The fine mesh is costly, and the 311 rejections from the abrupt start show that adaptation remains active during this transient.

The recording uses the Git base `6854413b` with local modifications from the work package, Rust 1.88.0 and profile `validation`. The SHA-256 fingerprints of this run allow identification of the inputs and the binary.

| Source | SHA-256 |
| --- | --- |
| Synthetic test and data in `transient_multilayer.rs` | `b6b9f76b03a2276a217d151a42cba5575ac3620d945c8240b609853cef665fa9` |
| Test executable | `19e749c41ae0142e8afa190a4e9c8277e990400202bf1a7c05c3dae3bb61ca45` |

The [Rust test](../../../back/crates/gazflow-core/tests/transient_multilayer.rs) contains the inputs. The full transient startup calculation is separated from rapid tests due to its cost. From the repository root, execute the following two commands.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer --test transient_adaptation57 -- --nocapture
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer -- --ignored --nocapture
```
