# Reuse of the mixture factorization over an interval

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

**Over 150 s of transport with imposed flows, reusing the LU reduces the median time by 16.50% for homogeneous gas and by 22.78% for mixture fronts.** The serialized states and balances coincide to the byte level between the two versions.

| Case | Reference (ms) | With reuse (ms) | Median time reduction | Faster pairs |
|---|---:|---:|---:|---:|
| Homogeneous methane | 382.53 | 319.40 | 16.50 % | 7/10 |
| 24 alternating parcels | 409.57 | 316.26 | 22.78 % | 7/10 |

The [report](rapport.json) provides the ten durations in microseconds per version and per case. Processes are launched sequentially after a warm-up phase for each version. The order of the two versions alternates in each pair. The Rust profile `validation` is optimized at level 2, under Docker, with a two-CPU quota without affinity. Other machine loads are not mitigated. The table compares the medians of each series. The median of the pairwise calculated reductions amounts to 20.99% for homogeneous gas and 11.87% with fronts. In the least favorable pairs, the new version takes respectively 12.06% and 13.61% more time.

The absolute balance deviations remain below 1.68 × 10⁻¹⁰ kg for mass and 3.25 × 10⁻⁷ mol for each constituent. Fingerprints cover complete states and balances. They remain identical across all repetitions. The seven mixing tests, ten transport tests, and six thermal transport tests pass on the same profile.

## Digital contract

The [mixing calculation](../../../../../../back/crates/gazflow-core/src/quality/mixing.rs) solves a common sparse matrix for constituents. The diagonal starts at 1. For each direct transfer, the incoming flow rate is subtracted from the downstream node row and the upstream node column, divided by the total incoming flow rate at the downstream node, provided that this rate has been reached from a known supply. An inactive node retains its previous composition. A significant flow without an upstream reference is rejected.

The [transport](../../../../../../back/crates/gazflow-core/src/quality/transport.rs) preserves the directed graph and performs a single LU factorization over an interval with constant flows. The `FixedMixing` type inherits the immutable flows and the list of transfers from this interval. It recalculates the accessibility mask at each front based on strictly positive inflows, the right-hand side, inactive node references, and balance checks. If the mask changes, it rebuilds the matrix and factors it again. The last sample of the interval follows the same rule. The subsequent call to `advance` constructs a new object, including if the network remains unchanged. No factors are stored in the saved states.

The mixture tests cover new compositions at constant mask, return to an inactive component followed by its reactivation at very low flow rate, loss of an upstream reference necessary, and changes in coefficients between two plans with the same mask. The origin path of injections and thermal mixing do not share the composition LU.

## Measurement case

The [preparer](cas.py) takes the public topology of GasLib-4197 and the steady-state flows from the [derived scenario echelle40](../echelle40/README.md). It retains the 4,197 nodes and 4,466 links. Each pipe is initialized with its mass calculated from the average density of cells of equal length and the XML cylindrical volume. The other 929 links are represented as direct transfers, of which 609 have non-zero flow. There is no fuel withdrawal at this steady state. The initial mass is approximately 34,323,553 kg. The maximum nodal defect of inlet flows is 1.28 × 10⁻¹¹ kg/s.

The [Rust bench](essai.rs) applies two 150 s snapshots from distinct states. The 36 positive-flow inputs supply pure methane. In the first run, all pipes are uniform. Transport still progresses through events, as short pipes can replenish their inventory within less than 150 s. In the second run, pipe `pipe_1103` discharges at 106.28 kg/s. Over the last 144 seconds of its outlet inventory, 24 parcels of six seconds alternate between methane and a 10% molar hydrogen mixture. The remainder of the pipe contains methane. Fronts and compositions are synthetic.

The measurement covers `TransportState::advance`, including preparation of transfers, mixing, parcel circulation, and balance checks. Data reading, column preparation, and output serialization are excluded. Flow and mass values are imposed. No hydraulic, thermal, or control calculations are timed. Thus, the measured factor cannot be applied to a daily hydraulic simulation.

[Reproduction](reproduction.md)
