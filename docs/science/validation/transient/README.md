# Transient references

**Note of December 25, 2026.** The default storage law for pipes is now [thermal relaxation](../../model/02-pipe.md#thermal-relaxation-storage). Pipe B03 and sheets C03, C04, coupling56, B02, and B04 have been recalculated with this law; the other references in this table, previously calculated, were performed under isothermal storage or fix this law ([sheet status](../README.md#choosing-a-check)).

When a time step fails, the HTTP response and the archive retain previously observed triggers, the number of Euler restart steps accepted, and the step reductions after Newton failure. At 400.001 s, the last millisecond that cannot be integrated leaves the states and the trigger of the 400 s reference case intact. A scheduled action date after the last accepted step does not prove execution of that action. The terminal flow exposes the balance and coverage. Detailed diagnostics are available in the archived result.

| Scenario | Reference available | GazFlow comparison |
| --- | --- | --- |
| [Long pipe Cha09](../cases/v4_morgen_cha09_period/README.md) | Numerically reproducible trajectory with morgen 1.2, outlet pressure and injected flow rate over 24 hours. | V4 succeeds on 16 points, with the same closures. |
| [Ideal reservoir B07](b07-reservoir.md) | Analytical inventory at constant flows and affine envelopes. | First contact at 3 600 s on case R05, saturation, cut-off, restart, and unserved mass. |
| [Passive networks B05](b05/reseaux-passifs.md) | Finite volumes and Radau, public pressures and flows TRR154, 289 outputs per day. | Flows at two ports, free pressures, inventory, phase, and amplitude on 11 and 40. Explicit failure on the 40 raw, distinct test at measured pressures. |
| [Pressure wave B05](b05/README.md) | Characteristics of the linearized model and analytical integral of the inventory. | Pressure, flow, mass, phase, and amplitude on 32 common instants and three pairs of time step and cell. |
| [Station C4 B03](b03-c4-station-restart.md) | Analytical stages and two refinements. | Power and flow verified on the stages. With default storage (thermal relaxation, 25 December 2026), eight rejections and delays of 2.04 and 7.43 s for the two switches; four rejections in isothermal storage (previously published delays: 9.62 and 15.28 s). |
| [Pressure regulator C5 B02](b02-c5-pressure-slope.md) | Pressure imposed in segments, two switches expected. | Reference to imposed time step verified. The adaptive reaches 14 400 s with four rejections and two switches. Two refinements quantify the deviations at the end of the ramp. |
| [GasLib-11 TRR154](trr154_gaslib11/README.md) | Initial state of the FAU distribution, ISO4 method described by authors and boundary conditions over 24 hours. | Comparison with analytical integral and descriptive deviations from initial ISO4 values, under published modes. The trajectory after t=0 requires an independent reference. |
| [Osiadacz triangle](osiadacz_triangle/README.md) | Published inputs, Osiadacz pressures at ±0.01 bar, Pambour and SIMONE flows at ±0.3 Sm³/s. | [343 points per configuration compared to SIMONE](osiadacz_triangle/simone.md). Partial V4 reference. L6 qualification awaits closure parameters and mass base. |

The [TRR154 and PADM source inventory for 11 and 40 nodes](b05/README.md) separates input scenarios, initial states, and aggregated results. Independent validation of 24 hours with active facilities remains open.

The [synthetic benchmarks L6](l6-synthetic.md) cover observed orders, mass balance, waves, mode transitions, and flow reversal.

## Extrema and balance on accepted steps (A03)

The Rust [transient::balance](../../../../back/crates/gazflow-core/src/transient/balance.rs) module is fed during the `simulate_observed` recall, prior to output filtering. It separately stores the initial state and extrema of each quantity with their time and location. Its memory depends on topology and does not include step history. For equal values, it retains the first time instance, followed by the identifier and index in the profile. These discrete extrema do not guarantee continuous values between steps.

Hydraulic quantities come from the accepted state, even outside the published grid. Inlet flows to facilities and outlet flows from pipes are distinct. Local ratios provide outlet and fuel flows at stations along with their margins [from B06](../stations/b06.md). The study service provides the initial inventory to the accumulator before the first step. It sums the masses of the two half-volumes of each cell in the initial profile. In case of mixing, densities on either side of a single junction may differ. An incomplete profile leaves the value unavailable. A direct call to the accumulator or an old dossier may also omit the initial inventory. This zero observation remains distinct from accepted steps. Coverage counts complete, partial, and missing-value steps per quantity. An early termination is read independently by comparing the last accepted time to the requested horizon.

The signed sum and absolute sum use the inventory deficiency of each step, without summing cumulative values. A restart preserves the same accumulator and maps local times back to the study clock. The first potential repetition of the restart boundary is ignored. The caller remains responsible for ensuring the correct restart point.

- The synthetic benchmark produces 105 Pa at 3 s, despite an initial state of 110 Pa, a rejected attempt at 120 Pa, and a second 105 Pa at 4 s. The calculation terminates at 4 s out of a 6 s duration. Residuals of +2, −3, and +1 kg yield a signed sum of 0 kg and an absolute sum of 6 kg.
- The integration test on a meshed network compares the memory-limited balance against a full trajectory sweep using both fixed and adaptive time steps. The check focuses on extremes, coverage, and the two sums. It serves as a validation of output handling. The field `summary` exposes the balance in transient responses, archives, and the last flow frame, including for interrupted calculations. It is absent if initialization fails. The initial inventory remains unavailable in these responses. The ODRÉ check compares nodal extremes against complete outputs over five day pairs.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --lib transient::balance
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test transient_imposed_step
```
