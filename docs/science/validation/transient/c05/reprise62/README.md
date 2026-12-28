# Restart at 23 h for the GasLib-4197 linepack controller

The [linepack controller from work package 60](../pilotage60/README.md#end-of-day-pressure-at-uniform-classes) adjusts the pressure at `source_11` at 24 h. The benchmark reuses hot nomination 1590, thermal relaxation storage, uniform composition bins of width 0.001 and a maximum of 8,192 parcels per pipe. The aim is to reproduce the eight archived trajectories while reducing the work needed for the controller's two corrections.

## What observations can be reused?

The reference run at 75 s starts from steady state and covers the full day. At 23 h, the prescribed pressure depends only on controls already applied. The 24 h setpoint then determines the slope of the last ramp. The [launcher](reprise.patch) retains all observations through 23 h in memory. It publishes the reference run before accepting a new setpoint on standard input. The [external controller](../../../../model/stock60.md) requests each probe run or proposed adjustment based on the daily runs it reads back. It receives no controls from the archive.

The [Rust session](../../../../../../back/crates/gazflow-core/src/transient/step_control/stock.rs) uses the same network, configuration and initial state. It verifies a fingerprint covering the network, initial state, options, thermodynamic evaluation mode, output times and schedule. Only the pressure at `source_11` at the final time is excluded. The fingerprint includes the flows prescribed at 24 h. The schedule must have 25 hourly points and 24 linear segments, with no distinct left-hand limit, conditional event or change in gas composition or injection temperature.

The integrator creates a checkpoint only after an accepted step ending at 82,800 s. The last sample contains cumulative masses, modes, temperature offsets and parcels. The session also retains the last step size, next proposed step size, counters, diagnostics and Newton factors. The factors remain private and are excluded from the checkpoint digest. No external restart files are accepted. Restarts preserve absolute times, breakpoints and the end time of 86,400 s. To assemble the full day, the launcher copies the reference observations up to the cutoff and appends only the new steps.

Prefix reuse is limited to prescribed-step TR-BDF2 at 75 s with gas quality transport and thermal relaxation. It excludes local step caps, a prescribed initial step, refinement after a discontinuity and the C12 session. Incompatible inputs or an unavailable restart trigger a full recalculation. Front correction still active at 23 h prevents checkpoint capture. A calculation error interrupts the test. The [verification script](regler62.py) distinguishes fallback to a full run from recalculation of the suffix alone. It credits the savings from five prefixes only if all five were reused.

## Verification

The [work package 60 traces](../pilotage60/stock.json) record 1,179 accepted steps per day at 75 s, including 1,126 through 23 h. The last of these steps lasts 30.475537 s. The next lasts 60.951075 s. Restarting directly at 75 s would therefore change the time grid. Each of the three probe runs and two proposals must recompute the last 53 steps. The launcher closes the session before confirmation. It then starts two separate `sources59` processes for confirmation at 75 s and verification at 37.5 s. Each process recomputes steady state and the entire day.

| Expected work | Reference run | Probe runs and proposals | Confirmation | Verification |
|---|---:|---:|---:|---:|
| Days | 1 | 5 | 1 | 1 |
| Observed steps | 1 179 | 5 895 | 1 179 | 2 325 |
| Recalculated steps | 1 179 | 265 | 1 179 | 2 325 |
| Reused steps | 0 | 5 630 | 0 | 0 |

Readback retains the [work package 60 checks](../pilotage60/controle.py), including 100 728 hourly pressures, five flow meter readings per step, the balance recomputed at each step and limit counters. The balance defect limit remains 10⁻⁷ kg. Inventory recovery errors must remain strictly below 0.05 kg and then 1 kg. For each restart, the checks also cover the checkpoint, step sizes on either side of the cutoff, fingerprints of frozen inputs and observations, and the number of stages solved. At the end of the campaign, histories and decisions must match the work package 60 log. The trajectory fingerprint covers the whole day, excluding run time and memory. Restart instrumentation is recorded separately under `work62`.

The numerical fidelity criterion `qualified` is independent of the 3 600 s timing target. As in work package 60, `integration_s` sums instrumented integration times. The `wall_s` field measures elapsed time from the first input checks to the controller's verdict, including steady-state calculations, writes and readbacks but excluding compilation. Readback alone cannot recover the original wall time or executable fingerprints. This comparison covers two paths through the same simulator on a constructed scenario. Assessing the physical accuracy of linepack requires synchronized measurements that are unavailable on this network.

## Serial campaign

The [log](registre62.json) reproduces the observations and decisions from all eight runs in work package 60. The 23 h checkpoint includes 11 rejections and 2,262 implicit stages already solved. Each suffix calculation adds 53 accepted steps, three rejections and 109 stages. Of the 10,578 observed steps, 5,630 are reused and 4,948 are computed. The number of stages actually solved falls from 21,258 to 9,948. The maximum balance defect is 1.3494 × 10⁻⁸ kg.

| Stage | Integration time (s) | Inventory change (kg) |
|---|---:|---:|
| Reference case at 75 s | 1 030.53 | −1 330.794304 |
| First probe run | 68.10 | −1 318.327701 |
| First proposal | 70.13 | −1.451416 |
| Lower probe run | 67.68 | −13.890762 |
| Upper probe run | 86.19 | +10.987371 |
| Second proposal | 85.65 | −0.000011 |
| Cold confirmation at 75 s | 1 320.56 | −0.000011 |
| Cold verification at 37.5 s | 2 039.96 | −0.759551 |

The five suffixes take 377.75 s in total. Total integration time is 4,768.80 s versus 7,729.72 s in the work package 60 archive. Wall time of **4,785.17 s exceeds the 3,600 s target**. The campaigns ran on different dates under different loads. The counters establish how much work was avoided. The timing difference cannot isolate the effect of restart alone.

The reference run and suffixes use the sequential indexed [transport](../../../../model/transport63.md) path. In this first campaign, both cold-start processes use the `sources59` launcher and engine revision `3c6fa3e8`, which predates the transport changes. The log records executable fingerprints. The comparison therefore also covers a change of code path. To reproduce this combination, build `sources59` in a separate copy at that revision and pass its path to `--cold`. The procedure below builds both launchers with the combined engine. All eight trajectories must still match exactly.

## Reproducing the tests

In a disposable copy, generate `sources59.rs` following the [previous acceptance test](../fenetre59/README.md#reproduce). Run the following script from the repository root to add two disposable examples. It explicitly sets sequential indexed mode on both launchers to reproduce the measured settings, since the core retains the historical path by default.

```bash
sh docs/science/validation/transient/c05/reprise62/preparer.sh
```

Respect the [CPU budget](../../../../../testing/cpu-budget.md). Mount the corpus at `/app/back/dat` and the initial inputs `i1590.json` and `i1590-seed.json` at `/evidence/reference/s2/inputs`. Reserve a clean results directory separate from those inputs. Run the following commands in the backend container.

```bash
set -eu
cd /app/back
d=/app/docs/science/validation/transient/c05/reprise62
out=/evidence
export RAYON_NUM_THREADS=2 OMP_NUM_THREADS=1 GAZFLOW_MAX_THREADS=2 CARGO_BUILD_JOBS=2
export RUSTFLAGS="-C target-cpu=native"
cargo build --release --locked -p gazflow-io --example froid62
cargo build --release --locked -p gazflow-study --example stock60
cargo build --release --locked -p gazflow-io --features gazflow-core/c12-prefix --example reprise62
b=target/release/examples
python3 -B "$d/regler62.py" dat "$out" "$b/stock60" --simulate "$b/reprise62" --cold "$b/froid62" > "$out/registre62.json"
python3 -B "$d/regler62.py" dat "$out" "$b/stock60" > "$out/relecture62.json"
python3 -B "$d/test_reprise62.py"
cargo test --locked -p gazflow-core --features c12-prefix --lib transient::step_control::stock
```

The Rust tests also compare every suffix sample with a full replay of a pipe with parcels, then check changes in controls, grid, state and tolerance. The Python tests distinguish fallback from prefix reuse, reject inconsistent evidence and verify that a new write preserves the previous trace.

## Optional parallel verification

The `--parallel-verification` mode changes how the last two daily runs are scheduled. After the controller requests confirmation, the [launcher](froid62.py) closes the restart session and starts both cold-start processes with identical controls. Each recomputes steady state and the full 24 h, with a maximum time step of 75 s for confirmation and 37.5 s for the fine grid. Each process uses a separate CPU and a single Rayon thread. The reference and probe runs still execute one day at a time with two Rayon threads available.

The fine-grid result stays in a temporary directory even if that run finishes first. The launcher reads back the confirmation and submits it to the controller. Only a new explicit request from the controller for the same candidate, schedule and 37.5 s step cap permits publication and readback of the second day. A mismatch or rejected confirmation prevents publication. On exit, the launcher terminates remaining processes and deletes temporary results. Fine-grid information therefore never enters the tuning process. Rejection at either stage rules out qualification.

### Result of the second campaign

The [parallel log](parallele62.json) records a wall time of **2 258.30 s**, or 37 min 38 s, below the 3 600 s target. All eight trajectories and the controller's decisions match the serial log exactly. The five restarts still save 5 630 steps. The maximum balance defect remains 1.3494 × 10⁻⁸ kg. Inventory changes by −0.000011 kg at confirmation and −0.759551 kg with the fine time step.

| Duration (s) | Serial campaign | Campaign with parallel verification |
|---|---:|---:|
| Integration of the reference case | 1 030.53 | 725.10 |
| Integration of the five suffixes | 377.75 | 255.95 |
| Confirmation at 75 s | 1 320.56 | 1 042.00 |
| Verification at 37.5 s | 2 039.96 | 1 267.36 |
| Sum of integrations | 4 768.80 | 3 290.41 |
| Overlap of the two cold processes | 0.00 | 1 044.25 |
| Wall time of the campaign | 4 785.17 | 2 258.30 |

Confirmation and verification ran on CPU 1 and CPU 6 respectively. Both used the same controls as the selected proposal. The campaign log confirms that the controller accepted the confirmation before requesting the fine-grid results.

Wall time differs by 2 526.87 s between the two runs. Measured overlap accounts for part of this difference. Both simulation executables were also recompiled. This time, confirmation and verification use the same transport engine as the reference and probe runs. The reference run alone, completed before the pair started, already takes 305.43 s less. Load conditions may vary. These two runs cannot attribute the gain to a single cause or guarantee run time on another machine.

### Reproduce the parallel verification

To reproduce this variant, reserve another destination with the same initial inputs. Use both examples built from the same source tree. Inside the container, the command requires affinity to two CPUs and a cgroup v2 quota of two CPUs. Before the reference run and at confirmation, the guard checks these settings, declared host capacity, reservation of two simulation slots and thread count. Retain the `GAZFLOW_CPU_HOST_CAPACITY` value supplied by the budget launcher, which was 22 on the test machine.

```bash
export GAZFLOW_CPU_QUOTA=2 GAZFLOW_MAX_CONCURRENT_SIMULATIONS=2
export GAZFLOW_MAX_THREADS=2 RAYON_NUM_THREADS=2
export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1
pair=/evidence/parallele62
mkdir -p "$pair/reference/s2/inputs"
cp "$out/reference/s2/inputs/i1590.json" "$out/reference/s2/inputs/i1590-seed.json" "$pair/reference/s2/inputs/"
python3 -B "$d/regler62.py" dat "$pair" "$b/stock60" --simulate "$b/reprise62" --cold "$b/froid62" \
  --parallel-verification > "$pair/registre62.json"
python3 -B "$d/regler62.py" dat "$pair" "$b/stock60" > "$pair/relecture62.json"
python3 -B "$d/test_froid62.py"
```

The `parallel_verification` field records the CPU number, control fingerprint and start and end times of each cold-start run in seconds since the pair was launched. The overlap duration includes file operations and must be positive. The `integration_s` field still sums both simulation times. Only `wall_s` measures the elapsed time for the campaign with parallel execution. Reading the traces alone cannot measure this overlap.
