# Independent thermal time step in the multilayer network

The [radial conduction of the network](radial58.md) can use a shorter thermal time step than the hydraulic time step and a second-order scheme for sources. The maneuver steps, flow rates at ports, and front passage times are provided by the same calculations as before.

## Activation and restart

In the Rust library, select the pipes with `DynamicThermalInput.multilayer`, then choose a maximum duration for integrating their sources.

```rust
use gazflow_core::thermal::multilayer::TimeIntegration;
dynamic.multilayer_time = Some(TimeIntegration::Sdirk2 { max_step_s: 7.5 });
```

The choice of `BackwardEuler { max_step_s }` refines the time step using the previous scheme. Without this option, each half-transport interval uses a single Euler implicit resolution. Pipes with global coefficient or two capacities retain their treatment. As with the multilayer geometry, the temporal choice is serializable for traceability and is rejected in the input JSON study. A Rust literal that fills all fields of `DynamicThermalInput` must add `multilayer_time: None` to preserve historical selection. `DynamicThermalInput::default()` does this automatically.

Each half-interval of source duration $D$, before or after parcel movement, is divided into $n=\lceil D / d_{\max}\rceil$ equal parts. The requested limit must be strictly positive and finite. The solver rejects more than one million sub-steps per half-interval. The stage command and pressures remain fixed. The work calculation uses the stage pressure derivative. Temperature and gas capacity are re-evaluated at each sub-step. No additional sub-step state is needed for restart. The same settings must be provided to reproduce the same trajectory.

## Equations and balance

On a sub-step of duration $d$, the contacts and pressure work per unit time $W_p$ are fixed. At each thermal iteration, a constant per-parcel capacity $C_p$ is used. The system is then linear. The gas equation is

$$ C_p \dot T_p = W_p - \sum_j \frac{L f_{pj}}{R_0}(T_p-T_{j,0}). $$

Each solid cell receives the incoming flow minus the outgoing flow. We denote $Y$ the vector of temperatures and $F(Y)$ its derivative. The algorithm [SDIRK2](../../../back/crates/gazflow-core/src/thermal/multilayer/time.rs) reuses the implicit elimination of profiles and parcels. With $\gamma=1-1/\sqrt{2}$ and $b=(1-\gamma)/\gamma$, it computes

$$ Y_1=Y_0+\gamma d F(Y_1),\qquad Y_2=Y_1+\gamma d F(Y_2),\qquad Y_+=Y_1+b(Y_2-Y_1). $$

For this linear system, this formulation is equivalent to the two-stage SDIRK2. On a proper value mode $\lambda$, with $z=\lambda d$, the amplification factor is

$$ R(z)=\frac{1+(1-2\gamma)z}{(1-\gamma z)^2} =1+z+\tfrac12 z^2+O(z^3). $$

The scheme is L-stable. Fast diffusion modes are damped as $z$ approaches $-\infty$. The factor may change sign. For each pipe, the calculation checks that the linearized gas and solid temperatures remain within the initial temperature interval, including the outer boundary, expanded by the extrema of $W_p d/C_p$ and zero. A local check completes this control. When all wall faces of a parcel remain steady state, up to rounding, at both resolutions and after extrapolation, the gas must remain between its initial temperature and its forced equilibrium.

$$ T_{p,\infty} = \frac{W_p + \sum_j G_{pj}T_{j,0}}{\sum_j G_{pj}}, \qquad G_{pj}=L f_{pj}/R_0. $$

This bound allows wall temperature to drop due to pressure work. It does not apply to walls that are temperature-variable.

If extrapolation exceeds these bounds beyond rounding, the calculation retains $Y_1$ and resumes the remaining duration $(1-\gamma)d$ in implicit Euler. This order-one reversion truncates no flow. This global pipe control does not guarantee monotonicity of each mode.

The first iteration uses $m_p c_p$ at the start. To avoid a large exchange with a variable capacity exceeding equilibrium at the enthalpy inversion point, the predicted enthalpy change is compared to that from the calorimetric law. If their absolute difference, divided by $C_p$, exceeds $10^{-10}$ K, the calculation restarts with the same profiles and the same balance using the secant capacity.

$$ C_p = m_p\frac{h(P_p,T_{p,+})-h(P_p,T_{p,0})}{T_{p,+}-T_{p,0}}. $$

The parcel's pressure and composition remain fixed during this evaluation. Only the converged iteration is retained. An invalid capacity or a persistent defect after sixteen iterations triggers a rejection.

For each of the four flows and the three inventory variations, two Euler integrals over duration $\gamma d$ are combined into $Q_1+bQ_2$. During reversion, the two integrals actually retained are simply added. Each parcel receives the full work $W_p d$ and transfers the calculated heat to the wall using the same weights. The solver then inverts the updated enthalpy using its equation of state. The balance `thermal.balance.multilayer` indicates the number of sub-steps over all selected pipes (`substeps`) and the number of reversals (`limited_substeps`). Zero counters are omitted during serialization.

## Temporal verification of imposed forcing sources

