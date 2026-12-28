# B14 · Zero-time balance with compression

The [daily benchmark](journee.md) imposes its own steady-state starting point on each variant. The control re-evaluates the transient system at the starting point, with zero time derivatives. It checks the normalized residual, the relative pressure deviation, and the relative density deviation against a threshold of 10⁻⁸, and then the relative mass imbalance against a threshold of 10⁻¹². These thresholds are those of `SolverOptions::default()`. The convergence of the steady state and the continuation of the calculation over 24 h each verify only part of the acceptance test.

## Origin and correction

Pipe pressures, flow rates, and volumetric densities are available in the initial state. For a station in service, local algebraic unknowns are also required. The Newton preparation initializes velocities at their nominal values, fuel at suction to zero, parallel flows equally, and intermediate pressures according to a geometric progression. Reusing this estimate to test the steady state amounts to evaluating a different physical configuration. A velocity may then miss its setpoint and the mass balance may ignore the station's withdrawal.

The steady-state calculation now retains local unknowns in SI, including their configuration and name, as well as recycling variables when the circuit exists. The control rescales these unknowns within its own copy of the vector and reassembles the equations with the schedule conditions. Neither the control nor the residuals are copied from the steady state. The Newton preparation for steps remains unchanged.

The optional JSON field `TransientState.stationary_station_values` is omitted when empty, in particular after an accepted step. The published station report retains its structure. Profiles and previous states without these unknowns remain readable and use historical initial estimates for diagnosis. It may still produce a false negative on a station equipped with this field. For such states, re-running the steady-state calculation allows recovery of physical values. Explicit construction of the Rust structure must initialize the field, for example with `Default::default()` for a profile.

An unknown station, a non-finite value, or an inconsistent order of unknowns in a preserved configuration triggers an error. If a configuration changes to zero, the previous values of that station are not injected and equilibrium cannot be certified. A new setpoint within the same configuration remains subject to residual calculation. As in other cases of out-of-equilibrium initial conditions, the transient calculation can proceed with the study.

## Reproduction

Use the limited backend container of the [acceptance test](journee.md) and launch the tests sequentially from `/app/back`. Only the second requires the GasLib corpus.

```sh
cargo test --locked --release -p gazflow-core --test transient_station station_departure_uses -- --test-threads=1
cargo test --locked --release -p gazflow-io --test transient_day_active active_day_initial_equilibrium -- --ignored --nocapture --test-threads=1
```

The [first trial](../../../../../back/crates/gazflow-core/tests/transient_station.rs) uses a piston machine, first driven electrically then by gas. It verifies JSON passage, equilibrium after restoration, identity of accepted samples with and without the field, and rejection of inconsistent values. A setpoint reduced from 40 to 39.9 kg/s and a speed increased by 1% must each prevent a positive diagnosis.

The [second trial](../../../../../back/crates/gazflow-io/tests/transient_day_active.rs) compares byte-by-byte the serialized conditions of the steady state and the zero schedule across the three variants of the 40-node network. It requires 300 seconds of simulation to compute the initial diagnosis via the standard path. Each line `B14-INITIAL` contains the fingerprint of the conditions, the number of cells, station variables, two residual ratios, pressure and volumetric density deviations, and thresholds. The test stops at the first rejection. The day and its replay remain to be controlled separately.

## Zero-control results, December 17, 2026

The uncorrected reference case terminated at the first rejection, for the GasLib-40 nominal case. The fuel equation for `compressorStation_4` carries the largest residual. The steady-state regime yields 63.236111 kg/s at the inlet of this stage, 63.092182 kg/s at the outlet, and 0.143929 kg/s drawn at the suction. Setting this last flow rate to zero in the initial control creates a continuity defect.

