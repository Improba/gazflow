# D04 · Cyclic anticipation on an analytical pipe

The `gazflow_study::anticipation` module reconstructs the state with D02 at each D01 emission. From the estimated flow rate and the two pressure values, it initializes four cells of a transient GazFlow calculation. The pressure profile squared is interpolated between the two nodes. Temperature and composition are fixed. The calculation integrates gas storage, continuity, and momentum with a prescribed time step of at most 60 seconds.

The reference causal method adopts the same historical time slot studied in D03, at the minute and in UTC for this benchmark. Each node of the profile uses the upstream pressure and the withdrawal from the previous minute, as available in their revision issued at emission. D02 provides the origin points. The peak variant increases the withdrawal by 40% during the first minute and maintains this factor thereafter. A consistent resolution per variant provides the 15 and 60-minute horizons. The hashing of the profile and of the effective boundary conditions enables recovery of the versions used. The ODRÉ series from D03 remain reserved for aggregated demand forecasting, within a separate campaign.

The [fixed protocol](anticipation-d04-protocole.json) defines the horizons, thresholds, and criteria prior to execution. The reference case uses synthetic observations from D02 and its analytical hydraulic truth separately. The reference pressure, computed using the independent steady-state relation, evaluates nominal forecasts at publication minutes. The deviations include historical noise and storage effects during these slow variations. The first limit is the first downstream sample below 5,995,000 Pa absolute. The journal provides its bounds between two numerical observations. A limit crossed between two time steps and then recovered before the next step may be missed by the calculation.

## Restart and reutilization

- A pressure aged by 60 seconds remains acceptable. The nominal interval and D02 diagnostics are published with the state. The cycle marks a historically acceptable pressure as degraded. States that are too old, incomplete, conflicting, or outside the benchmark domain are rejected.
- At restart, the last published result provides the checkpoint D01. Each time step that has never been published receives a report. Time steps whose delay exceeds 60 are set to `catch_up_expired`. The others reuse only the observations that had already arrived at their logical time. `valid_through_utc_ms` and `state_valid_at_processing` describe the validity of the initial state at the processing time. A forecast may cover a longer horizon than this validity.
- Each report and its checkpoint are published together in a dedicated and synchronized file. A restart verifies the protocol and the archive identity. Previous reports and the approved plan retain their fingerprints. The benchmark records the computation time, the publication time, and the time to restart the process. The computational budget, cooperative, is controlled between accepted steps. A step already committed may exceed its deadline and the current variant is then signaled without usable results. The computation budget excludes startup and storage. The audit also controls the publication time.
- D05 can read the `gazflow-anticipation/v1` reports in `cycles/`. The fields `status`, `confidence`, `pressure_freshness`, and the diagnostics D02 allow detection of unavailable windows. Each accepted sample carries its UTC instant, absolute pressure, downstream flow rate, inventory, and mass balance error. The first limit is bounded, or absent in the observed coverage. A consumer comparing variants must read the coverage and effective fingerprints of each window.
- D08 reuses within valid cycles the object `planning_state`, which contains the state and the opening model, as well as the fingerprint of `planning-network.json`. The D08 lot aligns these elements with the archive received by D07 and revalidates the decision validity. [D08 Path](transport-plan-d08.md)

The benchmark domain consists of a single horizontal pipe, from 5 to 7 MPa absolute and from 4 to 20 kg/s in direct flow. Ideal gas behavior, fully rough friction, and constant temperature are used for the reference case. The intervals D02 pertain to the initial state. The hydraulic prediction does not include a qualified probabilistic interval. No synchronized field measurements have participated in the campaign. Active network simulations, thermo-compositional transport, continuous archiving, and restart with a new archive represent distinct validations.

## Benchmark Results

The 15 continuous cycles yield 40 complete windows. Three cycles exceed the maximum pressure age and two others lose all anchoring in window D02. After interruption, two time slots are explicitly expired and 32 windows remain complete. Common reports retain their states, forecasts, and fingerprints. The plan locking is verified by its SHA-256 hash both before and after restart and late correction.

The absolute maximum pressure drop downstream of the nominal pressure equals 67.412 Pa, the periodic flow profile exactly matches the reference and the absolute mass residual maximum is 4.43 × 10⁻⁹ kg. The first 15 confirmed nominal breakthrough events coincide with the minute of the reference case. The 20 peak windows show a breakthrough earlier than their nominal counterpart or reveal a breakthrough within the short-term horizon. In the last Docker execution with three CPU cores, the cycles of regular and corrected traversals remain below 232 ms with publication, for a threshold of 500 ms. Cold restart initialization takes 1.23 s. A deliberately reduced budget of 20 ms interrupts actual resolution and the audit checks the absence of publication of samples from the interrupted variant. The incomplete temporary file of the simulated failure is ignored.

The independent replay D02 achieves an average absolute error downstream of 35.532 Pa for the causal window, compared to 110.427 Pa for persistence over 4,191 common points, with exact recovery. The anticipation sequences and duration measurements remain intact for this benchmark.

## Replay

In an offline GazFlow container, mount the storage under `/app`, the local Cargo registry, and a dedicated target directory. The following commands execute in `/app/back`. The directories `/app/preuves-d02` and `/app/preuves-d04` must be free.

```bash
cargo test --offline --locked -j 3 -p gazflow-study
cargo build --offline --locked -j 3 -p gazflow-study --example estimate_d02 --example anticipate_d04
"$CARGO_TARGET_DIR/debug/examples/estimate_d02" prepare /app/preuves-d02
python3 /app/scripts/anticipation-d04/audit.py \
  "$CARGO_TARGET_DIR/debug/examples/anticipate_d04" \
  /app/docs/testing/anticipation-d04-protocole.json \
  /app/preuves-d02/observations.json /app/preuves-d02/truth.json /app/preuves-d04
```

The example `anticipate_d04 OBSERVATIONS JOURNAL FIN_UTC_MS [REPRISE_UTC_MS]` reads only the observation archive. The audit runs continuous, interrupted, resumed, and restarted traversals. It checks the effect of a late correction and a future observation, the saving of the approved plan, and a forced budget expiration. Comparison with `truth.json` occurs after report generation.
