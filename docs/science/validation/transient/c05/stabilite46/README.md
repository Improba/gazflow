# Successive transports without composition change

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

At imposed flows, the median duration decreases by **34.47 %** for homogeneous methane and by **33.76 %** with 24 alternating parcels. Both cases last 150 seconds of simulated time. The hydraulic day also involves eleven gas sources and variations in flow rates.

## When can the mixture be reused?

The [network profile of 4,197 nodes](../profil46/README.md) assigns two-thirds of the computation time to the mixture and to parcel movement. To determine whether the previous solution remains valid, the solver compares the compositions exiting each pipe over a common hydraulic interval. External inputs and flows are then fixed. If the compositions remain identical bit by bit, the last mixture remains valid. Reuse is limited to isothermal transport without delivery audit and does not cross a plan change.

The [model description](../../../../model/06a-transient-quality-coupling.md#conditions-for-mixture-reuse) details the invariant. The [tests](../../../../../../back/crates/gazflow-core/tests/transient_transport.rs) particularly verify a drainage through both ends, followed by a composition variation without changing the number of parcels.

The complete version also avoids constructing a zero-mass parcel and checks twice whether previously recognized fraction classes are equal. In this case, the composition of the existing parcel is preserved as before. Mass, temperature, and origin controls remain applicable. No tolerance changes.

## Short comparisons

| Version versus benchmark | Case | Benchmark (ms) | Variant (ms) | Median reduction | Faster pairs |
|---|---|---:|---:|---:|---:|
| Mixture only | Homogeneous methane | 153.46 | 115.40 | 24.80 % | 8/10 |
| Mixture only | 24 parcels | 174.14 | 138.62 | 20.40 % | 6/10 |
| Complete | Homogeneous methane | 161.66 | 105.93 | 34.47 % | 10/10 |
| Complete | 24 parcels | 201.82 | 133.68 | 33.76 % | 8/10 |

Serialized states and balances match to the byte. Durations vary with load. The complete version incurs extra time on two pairs involving fronts, up to 28.35% on one of them. Both series have their own benchmarks. Thus, the difference in reductions does not measure the isolated contribution of parcel management.

[Raw commands and measurements](reproduction.md)

## Hydraulic day

On the pilot network, **the four pairs take longer** with changes. The gains from the short benchmark do not appear on these days. Each line compares a 24-hour integration against its own benchmark. A positive increase indicates a slowdown.

| Variant | Order | Reference case(s) | Variant(s) | Rise |
|---|---|---:|---:|---:|
| Mixture only | Variant then benchmark | 182.119 | 185.275 | 1.73 % |
| Mixture only | Benchmark then variant | 160.040 | 166.922 | 4.30 % |
| Complete | Benchmark then variant | 150.643 | 163.221 | 8.35 % |
| Complete | Variant then benchmark | 146.031 | 147.582 | 1.06 % |

The [eight controlled outputs](bilan.json) recover exactly the same fingerprint, excluding duration and memory peak. Both series use a two-CPU quota. Compilations and other tests were performed on the same machine. The benchmarks of each series differ from each other by several seconds. Two pairs do not allow isolating the effect of the modification on a dedicated machine. With eleven gas sources, only one output differs, requiring a full network mixture restart. The cost of this control must be accounted for in such cases.

The [piloted day](../pilotage42/README.md) comprises 325 time steps. The mass balance recomputed independently from linepacks and net inflows shows a maximum error of 8.500 × 10⁻⁸ kg, below 10⁻⁷ kg. The linepack increases by 2.102 kg over the day. This physical variation is distinct from the conservation defect. No time step exceeds the modified pressure limits. The 38 original pressure bounds and the minimum flow setpoint of regulator 1 remain violated.

## Two or four threads for the same calculation?

The four commands complete in **less than five minutes**. The median drops from **144.51 s with two threads** to **140.95 s with four threads** (a decrease of -2.47%). This refers to the same executable benchmark `echelle40` in profile `release`, with the initial guess already prepared. The [measurement files](threads.json) and the [protocol](reproduction.md#two-then-four-threads) distinguish elapsed time from CPU consumption.

| Order | Radius | Linux task peaks | Steady-state (s) | Day(s) | Command(s) | CPU (s) | Peak (Kio) |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 2 | 3 | 1.10 | 143.58 | 144.97 | 152.93 | 350116 |
| 2 | 4 | 5 | 1.10 | 139.41 | 140.78 | 154.66 | 350236 |
| 3 | 4 | 5 | 1.13 | 139.71 | 141.11 | 155.24 | 350520 |
| 4 | 2 | 3 | 1.14 | 142.65 | 144.05 | 152.02 | 350092 |

The quota remains set at four shared CPUs, without core reservation. The command includes reading, initialization, integration, and writing. The 325 observations of the four outputs exactly match the reference case. They include the outlet pressures at 309 and 677, the flow rates from regulators 1 and 110, the closest margins, the linepack, and the balances. The control does not compare each internal variable at every iteration.

The cross-order reduces the effect of a regular load drift. Two passes through tuning neither allow prediction of the 95th percentile nor recommend four threads for all networks. The cost of preparing a study and the cost of searching for a control strategy are not included. No comparison of calculated flow rates with SIMONE arises from this series.
