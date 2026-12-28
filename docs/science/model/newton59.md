# Adaptive Newton on fixed gas pipes

For this campaign, the library defaulted to `NewtonPolicy::Reference`. See the [current setting and constructor test](newton60.md). The policy [`Predict`](newton58.md) remains available with its initial scope. [`Auto`](../../../back/crates/gazflow-core/src/steady/newton/policy.rs) learns at which stage of the linear search a joint computation of the residual and Jacobian can save a scalar assembly. The choice remains local to the integrator. It must be recorded separately from the model stamp.

```rust
use gazflow_core::transient::{NewtonPolicy, TransientConfig};

let mut reference = TransientConfig::new(hydraulic);
reference.newton_policy = NewtonPolicy::Reference;
let mut adaptive = reference.clone();
adaptive.newton_policy = NewtonPolicy::Auto;
```

## Decision and cost

For each stage, Auto preserves the number of corrections from the last acceptable resolution and an integer score bounded between −2 and 2. The first observed stage initializes the score to zero. A strictly positive score allows prediction of that stage on the next stage of the same type. Only a full trial with a direction derived from cached factors can trigger early differentiation.

| Observation | Score variation |
|---|---:|
| The anticipated Jacobian is used to verify whether the residual and balance criteria have already been met | +1 |
| The anticipated Jacobian arrives before these criteria are satisfied | −2 |
| Without early differentiation, the number of corrections repeats | +1 |
| Without early differentiation, the number of corrections changes | −1 |

This weighting is a cost assumption. An unnecessary anticipation suspends the next one even at maximum score. Wall time participates in no decision. A resolution without correction resets the stage history to zero. Each history is consumed before resolution and is rewritten only upon success.

## Trajectory domain and protection

The two TR-BDF2 stages have separate histories. In isothermal storage, they preserve the same numerical factors as the reference. In stage-by-stage thermal relaxation, their storage slopes may differ and their factors remain distinct. Each new factorization resets the histories before recording the potential stage rank. An explicit integrator reset preserves the policy.

The domain includes only pipe cells, using GERG-2008 tabulated data, fixed gas, Colebrook-White without overloading, without convection, and with a strictly positive finite exchange duration factor. Constricted branches are allowed. Euler, isentropic, exact relaxation, active laws preserved, and composition or energy transport maintain reference. Compatibility tests of factors [remain those of the core](newton58.md#conditions-and-rollback).

The [solver](../../../back/crates/gazflow-core/src/steady/newton.rs) preserves pressure positivity, Armijo line search, iteration limits, residual, balance, and Newton step control. It recomputes the residual only at the same point if the branch fails. In such a case-failure of the direction, rejection of this direction, an accepted trial with a reduced step length, or a residual norm remaining strictly above half of the previous one-Auto is suspended at the end of the solution and the stage rank is erased. Loss of contraction also invalidates factors according to the reference rule. No preventive factor renewal is added.

## Nature of the proofs

* **Internal comparison.** The [solver tests](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs) monitor recurrent, late, and premature ranks, exclusions, restarts, and scalar trial counts. On four cells, a factor built with four times the Jacobian yields a correction close to one-quarter of the usual correction. This reference case forces contraction loss. The control applies to the state, convergence ratio, final Jacobian, and factorizations under the same reference perturbation.
* **Analytical balance and internal comparison.** On the [20 m pipe](../../../back/crates/gazflow-core/tests/transient_newton57.rs), mass is imposed by flow rates at both ends. Control at 10⁻⁷ kg and octet-by-octet comparison of adaptive series cover both estimators, the Euler restart and both exchange durations. [The pressure estimator limit](newton57.md#limit-of-the-two-estimators-on-a-short-pipe) persists even when the series are identical.
* **Comparison on a public network.** The [D14 controller](../validation/benchmarks/d14-full-networks/paires59.py) compares two storage laws and two estimators on GasLib-135. A 0.01% drawdown ramp is constructed and the 29 stations are forced into derivation. Each combination has its own reference. Agreement with the same solver on this day shows no error relative to field data or regulated stations.

## Measurements from December 27, 2026

On [GasLib-135, published scenario](../validation/benchmarks/d14-full-networks/paires59.json), the four series of twenty pairs yield the following results. The imposed pressure is 6 MPa. The 29 stations are in derivation. The 168 simulations, including heating, each cover 86,400 s. Within each pipe, all serial series share the same fingerprint, the same balances, the same steps, and the same controlled counters.

| Storage | Estimation | Median reference (s) | Auto median (s) | Auto p95 (s) | Median variation per pair | Median CPU variation per pair |
|---|---|---:|---:|---:|---:|---:|
| Relaxation | Doubling | 14.555 | 12.749 | 12.965 | −12.79 % | −14.28 % |
| Relaxation | On-board | 4.898 | 4.264 | 4.540 | −12.74 % | −13.07 % |
| Isothermal | Doubling | 10.346 | 8.609 | 8.861 | −16.58 % | −17.49 % |
| Isothermal | On-board | 3.332 | 2.831 | 3.045 | −14.52 % | −14.14 % |

On this shared machine, the 80 measured pairs favor Auto. The two estimators follow distinct trajectories. The results remain valid for this passive fixed-gas network with two computing threads. Neither a 2 s threshold nor a generalization to active stations or to GasLib-4197 with transport is established.

## Reproduction

In the container, since `back`, with the [CPU budget](../../testing/cpu-budget.md), the corpus data and a new results directory, compile without `d14-timings`.

```bash
set -eu
D=../docs/science/validation/benchmarks/d14-full-networks
cargo test --locked --profile validation -j 1 -p gazflow-core --lib -- \
    steady::newton assembly::system::reuse_tests --test-threads=1
cargo test --locked --profile validation -j 1 -p gazflow-core \
    --test transient_newton57 --test transient_reference --test transient_estimator \
    --test transient_thermal_relaxation --test architecture -- --test-threads=1
python3 -B -m unittest discover -s "$D" -p test_paires59.py
cargo build --locked --release -j 1 -p gazflow-io --bench d14_full_networks \
    --features nlp-ipopt --message-format=json > /tmp/d14build59.jsonl
b=$(python3 -B -c 'import json; print(next(o["executable"] for o in map(json.loads, open("/tmp/d14build59.jsonl")) if o.get("executable") and o["target"]["name"] == "d14_full_networks"))')
python3 -B "$D/paires59.py" "$b" /results/d14 --pairs 20
python3 -B "$D/paires59.py" /results/d14 --pairs 20
```

The first call to the controller creates the log `paires59.jsonl` and the balance `paires59.json`. The second re-reads the log. For a short check, use `--pairs 1` in both commands. Each combination starts with a heating pair, then alternates, beginning with Auto. The [benchmark](../../../back/crates/gazflow-io/benches/d14_full_networks.rs) reads `GAZFLOW_D14_NEWTON=auto` or `reference`. With `GAZFLOW_D14_PROOF=1`, it computes the fingerprint of the complete serial series after simulating the run. CPU times, process durations, and resident peaks include this operation. The controller checks inputs, the binary, the selected model and time step, the fingerprint, balances, and available counters at each pass, including heating. For simulation and CPU times, variations are calculated per pair according to `100 × (Auto / Reference − 1)`. The 95th percentile is the rank value `ceil(0,95 × n)` after ascending sorting.

The report retains `performance_qualified: false`. An isolated pair controls reproducibility. A decision on speed calls twenty pairs on a dedicated machine and more diverse solicitations.
