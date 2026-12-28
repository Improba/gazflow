# D01 · Measurement archives and replay clock

The Rust module `gazflow_study::measurement_replay` reads a local archive `gazflow-measurements/v1`. The [JSON schema](../contracts/measurement-replay-v1.schema.json) describes the file structure and the Rust reader enforces relationships between records. The format is independent of the solver's study directories. Each series has a location, a unit, and a declared source: public measurement, public simulation, or synthetic signal. A source label identifies the archive's origin. The reader operates exclusively on the data provided to it.

The [public replay H₂-SimNet](../science/validation/series/h2-simnet/README.md) uses the same contract with sixteen pathways in the source simulation and two masked pathways at evaluation.

## Observation and availability

The measurement date and reception date are whole UTC milliseconds. The first falls within the observation window, closed at the beginning and open at the end. The second is equal to or later than the first and may extend beyond the observation window until the end of the replay. An aggregated measurement may declare the start of its support, in which case its measurement date represents the end of that support. A series may thus preserve a daily data point as it was available at the decision date.

The declared unit applies to the value and its standard deviation. The reader converts pressures to Pa absolute, mass flow rates to kg/s, temperature to kelvins, energy to joules, and power to watts. The standard deviation follows only the scaling factor. A pressure measurement requires an absolute base to be specified. Readings with quality `bad` or `missing` remain traceable. A `suspect` point remains observable with its quality indicator, allowing the consumer to choose their treatment approach.

An optional civil timestamp preserves the local time and its explicit offset in minutes. If the archive declares a transition table, the offset must match this table at the UTC instant. The two occurrences of the repeated hour on October 26, 2025, in Europe/Paris remain distinct measurements. Representations of the skipped hour in spring are rejected when they contradict the declared transition. This table originates from the acceptance test input. The replay engine does not use any system timezone.

## Journal, holes, and restart

The replay orders arrivals by reception instant, then by packet identifier. A logical measurement key combines series and measurement date. Each higher revision replaces the visible reading at its reception instant and preserves in the journal the previous identifier and revision. A repeated packet is logged as a duplicate, even if a correction has since replaced it. An out-of-order earlier revision remains visible in the journal. Contradictory data under the same identifier or for the same logical revision renders the archive invalid.

A periodic series may declare a first scheduled interval, a physical step, and a delivery delay. Holes group missed intervals without good or suspect observations. Irregular data remain accessible, while holes are evaluated only on declared intervals. The journal preserves the actual reception time and enables re-diagnosis with information available at a past date.

The caller explicitly advances the clock or provides elapsed duration. Velocity is rational and preserves its fractional remainder between impulses. A pause halts progress by impulse. A restart point conserves the serialized archive fingerprint and the clock parameters. Restoration replays the prefix until the same instant, after integrity fingerprint verification.

## Analytical reference and controls

The independent generator prescribes a periodic flow rate and upstream pressure over 24 physical hours. An isothermal horizontal reference pipe associates mid- and downstream pressures according to the prescribed law `p(x)² = p_amont² − K q² x/L`. The downstream pressure remains hidden in the truth. A second configuration hides all pressure measurements and leaves flow rate observable for a future observability acceptance test. The perturbed delivery option adds a delay, a duplicate, a gap, a missing measurement, and a correction. Uniform noise centered at the chosen standard deviation with a fixed seed. A dated bias is applied to the median measurement. The pressures of this reference are synthetic.

In a backend container with the repository root mounted in `/app`, use the following commands from `/app/back`.

```bash
cargo test --locked -p gazflow-study measurement_replay
cargo run --locked -p gazflow-study --example replay_d01 -- /app/replay-d01-proof
```

The proof command creates a new folder containing `observations.json`, `truth.json`, `arrivals.json`, and `checkpoint.json`. The replay uses only `observations.json` and verifies that the log after restart exactly matches the continuous log. The exported reference traverses the time change and includes both occurrences of 02 h with their respective offsets. Tests also check invalid hours, revision contradictions, rejection of a restart on a modified archive, unit conversions, gap handling, and identity at 24 h on the noise-free flow rate.

The reference acceptance test produces 49 truth states and 148 logged arrivals. Among these arrivals, 146 install a new reading, correct a previous reading, and repeat a previously received package. Two generations of the acceptance test produce identical files byte for byte.
