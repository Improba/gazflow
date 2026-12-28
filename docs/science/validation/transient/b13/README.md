# B13. TR-BDF2 time-step comparison

**Note from 25 December 2026.** The transient calculations in this report used isothermal pipe storage, the default at the time. The default is now [thermal relaxation](../../../model/02-pipe.md#thermal-relaxation-storage). The report has not been recomputed and the difference has not been measured. `pipe_storage: isothermal` restores the storage law used for the published calculation.

The [27 December replay](#switching-replay-on-27-december-2026) covers both storage laws on C4.
The earlier tests and their rejections are preserved below.

The [four-ramp campaign](pointes/campagne/README.md) applies the hourly checks below at a cap of 1 800 s and repeats the quiet case at 300 s. The [minimum checks](pointes/minima.md) separately measure the difference due to sampling.

The [extension to three demand peaks](pointes/README.md) distinguishes accuracy at shared
hourly timestamps, extrema between readings and rejection at the noon
slope change. The original protocol remains unchanged.
The [10% refinement study](pointes/raffinement.md) isolates sensitivity to time steps,
comparison times and mesh.

## Protocol set before calculation

Each case has four independent trajectories on the same mesh. Adaptive
step doubling remains the default. The second trajectory changes only
the estimator, using the raw embedded pair. The other two impose the
time step without estimation at two refinement levels. There is no
interpolation. Output times are schedule nodes, including the end time.
The initial state is shared and excluded from maxima.

| Case | Times (s) | Maximum adaptive step (s) | Fixed steps (s) | Absolute pressure (Pa) | Flow (kg/s) | Linepack (kg) | Cumulative balance (kg) |
|---|---|---:|---|---:|---:|---:|---:|
| Tube | 10, 20, …, 120 | 5 | 0.125 then 0.0625 | 50 | 0.05 | 0.1 | 0.000001 |
| D14, GasLib-135 | 3 600, 7 200, …, 86 400 | 300 | 150 then 75 | 100 | 0.01 | 10 | 0.001 |

These experimental limits are proposed for numerical comparison.
They give no guarantee of model accuracy. On the tube, 50 Pa represents
0.5 mbar and 0.05 kg/s is one fortieth of the initial flow. On D14
the thresholds use a resolution of 1 mbar and 10 g/s. Linepack thresholds
are distinct from the conservation residual. They compare two inventories
at equal times, while the balance checks each study independently.

1. Require both references to finish without reducing the step. For each
   quantity, the maximum absolute difference between the two must stay
   within **one quarter** of its threshold. Otherwise refinement is insufficient.
2. Assess doubling and the embedded method separately against the finer
   reference. Require all three thresholds at every point and timestamp.
   Publish the direct difference between estimators too. This alone cannot
   validate either method.
3. Check absolute cumulative balance at its maximum over all tube steps
   and at the final time for D14. Report any interruption. A partial run
   never counts as a completed day or test.
4. The maximum normalized estimate over accepted tube steps describes
   local control. A value below one bounds neither trajectory differences
   nor spatial error. The existing D14 dump omits this estimate.

The horizontal tube is 500 m long and 0.8 m in diameter, with 50 cells.
It contains ideal gas at 300 K with specific gas constant 500 J/(kg K)
and constant friction factor 0.02. Upstream pressure is 3 MPa.
Downstream withdrawal rises linearly from 2 to 4 kg/s between 0 and
30 s, then falls to −2 kg/s at 90 s and remains there until 120 s.
Check reversal upstream as well, where flow is free. Compare all
51 pipe points, including endpoints. Retain the StepControl adaptive
tolerances, including the absolute flow floor of 0.000001 kg/s.
The requested minimum time step is 0.05 s, subject to the physical
floor of each test.

D14 retains the quiet day, published nomination, 29 stations in forced
bypass, 3 533 cells and detailed outputs at every step. Compare the 135
nodal pressures and 170 element flows available in the dump. The requested
minimum step remains 60 s. Hourly output misses extrema between hours.

These two cases do not qualify switching in C1, C4 and C5, active B14
maneuvers, restart after a discontinuity or the 582 and 4 197 networks.
Keep the default setting regardless of this benchmark’s outcome.

## Reproduction in the container

Follow the [D14 CPU and corpus procedure](../../benchmarks/d14-full-networks/README.md).
Record host resources in `/results/host.json` before imposing the cap.
Verify that parent quotas are visible and no other work consumes the
shared budget. From `back` in the resource-limited Linux container,
with a writable `/results` directory and read-only D14 corpus, run
each command separately. Run no tests in parallel. The small benchmark
needs only the gazflow-core dependencies.

```sh
E=../docs/science/validation/transient/b13
export RAYON_NUM_THREADS=1 OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1
python3 -B -m unittest discover -s "$E"
cargo build --locked --release -j 1 -p gazflow-core --example b13_estimators
target/release/examples/b13_estimators > /results/tube.json
python3 -B "$E/audit.py" tube /results/tube.json
```

The tube forces Rayon to one thread and retains the partial trajectory
and diagnostics if the solver interrupts a run. Raw producer JSON is
not a verdict. A tube error does not remove the need to time D14 separately.
Build the D14 benchmark or reuse its previously identified executable.
Set `D14_BINARY` to the exact path reported by Cargo.

```sh
cargo bench --locked -j 1 -p gazflow-io --features nlp-ipopt,d14-timings --bench d14_full_networks --no-run
python3 -B "$E/run_d14.py" "$D14_BINARY" /results/estimate --host /results/host.json
python3 -B "$E/audit.py" d14 /results/estimate
```

The D14 launcher creates a new directory and forces one thread.
It checks resources and the binary before and after each run. The four
raw outputs, their dumps and metadata support audit replay. Exceeding
the 2 s budget still counts as a complete run. An interruption stops
the launcher and leaves diagnostics on disk.

The reduction script returns 0 if both adaptive trajectories pass the
checks and 1 for a discrepancy or interruption. Inconsistent data raise
an exception without a verdict. Timings are observations from one run
per variant in the order shown. They include the lightweight tube observer
and exclude writing dumps. D14 process time additionally includes
initialization, checks and output. For any performance ranking, repeat
the alternating measurements from the B13 protocol. Store dumps outside
the repository and comply with the corpus terms.

## Additional regression checks

These separate checks replay the existing laws and thresholds. They do
not compare two adaptive trajectories between output times.

```sh
cargo test --release --locked -j 1 --no-fail-fast -p gazflow-core \
  --test transient_station --test transient_mode_hysteresis --test transient_restart \
  -- b13_estimators --ignored --nocapture --test-threads=1
cargo run --release --locked -j 1 -p gazflow-core --example b14_active_maneuvers \
  -- b13-estimators > /results/active.jsonl
python3 -B "$E/switches.py" /results/active.jsonl
```

- C4, on the electric station, requires the sequence of active equations,
  pressure, flow and power at the 7 200 and 14 400 s plateaus. C5, on the
  regulator, checks both switches and Euler restart after slope changes.
  The four-rejection cap applies to each adaptive reference case, at
  250 m for C4 and 500 m for C5.
- The restart test repeats closures at 60 and 120 cells. It retains a
  deliberately permissive relative tolerance of 10 to isolate restart,
  jump amplitude, front overshoot, total variation and the return to
  TR-BDF2. It does not validate normal time tolerances.
- The `b13-estimators` option of the B14 example enables adaptation on the
  [compression train](../b14/manoeuvres.md) at 125 m with a 4 s cap. The power, fuel, balance
  and delayed action oracles remain those of B14. The crossing bracket
  and tolerance are reported separately from coverage. The same example
  repeats the C5 schedule from C1 on two meshes of the [study domain](../b14/regularite.md),
  at 500 and 200 m. An interruption at 500 m has already occurred in this
  family. Exit code 1 from `switches.py` indicates incomplete coverage
  even if both estimators stop for the same reason. Missing values are
  never extrapolated. A completed calculation must also satisfy the C1
  values at both plateaus.

## First result for the 50-cell tube

Adaptive doubling stops at **68.488638336 s** after 346 accepted steps.
At that point requested flow approaches zero, expected at 70 s.
The embedded method stops at **0.124934760 s** after its only accepted
step. For both, the smallest admissible step at rejection is 0.088154703 s.
Normalized local errors at rejection reach 1.245840 and 2.716820,
respectively. The requested step can no longer decrease enough to satisfy
both the error tolerance and the inverse Courant floor for the stages.
Neither test covers the prescribed reversal at 70 s.

The fixed-step references reach 120 s and upstream reversal in 960
and 1 920 steps, with no rejection. Maximum cumulative residuals are
4.42 × 10⁻¹⁰ and 7.45 × 10⁻¹⁰ kg. However, the comparison between
these references fails to meet all the specified thresholds.

| Absolute reference difference | Maximum | Time | Refinement limit | Verdict |
|---|---:|---:|---:|---|
| Pressure at point 13 | 26.500 Pa | 110 s | 12.5 Pa | Exceeded |
| Inlet flow | 0.050726 kg/s | 120 s | 0.0125 kg/s | Exceeded |
| Linepack | 0.011803 kg | 110 s | 0.025 kg | Met |

This reference is inadequate. The partial runs cannot support comparing
the accuracy or full-horizon times of the two estimators. The case is
retained as a failure.

- Result SHA-256 `c4cae5fd757c1540a96dbde953f985d5e6ab8222079b5a3a7a83bb49ceb00995`
- [50-cell report](tube-audit.json) SHA-256 `8d1c37c8120fd948c19f67ae0c37ffa5ebcd5eb8e38d306c19605b6d861aa289`

## Second tube protocol at 200 cells

For this ideal gas without convection, the stage floor is
`Δx / (2 √150000)`. A cell length of 2.5 m instead of 10 m lowers this
floor from 0.012909944 to 0.003227486 s. The minimum adaptive step for
doubling, common to both controllers in this study, thus drops from
about 0.088155 s to 0.022039 s. The requested minimum is divided by four
to 0.0125 s so the configuration bound does not supersede the physical
constraint. Both reference steps are also divided by four, to 0.03125
and 0.015625 s. The second remains above the TR-BDF2 floor without
doubling, close to 0.01102 s.

The second test uses the same tube, disturbance and adaptive cap of 5 s.
The output grid, tolerances, balance check and all criteria in the
original table remain unchanged. The spatial check now covers 201 points.
Mesh changes may also affect stiffness and numerical dissipation.
Success would neither establish spatial convergence nor supersede
the first test.

```sh
cargo run --locked --release -j 1 -p gazflow-core --example b13_estimators_refined > /results/tube-refined.json
python3 -B "$E/audit.py" tube-refined /results/tube-refined.json > /results/tube-refined-audit.json
```

## Result at 200 cells and decision

**Refinement lets step doubling finish the test. The embedded method
stops at 30 s.** The fixed step of 0.03125 s covers 120 s in 3 840 steps,
and the 0.015625 s step in 7 680 steps. Both finish without rejection.
Maximum cumulative balance residuals are 9.44 × 10⁻¹⁰ kg and 2.41 × 10⁻⁹ kg,
respectively. The refinement check now meets all three limits set before
the test.

| Quantity | Maximum difference between references | Refinement limit | Maximum doubling difference from finer reference | Trajectory threshold |
|---|---:|---:|---:|---:|
| Outlet pressure | 9.237 Pa at 100 s | 12.5 Pa | 22.004 Pa at 90 s | 50 Pa |
| Inlet flow | 0.007431 kg/s at 60 s | 0.0125 kg/s | 0.037214 kg/s at 120 s | 0.05 kg/s |
| Linepack | 0.000883 kg at 110 s | 0.025 kg | 0.009763 kg at 110 s | 0.1 kg |

Doubling reaches 120 s with 718 accepted steps, 130 rejections and 5 088
implicit stages. Free inlet flow changes from +0.868867 kg/s at 60 s to
−0.150918 kg/s at 70 s. This sign change establishes reversal without
locating the zero crossing more precisely. The maximum cumulative balance
residual is 2.89 × 10⁻⁹ kg, below the 10⁻⁶ kg limit. The maximum local
estimator value on accepted steps is 0.999467. The three trajectory
differences in the table are measured separately at the twelve shared
timestamps.

The embedded method accepts 176 steps up to peak withdrawal at 30 s.
When attempting to restart after the slope change, the normalized error
reaches 1.919754 at the smallest admissible step, 0.022038676 s.
The floor for each stage is still 0.003227486 s. This stop precedes
reversal and precludes comparing trajectories and runtimes over the full
horizon. In both reports, `balance_ok: false` for an interrupted trajectory
indicates that the balance over 120 s cannot be validated. The flag alone
does not indicate a numerical violation in the completed portion.

**The comparative test still fails.** Doubling meets the thresholds on
this mesh and profile. Increasing the mesh to 200 cells did not qualify
the embedded estimator. These tests justify neither a change of default
nor a general claim of faster execution.

- Result SHA-256 `19892eeb4dc24094a5e344aad302b33c714730372d0c17e7a377b2b2261f6d07`
- [200-cell report](tube-refined-audit.json) SHA-256 `9bfca3970a9b59632aff78699ce984999c511be5f7b26ec94c5e0b940852f46b`

Only the JSON summaries of the two audits are retained here. Both were
reproduced byte for byte from the original raw outputs. The hashes identify
these specific runs. Runtimes appear in the files and may change on replay.

## Switching replay on 27 December 2026

The [controller](../../../model/07-numerics.md#schedule-and-time-step-control)
uses the end time of the rejected trial to propose subsequent Euler steps.
At each step it solves the equations, checks the regime again and estimates
error if the regime remains unchanged. The first rejection still counts,
as does any subsequent rejected trial. On C4, each avoided repeated
prediction saves a two-stage TR-BDF2 solve. Checking the corresponding
Euler step costs one additional factorization. The two steps that actually
cross the limit still have no estimate.

The comparison uses the controller from `5c3f9fee` with identical C4 inputs.
The cap remains four rejections, with zero forced step reductions. Maximum
error is the normalized maximum over published estimates only. Balance is
the maximum absolute cumulative residual over all accepted steps.

| Storage | Estimator | Rejections before / after | Stages before / after | Accepted steps | Estimated steps before / after | Maximum error | Balance (kg) |
|---|---|---:|---:|---:|---:|---:|---:|
| Isothermal | Step doubling | 4 / 4 | 673 / 673 | 197 | 195 / 195 | 0.835080 | 1.834 × 10⁻⁶ |
| Isothermal | Embedded | 6 / 4 | 355 / 351 | 208 | 204 / 206 | 0.830303 | 1.227 × 10⁻⁶ |
| Relaxation | Step doubling | 8 / 3 | 687 / 677 | 192 | 185 / 190 | 0.733949 | 1.508 × 10⁻⁶ |
| Relaxation | Embedded | 4 / 4 | 348 / 348 | 201 | 199 / 199 | 0.675421 | 7.927 × 10⁻⁷ |

The [station test](../../../../../back/crates/gazflow-core/tests/transient_station.rs)
checks both plateaus and the sequence of active equations. At each step
it checks linepack using half volumes, equal flow rates at the electric
station, zero fuel and mechanical and electrical power to within 1 W using
the pressure ratio and adiabatic efficiency. For Euler steps it also checks
exchanged mass from the two boundary flows. The regular relaxation test
now also requires at most four rejections. The C5 regulator at 500 m
finishes in 154 steps per estimator, with two rejections and 558 stages
for doubling and three rejections and 264 stages for embedded estimation.

The intervals for both equation changes and the accepted step counts are
unchanged on C4. The test records the last state under the old equation
and the first state under the new one separately, first on the outward
switch and then on return. Each detection clears the stored deadline.
Intervals can still span 150 s. Meeting the rejection budget does not
qualify the timing.

| Storage | Estimator | Switch to pressure limit (s) | Return to setpoint (s) |
|---|---|---:|---:|
| Isothermal | Step doubling | 2 155.004 to 2 305.004 | 8 496.280 to 8 646.280 |
| Isothermal | Embedded | 2 262.456 to 2 299.956 | 8 541.840 to 8 691.840 |
| Relaxation | Step doubling | 2 222.417 to 2 297.417 | 8 629.307 to 8 638.682 |
| Relaxation | Embedded | 2 203.519 to 2 353.519 | 8 538.121 to 8 688.121 |

### Trajectories near switches

The diagnostic reuses the two [B03](../b03-c4-station-restart.md) windows,
from 2 180 to 2 350 s and from 8 500 to 8 790 s. It compares maximum
absolute differences in discharge pressure, suction flow, pipe linepack
and shaft power. Detection times come from the first accepted solution
under the new equation. Delay is the difference in these times between
two runs, without regime interpolation.

Three references per storage law cover both windows up to 8 800 s.
The stated step is the imposed cap. Mode restarts may shorten it even
without reduction due to Newton failure. Spatial comparison refines
125 to 62.5 m at a 1 s cap. Temporal comparison refines 1 to 0.5 s at
62.5 m. The check varies one setting at a time. Inverse Courant floors
depend on the mesh, so accepted timestamps may change with spatial
resolution. Each row uses the coarser run’s timestamps and linearly
interpolates continuous quantities from the finer run at those times.

| Storage | Refinement | Pressure (Pa) | Flow (kg/s) | Linepack (kg) | Shaft power (W) |
|---|---|---:|---:|---:|---:|
| Isothermal | Space | 0.1154 | 0.000121 | 0.00403 | 9.73 |
| Isothermal | Time | 0.0174 | 0.000280 | 0.00218 | 22.60 |
| Isothermal | Both | 0.1270 | 0.000283 | 0.00396 | 22.83 |
| Relaxation | Space | 0.1137 | 0.000013 | 0.00401 | 1.08 |
| Relaxation | Time | 0.1888 | 0.000242 | 0.00204 | 19.50 |
| Relaxation | Both | 0.1557 | 0.000244 | 0.00413 | 19.70 |

With isothermal storage, both runs capped at 1 s detect switches at
2 295.5 and 8 631 s. The 0.5 s reference detects them at 2 295.388 and
8 631 s. With relaxation, both 1 s runs give 2 295.5 and 8 631.5 s,
and the 0.5 s run gives 2 295.375 and 8 631.25 s.

The four adaptive studies at 250 m reach 14 400 s. For each quantity,
the first number below uses adaptive timestamps with interpolation
of the 62.5 m, 0.5 s reference. The second uses reference timestamps
with interpolation of the adaptive outputs. This second measure includes
the effect of output between solutions sometimes 150 s apart. It reveals
a loss of resolution that may go unnoticed at adaptive timestamps alone.

| Storage | Estimator | Outward / return delays (s) | Pressure (Pa) | Flow (kg/s) | Linepack (kg) | Shaft power (kW) |
|---|---|---:|---:|---:|---:|---:|
| Isothermal | Step doubling | 9.62 / 15.28 | 665 / 916 | 0.1892 / 0.1855 | 5.430 / 5.692 | 15.251 / 14.951 |
| Isothermal | Embedded | 4.57 / 60.84 | 1 581 / 2 491 | 0.0975 / 0.2389 | 13.401 / 16.756 | 7.860 / 23.785 |
| Relaxation | Step doubling | 2.04 / 7.43 | 43 / 184 | 0.0506 / 0.0498 | 0.939 / 1.405 | 4.079 / 4.018 |
| Relaxation | Embedded | 58.14 / 56.87 | 1 514 / 3 247 | 0.000082 / 0.3210 | 13.044 / 20.074 | 2.835 / 31.954 |

With relaxation and the embedded estimator, the first switch to the limit
is detected at 2 353.519 s, after the first window ends. The only adaptive
point in that window is at 2 203.519 s. The flow difference of
0.000082 kg/s at adaptive timestamps thus masks part of the transition.
The 150 s step width remains a resolution limit.

The evidence rests on a constructed case, analytically calculated
equilibria and refinement using the same solver. Differences near regime
changes persist for both storage laws. Meeting the rejection budget and
local threshold for estimated steps is insufficient to qualify instantaneous
margins or physical delay on an instrumented network.

Reproduce from `back` in the resource-limited validation container.

```sh
cargo test --locked --offline --profile validation -p gazflow-core \
  --test transient_station --test transient_mode_hysteresis \
  -- b13_estimators --ignored --nocapture --test-threads=1
cargo test --locked --offline --profile validation -p gazflow-core \
  --test transient_station -- c4_measures_the_trajectory --ignored --nocapture --test-threads=1
```

## Switching checks on 26 December 2026

The [closure reference case](../../../model/ruptures57.md) reproduces rejection of the raw embedded
method and checks the new step-doubling verification after restart.
Both adaptive meshes meet the shape and accepted-step cost criteria.
The 17 December result below still refers to the previous controller.

For C4, the [optional test](../../../../../back/crates/gazflow-core/tests/transient_station.rs)
runs all four combinations before issuing a verdict. With the same
historical limit of four rejections and no forced reduction, the rejection
counts are as follows.

| Storage | Step doubling | Embedded |
|---|---:|---:|
| Isothermal | 4 | 6 |
| Thermal relaxation | 8 | 4 |

The `b13_estimators_c4_station` regression check then failed for two
combinations. Passing the pressure, flow and power checks was insufficient
to meet the rejection budget. The regular test for default storage still
had its own criterion of eight rejections at that point.

The [trial log](../c05/relaxation57/README.md#separate-diagnosis-of-the-first-step-and-c4-rejections)
for engine `9293b12c` separates rejections due to equation changes from
those due to local error. Counts cover the full C4 trajectory without
combining trials targeting the same switch.

| Storage | Estimation | Equation changes detected during trials | Local error > 1 | Total |
|---|---|---:|---:|---:|
| Isothermal | Step doubling | 2 | 2 | 4 |
| Isothermal | Embedded | 4 | 2 | 6 |
| Relaxation | Step doubling | 7 | 1 | 8 |
| Relaxation | Embedded | 2 | 2 | 4 |

With relaxation and doubling, a 300 s trial starting at 8 348.057 s
predicts the return to the setpoint. Euler restarts of 150, 75, 37.5 and
18.75 s remain on the initial side. After each one, TR-BDF2 detects
a change again on its next trial. The 9.375 s restart finally crosses
the threshold. This produces five rejections for the transition alone.
With the isothermal embedded method, the first switch produces three
such rejections. In both cases the error-based rejections came from
doubling, also used to restart the embedded method. These figures do
not justify removing intermediate trials. Keeping a crossing bound would
require revalidating it after every state change, with checks on delay
and stage cost.

## Switching results as of 17 December 2026

In a sequential release run, the C5 regulator takes 151 steps, four
rejections and 538 stages with doubling. In embedded mode it takes
170 steps, five rejections and 298 stages. On station C4, the number
of rejections rises from four to six. Both four-rejection criteria are
therefore exceeded. For Euler restart, doubling covers all five reference
configurations. With the embedded estimator the first trial stops without
a series after the test’s 64 choices of horizon. This check cannot identify
a single cause for the stop or support a verdict on the remaining four
configurations.

The three long tests marked `ignored` report these differences as failures.
The lower stage count on C5 does not justify changing the reference setting.

### Additional profiles on the same day

The `switches.py` reader gives a negative overall verdict. On the active
network with a 125 m mesh and initial step of 4 s, both methods accept
six steps and stop at 24 s. Their normalized errors at the smallest
admissible step are 3.97 and 38.89 respectively for a threshold of 1.
The inverse CFL constraint prevents further refinement. On C1 at 500 m
both methods fail at the Euler restart at time zero with an error of 1.46.

On C1 at 200 m both methods reach 14 400 s with two regime changes.
Doubling accepts 401 steps and rejects three. The embedded method accepts
407 and rejects seven. Mass balance differences are 2.82 and 4.46 mg,
respectively. The intervals locating the switches overlap between the
two runs. This overlap cannot establish absolute timing error against
a measurement.

## Quiet day on GasLib-135, 20 December 2026

The 300 s cap remains the reference case. A supplementary test raises
the adaptive maximum to 3 600 s on a slowly varying day. All boundaries
are sampled on the same hourly schedule and the benchmark outputs every
accepted state. The reader compares only the 24 shared hourly timestamps.
The fixed-step references at 150 and 75 s are identical across campaigns
and meet the quarter-threshold criteria.

### Control runs with `fe2a512`

| Maximum step (s) | Estimator | Steps | Stages | Simulation (s) | Difference (Pa) | Difference (kg/s) | Linepack difference (kg) |
|---:|---|---:|---:|---:|---:|---:|---:|
| 300 | Step doubling | 288 | 1728 | 17.894 | 0.000289 | 0.0000000696 | 0.0002008 |
| 300 | Embedded | 288 | 580 | 6.107 | 0.001455 | 0.0000001008 | 0.0010303 |
| 3600 | Step doubling | 24 | 144 | 1.471 | 0.061526 | 0.0000025152 | 0.0402524 |
| 3600 | Embedded | 24 | 52 | 0.565 | 0.319122 | 0.0000142311 | 0.1513949 |

No steps were rejected. Differences are maxima against the 75 s step.
Balances at 24 h meet the 1 g threshold. The check uses one thread and
one run per estimator and cap. The
[direct engine comparison at 300 s](../../benchmarks/d14-full-networks/README.md#direct-comparison-on-gaslib-135-20-december-2026)
uses two threads and twenty pairs.

### Repeated runs with the 3 600 s cap and `fe2a512`

All runs use the same release binary, one Rayon thread and two shared
CPUs without pinning on a Core Ultra 7 155H. One warmup pair is excluded.
Subsequent pairs alternate between doubling followed by the embedded
estimator and the reverse order. The 95th percentile is the nineteenth
of twenty sorted values. All exported trajectories are identical to the
first run of their own method.

| Estimator | Timed operation | Median (s) | 95th percentile (s) | Maximum (s) | Under 2 s |
|---|---|---:|---:|---:|---:|
| Step doubling | simulation | 1.492 | 1.547 | 1.585 | 20/20 |
| Step doubling | full process | 1.637 | 1.693 | 1.732 | 20/20 |
| Embedded | simulation | 0.547 | 0.588 | 0.589 | 20/20 |
| Embedded | full process | 0.693 | 0.729 | 0.745 | 20/20 |

The full process includes generating output and writing the sample file.
The [condensed record](../../benchmarks/d14-full-networks/mesures-fe2a512.json) supports recomputing these statistics without
the solver. Shared-workstation measurements remain exploratory and the
300 s D14 protocol remains over budget. The embedded estimator still
fails the tube and switching tests. The hourly schedule can mask extrema
between outputs. Step doubling remains the reference setting.

### Historical results on 20 December 2026 before the final rerun

With the prepared-table binary, the first control run gave 23.131 s
for doubling and 8.352 s for the embedded method at the 300 s cap,
then 1.989 s and 0.663 s at the hourly cap. Counters and differences
from the 75 s step match those of the final rerun. The twenty pairs
at the hourly cap gave the following values.

| Estimator | Timed operation | Median (s) | 95th percentile (s) | Maximum (s) | Under 2 s |
|---|---|---:|---:|---:|---:|
| Step doubling | simulation | 1.781 | 1.820 | 1.875 | 20/20 |
| Step doubling | full process | 1.935 | 1.979 | 2.019 | 19/20 |
| Embedded | simulation | 0.653 | 0.684 | 0.700 | 20/20 |
| Embedded | full process | 0.806 | 0.855 | 0.869 | 20/20 |

### Replay on a shared workstation

On the host, generate the file with `measure_d14.py host --shared`
following the [D14 procedure](../../benchmarks/d14-full-networks/README.md).
In the container specified there, use two shared CPUs and preserve the
launcher’s quota environment and Rayon setting. Each computation subprocess
switches to one thread. From `back`, use the same binary for every
experiment. The results directory must be new and outside the repository.

```sh
E=../docs/science/validation/transient/b13
for n in 300 3600
do
  python3 -B "$E/run_d14.py" "$D14_BINARY" /results/step$n --host /results/host.json --adaptive-max "$n"
  python3 -B "$E/audit.py" d14 /results/step$n --adaptive-max "$n"
done
python3 -B "$E/repeat_hourly.py" /results/step3600 /results/paired.jsonl --binary "$D14_BINARY"
python3 -B "$E/repeat_hourly.py" /results/step3600 /results/paired.jsonl
```

The last command checks the log and recomputes the statistics without
running the solver. A truncated log, changed hash or incompatible cap
leads to rejection.
