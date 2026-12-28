# Transient isothermal benchmarks from GasLib

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

The benchmark restarts the networks from lot L4. GasLib-135 follows the passive nomination used for comparison with pandapipes. GasLib-582 follows the passive case of benchmark L4. GasLib-4197 adopts the acceptable scenario of the passive benchmark at 4,197 nodes. The imposed openings and pressures of these three cases remain fixed. The imposed injections evolve linearly over 12 h to 100.01% of their initial value, then return over another 12 h to their original nomination. The target mesh size is 10 km and the EOS is the isothermal GERG table at 288.15 K. The calculation starts from the steady-state result on the same mesh. [Benchmark and scenarios](../../../../back/crates/gazflow-io/benches/steady_gaslib.rs)

The controller uses TR-BDF2 with a two-half-step comparison, time steps between 60 and 300 s, a local relative error tolerance of 1e−4, and absolute tolerances of 1e−6 kg/m³ and 1e−6 kg/s. Time measurements exclude table construction and initial steady-state computation. The machine is equipped with an Intel Core Ultra 7 155H. Docker uses Rust 1.88 and profile `bench`, with `RAYON_NUM_THREADS=8` and `OMP_NUM_THREADS=1`.

```bash
docker compose run --rm --no-deps -T \
  -e GAZFLOW_L6_TRANSIENT_CASE=all -e RAYON_NUM_THREADS=8 -e OMP_NUM_THREADS=1 \
  back cargo bench --locked -p gazflow-io --bench steady_gaslib
```

## Control measurement after parallelization

The three benchmarks retain the nodes from the GasLib files. On 135, they use 141 out of 170 published elements. On 582, they use 581 out of 609 elements. On 4197, they use 4,334 out of 4,466 elements. These measurements qualify the passive scenarios of L4. The D14 budget for complete networks requires a calculation that also preserves stations and pressure regulators.

The optimized binary of revision `2517771` was replayed on December 4, 2026, with eight Rayon threads and an eight-CPU Docker limit. Other tasks were running on the host. Each simulation covers 24 h with 288 accepted steps, no rejections, and two numerical factorizations.

| Network | Cells | Observed time | Target | Maximum normalized local error | Cumulative mass drift |
|---|---:|---:|---:|---:|---:|
| GasLib-135 | 764 | 6.04 s | 2 s | 0.01935 | +8.38 × 10⁻⁶ kg |
| GasLib-582 | 320 | 9.81 s | 10 s | 0.00214 | −2.01 × 10⁻⁸ kg |
| GasLib-4197 | 3 544 | 105.26 s | 120 s | 0.01111 | −1.33 × 10⁻⁹ kg |

Benchmark 135 remains above the target. Another measurement on the same revision gave 9.44 s on 135 and 7.80 s on 582. The 582 margin thus depends on the machine load. The benchmark displays runtime and mass conservation error for each network.

## Cost analysis

On the first run, both full and half-time steps used the same numerical factors. Alternating between 300 and 150 s consistently exceeded the maximum reuse ratio of 1.5, resulting in 576 factorizations for 288 time steps in cases 135 and 582. Separating the caches reduces the number of factorizations to 2/288 along these trajectories and to 4197, corresponding to 0.00695 per time step. The number of rejected trials is zero for these three runs.

Before parallelizing the boxes, the measured times after this correction and the repair of the Darcy output were 16.57 s, 8.75 s, and 106.06 s for cases 135, 582, and 4197. The maximum normalized local errors were respectively 0.01935, 0.00214, and 0.01111. A CPU profile from revision `2517771` on benchmark 135 collected 14,139 samples using gperftools at 250 Hz and eight threads Rayon. Inclusive CPU time, parallel assembly accounts for 46.4% of the samples, density evaluation alone for 17.9%, system structure preparation for 15.6%, and hydraulic interpolation for 14.5%. These values overlap when calls appear in the same stack frame. The table above comes from a run without instrumentation.

The estimator performs six implicit steps for each accepted time step of TR-BDF2. Each step currently reconstructs the assembly and the state ratio. The assembly previously parallelized only the algebraic lines. It now also evaluates the boxes in parallel and then disperses them in the same CSC order. A sentinel compares each box flow and pressure value between the sequential path and a group of one or three execution threads. [Determinism Sentinel](../../../../back/crates/gazflow-core/tests/transient_network.rs)

The first replay of case 4197 also encountered a Darcy value with magnitude not representable on a pipe nearly at zero flow. Its product with the flow remained regular and the hydraulic residual had converged. The optional Darcy diagnosis is absent when its divergence exceeds representability limits. Pressure, flow, Reynolds number, and Mach number remain evaluated. [Pipe Diagnosis](../../model/02-pipe.md)
