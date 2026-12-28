# Refine intervals without modifying the controls

Two preliminary calculations sample the same pressures at the same dates. For each date $t_i$, the indicator is the maximum over the nodes of the absolute value of the pressure difference in Pa. The user sets the threshold and the final time step in seconds. The [constructor](../../../back/crates/gazflow-core/src/transient/windows.rs) marks the interval from $t_{i-1}$ inclusive to $t_i$ exclusive when the maximum is strictly above the threshold. The first interval starts at zero. Two adjacent marked intervals are merged.

```rust
use gazflow_core::transient::{TransientConfig, pressure_refinement};

let mut config = TransientConfig::new(hydraulic);
config.step_windows = pressure_refinement(&observations, 5., 18.75)?;
```

The controller imposes a stop at both ends of each window. No control node, boundary jump, or Euler restart is added. The local upper bound applies to the proposal, the distribution of remaining steps, and new attempts. In adaptive mode, step reduction begins upstream if the ratio between successive steps requires it. During replay on a refined mesh, the proposed first step and local upper bounds are bounded by the new study upper bound. Once the window is completed, step growth is still limited by the authorized ratio. Absolute bounds, error estimators, and the inverse CFL remain in force. A local upper bound exceeding the global bound or an interval that cannot be subdivided may therefore lead to a rejection. The C12 restart mode excludes this option.

Windows are an option of the Rust core. Archive indicators, thresholds, and windows in addition to the model stamp. An empty list preserves the initial behavior. The [acceptance test 1590](../validation/transient/c05/fenetre59/README.md) uses hourly dates, an imposed global ceiling, and two new full calculations whose time steps are halved. The initial maximum is used solely to select intervals. It neither bounds the error relative to the exact solution nor constrains fluctuations between observations. A memory effect, a composition discontinuity, or a switch may move the maximum outside the retained windows. Therefore, the entire horizon must be rechecked.
