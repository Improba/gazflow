# Cost of abrupt thermal startup

The [startup reference case](demarrage59.md) imposes from the outset thermal exchanges on a 100 m pipe at a given flow rate. The initial steady state remains isothermal at 310 K. The target of 20 s, the initial and minimal time step of 2 ms, the upper bound of 4 s, the axial mesh of 477 cells and 20 radial cells per cell are common across all calculations. Acoustic verification of the first 20 milliseconds and all mass and energy balance checks per time step remain active.

## Three separable changes

1. For a [multilayer exchange](../../../back/crates/gazflow-core/src/thermal/multilayer/contacts.rs), all cells of a pipe share the same geometry, stage capacity, and stage duration. Radial resistance reduction is therefore computed once per exchange. Temperature residuals remain distinct. Contact with parcels and flow rates from each cell are still solved together. Coefficients are local to this call. No factor is passed to the next trial, even if its duration is identical.
2. [`RefinementStudy::thermal_start_observed`](../../../back/crates/gazflow-core/src/transient/adaptation.rs) provides the observer with the initial state and each accepted sample. Only the input schedule stops and the final end remain in the series. Indicators, the maximum CFL floor, and the budget use all time steps. An observer may have received a prefix before a failure. For this benchmark without intermediate stops, the series contains only one final state. Parcels and event diagnostics may still occupy growing memory.
3. [`ThermalGrowth::Damped`](../../../back/crates/gazflow-core/src/transient/step_control.rs) modifies the proposal based on an accepted thermal TR-BDF2 step. For the normalized error $E$, the factor becomes $0{,}9 E^{-1/3}$ instead of $0{,}9 E^{-1/2}$ with `ThermalGrowth::Standard`. Both factors are bounded here between 0.5 and 2, with 2 for a zero error. Damping targets rapid error variations near acoustic fronts. It appears in the input fingerprint. The order retained for coupling estimation remains one, with an integer step compared to two half-steps, the threshold $E \leq 1$, and the usual reduction after rejection. The historical calculation `thermal_start` preserves the complete series and the standard proposal.

### Stop near the floor

A first trial of the amortized step, halted at 20 ms, left 3.193299 ms to be traversed after 16.806701 ms. An error of 1.107331 prevented a single step and two steps would have required at least 4 ms. This deadlock concerns the choice of the last partition. Switching to 20 s without an imposed 20 ms step did not encounter this rejection.

When the amortized proposal is below twice the current physical minimum and there remains sufficient time to accommodate two to four steps, the next proposal equally divides the remaining time among that number of steps. The current minimum takes into account the inverse CFL. Each trial remains subject to its own limits, error tolerance, and possible rejections. The test thus reaches 20 ms and remains within the 5% acoustic band for each accepted step. This anticipation does not guarantee the existence of an admissible partition for another schedule.

## Results at 20 s

The initial reference uses base `f8748cbd` with display of five final quantities. The following three trials use the same executable from the lot, with shared radial coefficients. Each test is executed separately, outside compilation, under Docker with a two CPU quota and profile `validation`. The machine is shared and each variant is timed once.

| Variant | States preserved | Accepted steps / rejections | Stages | Duration | Peak resident memory |
| --- | ---: | ---: | ---: | ---: | ---: |
| Initial reference | 1 321 | 1 321 / 311 | 9 792 | 77.17 s | ≥ 611 468 Kio |
| Shared coefficients, complete history | 1 321 | 1 321 / 311 | 9 792 | 79.302 s | 769 012 Kio |
| Step-by-step tracking, standard proposal | 1 | 1 321 / 311 | 9 792 | 71.038 s | 14 084 Kio |
| Step-by-step tracking, amortized proposal | 1 | 1 375 / 137 | 9 072 | 63.887 s | 13 944 Kio |

The first memory reading corresponds to `VmHWM` observed before calculation completion. The other three originate from `wait4` after termination of each process. Tracking with the standard proposal reduces the peak memory by 98.17% compared to the complete history on the same binary, corresponding to a division by 54.6. At complete history, the transition from 77.17 to 79.302 s shows no time gain attributable to shared coefficients. The numerical indicators in the following table and the five final values are identical to the precision displayed in the first three lines.

With damping, 54 additional accepted steps are accompanied by 174 fewer rejections. The reduction reaches 56% in rejections and 7.35% in stages. The measured time decreases by 17.21% compared to the initial reference, by 19.44% compared to the full history of the same binary, and by 10.07% compared to the standard tracking. A first damped trial before the final balancing steps took 59.92 s and 13,872 Kio. Shared-node times remain indicative.

| Measurement | Reference | Damped proposal |
| --- | ---: | ---: |
| Maximum normalized error | 0.998763 | 0.999275 |
| Maximum CFL floor reduced to integer step | 0.001598602 s | 0.001598602 s |
| Maximum mass defect per step | 5.76 × 10⁻¹² kg | 6.30 × 10⁻¹² kg |
| Maximum gas and solid defect per step | 6.01 × 10⁻⁴ J | 5.55 × 10⁻⁴ J |
| Maximum downstream pressure amplitude | 24.1474 Pa | 24.1366 Pa |
| Maximum upstream flow rate amplitude | 0,0305171 kg/s | 0,0305661 kg/s |

| Value at the same final date | Reference | Optimized | Absolute deviation | Comparison bound |
| --- | ---: | ---: | ---: | ---: |
| Downstream pressure (Pa) | 2 999 988.372144 | 2 999 988.568056 | 0.195911 | 0.24 |
| Upstream flow rate (kg/s) | 0.123717815 | 0.123673569 | 4.42 × 10⁻⁵ | 3 × 10⁻⁴ |
| Gas inventory (kg) | 547.547690329 | 547.547693793 | 3.46 × 10⁻⁶ | 10⁻⁴ |
| Gas in the last cell (K) | 309.827432437 | 309.827437030 | 4.59 × 10⁻⁶ | 10⁻³ |
| First wall cell upstream (K) | 303.03004530057 | 303.03004530141 | 8.39 × 10⁻¹⁰ | 10⁻⁵ |

Deviations are computed before rounding. Comparison bounds were set prior to reading the optimized results. For pressure and flow, they are approximately 1% of the reference case amplitude. For inventory and temperatures, they cover the deviation between two solutions at 20 s, independently of per-step conservation checks. Maximum pressure and flow amplitudes are computed on different temporal grids. This comparison within the same code does not bound phase error nor the maximum deviation between two trajectories over the entire transient. Acoustic verification applies only at the beginning of the calculation, and experimental validation remains open.

## Reproduction

The [benchmark Rust](../../../back/crates/gazflow-core/tests/transient_multilayer.rs) compares at 60 ms the serialized outputs, indicators, and the maximum CFL limit both with and without intermediate sample conservation. By default, it verifies their exact equality, the two preserved timestamps at 20 and 60 ms, and the same computational fingerprint. An optional amortized time step limit terminates the attempt at 2 ms.

Starting from the root of the storage, execute the three long passages separately to distinguish their costs. The three current code variants share radial coefficients. To measure the initial reference without this sharing, execute the first long passage on revision `f8748cbd`. This historical test displays maxima and step counts, without the five final values added here.

```sh
docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
  -p gazflow-core --test transient_multilayer --test transient_adaptation57 \
  --test radial_multilayer --test transient_multilayer_time -- --nocapture
for test in abrupt_start_to_twenty_seconds streamed_start_to_twenty_seconds damped_start_to_twenty_seconds
do
  docker compose run --rm --no-deps -T back cargo test --locked --profile validation \
    -p gazflow-core --test transient_multilayer "$test" -- --ignored --nocapture
done
```
