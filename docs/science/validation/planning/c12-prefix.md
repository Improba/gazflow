# C12 and B13 · Restart at the end of the frozen minute

**Note of December 25, 2026.** The transient calculations for this sheet were performed using isothermal pipe storage, the default law of the era. The default law is now the [thermal relaxation](../../model/02-pipe.md#thermal-relaxation-storage). The sheet has not been recalculated and the deviation has not been measured; `pipe_storage: isothermal` restores the storage law from the published calculation.

This experiment compares two simulations of [eight scenarios C12](c12.md) performed on a single CPU. The candidate must reproduce the same outputs, the same decisions, and the same costs as the recalculation. The thresholds from recipe C11 and the rejection case `strict` are preserved. The code is reserved for the Cargo `c12-prefix` functionality, which is disabled by default. No service retains a checkpoint between two studies.

## Domain

Each scenario performs the two searches C11 with a budget of 32 transitions and one candidate per search. The two commands may diverge as early as the second minute. The last common time point of the family is therefore 60 s, even though two of its candidates may coincide more closely. The first seven variants use the same thresholds. The eighth variant imposes a tolerance of 0.1 kg for the alignment between schedule and inventory instead of 1 kg. It establishes its own family and pays the initial computation cost for its six steps.

The [experimental kernel](../../../../back/crates/gazflow-core/src/transient/prefix.rs) is limited to an ideal gas model, three nodes, three arcs, mesh cells of at most 1 km in length and 180 s in duration, with a prescribed time step of at most 10 s using TR-BDF2. The initial phase must contain exactly six detailed steps of 10 s with no rejection, no reduction, no mode change, no restart, no jump to a cut, or any additional trial. Conditional events, adaptive behavior, on-demand outputs, composition transport, and thermal effects are rejected. The controller verifies the absence of parcel and thermal state history. An experiment involving mixtures will require preserving and controlling these states in addition. The valve closure at 120 s is handled by the standard integrator.

## Evidence and accounting

1. The [family](../../../../back/crates/gazflow-study/src/planning/prefix.rs) links the network, the complete initial model, the sources, the inventory terminals, the first locked time interval, the budget, and the thresholds. A second fingerprint links these parameters to the effective initial state, the equilibrium diagnosis, the physical closure, and the schedule of the first two temporal nodes, including the left boundary. The remainder of the plan may change. Report C11 preserves its own fingerprint of the complete schedule.
2. The kernel only stores accepted samples and those already returned to the observer. It retains the last step, the next proposed step, the number of stages, and the restart-required values, including the Courant floor, operating modes, and cumulative quantities. Controller fields incompatible with restart in this domain must be inactive. The restart fingerprint links these steps, the serialized history, and the parameters. Newton numerical factors remain in memory, shared read-only. The mesh structure is reconstructed. The factors are neither serialized nor included in the fingerprint.
3. Upon restart, the controller verifies the fingerprint before any delivery. The six samples are again sent to the ordinary observer in the same order and at the same times. It reconstructs the log, extrema with their dates and locations, coverages, and balances. The first proper hydraulic calculation for the branch starts at 60 s. An invalid integration interruption invalidates the session.
4. The reader compares the fingerprints of detailed steps and chained diagnostics, the 60 s balance and final balance, the list of accepted instants, the number of rejections, and the complete C11 reports. It also re-executes the [independent check](../../../../scripts/c12/cases.py) for purchases, service, balance deviation, and inventory. Any divergence invalidates the pair. The guided candidate from `strict` must remain rejected without any publicly publishable savings. A numerical or external interruption prevents a conclusion on time.
5. The reference case `ordinary` executes the usual path C11 in the same binary. The instrumented reference case `full` recalculates and verifies the prefix at each passage. The mode `reuse` computes it twice across the sixteen candidates. It must deliver 14 × 6 = 84 accepted steps and avoid 168 stage resolutions. The stage counter of the trajectory includes the stages of the prefix. Only `solved_stages` deduces the reused stages. The two measured modes perform identity checks. The times include both searches and step observations.

## Reproduction

Use the bounded container of [C12](c12.md#execution), with the host capacity measured prior to reservation, the deposit, and mounted scripts, and an empty persistent journal directory. The only prerequisites are the Rust sources of the project and `scripts/c12/{cases,campaign,prefix}.py` with `scripts/cpu/budget.py`. The input set is generated locally, without external corpus or IPOPT. Starting from `/app/back`, execute the following commands sequentially.

```bash
cargo test --locked --release -p gazflow-study --features c12-prefix --test multi_period_planning c12_prefix -- --nocapture --test-threads=1
cargo build --locked --release -p gazflow-study --features c12-prefix --example c12_prefix
D=/app/scripts/c12
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/prefix.py" /out/prefix.jsonl --binary target/release/examples/c12_prefix --rounds 2 > /out/prefix-summary.json
python3 -B "$D/prefix.py" /out/prefix.jsonl
```

The [launcher](../../../../scripts/c12/prefix.py) checks Docker quota and affinity, pins each child to the same CPU, and sets Rayon and native libraries to a single thread. Only one child is active. The maximum delay is 20 s per process, with 256 MiB reserved memory and at least 128 MiB available for computation at launch. Negative controls separately modify the external threshold, solver tolerance, initial profile, network, first tariff, or controller. The standard reference case, these six expected rejections, and a pair of warm-up runs are excluded from statistics. The order of each measured pair alternates. Two pairs constitute an exploratory check.

The summary distinguishes internal lot time, process duration including JSON exchanges, CPU time, and maximum resident memory. `history_json_bytes` measures the serialized size of the six detailed steps. It excludes factors and auxiliary memory. This benchmark neither qualifies the durable restart B11, nor mixture transport, nor networks with 135, 582, or 4,197 nodes. It records no production gain.

## First run on December 17, 2026

The optimized binary traversed the eight variants within a container limited to CPU 0, quota 1, and a memory ceiling of 4 GiB, on a shared host. After a warm-up pair, **two measured pairs** alternated the order of trials. Each measurement covers both searches for each of the eight variants.

| Measurement per lot | Full recalculation | Restart at 60 s |
|---|---:|---:|
| Median of instrumented computation (ms) | 22.305 | 18.442 |
| p95 and maximum of computation (ms) | 23.515 | 18.529 |
| Median end-to-end duration (ms) | 26.101 | 23.661 |
| Median CPU process duration (ms) | 24.013 | 20.370 |
| Maximum resident peak (Kio) | 18 896 | 18 896 |
| Actual stages solved | 592 | 424 |
| Steps recovered from history | 0 | 84 |

Internal computation includes plan search, integrations, checks, and proof construction. End-to-end duration spans from process launch to detection of completion. It includes input reading and result serialization, excluding Python journal reading. With two measurements, the upper p95 is the maximum. The history of six steps represents 18,622 octets in JSON per family, excluding factors. Identical resident peaks do not allow inferring the marginal memory cost.

The two modes reproduce the ordinary ratio C11. The fingerprints of detailed outputs, diagnostics, and balances are consistent between modes. The seven economically comparable pairs retain their decisions. In `strict`, the guided plan reaches the requested 360 kg but is rejected for a deviation of 0.583 kg against an authorized limit of 0.1 kg. No cost saving is displayed for this pair.

The six counter-tests each achieve the expected rejection. Twelve Python C12 tests pass, including checks on log alteration, extrema, and counters. The computation and full process are shorter with restart in this section. The small sample size and other loads at the site prevent a performance decision in production.

| Proof | SHA-256 |
|---|---|
| Binary | `ce805a5b87c240b1a2dd979a3631ee2a8608ddd95a1b8a1f69f1619d9770d9a1` |
| Campaign log | `46681a279feedda6ff1f3b35bb5d621bc7cb06ef83d034d650f029317adc4d7f` |
| Summary | `8297c7cfdf83f1e17bc15d03caf53f8df73d851c98415096d608d645e1309221` |
| Economic and hydraulic reports C11 | `2749ecfaa222fd66934296352cea6e6d7269526ea4c27df6f933c24b9dfc5f51` |
| Common proof of trajectories and controls | `dab5a0ce86f3f0b48d6d1f20cb99ab66ff862e2a20aed85c7117ad4dd534110d` |
