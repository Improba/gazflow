# C05 · One day on GasLib-4197

[Local mesh refinement and automatic inventory restitution on pipe 1590 during relaxation](pilotage60/README.md)

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

[Total duration and reproducibility at two and four threads](stabilite46/README.md)

[Solver time per step on 4,197 nodes](profil46/README.md) · Modified study, 325 end steps.

[Replay on 4 197 nodes with modified controls and limits](echelle40/README.md). The change in starting point separates this case from the comparison of the two policies below.

[Minimum paths to refill sector 110](repair/README.md), conditional variants on 17 nominations.

**Coverage criterion.** Both policies must reach 86,400 seconds from the same initial state, produce the 24 detailed hourly outputs, and satisfy the final mass balance in absolute value at 10⁻⁷ kg. The audit requires successful execution, memory measurements, and agreement between observed steps and the final report. Pressure oversteps remain visible even if integration succeeds.

## R08 · Replication of independent pipes

The [analytical test](../../../../../back/crates/gazflow-core/tests/transient_r08_replication.rs) combines N pipes in a single resolution, each with its own upstream pressure. The N − 1 valves connecting them remain closed. Each horizontal pipe of 3,000 m and cross-section 0.25 m² consists of two cells. Ideal gas at 300 K verifies RT = 150,000 J/kg. Local inertia is preserved, with no friction or convection.

With t in seconds and u = x/L, the initial profile triggers a linepack discharge. The upstream pressure decreases at 5 Pa/s and the outlet draws 5 kg/s. The exact solution of the continuity and momentum equations is

```text
p(x,t) = p₀ − 5t                         Pa absolus
q(x,t) = 4,975 + 0,025u                  kg/s
M(t) = 750 p(x,t) / 150 000 = p(x,t)/200 kg
```

Flow rate remains constant over time and pressure is uniform in space. The difference between inlet and outlet is −0.025 kg/s, or −90 kg per hour. With p₀ = 3,000,000 Pa, the inventory decreases from 15,000 to 12,840 kg per pipe over 24 hours. The discrete Euler implicit equations on this linear profile reproduce this reference to within rounding and solution precision.

The test increases N from 1 to 2, then to 8 over a 2-hour period, and repeats the sequence for 24 hours. At each hour, it checks all node and mesh point pressures to within 0.001 Pa, flow rates to within 10⁻⁹ kg/s, and the absence of transfer between pipes. The total inventory must recover to within 10⁻⁶ kg of the analytical sum and N times the result of the single pipe case. The balance residual is limited to 10⁻⁸ kg per time step and 10⁻⁷ kg in cumulative sum. The observer requires one time step and one stage per hour, without reduction or rejection, even if the sequence retains only the last state.

The relative convergence tolerance for this analytical test is 10⁻¹⁴. The continuity tolerance remains at 10⁻¹². These settings are specific to the benchmark and do not affect user studies. At a relative tolerance of 10⁻¹², the time step residual at 21 h for two pipes is 1.032 × 10⁻⁸ kg, with a cumulative sum of 1.092 × 10⁻⁷ kg. Reducing the continuity tolerance alone to 10⁻¹³ is insufficient. With both tolerances set to 10⁻¹³, eight pipes exceed the limit at the 6 h time step. With the retained settings, the maximum absolute values over the 80 hourly readings of the benchmark, including asymmetric control, are 3.069 × 10⁻¹⁰ kg per time step and 3.418 × 10⁻⁹ kg in cumulative sum, rounded up.

Asymmetric control raises one of the three initial pressures and its setpoint by 20,000 Pa. Only the central pipe gains 100 kg. Omitting its pressure reference must cause failure of the steady-state validation. Removing a physical connection must trigger rejection of topological connectivity. The case of gas trapped in a transient calculation remains distinct.

Starting from `/app/back` in the limited container, launch `cargo test --locked -p gazflow-core --test transient_r08_replication -- --test-threads=1`. These standard tests do not require the corpus. Their hydraulic similarity does not imply compliance with pressures on GasLib-4197, nor with memory, computation time, or composition transport on this network.

## Scenario pressures for the fully open case

The minimum pressure at step 808 of the calculation without reduction is 91.12888 bar absolute. However, in the controlled network file, 689 outlets, one source, and one internal node all have a ceiling of 71.01325 bar absolute or less. These 691 nodes thus exceed their ceilings by more than 20 bar at each time step. For the other nodes, the ceiling is set at 101.01325 bar, and the maximum observed pressure is 101.04224 bar. All floor values remain below the calculated pressures. The number of other oversteps varies from 7 to 13. Their identifiers cannot be deduced solely from counting.

The highest floor and the lowest ceiling impose a gap of at least 50.39 bar. The computed field extends by less than 10 bar at each time step. A simple translation of the field is therefore insufficient. The [local expansion control](../../../../../scripts/r08-4197/README.md) compares two steady-state initializations with identical withdrawals. It does not correspond to a second day nor to a field qualification.

## Computation domain

