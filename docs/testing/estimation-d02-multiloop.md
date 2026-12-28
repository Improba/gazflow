# D02 · Acceptance Test R12 on a passive multi-mesh network

This protocol defines the test suite, disturbances, and criteria prior to execution. It extends the [acceptance test to a mesh](estimation-d02-mesh.md) on the same offline estimation API. The pressures at D and E, all pipe flows, and the balancing injection at A are reserved for control.

## Analytical truth

Four nodes A, B, C, and D form a complete graph. A pipe connects D to the terminal node E. The cycles A-B-C-A, A-B-D-A, and A-C-D-A are independent and share the pipes AB, AC, and AD. The benchmark fixes the following orientations and coefficients.

| Pipe | Orientation | K (10⁸ Pa²/(kg/s)²) |
| --- | --- | ---: |
| `ab` | A → B | 1.0 |
| `ac` | C → A | 1.4 |
| `ad` | A → D | 1.7 |
| `bc` | B → C | 0.8 |
| `bd` | D → B | 1.3 |
| `cd` | C → D | 1.1 |
| `de` | E → D | 1.6 |

The replay consists of 16 time steps spaced by 300 s, numbered from 0 to 15. At time `i`, the absolute pressure at node A is `6 000 000 + 600i` Pa. The parameter `s` follows `[-4, -3, -2, -1, 0, 1, 2, 3, 4, 5, 4, 3, 2, 1, 0, -1]`. We subtract respectively `0`, `9 + 2s`, `24 − 3s`, `32 + s`, and `40 + 2s`, in units of 10⁸ Pa², from the square of the pressure at node A. For each oriented pipe from `u` to `v`, the direct inversion yields `q = signe(p_u² − p_v²) √(|p_u² − p_v²| / K)`. The sum of outgoing flows minus incoming flows gives the external injection at each node. This construction imposes pressures and derives observations through local operations, independently of the hydraulic solver's resolution.

The shared pipes AB, AC, and AD are traversed throughout the series. The flows in BC and CD change sign and pass exactly through zero. The injections at node A vary during the replay. The only measurements are the signed injections at nodes B, C, D, and E, and the pressures at nodes A, B, and C. The benchmark exactly verifies the reversal of all flow directions and declaration orders. Closing BC preserves two cycles. Pressure truth is maintained and injections are recalculated by removing BC from the balance. Closing DE isolates node E and must lead to a rejection of the construction.

## Fixed measurements and thresholds

The declared standard deviations are 30 Pa for pressure and 0.005 kg/s for injection. In the perturbed replay, pressures receive deterministic noise of ±12 Pa, according to `(7i + 11j) modulo 25 − 12` with `j = 0, 1, 2` for nodes A, B, and C. An additional bias of +900 Pa affects node C starting at time step 8. Pressure B has poor quality at time step 3, and the three pressures are missing at time steps 5 to 7. Injection E is missing at time step 13, and injection B has poor quality at time step 14. Exploitable injections are exact.

The instantaneous state is compared to a causal window of 20 minutes with a maximum anchoring age of 10 minutes. The process uncertainty for a historical anchor is 20 Pa/min. A half-width exceeding 1,000 Pa triggers a diagnosis of a wide interval. The acceptance test thresholds are as follows.

| Check | Criterion |
| --- | --- |
| Exact benchmark, all nodes and connected variants | Pressure deviation < 10⁻⁵ Pa |
| All published states, flows, and balancing injections | Deviation < 10⁻⁸ kg/s |
| All published states, balances, and pressure losses recalculated from outputs | Node residual < 10⁻¹⁰ kg/s and pipe residual < 0.1 Pa² |
| Maximum error on nodes D and E, instantaneous and windowed | < 250 Pa and < 350 Pa, respectively |
| Descriptive coverage of hidden pressures by nominal intervals | ≥ 90% for each method |
| Common average absolute error on nodes D and E | Each of the two methods must exceed the last available instantaneous result, on 20 common values |
| Rejection of the instantaneous state | Time steps 5, 6, 7, 13, and 14 |
| Rejection of the window | Time steps 7, 13, and 14 |
| Pressure recovery through the window | Time steps 5 and 6, with ages of 5 and 10 minutes and reporting of a historical anchoring. Historical anchoring expired at time step 7. |
| Discrepancy and wide interval in the snapshot | Absence at time 4 and reporting at time 8 |

The coverage check describes only this synthetic benchmark. The test does not measure an industrial cycle budget.

Starting from the deposit root, run the test in the development container.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-study --test multiloop_estimation -- --nocapture
```

## Results from December 20, 2026

The [Rust test](../../back/crates/gazflow-study/tests/multiloop_estimation.rs) recovers signed flows and pressures on the variants of the exact benchmark. The separation of E is rejected. The [model and its closure criterion](../science/model/estimation-d02-mesh.md) explain why the three loops must be controlled simultaneously.

| Method on the perturbed series | Pressures D and E published on 32 | Mean absolute error on the 20 common values (Pa) | Maximum on published pressures (Pa) | Rejected instants |
|---|---:|---:|---:|---|
| Preservation of the previous snapshot | Outside availability notation | 885.158 | Outside notation | Outside notation |
| Robust instantaneous result | 22 | 15.790 | At most 28.929 | 5, 6, 7, 13, 14 |
| Causal window | 26 | 15.249 | At most 28.929 | 7, 13, 14 |

All published pressures are within their nominal range. The window recovers four additional pressures on two time steps. The bias of C is reported, as is the wide interval. Usable injections are exact and known. The truth model shares the estimator's loss law. This result validates the inversion on these topologies and does not measure the adequacy of this law for a real installation.
