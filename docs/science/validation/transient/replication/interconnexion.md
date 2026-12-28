# R08 · A mesh chain with analytical reference

## Protocol fixed before calculation

A single node imposes a pressure. From inlet to outlet, each pattern consists of a diamond followed by a serial link. Each diamond branch has two pipes. The link leads either to the next pattern’s bifurcation or to the final outlet. For N patterns, the 4N + 1 nodes and 5N pipes form an open component with N independent cycles. No internal node supplies or withdraws gas.

Each horizontal pipe has a length L = 3 600 m and consists of two cells. The cross-sectional area is A with A = 0.25 m². In the narrow path, the wide path, and the connection, the velocity factor a takes values of 1/4, 3/4, and 1, respectively. The ideal gas at constant temperature 256 K satisfies RT = 131 072 J/kg. The model conserves local inertia, without convection or friction.

Let h be time in hours and s be distance from the inlet in units of L. For cell i, numbered from zero, s ranges from 3i to 3i + 2 in each path, and then to 3i + 3 in the connection. The exact solution is

```text
p(h,s) = 3 145 728 − 2 048 h − s               Pa absolus
ρ(h,s) = p(h,s) / 131 072                       kg/m³
Q(h,s) = 5 + h/4 + s/256                        kg/s
q(h,s) = a Q(h,s) + c                           kg/s
M(h)   = 3N A L p(h,3N/2) / 131 072            kg
```

The offset c is +0.5 kg/s on the narrow path, −0.5 on the wide path and zero on each link. This initial circulation persists without friction. It prevents recovery of the flow split from cross sections alone. At branches the offsets cancel and the cross sections add up. With t in seconds and x in meters, ∂q/∂t = a/(4 L) = −a A ∂p/∂x in SI units and ∂q/∂x = a/(256 L) = −a A ∂ρ/∂t. These affine fields also satisfy backward Euler and the cell averages. The hourly mass change is −3N × 3 600/256 kg. The profile initializes the calculation. Only p(h,0) and withdrawal Q(h,3N) are prescribed thereafter.

The [test](../../../../../back/crates/gazflow-core/tests/transient_r08_connected.rs) uses fixed Euler implicit method with time step 3 600 s, relative tolerance 10⁻¹⁴ and continuity tolerance 10⁻¹². Short run for 2 h on four motifs, then 24 h on 16, 256 and 1 049 motifs. Each size uses two replays, the last hour detailed only and all detailed hours. Controls are performed on each hour in both modes. Reject any controlled value that is infinite, loss of coverage, unrejected step, reduction, additional step, missing or unexpected exit, or any absolute deviation exceeding the limits of the [protocol R08](protocole.en.md) applicable here. Comparison with N independent copies has no meaning in this geometry.

| Check | Limit |
| --- | ---: |
| Node pressures and at three points along each pipe | 0.001 Pa |
| Density at points | 10⁻⁸ kg/m³ |
| Flow rates at points and nodal injections | 10⁻⁹ kg/s |
| Global inventory versus M(h) | 10⁻⁶ kg |
| Net mass at boundaries per hour | 10⁻⁶ kg |
| Global balance per time step | 10⁻⁸ kg |
| Cumulative global balance | 10⁻⁷ kg |
| Maximum continuity defect within cells | 10⁻¹⁰ kg/s |

For each day, require a strictly positive elapsed time and a resident Linux peak in a new process. Optimized compilation, Docker with two shared CPUs and 6 GiB, Rayon with two threads. Include construction, validation, integration, and checks within the duration. Exclude compilation and process creation. No performance threshold.

## Measurements from December 21, 2026

The six days of the first pass reach 86,400 s and satisfy thresholds at each hour. Each solution accepts 24 steps in 24 implicit stages, without rejection or reduction. The short control on four parcels also passes in both modes.