The [test](../../../../../back/crates/gazflow-io/tests/transient_day_4197_global.rs) uses the topology, catalog, and naming GasLib-4197 `hot_2476`. The [fully open case](../../../../../back/crates/gazflow-io/src/v2/gaslib/study.rs) fixes the controls, the reference pressure at the source upper bound, the maximum flow rate, and the gas from the 32 injections outside sources based on proximity in the graph. These are study assumptions. Each source carries a pseudo-component described by global properties using the pseudo-critical law of Papay. No detailed molecular composition is qualified here.

The [profile](../../../../../back/crates/gazflow-io/tests/support/day_profile.rs) modulates withdrawals by ±10% through a sampled sinusoidal function, sampled hourly and linearly interpolated. The reference source flow absorbs the balance. Volume conversions use the local mixture. TR-BDF2 advances in time steps of up to 300 s with possible reductions and mesh sizes of up to 2 km. The 3,537 pipe lengths in the XML file yield 4,292 cells when each length divided by 2 km is rounded up to the nearest integer. The audit verifies this total. Each pipe is represented by a non-empty transport column. If the maximum per pipe is M, the total number of parcels must therefore lie between 3,536 + M and 3,537 × M. The preserved states are the hourly outputs. The observer traverses each accepted step.

| Policy | Parcel handling |
|---|---|
| `raw` | Normal transport without reduction C02. The usual rule for merging identical compositions within the engine tolerance remains active. |
| `reduced` | [Reduction C02](../c02-quality-memory/README.md) with width classes 0.01 in molar fraction and capacity of 256 parcels per pipe. No species threshold declared for this gas group. |

A capacity reached does not prove that a new insertion has been rejected. Consult the termination cause issued by the solver. A code 137 alone does not distinguish between an external stop and memory exhaustion.

## Reproduction

Starting from the root, verify the three SHA-256 hashes before launching a computation. The Rust test re-emits the file fingerprints read within the container. The absence of a file causes the test to fail, including outside CI.

```sh
A=docs/science/validation/transient/c05
python3 -B "$A/audit.py" back/dat
python3 -B -m unittest discover -s "$A"
```

Respect the [common CPU budget](../../../../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization). Precompile the target in release mode within Docker using `--no-run`. Then launch the two commands below separately in two fresh Linux containers, from `/app/back`, using the same executable and the corpus in read-only mode. Set memory to 12 GiB, `CI=1`, and limit OpenMP and BLAS to one thread, Rayon and Docker quotas to the same available budget, up to four CPUs. Verify affinity, quotas, and the absence of other GazFlow loads before each launch.

```sh
cargo test --locked --release -p gazflow-io --test transient_day_4197_global \
  gaslib4197_global_gas_day_integrates_without_stopping -- --ignored --exact --nocapture
cargo test --locked --release -p gazflow-io --test transient_day_4197_global \
  gaslib4197_global_gas_day_with_parcel_reduction -- --ignored --exact --nocapture
```

For each run, preserve a new log file combining both streams without prefixes, the actual exit code, the revision, the binary fingerprint, and the effective limits. Independently record the container peak (`memory.peak` in bytes under cgroup v2) and `memory.events` before its deletion. The group includes other container processes and the file cache. The maximum of `VmHWM` read from `/proc/self/status` at each step covers only the test process up to the last recorded value. The audit retains its highest recorded value in KiB, even if subsequent values decrease. The duration `elapsed_s` spans from the start of initialization to the recording, excluding import, compilation, and container startup.

Starting from the root, with the actual paths and statuses in the four variables below, compare the two logs. For a single pass, omit the second line of options and select the corresponding mode.

```sh
python3 -B "$A/audit.py" back/dat \
  --mode raw --log "$RAW_LOG" --exit-code "$RAW_STATUS" \
  --compare-reduced "$REDUCED_LOG" --reduced-exit-code "$REDUCED_STATUS"
```

The `numerical_pass` field of the pair requires two numerical successes. The `common` section limits peaks and delays to the last common detailed hour. At each common hour, it compares the inventory, the balance, the nodal pressure extrema, and fingerprint-based violations of node-overrun pairs. Hours where decisions differ are published without interpolation or added equivalence threshold. `outside_node_steps` sums up all overruns across accepted time steps, regardless of their duration. It provides neither a duration nor a number of distinct nodes. Two numerical successes do not demonstrate either the feasibility of the scenario or the physical equivalence of the trajectories.

## Historical traces

On December 7, the version that retained each complete state was terminated after 3 h 25 of computation and 45.8 GB of resident memory. Counts of 8,591 parcels at 1 h and 44,714 at 6 h illustrated the cost of retention. The current benchmark now only preserves hourly outputs.

On December 16, both processes were terminated upon request with code 137. Prefixes are not restart states and precede the added identity and sequence checks included in the audit. No complete day is established by these traces.

| Trace | Last instant (s) | Step | Hours | Parcel peak | Maximum per pipe | Observed peak (Kio) | Maximum nodes outside pressure bounds |
|---|---:|---:|---:|---:|---:|---:|---:|
| `raw` | 12 850 | 60 | 3 | 24 299 | 298 | 146 448 | 701 |
| `reduced` | 56 186.24675 | 238 | 15 | 7 409 | 175 | 255 204 | 702 |

