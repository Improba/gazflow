# S3. Newton and TR-BDF2 with thermal relaxation

The experiment separates three questions. Does the implicit box use the correct density at each stage? How much Newton work can be avoided at constant accuracy? Does the local norm detect a pressure error if mass integration is correct?

## Density caching

**Local analytical proof.** At 3 MPa, an ideal gas with specific heat capacity 500 J/(kg K) changes from 20 kg/m³ at 300 K to 19.672131 kg/m³ at 305 K. In a pipe of 1 000 m length and diameter 0.8 m, only the temperature of the upstream half-volume is modified. For two mass flow rates of 10 kg/s and a time step of 60 s, the continuity residual is `(π D² L / 8) × (p/(R × 305) − p/(R × 300)) / 60 = −1,37337384 kg/s`. This calculation refers to a Newton iteration before convergence.

At revision `26714570`, if pressures and flow rates retained the same bits, the scalar residual could re-read the two previous densities and return zero in this example. The assembly with derivatives recalculated the densities before certifying convergence. The defect thus pertained to a possible direction and to the linear search. It does not quantify an error in the published solution mass.

The [corrected box](../../../back/crates/gazflow-core/src/transient/pipe.rs) recalculates densities, unless both the previous and current linepacks are isothermal at both ends. The spatial term without convection uses the gas at the mean pressure and remains reusable for identical ports. With convection, the flow `q²/ρ` also enforces density identity. Test `unchanged_ports_do_not_freeze_a_new_storage_law` compares cache and new calculation with and without convection, chains two thermal differences, one isothermal return, and an isentropic path, then verifies the rejection of a deviation outside the domain. The [assembly tests](../../../back/crates/gazflow-core/src/assembly/system/reuse_tests.rs) control the mesh, SI data, reset after failure, and comparison to the last bit on the GERG table.

## Two independent experiments.

This section describes the initial campaign benchmark. The [core availability](newton58.md) precedes the [current setup](newton60.md).

The [solver](../../../back/crates/gazflow-core/src/steady/newton.rs) preserves the corrected reference. Only the [bench D14](../../../back/crates/gazflow-io/benches/d14_full_networks.rs) compiled with `d14-timings` reads `GAZFLOW_D14_NEWTON`. It explicitly selects `TransientConfig::newton_experiment` for each study. The cache reconstruction preserves this selection and erases the history. An unknown value is rejected by the bench. The [variants](../../../back/crates/gazflow-core/src/steady/newton/policy.rs) target TR-BDF2 with relaxation, fixed homogeneous table, only pipe cells, and compatible factors. The bench stations are under forced derivation. Heat and quality transport, active laws, and local gases are excluded.

* `reference` retains the Armijo search with scalar residual and assembles the current Jacobian to confirm convergence.
* `candidate` stores the number of previous resolution updates of the same type of stage. At this stage, if the direction reuses factors and the step is integer, the Armijo test simultaneously computes the Jacobian. In case of derivation failure, the scalar residual is retried at the same point. If the prediction is too late, the usual verification has already occurred. If it is too early, the calculation proceeds with the same criteria. An anticipated Jacobian then becomes more expensive than a scalar residual. Optimization aims at achieving sample identity, balance, and counted factors.
* `refresh` changes the modified Newton algorithm. With unchanged factors, each stage updates its counter `c ← max(0, c + itérations − 2)`. If `c ≥ 8`, the next stage of this type restarts from its initial guess with a new tangent. Refactorization resets the counter to zero. The constants 2 and 8 are experimental cost hypotheses. A change in direction may affect rounding and the trajectory.

The trapezoidal and BDF stage histories are separate when the storage slope depends on duration. Full-step and half-step tests also have their own caches. Incompatible topologies, split controls, models, or scales prevent reuse of factors. Existing folds remain active if the direction fails, if Armijo rejects the step, or if the residual norm does not decrease by at least half. The [Newton test](../../../back/crates/gazflow-core/src/steady/newton/policy/tests.rs) compares the two types of stages, counts scalar trials, checks the Jacobian, the step change from 30 to 60, and the independence of the two counters.

During a restart, the Euler implicit and trapezoidal methods use the same numerical factors location. An Euler step of 30 s and the first stage of a TR-BDF2 step of 100 s have implicit weights close to (30 and 29.29 s), but relaxation is applied over different durations (30 and 58.58 s). If other conditions allow it, Newton can reuse the factors. The test checks that the Euler step erases the experimental history at this location and provides neither prediction nor iteration excess to the trapezoidal method. The first trapezoidal step solved after this restart initializes its own history.

## Limit of the two estimators on a short pipe