| Nodes | Cells | Pipes | Detail preserved | Duration (s) | Peak (Kio) | Max step (kg) | Max cumulative (kg) |
| ---: | ---: | ---: | --- | ---: | ---: | ---: | ---: |
| 65 | 16 | 80 | Final | 0.0225 | 6 396 | 3.877 × 10⁻¹¹ | 4.525 × 10⁻¹¹ |
| 65 | 16 | 80 | Hourly | 0.0243 | 8 248 | 3.877 × 10⁻¹¹ | 4.525 × 10⁻¹¹ |
| 1 025 | 256 | 1 280 | Final | 0.3808 | 19 088 | 1.866 × 10⁻⁹ | 4.757 × 10⁻⁹ |
| 1 025 | 256 | 1 280 | Hourly | 0.4223 | 48 916 | 1.866 × 10⁻⁹ | 4.757 × 10⁻⁹ |
| 4 197 | 1 049 | 5 245 | Final | 1.4630 | 60 604 | 4.933 × 10⁻⁹ | 1.617 × 10⁻⁸ |
| 4 197 | 1 049 | 5 245 | Hourly | 1.6816 | 183 768 | 4.933 × 10⁻⁹ | 1.617 × 10⁻⁸ |

At 4,197 nodes, the inventory decreases from 67,941,198.657 to 66,879,086.157 kg. The 1,062,112.5 kg withdrawn from the inventory corresponds to 12,29296875 kg/s over 24 hours. The inlet flow increases from 5 to 11 kg/s, while the outlet flow rises from 17,29296875 to 23,29296875 kg/s. At 24 hours, the first link receives 11,0078125 kg/s and the last link receives 23,2890625 kg/s. The pressures at the two ends of the network differ by 3,147 Pa.

Across the six calculations, the absolute maxima against the analytical solution remain below 9.32 × 10⁻¹⁰ Pa, 7.11 × 10⁻¹⁵ kg/m³, 4.30 × 10⁻¹³ kg/s, and 7.46 × 10⁻⁹ kg for the inventory, and 1.40 × 10⁻⁹ kg for the net hourly mass. The worst continuity defect in a parcel remains below 7.11 × 10⁻¹⁵ kg/s. For the same mesh size, both modes yield identical maxima and final inventory values in double precision.

This synthetic chain completes the [isolated pairs](README.md). Its repetitive geometry, developed length of 11,329.2 km along a path, and affine fields make it a numerical check. The test does not cover composition fronts, stations, or friction-induced pressure losses. It does not address any constraint of [GasLib-4197](../c05/README.md), which has not been replayed. Shared-node execution times do not allow comparison with SIMONE.

## Reproduction

In the Linux container of the project, since `/app/back`, limit Docker to two CPUs and 6 GiB, set Rayon to two threads, and keep BLAS and OpenMP libraries at one thread. Leave `R08_CONNECTED_CASE` absent from the environment.

```sh
cargo test --release --locked -p gazflow-core --test transient_r08_connected \
  -- --nocapture --include-ignored
```

Wait for two successful tests, six JSON objects prefixed by `R08_CONNECTED` with `pass=true`, and a zero exit code. The two modes correspond to `hourly=false` then `hourly=true`. Each child process measures its own maximum resident memory (`VmHWM`), including the benchmark. The launcher continues other tests after a rejection and retains the diagnostics of failed processes.

## Traceability

The SHA-256 hash of the protocol before measurement (the first 68 lines of this file, including line endings) is `79bfda737cb4c01e12ad776875494b1c54a83cd425fa07e37dcacd1eb55acdad`.

The first run produced the six readings above and both Rust tests succeeded. The image did not contain the Rust trainer. A modification of the launch script during execution triggered a command error after the tests (script error code 127). A second execution uses the trainer mounted in read-only mode and reuses the same thresholds.

This replay succeeds with Rust 1.88.0 and Clippy without warnings, exit code zero. The six final inventories and the eight daily maxima are identical to those from the first run. The SHA-256 fingerprint of the test binary in the replay is `421dd4aa64ead2aec57f80e70e348a0ac81892c8a54b7a67d370049119cd07be`.

| Nodes | Final (s) | Final (Kio) | Schedule (s) | Schedule (Kio) |
| ---: | ---: | ---: | ---: | ---: |
| 65 | 0.0161 | 6 340 | 0.0188 | 8 336 |
| 1 025 | 0.3756 | 18 716 | 0.4586 | 48 892 |
| 4 197 | 2.2816 | 60 664 | 2.1109 | 183 612 |

At 4,197 nodes, the duration ranking reverses between the two runs. Therefore, these two observations do not allow attributing a time gain to output filtering.
