# R03, flow to pressure then back

## Question

The [C5 regulator](../b02-c5-pressure-slope.md) experiences operating regimes over two ramps of 3 600 s. The [isolation case](../isolation-r03.md) records the commanded valve closure. Here, no control action occurs. The calculated pressure immediately downstream of the regulator determines which of its two constraints is active. A characteristic-based solution provides the two switching times and four physical quantities.

## Reference before execution

The [pipe B05](README.md) is horizontal, of length L = 1 600 m and diameter 0.8 m. Its cross-section is S = 0.16π m². Perfect gas at 320 K, with R = 500 J/(kg K), c = 400 m/s, without convection or friction. The axis runs from the regulator to the outlet. The upstream pressure of the regulator remains at 6 MPa absolute. The setpoint pressure downstream P is 4.5 MPa absolute and the upper flow limit Q is 50 kg/s.

Set T = L/c = 4 s, Z = c/S, H = 1 000 Pa, a = 85/64 s and h(t) = H sin²(πt/T). The outlet pressure of the pipe remains at p₀ = P − h(a). At initial time, q(x) = Q and p(x) = p₀ + H sin²(πx/L). This state is provided, out of equilibrium. Both ends of the profile satisfy boundary conditions from the outset.

In the acoustic model, p ± Z(q − Q) are conserved along characteristics of velocity ±c. Until 3 s, each end receives exclusively values from the initial profile. At the inlet, the incident value p − Z(q − Q) is p₀ + h(t). The ceiling Q imposes q = Q as long as this pressure remains below P. Once P becomes active, the pressure P takes over. At the outlet, p + Z(q − Q) also equals p₀ + h(t), by symmetry of the profile. With b = T − a and δ = h(a), we obtain

* p_inlet = min(P, p₀ + h(t)).
* q_inlet = Q − max(h(t) − δ, 0) / Z.
* q_outlet = Q + h(t) / Z.
* M(t) = S L (p₀ + H/2) / c² − [F(t) + F(u) − F(a) − δ(u − a)] / Z, with u = min(b, max(a,t)) and F(t) = H[t/2 − T sin(2πt/T)/(4π)].

This last identity integrates the net flow in the pipe. The two exact crossings are **1.328125 s** and **2.671875 s**. The numerical measure is the interval between two successive accepted states, without interpolation between modes. The localization uncertainty is the width of this interval. It is not a confidence interval.

| Cells | Time step in s | Pressure transition, s | Flow return, s |
|---:|---:|---:|---:|
| 64 | 0.125 | [1,25, 1,375] | [2,625, 2,75] |
| 128 | 0.125 | [1,25, 1,375] | [2,625, 2,75] |
| 128 | 0.0625 | [1,3125, 1,375] | [2,625, 2,6875] |
| 256 | 0.0625 | [1,3125, 1,375] | [2,625, 2,6875] |
| 256 | 0.03125 | [1,3125, 1,34375] | [2,65625, 2,6875] |

Consecutive pipes vary only one parameter at a time. The diagonal 1, 3, 5 reuses the three grids B05. In total, 240 direct TR-BDF2 time steps are performed via `TransientStepper`, without involving the restart controller. This reference case does not record rejections from controller C5 nor margins of an industrial station.

## Decision

Require on the five grids the two expected changes, in order and within the above intervals. Each observed mode change must coincide with the motor signal change, including if an intermediate stage has changed operating mode. Reject any unexpected equation. On all states, restart the pointwise ceiling B05 of 1.25% of scales H, H/Z for both flows, and SLH/c² for the linepack. On the six common time instants spaced by 0.5 s, the maximum error of each quantity must be at most 0.6 times the previous one at each diagonal refinement. The phase criterion on a free period remains properly assigned to B05. Require simultaneously the mass limits of 10⁻⁸ kg and 10⁻¹² kg per time step, and then 10⁻⁷ kg and 10⁻¹¹ kg at the cumulative final state. The reader also requires a consistent signed sum at each time step.

## Execution

The [Rust test](../../../../../back/crates/gazflow-core/tests/transient_r03_regulator.rs) is ignored by default. The [reader](regulator_switch.py) is mandatory for judgment. Since `/app/back` within the bounded container, on a new destination written into `/evidence`, execute

```sh
set -eu
D=/app/docs/science/validation/transient/b05
python3 -B -m unittest discover -s "$D" -p test_regulator_switch.py -v
cargo test --locked --release -p gazflow-core --test transient_r03_regulator \
  acoustic_regulator_traces -- --ignored --exact --test-threads=1 --nocapture \
  > /evidence/regulator.log 2>&1
python3 -B "$D/regulator_switch.py" /evidence/regulator.log > /evidence/regulator.json
```

The success of synthetic reader tests is distinct from the outcome of this command. The five series and the journal fingerprint must be preserved. A coverage error, a decision error, a trajectory error, or a balance error prohibits concluding that a switch has been verified.

## Results on the December 2026 benchmark

The reader detects the two switches on the five combinations of time steps and mesh cells. The common intervals range from 1.3125 to 1.34375 s and from 2.65625 to 2.6875 s. Each has a width of 31.25 ms and contains its analytical instant, respectively 1.328125 and 2.671875 s. These are localization bounds. The test does not measure an actuator response delay. The journal of this execution carries the SHA-256 fingerprint `e30540714baba6ff8b4e0c43c45f9e651eb1617571a75059c73bb1c0d06f30f2`.
