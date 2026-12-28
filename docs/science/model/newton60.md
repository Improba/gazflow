# Newton Auto by default in transient mode

The [study constructor](../../../back/crates/gazflow-core/src/transient/study.rs) and `NewtonPolicy::default()` now require `Auto`. The solver selects at each stage whether it can anticipate Jacobian computation. In Rust, to recover the reference path across all stages of a study, set the policy before building the integrator.

```rust
use gazflow_core::transient::{NewtonPolicy, TransientConfig};

let automatic = TransientConfig::new(hydraulic);
let mut reference = automatic.clone();
reference.newton_policy = NewtonPolicy::Reference;
```

Local [studies, HTTP, and streaming](../../../back/crates/gazflow-study/src/transient.rs) use the same constructor. The `gerg_isothermal_table` tuning remains optional and disabled by default. Direct calculations thus remain in reference. The model stamp and the JSON contract do not change. To reproduce a timing measurement, record the solver version, the requested policy, and the study parameters.

## Activation conditions

1. **Configuration.** An internal cache without configuration retains `Reference`. The constructor uses it in the absence of a table, in the presence of composition or energy transport, of a gas described by global quantities, of friction or viscosity overloads, of per-pipe tuning, or of a C12 restart session. Exact relaxation and null, negative, or infinite exchange duration factors also exclude anticipation. Ordinary validity checks apply.
2. **Stage.** The [selector](../../../back/crates/gazflow-core/src/steady/newton/policy.rs) requires TR-BDF2, GERG-2008 tabulated for fixed gas, Colebrook-White, without convection, in isothermal storage or in stage-developed relaxation. The [assembled system](../../../back/crates/gazflow-core/src/assembly/system.rs) must contain at least one cell, exclusively pipe cells, without local gas, with pressure interpolation. The forced branch stations of benchmark D14 satisfy this condition. A preserved regulation law or an Euler restart step eliminates both Auto histories.
3. **Newton Test.** The [credit and interruption rules](newton59.md) remain in force. Without compatible factors, the stage learns cold. A prediction applies only to a full test with direction derived from cache. If derivation fails, the solver retries at the same point using only the residual. A loss of contraction suspends anticipation and invalidates the factors. Armijo search, convergence thresholds, balances, and step control remain common.

## Scope of controls

| Proof | Reference case | Check |
|---|---|---|
| Internal comparison | [Four fixed-gas cells](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs) | Serialized results and number of scalar trials before and after restart. The defect must save trials after learning with each of the two storage laws. |
| Deterministic rollback | [Selection and solver](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs) | Exclusions, regulator preserved, Euler restart, and imposed contraction loss. On the tested overloads, scalar trials must remain identical to the reference even after six passes. |
| Analytical balance and internal comparison | [20 m pipe](../../../back/crates/gazflow-core/tests/transient_newton57.rs) | Inventory and integral of flows at 10⁻⁷ kg, two estimators, step at 40 s. Series identity and separate mass checks at outputs, absent from JSON. |
| Non-regression of studies | [GERG table](../../../back/crates/gazflow-server/tests/offline_transient.rs) and [C12 restart](../../../back/crates/gazflow-study/tests/multi_period_planning.rs) | Explicit selection of the table, compatibility between direct calculation and C12 replay for perfect gas. |
| Internal comparison on public geometry | [D14](../validation/benchmarks/d14-full-networks/paires59.py) | GasLib-135, 29 forced branch stations, built ramp of 0.01%, 86,400 s at two wires. Each law and each estimator has its own reference. |

The identity between the two Newton paths neither bounds pressure error nor phase error. Control D14 pertains to a passive case. It neither measures station regulation performance nor agreement with an instrumented network.

## Comparison as of December 27, 2026

The [uninstrumented report](../validation/benchmarks/d14-full-networks/paires60.json) compiles 168 simulations of the same day, conducted on a shared node with two wires. For each line, the heating pair precedes twenty measured pairs. The defect appears first in the odd pairs. The [archive control](../validation/benchmarks/d14-full-networks/test_paires59.py) retrieves inputs, settings, series fingerprints, terminal states, balances, and counters from the [previous lot](newton59.md). Each pass includes 288 accepted steps without rejection. Duplication resolves 1,728 stages and the embedded version 580. Trajectories may differ between lines.

| Storage | Estimator | Median reference (s) | Median defect (s) | P95 defect (s) | Median variation per pair | Median CPU variation per pair |
|---|---|---:|---:|---:|---:|---:|
| Relaxation | Doubling | 13.900 | 12.062 | 12.251 | −13.30 % | −14.13 % |
| Relaxation | Onboard | 4.587 | 3.980 | 4.092 | −13.27 % | −12.96 % |
| Isothermal | Doubling | 9.674 | 8.218 | 8.353 | −14.77 % | −16.43 % |
| Isothermal | Onboard | 3.207 | 2.725 | 2.844 | −14.81 % | −14.50 % |

Each variation equals `100 × (défaut / référence − 1)` within the same pair. The p95 is the 19th value out of 20 after ascending sorting. The 80 measured pairs favor the defect in simulation duration and CPU time. The order of passage may have an effect on the measured amplitude. During relaxation with the embedded estimator, the median reduction is 11.94% when the defect occurs first and 14.51% when it occurs second. The four configurations maintain the same variation trend in both orders. None of the 168 passes drops below 2 s. The measurements do not guarantee these gains on different hardware or different operating regimes.

## Reproduction of control D14

In the container, starting from `back`, restart the [compilation D14 without instrumentation](newton59.md#reproduction) to obtain the executable `$b`. Use a new directory and the [CPU budget](../../testing/cpu-budget.md).

```bash
D=../docs/science/validation/benchmarks/d14-full-networks
python3 -B -m unittest discover -s "$D" -p test_paires59.py
python3 -B "$D/paires59.py" "$b" /results/d14 --pairs 20 --default
python3 -B "$D/paires59.py" /results/d14 --pairs 20 --default
```

The [benchmark](../../../back/crates/gazflow-io/benches/d14_full_networks.rs) reads `GAZFLOW_D14_NEWTON=reference` for reference. The controller removes this variable from the environment of the second branch. It then checks `proof.newton_default = true` and `requested_newton_policy = auto` at each iteration, including during heating. The journal `paires60.jsonl` and section `policies` of the report preserve these two indicators. The SHA-256 fingerprint of the series is computed after simulation timing. CPU and process durations include the computation of this fingerprint. The two calls control the same sequence and produce report `paires60.json`. For a short identity check, replace `--pairs 20` by `--pairs 1` in both commands. The report retains `performance_qualified: false`.
