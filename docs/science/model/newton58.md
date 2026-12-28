# S3. Prediction of the last Newton correction

The [Rust kernel](../../../back/crates/gazflow-core/src/transient/mod.rs) provides the prediction without activating `d14-timings`. The reference was the default setting of this lot prior to [Newton Auto](newton60.md). To compare the two runs, start from the same hydraulic configuration and the same initial state, then create an integrator per configuration.

```rust
use gazflow_core::transient::{NewtonPolicy, TransientConfig};

let mut reference = TransientConfig::new(hydraulic);
reference.newton_policy = NewtonPolicy::Reference;
let mut predicted = reference.clone();
predicted.newton_policy = NewtonPolicy::Predict;
```

The choice concerns the order of assemblies. The model, tolerances, time step controller, and serial stamp are common. To reproduce a cost measurement, record the choice in addition to the stamp. The HTTP studies and standard replay use the [current engine setting](newton60.md).

## Conditions and rollback

The [policy](../../../back/crates/gazflow-core/src/steady/newton/policy.rs) applies to TR-BDF2 stages with stage-wise thermal relaxation, finite and strictly positive time exchange factor, GERG-2008 tabulated, fixed gas, Colebrook-White friction without overload and without convection. The conserved equations must exclusively involve pipe cells. A forced bypass station may be contracted. An active conservation law, composition or energy transport, an absent table, Euler and other storage laws remain on the reference.

Each integrator maintains its own history. Trapezoidal and BDF stages, as well as full-step and half-step tests, are separated. An explicit restart clears the history but retains the study policy. A stage without compatible factors uses the reference and may initiate a new prediction after convergence. Compatibility depends on the sparse structure, derivations, model, implicit time ratio (at most 1.5), and pressure and flow rate scaling ratio (at most 1.25). Euler clears the trapezoidal prediction it shares a factor location with.

The [solver](../../../back/crates/gazflow-core/src/steady/newton.rs) stores the number of corrections from the last stage of the same type. At this stage, for a computed direction using cached factors and a search length equal to one, it computes the residual and the Jacobian together. If differentiation fails, it reevaluates the residual alone at the same point. A reduction of the search length corresponds to a scalar calculation. If the prediction is premature, the Jacobian may incur unnecessary work. If it is late, the usual verification has already occurred. The Armijo line search, the residual, balance, and correction criteria, and the Jacobian verification at the accepted point remain in effect. The loss of contraction invalidates the factors according to the same rules.

## Proofs and limits

* **Internal comparison**. The [solver test](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs) interpolates two caches on a 2 km pipe divided into four cells. It compares states, ratios, factorizations, and Jacobians between the two stages, counts scalar trials and prediction forces for stage 1 and maximum stage. Transition from 30 to 60 seconds triggers a new factorization. The test also verifies the integrator restart and model exclusions.
* **Analytical balance and internal comparison**. The [48-second short case](../../../back/crates/gazflow-core/tests/transient_newton57.rs) maintains mass conservation at 10⁻⁷ kg and a step of 40 seconds. It compares serialized series at the byte level for both estimators, against ceilings of 4 and 1 seconds, and with initial exchange times targeted at 40 and 0.4 seconds. Agreement between series does not bound pressure error.
* **Prior measurement on a public network**. The [twenty pairs per estimator](newton57.md#twenty-pairs-per-estimator) on GasLib-135 relate to a ramp of 0.01% and 29 derivations. The median reductions in paired durations were 12.92% in double mode and 13.47% in embedded mode. The site was shared. These values do not characterize active regulation, terrain conditions, or the execution time of the current version. A target of 5 seconds, then 2 seconds, and benefits over other operating regimes remain to be demonstrated.

## Measurements from December 27, 2026

The [new paired benchmark](../validation/benchmarks/d14-full-networks/paires58.json) uses revision `d2e6ba1a` on GasLib-135, two CPU cores, two Rayon threads, a ramp of 0.01%, and 29 derivations. It measures the transient calculation time reported by D14. For each estimator, a heating pair precedes twenty pairs whose order alternates. The instrumented binary is shared between the two options. The node is shared.

| Estimator | Reference, median (s) | Prediction, median (s) | Prediction, p95 (s) | Median variation per pair |
|---|---:|---:|---:|---:|
| Doubling | 12.010 | 10.460 | 10.584 | −13.37 % |
| Onboard | 3.978 | 3.441 | 3.599 | −13.03 % |

For a given estimator, the 42 iterations agree on the fingerprints of the samples and terminal state, the balances, the steps, the stages, the factorizations, the resolutions, and the direct GERG evaluations. The two branches yield 288 steps accepted, with no rejection. The two estimators do not produce the same trajectory. The 40 paired duration differences are favorable for prediction. Only the on-board version remains here below 5s in median and at 95th percentile. No branch reaches 2s in median. The verdict `performance_qualified: false` remains valid, due to the absence of measurements on a dedicated host. Prediction is optional, and activation by default remains to be instructed for other operating modes.

## Reproduction

In the container since `back`, with the [CPU budget](../../testing/cpu-budget.md), run the checks without instrumentation.

```bash
cargo test --locked --profile validation -j 1 -p gazflow-core --lib -- \
    steady::newton assembly::system::reuse_tests --test-threads=1
cargo test --locked --profile validation -j 1 -p gazflow-core \
    --test transient_newton57 --test transient_reference --test transient_estimator \
    --test transient_thermal_relaxation --test architecture -- --test-threads=1
cargo check --locked -j 1 -p gazflow-io --bench d14_full_networks --features nlp-ipopt
```

For the measurements, build with probes, then execute the [paired launcher](../validation/benchmarks/d14-full-networks/paires57.py) with a new results directory. The file `paires57.json` produced by the launcher is published here under the name `paires58.json`.

```bash
cargo build --locked --release -j 1 -p gazflow-io --bench d14_full_networks \
    --features nlp-ipopt,d14-timings --message-format=json > /tmp/d14build.jsonl
b=$(python3 -B -c 'import json; print(next(o["executable"] for o in map(json.loads, open("/tmp/d14build.jsonl")) if o.get("executable") and o["target"]["name"] == "d14_full_networks"))')
mkdir -p /results/d14
python3 -B ../docs/science/validation/benchmarks/d14-full-networks/paires57.py "$b" /results/d14
```

The [benchmark D14](../../../back/crates/gazflow-io/benches/d14_full_networks.rs) reads `GAZFLOW_D14_NEWTON`. The values `reference` and `base` select the reference. Without a variable, the benchmark inherits the constructor, currently equivalent to a demand `auto`. `predict` and the old name `candidate` request the prediction. The field `detail.requested_newton_policy` indicates the demand. To verify the actually anticipated work, follow the [instrumented procedure](newton57.md#reproduction) and the counter `newton_predicted_trial`. The renewal `refresh`, which may modify directions, remains reserved to the compiled benchmark with `d14-timings`. The benchmark rejects any other value.
