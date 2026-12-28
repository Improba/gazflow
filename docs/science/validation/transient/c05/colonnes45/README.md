# Iteration over columns in GasLib-4197

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

On **150 s of transport at imposed flows**, the median computation time decreases by **37.68%** with homogeneous methane and by **33.28%** with mixture fronts. Both versions produce identical serialized states and balances at the byte level.

| Case | Initial median (ms) | Ordered traversal (ms) | Median reduction | Paired median reduction | Faster pairs |
|---|---:|---:|---:|---:|---:|
| Homogeneous methane | 191.02 | 119.05 | 37.68 % | 39.40 % | 10/10 |
| 24 alternating parcels | 209.68 | 139.89 | 33.28 % | 36.76 % | 10/10 |

The computation traverses the 3,537 pipes and their gas columns in the same order. At each front, it avoids identifier searches to locate the next event, reads compositions, and moves parcels. Both versions already reuse the [mixture factorization](../lu42/README.md).

## Measurement scope

The [benchmark](../lu42/essai.rs) includes the 4,197 nodes and 4,466 links of the [steady-state modified case](../echelle40/README.md). It measures `TransportState::advance` at constant flows. The first case uses pure methane. The second alternates between methane and a 10% molar hydrogen mixture in `pipe_1103`. The timer includes the mixture and balance checks. It excludes state preparation, serialization, and hydraulic resolution. These results therefore do not represent the gain over a full day.

The [raw durations](rapport.json) come from ten alternating pairs after warming up, under Docker with two shared CPU cores and the Rust profile `validation` optimized at level 2. The ordered path is faster in the five pairs where it occurs first and in the five where it occurs second, in both cases. The smallest reductions are respectively 28.29% and 19.32%. The node load may vary. The historical campaign durations on LU do not serve as a reference case.

The [benchmark comparator](../lu42/compare.py) compares the output files generated during warming-up, then verifies their fingerprints at each repetition. Both fingerprints also match those in the archive. The absolute balance deviations remain below 1.68 × 10⁻¹⁰ kg for mass and below 3.25 × 10⁻⁷ mol for each constituent.

[Reproduction, order verification, and measurement reading](reproduction.md)

## Pilot day

On the same modified network, the solver integrates over 24 hours with two pilot sources and 325 time steps. The table shows the elapsed seconds during integration (`day.elapsed_s`), excluding steady-state computation.

| Computation order | Before (s) | After (s) | Reduction |
|---|---:|---:|---:|
| New then reference | 252.09 | 186.34 | 26.08 % |
| Reference then new | 267.78 | 153.08 | 42.83 % |

The four outputs have [the same fingerprint](journees.json) once the two timers and the maximum resident memory are removed. The final inventory exceeds the initial inventory of 34.32 million kg by 2.10 kg. At the end of step 325, pressures respect the study limits and the recomposed balance remains below 10⁻⁷ kg in absolute value. The 38 pressure ceilings and the minimum initial flow rate are still violated. Two pairs of measurements taken on the same Docker host with two shared CPU cores are insufficient to predict runtime on another scenario. The host load has varied. The monitoring terminal closed during the last pass, which continued within the same container until completion. The [next campaign](../stabilite46/README.md) measures the full control with a target duration of less than five minutes for large networks.

Follow the [calculation reproduction](../pilotage42/README.md#calculation-reproduction) using the same inputs and executables `echelle40` in profile `release`. For the reference case, use revision `54f9318`. Measurements employ the preserved binary from `db42df4`, with the same calculation code. For the modified version, use the revision associated with this folder. Preserve all complete exports in table order and launch from the root of the modified version the following command.

```sh
d=docs/science/validation/transient/c05/colonnes45
python3 -B "$d/journees.py" apres1.json avant1.json avant2.json apres2.json
```

The [control](journees.py) separately verifies the published inventories and other fields of the reference before computing the gains.
