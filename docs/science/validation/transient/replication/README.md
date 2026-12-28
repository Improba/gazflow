# R08 · 4 224 nodes in independent components

**The 48 calculations satisfy the benchmark thresholds after correction.** The six previous days rejected at 4 224 nodes now pass with both output policies and three resolution tolerances. The maximum mass defect per time step decreases from 1.345 × 10⁻⁸ to **6.7812 × 10⁻⁹ kg** for a limit of 10⁻⁸ kg. The thresholds, gas, geometry, scales, solicitations, and horizons remain unchanged.

The [replay case R08](../../../../plans/plan-implementation-simone.md#register-of-23-use-cases) measures load ramp-up on independent patterns. The [transport case on GasLib-4197](../c05/README.md) includes interactions between components and distinct controls. Its pressure oversteps remain open.

## Why the balance failed

At 16 h, each of the 2 112 inputs shows the same flow rate deviation of two units from the last bit. The errors accumulate. The [independent control](bilan-16h.md) separates local residuals, the discrepancy between flows at ports and nodes, and rounding errors in sums. Summation alone would have masked part of the problem.

At very high precision, the [solver](../../../model/07-numerics.md#precision-close-to-rounding) attempts the last Newton correction available and retains it if it improves the residual while respecting convergence controls. A compensated sum then reduces the error on net flow rates at boundaries. The usual tolerance of 10⁻⁸ activates neither of these two operations.

## Days after correction

The [48 measurements](mesures.json) cover the 16 points of the protocol at each of the three tolerances, including the two stricter settings as non-regression controls. Each line below concerns 2,112 pipes over 24 hours. The last two columns provide the absolute maxima over all time steps. Duration and resident peaks are unique measurements per case on a shared node.

<!-- chiffres:replication -->
| Tolerance | Output | Runtime (s) | Peak (KiB) | Per step (kg) | Cumulative (kg) |
|---|---|---:|---:|---:|---:|
| 10⁻¹⁴ | Final | 0.696789 | 37408 | 6.7812e−09 | 7.3924e−09 |
| 10⁻¹⁴ | Hourly | 0.819500 | 106060 | 6.7812e−09 | 7.3924e−09 |
| 10⁻¹⁵ | Final | 0.772177 | 37232 | 6.7812e−09 | 7.4506e−09 |
| 10⁻¹⁵ | Hourly | 0.829411 | 105940 | 6.7812e−09 | 7.4506e−09 |
| 5 × 10⁻¹⁶ | Final | 0.723724 | 37456 | 2.9104e−11 | 6.9849e−10 |
| 5 × 10⁻¹⁶ | Hourly | 0.843388 | 105512 | 2.9104e−11 | 6.9849e−10 |
<!-- fin:replication -->

A second complete run with the same executable reproduces the 48 measurements identically, except for duration and memory peak.

On the 48 points, the maximum deviation from analytical pressures is below 4.66 × 10⁻¹⁰ Pa. That of flow rates is below 1.78 × 10⁻¹⁵ kg/s. The final inventory of the large case amounts to 39 916 792.749 kg. The global inventory is identical to N times the unit inventory in double precision at each hour. Both output modes yield the same maximum deviations and the same final inventories at fixed precision, mesh size, and duration.

## What is controlled by replication

The [Rust test](../../../../../back/crates/gazflow-core/tests/transient_r08_replication.rs) assembles **a single implicit system** with N pipes. The N − 1 closed valves ensure topological connectivity without gas transfer. Each pipe has its own boundary conditions. Each local pressure must follow the same solution as N increases. The total mass must recover both the analytical value and N times the mass of a single pipe simulated separately. The [initial case](../c05/README.md#r08--replication-of-independent-pipes) preserves its asymmetric control over three pipes.

The [protocol](protocole.en.md) fixes the new profile, steps, outputs, and thresholds prior to measurement. Its SHA-256 is `621ba7066458a30b76b26cc054cdca8c6a114115e8cb52b9e0cc7c10a209be78`.

## Reference with variation of flow rate and volumetric density

A horizontal pipe of length L = 3 600 m and cross-section A = 0.25 m² comprises two cells. The reference ideal gas has R = 512 J/(kg·K) and T = 256 K. With h = t/3 600 and u = x/L, the exact field is given by

```text
p(h,u) = 3 145 728 − 16 384 h − u          Pa absolus
ρ(h,u) = p(h,u) / 131 072                 kg/m³
q(h,u) = 5 + h/4 + (u − 1)/32             kg/s
M(h)   = 900 p(h, ½) / 131 072            kg par conduite
```

The calculation receives the initial field together with the two only upstream pressure and downstream flow ramp inputs. The linepack discharge is 112.5 kg per pipe per hour, since q(h,0) − q(h,1) = −1/32 kg/s. The local continuity equation A ∂ρ/∂t + ∂q/∂x = 0 also holds point by point. A pressure drop of 1 Pa accelerates the gas according to ∂q/∂t = −A ∂p/∂x = 1/14 400 kg/s². This case preserves local inertia without convection or friction. These affine fields also satisfy finite differences and cell averages in Euler implicit scheme. Several exact constants in base two facilitate the accumulation control. This choice does not test sensitivity to all numerical representations.

## Measurements prior to correction, 20 December 2026 on fb7224f

The table reproduces the sixteen points of the protocol at 10⁻¹⁴. Both modes yield the same absolute maxima and the same final inventory for each pair. The last two columns provide the absolute maxima over the entire horizon, including hours without detailed diagnostics.

| h | Pipes | Final (s) | Final (Kio) | Schedule (s) | Schedule (Kio) | Step (kg) | Accumulation (kg) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 2 | 1 | 0.000121 | 5 288 | 0.000114 | 5 468 | 8.015 × 10⁻¹² | 9.621 × 10⁻¹² |
| 2 | 16 | 0.001163 | 5 820 | 0.001177 | 5 900 | 2.728 × 10⁻¹¹ | 5.434 × 10⁻¹¹ |
| 2 | 256 | 0.016337 | 9 096 | 0.013140 | 9 316 | 6.912 × 10⁻¹⁰ | 8.222 × 10⁻¹⁰ |
| 2 | 2 112 | 0.105844 | 35 604 | 0.106601 | 35 620 | 6.403 × 10⁻⁹ | 6.548 × 10⁻⁹ |
| 24 | 1 | 0.000781 | 5 420 | 0.000421 | 5 576 | 6.396 × 10⁻¹¹ | 6.103 × 10⁻¹⁰ |
| 24 | 16 | 0.006949 | 5 912 | 0.006624 | 6 660 | 1.113 × 10⁻⁹ | 9.336 × 10⁻⁹ |
| 24 | 256 | 0.063718 | 9 064 | 0.071394 | 17 740 | 3.260 × 10⁻⁹ | 2.752 × 10⁻⁸ |
| 24 | 2 112 | 0.646409 | 36 528 | 0.757866 | 105 140 | **1.345 × 10⁻⁸** | **1.906 × 10⁻⁷** |

The [second protocol](precision.en.md), fixed after the first rejection, maintains the same thresholds. Its SHA-256 is `b78e4800586f7a8477409abee915503df6c103c0163a6abfe9de804a8cdfeff2`. Each setting yields 14 acceptances and two rejections. The six rejections concern the same 2,112 pipes over 24 hours. The figures below are the two replays of this stage.

| Relative tolerance | Final (s) | Final (Kio) | Schedule (s) | Schedule (Kio) | Step (kg) | Accumulation (kg) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 10⁻¹⁵ | 0.722435 | 36 540 | 0.756102 | 105 252 | **1.345 × 10⁻⁸** | 9.223 × 10⁻⁸ |
| 5 × 10⁻¹⁶ | 0.757891 | 36 828 | 0.784008 | 105 440 | **1.345 × 10⁻⁸** | 6.618 × 10⁻⁸ |

At 4,224 nodes over 24 hours, the inventory decreases from 45,619,192.749 kg to 39,916,792.749 kg. A second complete run with the same executable reproduces the 48 readings identically, except for duration and peak memory.

Over the 48 points, the maximum deviation between the computed inventory and N times the unitary calculation is zero in double precision. The absolute maxima against the analytical solution are below 7.46 × 10⁻⁹ kg for inventory, 4.66 × 10⁻¹⁰ Pa for pressures, 3.56 × 10⁻¹⁵ kg/m³ for densities, and 1.96 × 10⁻¹⁴ kg/s for flow rates. The worst continuity violation in a cell is below 1.25 × 10⁻¹⁴ kg/s. No step rejection nor any reduction occurs.

The [motor balance](../../../../../back/crates/gazflow-core/src/transient/study.rs) subtracts from the inventory variation the net mass at the boundaries. The maximum deviation on this net mass reaches 1.3155 × 10⁻⁸ kg at the initial setting. At 24 h, the inlet flow rate of 10.96875 kg/s has a binary spacing of 2⁻⁴⁹ kg/s. A deviation of this order, with the same sign across all 2,112 inlet flows during 3,600 s, would amount to 1.351 × 10⁻⁸ kg. This calculation explains the sensitivity of the absolute threshold. It does not identify the root cause of the defect between local resolution and flow summation. The [subsequent diagnosis](bilan-16h.md) distinguishes these two aspects based on flow rates and component densities.

These 4,224 nodes belong to 2,112 independent pairs. The measurements neither validate sector coupling, nor mixing, nor the feasibility of a nomination on [GasLib-4197](../c05/README.md).

## Reproduction

In the Linux container of the project, since `/app/back`, limit Docker to two shared CPU cores and 6 GiB. Set Rayon to two threads, OpenMP and BLAS to one. The external corpus is unnecessary. Leave `R08_CASE` and `R08_PRECISION` absent from the environment prior to the first command. Execute each command separately to preserve its status.

```sh
cargo test --locked --release -p gazflow-core --test transient_r08_replication
R08_PRECISION=initial cargo test --locked --release -p gazflow-core \
  --test transient_r08_replication -- --ignored --nocapture
cargo test --locked --release -p gazflow-core \
  --test transient_r08_replication -- --ignored --nocapture
R08_PRECISION=strict cargo test --locked --release -p gazflow-core \
  --test transient_r08_replication -- --ignored --nocapture
```

The four standard tests pass, including the new short profile and a rejection control. The following three commands launch tolerances 10⁻¹⁴, 10⁻¹⁵, and then 5 × 10⁻¹⁶. Each extended acceptance test requires sixteen JSON objects prefixed by `R08`, all containing `pass=true`, and returns a zero exit code. On the corrected version, the three commands return zero with the Rust 1.88.0 test executable having SHA-256 fingerprint `4a8823920ff2d59261cbf420d001a4a66b44726d2bbc2c318e028ee4761418af`. Preserve the JSON lines from the 48 calculations, without the benchmark prefix, to form the table of [measurements](mesures.json). The [documentary check](../../coherence.md) recalculates each verdict from the maxima and verifies both modes.

Prior to correction, the three commands returned exit code 101 with two `pass=false` objects each. Historical measurements use the binary `f12a70385f1ee8a0df2a5eddc347ebbe4e6516a232b1acd925bd39b7b506e37d`.

Each object describes a new process. The peak `VmHWM` in Kio includes the prior unit reference calculation and benchmark allocations. The elapsed time includes network construction, validation, solution, and hourly controls. It excludes the unit reference, compilation, and process startup. A single run on a shared host does not allow deducing a speed gain.

In both modes, the benchmark examines the state at every hour. In final mode, only the last hour contains detailed diagnostics and remains in the series. In hourly mode, all hours contain these diagnostics and remain in the series. The checks cover both nodes, the three pipe points, zero flows in connections, and balances, even outside the preserved outputs.

The [historical diagnostic](echelles.md) documents two insufficient paths before Newton's correction. The acceptance test thresholds remain unchanged.