The [Rust benchmark](../../../back/crates/gazflow-core/tests/transient_multilayer_time.rs) advances the transport over four time intervals of 120 s with zero flow at the ports. A pipe of two meters is divided into two cells of equal length. Parcels of 0.5, 1, and 0.5 kg occupy respectively the first half of the first cell, the two central half-cells, and the last half-cell. The gas leaves at 330, 295, and 280 K, while the solid parts of each cell are at 301 and 287 K. The remote boundary is at 286 K. The resistances and capacities of the [reference cut](../validation/transient/radial57/protocole.md) use one cell per material. At 3 MPa, the reference case employs a synthetic calorific law $h(T)=2200T+2(T-300)^2$ in J/kg for $T$ in kelvins. The imposed work terms correspond to +50 and −30 Pa/s. These forcing terms are used to isolate thermal integration. They do not represent a calculated pressure evolution in a closed pipe.

The independent RK4 reference reconstructs the resistances, capacities, and nine temperature equations from physical data. It also integrates the four flows. The comparison of its time steps of 0.25 and 0.125 s must yield less than $10^{-10}$ K and $10^{-6}$ J at the four time points. The deviations at the 0.125 s step are measured separately for thirteen quantities. Each maximum must give an observed order $\log_2(e_d/e_{d/2})$ between 1.85 and 2.15 on each pair, without reversion.

On December 27, 2026, the observed orders range from 2.0123 to 2.0238 on the first pair and from 2.0054 to 2.0113 on the second pair. The tables provide the maxima by temperature family and the deviations on cumulative integrals. The four transport intervals are identical across the three grids. None of the three runs triggers a reversion.

| Thermal time step | Gas (K) | Wall (K) | Coating (K) | Soil (K) |
|---:|---:|---:|---:|---:|
| 30 s | 0.015522 | 2.264 × 10⁻⁴ | 2.129 × 10⁻⁴ | 3.089 × 10⁻⁸ |
| 15 s | 0.003836 | 5.567 × 10⁻⁵ | 5.257 × 10⁻⁵ | 7.644 × 10⁻⁹ |
| 7.5 s | 0.000954 | 1.381 × 10⁻⁵ | 1.308 × 10⁻⁵ | 1.902 × 10⁻⁹ |

| Thermal time step | Gas to wall (J) | Wall to coating (J) | Coating to ground (J) | Ground to exterior (J) |
|---:|---:|---:|---:|---:|
| 30 s | 14.1913 | 1.59179 | 0.368632 | 5.140 × 10⁻⁵ |
| 15 s | 3.50684 | 0.392717 | 0.091274 | 1.274 × 10⁻⁵ |
| 7.5 s | 0.87200 | 0.097686 | 0.022718 | 3.171 × 10⁻⁶ |

## Network with compression, mixing, and inversion

A variant of the [reference case C02/C03/C04](../validation/transient/c04-delivery/README.md#active-compressor-inversion-and-expansion) preserves the 24 Euler hydraulic steps of 2 s and the same controls. It applies SDIRK2 with a time step upper bound of 0.25 s to the multilayer profiles of two axial cells, each comprising two wall cells, two coating cells, and sixteen soil cells. The [delivery test](../../../back/crates/gazflow-core/tests/transient_delivery_coupled.rs) requires at least eight sub-steps per hydraulic step, without reversion. It monitors the discharge setpoint, the enthalpy input at the station, the pressure work, constituents, and energy at each step. It also compares the twelve steps following restart from 24 s. The delivered quantities reference uses simulated port flows. The electric motor does not consume any combustible gas.

Over the 48 s period, the twelve steps after restart reproduce the continuous steps. The maximum imbalance in the gas and solid balances is 5.494 × 10⁻⁶ J per step, and the maximum deviation of delivered quantities from the reference reaches 1.364 × 10⁻¹² mol. At inversion, the pressure work is −374,573.15 J and the flow rate at the inlet of the pipe is −2.472 kg/s. The [historical reference](radial58.md) retains its defect of 2.942 × 10⁻⁶ J. These conservation errors do not measure temperature error.

## Other checks and limits

- An analytical solution highlights the limitations of global bounds alone. At 310, 262, and 310 K, the three parcels leave both walls at 286 K through exact compensation. Masses are multiplied by $30/(7\,2200\,R_0)$ such that each wall deviation is multiplied by $\exp(-7)$ at 30 s. Without local control, $R(-7)=-0{,}204158$ would cause deviations at the wall to reverse sign at each half-step while still respecting global bounds. The two Euler reversals preserve the sign but leave a wall deviation of 0.07287 K after 60 s instead of 0.000020 K. At a thermal step of 1 s, the test requires an error below $10^{-6}$ K relative to the analytical solution, without reversion. The control expansion at −2,500 Pa/s allows the initially 287 K gas to cool below 286 K.
- The stiff reference reduces the three gas masses by a factor of one million. The two 30 s sub-steps bring a gas at 260 or 330 K near a wall initially at 286 K. Constant and variable capacity tests control the reversal, the direction of heat exchange, the transferred heat, and a final deviation from 286 K below $10^{-5}$ K.
- The restart control imposes a flow rate of 0.1 kg/s for 7 s, followed by a reversal of the flow for 8 s with a 50% molar hydrogen injection. The maximum thermal time step is 0.7 s. Mass, component, enthalpy, and layer balances are checked at each time interval. The restart JSON state and the continuous calculation must yield the same state and the same balance after the flow reversal.
- Uniform rest, rejection of invalid steps, and reading a balance without flow meters complete these internal checks. The source refinement does not demonstrate the order of the coupled hydraulic network, nor the spatial accuracy of the cross-section, nor agreement with field observations.

## Reproduction

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer_time --test transient_multilayer \
  --test transient_dynamic_thermal --test transient_delivery_coupled \
  --test radial_multilayer -- --nocapture
```
