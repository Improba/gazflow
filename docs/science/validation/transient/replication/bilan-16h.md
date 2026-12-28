# R08 · Detailed balance for the 16 h time step

The diagnostic applies to the case with 4,224 nodes of the [replication](README.md), using three Newton tolerances and both output modes. The replay applies the original [criteria](protocole.en.md) to the reference `2561f0a` and to the solver with Newton correction at convergence and compensated summation of boundary flows.

## Result of the reference at 16 h

The six trials yield the same decomposition of the 15 h to 16 h time step. On each of the 2,112 pipes, the inlet flow rate is 8,968749999999996 kg/s, two units below the last bit of the reference. The mid-flow rate is one unit below the last bit of the reference. The downstream flow and imposed withdrawal both coincide at 9 kg/s.

| Signed magnitude on the time step | Mass (kg) |
| --- | ---: |
| Inlet injections minus reference | −2.701199 × 10⁻⁸ |
| Downstream withdrawals minus reference | 0 |
| Reconstructed inventory variation minus reference | +5.091128 × 10⁻⁹ |
| Net flows at ports minus net flows at nodes | 0 |
| Sum of integrated local residuals over 3 600 s | +3.210312 × 10⁻⁸ |
| Rounding of terms and sum of inventory | −4.741882 × 10⁻⁹ |
| Rounding of the integrated net global flow | +1.391527 × 10⁻⁸ |
| Balance published by the solver | +1.344597 × 10⁻⁸ |

The maximum continuity residual of the time step reaches 2.222181 × 10⁻¹⁵ kg/s on a cell. The residuals have the same sign and their integrated sum equals the global defect before rounding of reductions. The upstream flow defect contributes to these residuals, as does the inventory variation error. The two global roundings partially compensate for this defect. The time step remains above 10⁻⁸ kg.

The diagnostic attributes the global defect to the exported values and their reduction. The scope is limited to this synthetic day of hydraulically independent pipelines.

## Verification of the correction over 24 h

All six corrected days pass the benchmark and external reader checks. Both output modes give identical balances at the 24 times for each setting. At 16 h, flow rates at all three points match their references exactly on every pipe. The maximum local residual is 1.735 × 10⁻¹⁸ kg/s and the sum over the hour is +2.638 × 10⁻¹¹ kg. This mass corresponds to the difference between the nominal cross-sectional area of 0.25 m² and its value computed in binary64, 0.24999999999999997 m².

| Newton tolerance | Time of worst reference step | Reference step (kg) | Reference cumulative (kg) | Corrected step (kg) | Corrected cumulative (kg) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 10⁻¹⁴ | 22 h | 1.351 × 10⁻⁷ | 1.289 × 10⁻⁶ | 6.779 × 10⁻⁹ | 7.386 × 10⁻⁹ |
| 10⁻¹⁵ | 18 h | 6.924 × 10⁻⁸ | 3.433 × 10⁻⁷ | 6.779 × 10⁻⁹ | 7.386 × 10⁻⁹ |
| 5 × 10⁻¹⁶ | 16 h | 3.210 × 10⁻⁸ | 1.205 × 10⁻⁷ | 2.638 × 10⁻¹¹ | 6.331 × 10⁻¹⁰ |

The table shows the absolute maxima reconstructed by the external reader at 24 h. The reference cumulative value exceeds 10⁻⁷ kg at the three settings. After correction, the worst time step occurs at 10 h for the first two settings. The corrected engine publishes a maximum of 6.781 × 10⁻⁹ kg per time step and of 7.451 × 10⁻⁹ kg in cumulative total over the six trials. At 16 h, its balance amounts to +2.910 × 10⁻¹¹ kg after rounding the inventory variation.

## Method

For each step, the benchmark records the initial and final densities at the three points of each pipe, the three end-step flows, and the two signed nodal injections. The 2,111 connections remain closed and the benchmark contains no fuel. For a cell, with indices G and D in the pipe direction and Δt = 3,600 s,

```text
∆M_cellule = (A ∆x / 2) [(ρ_G − ρ_G,ancien) + (ρ_D − ρ_D,ancien)]
r_cellule = ∆M_cellule − ∆t (q_G − q_D)
B_ports = ∆t somme(q_amont − q_aval)
B_nœuds = ∆t somme(injection_amont + injection_aval)
∆M − B_nœuds = somme(r_cellule) + (B_ports − B_nœuds)
```

The reference to 16 h gives 8.96875 kg/s upstream, 8.984375 kg/s at the center, and 9 kg/s downstream. The total mass variation amounts to −237 600 kg. The signs indicate a positive supply and a negative withdrawal at the nodes. The term `B_ports − B_nœuds` measures the closure between the calculated pipe flows and the node injections. The [assembly](../../../../../back/crates/gazflow-core/src/assembly/structure.rs) recalculates the injection of an upstream pressure node from the pipe flow. At the downstream node, it preserves the imposed withdrawal. The difference between the downstream port flow and the withdrawal thus contributes to this term.

The reader uses exact fractions of the binary values 64 exported, including the cross-sectional area `π d² / 4` computed by the solver. It also calculates the two sequential binary reductions 64 in their original order and compares them to the solver outputs. The local residual is reconstructed from the exported states. Its maximum is compared to the maximum continuity published by the solver at the same time step. The reader checks the balance at each step, the signed cumulative value since origin, the net mass at boundaries, and continuity against the protocol thresholds. The other criteria remain verified by the benchmark.

## Reproduction

From `/app/back` in the project container, with an optimized profile and under a two-CPU quota of the [protocol](protocole.en.md), first run the standard benchmark.

```sh
cargo test --locked --release -p gazflow-core --test transient_r08_replication
```

Then retrieve the 24 time steps of each of the six trials into a log. The [launcher](../../../../../scripts/r08-replication/run_balance_trace.sh) activates the logging for the major day and collects the verdict of each trial in a new process.

```sh
bash /app/scripts/r08-replication/run_balance_trace.sh > bilan-r08.log 2>&1
```

From the root of the repository, pass the log to the [Python reader](../../../../../scripts/r08-replication/balance_trace.py). It requires 2,112 readings per time step and one verdict per calculation, checks the balance identities, and verifies equality of the two output modes. The report provides details at 16 h, the time of the reconstructed worst time step, the maxima, and the final cumulative. Option `--require-accepted` requires that all thresholds be satisfied by both the benchmark and the external calculation.

```sh
python3 scripts/r08-replication/balance_trace.py back/bilan-r08.log
```
