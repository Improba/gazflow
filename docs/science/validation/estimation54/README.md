# D02 · Recover several missing injections from pressures

The optional method [`MeshEstimator::estimate_with_pressure_recovery`](../../../../back/crates/gazflow-study/src/state_estimation/mesh/recovery.rs) handles a single replay of event D01. It applies to the [horizontal passive network](../../model/estimation-d02-mesh.md) with known topology and coefficients. If all injection meters are available, it exactly reconstructs the ordinary instantaneous state. Existing calls to `estimate` retain their rejection criteria, including within a window.

## When can a meter be replaced by a manometer?

The reference and each node without a meter must receive a punctual absolute pressure at time, of good quality, with strictly positive uncertainty. All other injections are measured or zero by construction. A suspicious injection remains used with a tripled standard deviation. A poor measurement, absence, average, or value still in transit cannot provide the current data.

Let R denote the set of nodes at which pressure is fixed. Elsewhere, mass balance is imposed. This observability condition is sufficient. A manometer located elsewhere might occasionally complete the system, but this method does not verify the rank of such configurations. It rejects the entire network and indicates the nodes without anchoring in `unanchored_nodes`. The solver never replaces a missing pressure with an old value to infer an injection.

## Calculation and uniqueness

The [mesh solver](../../../../back/crates/gazflow-study/src/state_estimation/mesh.rs) builds a forest by breadth-first traversal from all roots R. For N nodes and M pipes in service, the forest has N − |R| branches. By tracing imposed injections back to the roots, we obtain a first balanced flow at nodes outside R. Each pipe outside the forest adds an independent correction direction, for a total of M − N + |R|. Each direction preserves all imposed balances. It traverses a loop within the same tree or a path between two roots.

For an oriented flow rate q, let bᵣ(q) denote the sum of outgoing flows from root r minus incoming flows. On flows satisfying imposed balances, the potential is written as

```text
Φ(q) = Σᵢ Kᵢ |qᵢ|³ / 3 − Σᵣ∈R pᵣ² bᵣ(q)
```

The linear term preserves the strict convexity and the potential's growth toward infinity. The minimum is unique. For an oriented direction c from a to b, its derivative vanishes when

```text
Σᵢ cᵢ Kᵢ qᵢ |qᵢ| = pₐ² − pᵦ² = T
```

For a loop, we set T = 0. The correction δ along c is sought by dichotomy between −H and H, with H = max |qᵢ| + √(|T| / max Kᵢ) along the path. At both ends, all oriented terms have the same sign, and the term with largest K alone covers |T|. No calculation divides by q. Simultaneous closure preserves a ceiling of 256 passes, with for each direction a tolerance of 64 ε max(1 Pa², |T| + Σᵢ Kᵢ qᵅ²) on the path branches. Numerical non-convergence leads to a rejection.

Pressure losses along the trees yield internal pressures. Any non-positive or non-finite pressure invalidates the solution. The injection recovered at each root equals bᵣ(q). The nodal residual at a root thus verifies only the consistency of the calculation. The precision control of injections separately uses the masked analytical truth.

## Uncertainty and check

For each input used, either pressure or injection, two new resolutions apply ± one standard deviation. For each output, the largest absolute deviations per input are summed. This local scale accounts for the possible reversal of flow directions. The published half-width equals 1.96 times this sum. An impossible perturbation blocks the result. Rule `WideInterval` pertains to the pressure thresholds of the study. There is no automatic acceptance threshold in kg/s.

The additional manometers available for use are excluded from the adjustment process. For each, the calculated pressure is compared to the measured value. If the difference exceeds four times the square root of the sum of the squares of their scales, publication of the state and all injections is blocked. The report separates verified nodes (`checked_nodes`) from conflicting nodes (`conflicting_nodes`). Without an additional benchmark, a reconstruction remains possible. A common error among manometers or a bias on a boundary may then go undetected. A conflict does not indicate a faulty sensor.

List `excluded_sensors` and diagnosis `FlowMissing` remain visible even in case of success. Field `recovered_injections_kg_s` contains only reconstructed injections, indexed by node. The reference remains in `estimate.state.slack_injection_kg_s`. The replay remains intact.

## Reproduction

The [protocol](protocole.en.md) and the [tests](../../../../back/crates/gazflow-study/tests/multiloop_estimation/recovery.rs) use a synthetic analytical truth, without GasLib data. Run from the root of the repository within Docker.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test multiloop_estimation --test mesh_estimation --test state_estimation -- --nocapture
```

## Results from December 22, 2026.

SHA-256 fingerprint of the development protocol before implementation, `a832753388bd9d364dbcd5af5df20ae58729372c42e743c754416aeecb424c4b`.

On the exact series, both injections are missing at every instant. The 48 states of the three configurations satisfy tolerances, including refluxes and zero flows. On a single pipe with equal pressures, a zero flow maintains a non-zero half-width, controlled by analytical inversion. If a pressure perturbation reaches zero, the calculation rejects the state.

On the perturbed series of 16 instants, the ordinary instantaneous and window-based methods reject the 12 instants without counters B and C. The option recovers 8 of these 12 instants. At the four instants where both counters are available, the result remains that of the ordinary instantaneous method. The remaining four rejections have distinct causes.

| Index. | Observation | Decision |
|---:|---|---|
| 5 | Pressure of C received two seconds too late. | Anchor C absent. |
| 6 | Suspect reference pressure | Anchoring rejected |
| 7 | Average pressure at B over 60 s | Anchoring at B rejected |
| 8 | Manometer D shifted by +900 Pa | Conflict at D, no injection published |

The errors and intervals below pertain only to the eight recovered time instants. The maintenance retains the last available measurements at B and C and the last ordinary instantaneous reading at E.

| Hidden quantity | Values | Mean absolute error of maintenance | Mean absolute error reconstructed | Maximum absolute error | Mean half-width | Observed coverage |
|---|---:|---:|---:|---:|---:|---:|
| Injections at B and C (kg/s) | 16 | 4.32206 | 0.02031 | 0.13285 | 0.20388 | 16/16 |
| Pressure at E (Pa) | 8 | 3 941.62 | 9.40 | 20.12 | 163.75 | 8/8 |

On this execution of development, the average of the 16 calls to `estimate_with_pressure_recovery` is 5.476 ms. The Rust test profile is not optimized within a container limited to two CPU cores, with only one test thread. The measurement includes rejections, ordinary computations, and restarts, and excludes data preparation and replay advancement. It does not impose any cycle budget.

A complementary check test, added after the protocol, moves the manometer from D to E, restores the counters at B and C, and masks only that at E. The reference pressure and terminal pressure are separated at junction D. The 16 exact states recover the pressure at D to within less than 10⁻⁵ Pa and the injection at E to within less than 10⁻⁸ kg/s.

These sample sizes are insufficient to validate a 95% coverage. The anchoring manometers remain close to truth at the recovered time instants. The benchmark does not measure coefficient or topology errors, nor the effects of variable linepacks, stations, or transient operation. Network instrumentation validation remains open.