| Start on 40 nodes | Normalized residual at steady state | Normalized residual at zero | Relative mass imbalance at zero | Equilibrium |
|---|---:|---:|---:|---|
| Nominal, before correction | 1.110 × 10⁻¹⁵ | 2.279 × 10⁻³ | 1.139 × 10⁻³ | Rejected |
| Nominal, after correction | 1.110 × 10⁻¹⁵ | 1.110 × 10⁻¹⁵ | 1.044 × 10⁻¹⁶ | Verified |
| Peak, after correction | 1.110 × 10⁻¹⁵ | 1.110 × 10⁻¹⁵ | 1.044 × 10⁻¹⁶ | Verified |
| Unavailability, after correction | 1.955 × 10⁻¹⁴ | 1.955 × 10⁻¹⁴ | 9.674 × 10⁻¹⁷ | Verified |

The four evaluations use 580 cells, up to 2 km, and the same setpoint of 7,000 rpm on machine 4. In each case, the zero schedule conditions are identical to the steady-state conditions. Relative pressure and volumetric density deviations are zero. After correction, the iteration-free control recovers at each instance the steady-state residual and mass imbalance. The peak and nominal share the same zero state. The unavailability of source 2 alters the initial state and the fuel draw, reaching 0.141909 kg/s.

The independent control on a piston machine succeeded, including rejections and acceptance sample identity tests. These targeted tests neither qualify the 24-hour runs nor any other benchmark topologies.

| Controlled element | SHA-256 |
|---|---|
| Zero nominal conditions, before and after correction, and peak at zero | `7e5cad188bf205a73aed86ddb74ed679c7b863dfaf190de0250ea32ca46e5e26` |
| Zero conditions with unavailability | `4061444cef80668e1a1bcdde4b9dfcf63112f23ef5da30b6fe95d7f6243d9255` |
| Journal of the rejected reference case | `47d0b768b538d5493c76cf8a257fae2c7da9d6c8c4988bbf483e300020b2b966` |
| Journals of the two tests after correction | `47af2f132fa8245dd7f4939f2552aaa93d846f301d55679a7e7c79d86a5a8f57` |

## Original daily controls after correction

On December 17, 2026, two distinct invocations of the long test `active_day_matrix` in release profile reproduced the nine result lines identically, excluding duration. Comparison against the first historical run reveals only one field modified outside duration on each of the five completed days. The field `outcome.initial_equilibrium` transitions from false to true on the two completed days of the 11 and the three completed days of the 40. The trajectory fingerprints, balances, and margins remain unchanged, as do the reasons for the four initial failures.

| GasLib-40 | Step | Minimum pressure margin (Pa) | Inventory variation (kg) | Signed balance (kg) |
|---|---:|---:|---:|---:|
| Nominal | 288 | 2 082 097 | +14 041.31 | −2.02 × 10⁻⁹ |
| Peak | 288 | 2 082 803 | +12 156.93 | +1.09 × 10⁻¹⁰ |
| Unavailability | 288 | 2 101 325 | +19 733.10 | −4.23 × 10⁻¹⁰ |

The three cases above satisfy the checks of the [24 h benchmark](journee.md). Each variant has its own initialization, leaving the feasibility of a single plan starting from a common state unverified. The nominal and peak cases for the 11 network still exceed 10⁻⁷ kg in signed mass-balance error, at 6.73 × 10⁻⁷ and 8.08 × 10⁻⁷ kg, respectively. The pressure margin at peak demand is negative by 330 013 Pa. The 11 outage case and the three studies on the 135 network fail to start. Both invocations of the overall test therefore reported a failure, and the comparison reader confirmed the same rejection in both cases.

| Complete journal | SHA-256 |
|---|---|
| Before correction | `22e0b60227fb69085be942a75eeb2a114af652be53710f2a74129c7933c8eba9` |
| After correction, first pass | `21e3a2a1a10e5bdad6353b07ccf3d4e3803a00a79968e09078d9886b392f096e` |
| After correction, second pass | `1fdb24851f8321adcc4d03815ec8e0909d21192ccb4e3422af019a94f0ef8181` |