The [48 test](../../../back/crates/gazflow-core/tests/transient_newton57.rs) uses a single cell of 20 m in diameter 0.5 m, with algebraic momentum, methane GERG at 288.15 K and an inlet pressure of 6 MPa. Both flow rates are then imposed. The outlet remains at 10 kg/s. The inlet increases linearly from 10 to 10.1 kg/s over 16 s, decreases over 16 s, and then varies from 10 to 9.95 kg/s over 40 s. The first time step after the jump must be an implicit Euler step.

**Analytical mass proof.** The 32 s triangle adds 1.6 kg and removes 0.4 kg in the last 8 seconds. At each time step, the test checks the exact integral, the linepack, and the balance error to within 10⁻⁷ kg. The adaptive norm follows the average volumetric density. The algebraic flow rate is excluded. An exact mass integration can thus coexist with a pressure error linked to the temperature deviation in the linepack.

**Temporal numerical comparison.** Two heat exchange factors target respectively 40 s and 0.4 s for the initial relaxation time at the inlet. The coefficient is then recalculated stage by stage. Maxima occur at the downstream pressure and downstream temperature deviation at 8, 16, 24, 32, 40, and 48 s, without interpolation. Comparisons are made against fine imposed time steps on the same mesh. There is no terrain measurement nor spatial resolution validation. In particular, a single cell does not resolve the propagation of a shock front.

| Targeted initial exchange time | Estimator | Local maximum error before jump, ceiling at 4 s | Pressure deviation at 4 s then at 1 s (Pa) | Temperature deviation at 4 s then at 1 s (mK) |
|---|---|---:|---:|---:|
| 40 s | Doubling | 3.45 × 10⁻¹⁰ | 3.841 then 0.497 | 0.143 then 0.010 |
| 40 s | Onboard | 1.64 × 10⁻⁹ | 12.821 then 0.935 | 0.467 then 0.037 |
| 0.4 s | Doubling | 2.09 × 10⁻¹⁰ | 3.456 then 0.322 | 0.125 then 0.012 |
| 0.4 s | Onboard | 1.02 × 10⁻⁹ | 11.386 then 1.085 | 0.407 then 0.040 |

Differences are measured against the fixed step of 1/32 s. The two fixed steps of 1/16 and 1/32 s differ by at most 0.0271 Pa and 0.000606 mK for 40 s, and by 0.00483 Pa and 0.000206 mK for 0.4 s. At the 4 s cap, each of the four runs accepts 13 steps without rejection, including one Euler restart. Step doubling requires 73 stages and the embedded estimator 33. In all four runs, the pressure difference exceeds 1 Pa at the five observation times before the flow change, despite the very small local norm. The norm is dimensionless. The pressure and temperature maxima in the table also include the sixth observation time, after the restart.