At the last common hour, 10,800 s, the observed maxima since startup are 20,301 and 4,329 parcels, 256 and 61 per pipe, 123,540 and 103,840 Kio, respectively. In both cases, up to 701 nodes exceed published bounds, and the worst margin reaches −9.1965 MPa. The observed delays of 208.70 s and 56.35 s on a shared node do not constitute an isolated performance measure.

## Rejection at 256 parcels on December 17, 2026

Based on `4d975b4` with the benchmark C05, process `reduced` ended with code 101 after 324 steps rejected and 22 hourly outputs. The first observation at 256 parcels in a pipe dates back to 81 150 s. The last accepted state, at 81 225 s (22 h 33 min 45 s), contains 8 635 parcels. The next test on [81 225,000000000 s, 81 236,309929367 s] fails in `pipe_1213` with reason `limit of 256 parcels reached without an admissible inlet merge`. This pipe connects `innode_1253` to `innode_1252` over 2,10164899338 km, with a diameter of 150 mm. The message states that the incoming lot at this instant cannot reach its neighbor according to rule C02. It neither provides the molar fractions nor the entry direction that caused this rejection.

The attempt report indicates a normalized hydraulic residual of 1.02 × 10⁻¹⁴ and a relative mass imbalance of 1.59 × 10⁻¹⁶. The momentum equation of `pipe_2581[1]`, cited because it has the largest residual, satisfies the tolerance. The limit reached concerns the representation of gas in parcels. The container reports no OOM event. The peak group size reaches 388,620,288 bytes, the maximum resident memory observed for the process is 342,056 Kio, and the delay at the last accepted state is 177.944 s. These measurements pertain to a single run with an optimized profile, four authorized CPUs, Rayon with four threads, and 12 Gio memory limit.

The accumulated balance defect at this instant is +8.408 × 10⁻⁹ kg, and the largest absolute defect per step is 1.859 × 10⁻⁹ kg. There remain 5,175 s to compute. **The daily criterion is rejected.** The measured nodal pressures range from 9.112888 to 10.104224 MPa absolute. At each step, between 698 and 702 nodes exceed limits, with the worst margin of −9.254691 MPa and 227,110 cumulative overflows across steps. The open-scenario thus also fails the pressure control, independently of pipeline capacity.

The SHA-256 fingerprint of the binary is `de902b3802f9993c93bf9697dd2bc78311166cb089ed55ad72234af7bb0fe3eb`, and that of the complete log is `459ee445da5595ad2cef6df83e27b0c01fabd5989bc2fc06bc28848b72cf9706`.

## Day without reduction on December 17, 2026

On the same archive of `4d975b4` with test C05, the same executable and the three identical GasLib files as for the reference case at 256, calculation `raw` reached 86 400 s and produced the 24 detailed hourly outputs. It accepted 808 steps, rejected 629 attempts, and performed 586 step reductions. The 4,292 cells required 2,831 stage resolutions. The final mass defect is +3.646 × 10⁻⁸ kg, the largest absolute defect per step being 2.031 × 10⁻⁹ kg. Individual checks passed. The pair remains rejected since the reference case at 256 stops at 81,225 s.

The last linepack value is 89,044,258.12 kg. The maximum reached 806,433 parcels across the network and 13,511 in a single pipe. The highest resident value observed at accepted steps is 2,400,044 Kio. The process group reaches 2,980,433,920 bytes, with no memory exhaustion. Pressures range from 9.112888 to 10.104224 MPa absolute. At each step, between 698 and 704 nodes are out of bounds. A total of 701 nodes are out of bounds at the end. The open-all scenario therefore does not allow concluding to an acceptable service. This observation does not rule out the feasibility of other commands on the network.

| Measurement at the last common hour, 79,200 s | No step reduction | At 256 |
| --- | ---: | ---: |
| Duration since start (s) | 21 701.44 | 172.77 |
| Maximum resident value observed at steps (Kio) | 2 392 264 | 328 764 |
| Maximum number of parcels | 665 860 | 8 573 |

The sets of node overflows and direction coincide at the 22 common hourly outputs. The maximum absolute differences at these times reach 74.064 kg for the inventory, 10.316 Pa for the minimum pressure, and 5.469 Pa for the worst margin. Agreement of the sets does not guarantee equality of pressures or absence of differences between two measurements.

The elapsed time at the last state without step reduction is 34,664.00 s, including a 423.66 s suspension after step 668 and CPU sharing periods starting from measurement 786. Only the 22 hours above precede these changes. This isolated passage does not represent a speed gain over 24 hours.

SHA-256 fingerprint of binary `de902b3802f9993c93bf9697dd2bc78311166cb089ed55ad72234af7bb0fe3eb`. SHA-256 fingerprint of log `bff894c93d08e08eeae7b4dcbc98abfebd79f5bec91a6d2ab8106c836f75a936`.