The [analytical counterexample of sharp decay](07-numerics.md#analytical-control-on-a-stiff-decay) remains valid. The raw embedded estimator strongly overestimates this error for `hλ = −100`. Front protection, Euler restart, and default time step doubling remain in place.

## Day D14 on GasLib-135

The [benchmark D14](../validation/benchmarks/d14-full-networks/README.md) retains its public designation, with 29 branch stations, 3,533 cells, and a suction lift increase of 0.01% at noon. The control uses the 135 nodal pressures, the 170 element flow rates, and the total linepack at the 288 common dates. The sample fingerprints also cover the serialized internal states. The resolution and assembly counters include solver work. Nested durations do not add up. The resident peak of the process includes initialization and serialization after simulation.

### Work and fingerprints

The [ten release-mode calculations](../validation/benchmarks/d14-full-networks/newton57.json) run on two threads on a shared node. All reach 86,400 s without rejection, with four numerical factorizations each. At 300 s, they accept 288 steps. Doubling uses 1,728 stages and the embedded solver.
580. The GERG column counts direct evaluations of the equation of state during the transient, excluding table interpolations. Simulation time excludes the initial guess and sample serialization.

| Estimator | Variant | Ceiling (s) | Assemblies | Linear resolutions | GERG | Simulations (s) | Peak resident (Kio) |
|---|---|---:|---:|---:|---:|---:|---:|
| Doubling | `26714570` | 300 | 8 216 | 4 877 | 2 817 | 18.48 | 668 000 |
| Doubling | Corrected reference | 300 | 6 843 | 3 456 | 2 817 | 27.09 | 667 848 |
| Doubling | Prediction | 300 | 5 123 | 3 456 | 2 817 | 24.78 | 668 020 |
| Doubling | Renewal | 300 | 6 843 | 3 456 | 2 817 | 30.49 | 667 816 |
| Onboard | `26714570` | 300 | 2 858 | 1 730 | 1 669 | 6.16 | 667 076 |
| Onboard | Corrected reference | 300 | 2 300 | 1 160 | 1 669 | 8.72 | 667 044 |
| Onboard | Prediction | 300 | 1 726 | 1 160 | 1 669 | 7.42 | 666 988 |
| Onboard | Renewal | 300 | 2 300 | 1 160 | 1 669 | 10.61 | 666 764 |
| Doubling | Corrected reference | 150 | 13 584 | 6 907 | 4 545 | 55.06 | 1 304 480 |
| Doubling | Corrected reference | 75 | 26 240 | 13 711 | 8 001 | 99.95 | 2 577 004 |

**Cache correction.** The fingerprints change for both estimators between `26714570` and the corrected reference. Differences remain below 4.29 × 10⁻⁷ Pa, 2.05 × 10⁻¹⁰ kg/s and 1.26 × 10⁻⁶ kg. With step doubling, the number of assemblies falls but their cumulative time rises from 9.64 to 15.22 s. History processing also rises from 3.36 to 5.18 s and result generation from 1.98 to 3.20 s. CPU time for the full process falls from 31.08 to 28.63 s. These single runs of two versions cannot separate the effects of the correction, instrumentation, machine load and cache state.

**Prediction.** For each estimator, the prediction preserves the fingerprints of the corrected reference, the balances, and the number of resolutions. With doubling, scalar assemblies decrease from 5,111 to 3,387 and derivative assemblies increase from 1,732 to 1,736. The net savings amount to 1,720 assemblies out of 6,843, or 25.1%. With embedded execution, the savings are 574 out of 2,300, or 25.0%.

**Renewal.** Neither of the two runs triggers `newton_refresh`. Counters and outputs remain identical to those of the corrected reference. However, durations increase by 12.6% and 21.6%, respectively. No additional factorization can be attributed to these discrepancies. This day does not allow judging the benefit of an actual renewal.

### Twenty pairs per estimator

The [pairs report](../validation/benchmarks/d14-full-networks/paires57.json) is generated by the `24633380` engine with instrumentation, on the same two reserved cores, during campaign 4197, on two other cores. This second binary includes a built-in rejection check after restart. This path is not triggered here. The sample fingerprints match the previous detailed measurements. The 84 executions, including four warm-ups, preserve the unique fingerprint of their estimator and the same number of linear resolutions.

These twenty pairs per estimator were measured before the correction, excluding Euler iterations from the experimental history. The measured day contains no Euler restart. The times below remain those of `24633380` and do not reflect the cost of a restart. A control pass for each combination on `9293b12c` retrieves the same four sample fingerprints, using binary `9a93c896970d9c9756985017920b0d2c239a32b3d0f795e9e31deac383775714`. These four controls are not added to the twenty pairs. After relocating the parameterization in the benchmark, binary `6333188f4a27c38f7e8419cb4b5a287b6dea784538226f35b94161e99be9e418` retrieves the same four fingerprints and the work counts. Doubled, the number of assemblies decreases from 6,843 to 5,123 for 3,456 linear resolutions. On-board, it decreases from 2,300 to 1,726 for 1,160 resolutions. Choices are now independent between studies of the same process.

| Estimator | Newton | Median (s) | 95th percentile (s) | Median CPU time (s) | Maximum resident peak (Kio) |
|---|---|---:|---:|---:|---:|
| Doubling | Reference | 20.608 | 22.921 | 27.117 | 668 072 |
| Doubling | Prediction | 17.751 | 19.419 | 23.751 | 668 116 |
| Onboard | Reference | 7.252 | 7.858 | 9.054 | 667 184 |
| Onboard | Prediction | 6.232 | 7.084 | 8.225 | 667 180 |

The median change **in the paired ratios** reaches −12.92 % with step doubling and −13.47 % with the embedded estimator. Prediction is faster in 19 and 18 pairs out of 20, respectively. The 95th percentile of the changes reaches −4.23 % and +10.67 %, respectively. Dividing the two medians in the table does not yield these figures. Cumulative CPU time differs from elapsed wall time. None of these profiles achieves a median of 5 s or 2 s. The conclusions apply only to the workload and network tested. Repeat the test on a dedicated machine before recommending prediction.

### Sensitivity to time step

These absolute maxima compare corrected references against 288 common dates, without interpolation. One milligram per second equals 10⁻⁶ kg/s.

| Two compared trajectories | Pressure (mPa) | Flow rate (mg/s) | Total inventory (g) |
|---|---:|---:|---:|
| Doubling at 300 and 150 s | 0.595 | 0.610 | 0.174 |
| Doubling at 150 and 75 s | 0.233 | 0.319 | 0.048 |
| Doubling at 300 and 75 s | 0.735 | 0.629 | 0.222 |
| On-board at 300 s and doubling at 75 s | 2.996 | 1.685 | 0.920 |

The maximum pressure shifts from `sink_4` at 43,500 s to `sink_36` at 43,800 s for the first refinement and the second. The maximum inventory appears at noon in all four comparisons. The absolute balance defect at end-of-day reaches 0.0241 g at 75 s, a value distinct from the inventory discrepancies between simulations. These tests show a successive reduction in discrepancies under a weak load. They neither establish an asymptotic order nor provide an error relative to the field. Doubling and the Newton reference policy were the default choices during this campaign.

The [SIMD reference case](../validation/benchmarks/b13-simd/README.md) isolates Euler continuity, with data already arranged in columns. It excludes, in particular, the preparation of storage laws, interpolations, and derivatives. Its result therefore does not directly apply to the above assemblies. No GPU kernel has been evaluated. The [shared campaign prefix](../validation/planning/c12-135.md) assumes a common starting point and history, both of which are absent from the comparison between two estimators.

### Reproduction

Starting from `back` in the benchmark container, with the [shared CPU budget](../../testing/cpu-budget.md), the read-only corpus and `/results` editable, build the benchmark in each tree with `cargo build --locked --release -j 1 -p gazflow-io --bench d14_full_networks --features nlp-ipopt,d14-timings --message-format=json`. Copy the file `executable` from target `d14_full_networks` to `/results/base` for `26714570` and to `/results/corrected` for the studied version. Then launch in the second tree, without any other option `GAZFLOW_D14_*` defined, the following commands.

```bash
set -eu
D=../docs/science/validation/benchmarks/d14-full-networks
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
export GAZFLOW_D14_DATASET=GasLib-135 GAZFLOW_D14_STUDY=transient GAZFLOW_D14_WORKERS=2
export GAZFLOW_D14_SCENARIO=published GAZFLOW_D14_PIPE_STORAGE=thermal_relaxation
export GAZFLOW_D14_ADAPTIVE=1 GAZFLOW_D14_MAX_STEP=300
for arm in base reference candidate refresh
do
    binary=/results/corrected
    if [ "$arm" = base ]; then binary=/results/base; fi
    export GAZFLOW_D14_NEWTON="$arm"
    for estimator in step_doubling embedded
    do
        export GAZFLOW_D14_ESTIMATOR="$estimator"
        python3 -B "$D/mesure57.py" "/results/$arm-$estimator" "$binary"
    done
done
export GAZFLOW_D14_NEWTON=reference GAZFLOW_D14_ESTIMATOR=step_doubling
for h in 150 75
do
    export GAZFLOW_D14_MAX_STEP="$h"
    python3 -B "$D/mesure57.py" "/results/reference-$h-step_doubling" /results/corrected
done
python3 -B -m unittest discover -s "$D" -p test_newton57.py
python3 -B "$D/newton57.py" /results > /results/newton57.json
python3 -B "$D/paires57.py" /results/corrected /results
unset GAZFLOW_D14_NEWTON
cargo test --locked --profile validation -j 1 -p gazflow-core --lib -- \
    steady::newton transient::pipe assembly::system::reuse_tests transient::step_control::tests --test-threads=1
cargo test --locked --profile validation -j 1 -p gazflow-core \
    --test transient_newton57 --test transient_reference --test transient_estimator \
    --test transient_thermal_relaxation -- --test-threads=1 --nocapture
```

The [launcher](../validation/benchmarks/d14-full-networks/mesure57.py) uses a separate process per invocation. The [control](../validation/benchmarks/d14-full-networks/newton57.py) checks the fingerprints of raw files, end-of-day, inputs, steps, resources, and maxima. Trajectory files remain outside the repository.

The [benchmark by pairs](../validation/benchmarks/d14-full-networks/paires57.py) uses the same binary with and without prediction, without trajectory export. For each estimator, it first runs a warm-up of the reference and prediction, then twenty pairs alternating in order. The first measured pass uses the prediction. It checks at each execution the fingerprints of complete samples, diagnostics, and counters. The CPU time and peak resident memory are those of each child process under Linux. For each metric, the 95th percentile is the 19th value after sorting among twenty. The pair-wise variation is `100 × (candidat / référence − 1)`. Relaunching `python3 -B "$D/paires57.py" /results` without binary recalculates the balance `paires57.json` from the journal `paires57.jsonl`. For a new measurement, provide a directory where this journal does not exist.

A decision on flow velocity requires heating, twenty alternating pairs on a dedicated station, the median, the 95th percentile, and memory. The targets of 5 s and then 2 s remain to be qualified.
