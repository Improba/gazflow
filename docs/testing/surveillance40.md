# R12 to R15 on a single clock

[Benchmark continuation](surveillance42/README.md) · The new scenario separates the first reception from its disk acknowledgment and adds control paths. Publication clocks differ. The results below remain those from the memory-based test.

## Pre-first-execution protocol

Thirty minutes D01 synthetic. The measurement closure occurs at 5 s inclusive, the validity period extends to 60 s inclusive, and the message queue contains three messages. D04 has 500 ms per cycle and five minutes of forecast. It compares the forecasted flow from the previous day at 75% of that flow, on a pipe with a minimum downstream absolute pressure of 5,995,000 Pa. No variant with a balance defect exceeding 0.001 kg shall be proposed. R14 maintains 0.30 kg/s, two confirmations, 1000 Pa guard pressure, and the reference case bounds on independent inventories.

| Minutes inclusive | Scenario truth |
|---|---|
| 2 to 4 | Upstream pressure loss of 0.85 kg/s, missing downstream inventory at nodes 3 and 4, interrupted collector |
| 6 to 8 | Isolated output bias of -1 kg/s |
| 9 | Received output flow at 5.001 s |
| 10 to 12 | Downstream pressure loss of 0.90 kg/s and lost acknowledgment at 11 |
| 14 to 16 | Upstream pressure loss of 0.85 kg/s completely masked |
| 19 to 21 | Common output bias of -1 kg/s for both outputs |
| 23 to 26 | Upstream pressure loss of 0.85 kg/s during a computation failure |
| 27 and 28 | Pressure difference of 3000 Pa |

For each loss, count the first alarm within the window, including ambiguous cases. The target delay is 120 s from the end of the first touched interval to detection and to the recipient separately. Target zero false positives and count each negative minute. Verify restart without message loss or duplication at the collector and ensure past state freezing. Preserve qualification failures and distinguish them from non-regression tests.

## Initial result

**Two losses detected out of four, none received within 120 s.** The common bias episode generates a false alarm during two of the 17 minutes without loss. The two real detections and one false positive form three distinct episodes. Recall is 2/4 and episode precision is 2/3. Over the 30-minute period, the balance results in 18 abstentions, 7 minutes without mass anomaly detection, 2 ambiguous location alerts, and 3 section-specific alerts, two of which are false.

| Loss | Detection | Publication after detection | At the collector | Since the start of the first interval |
|---|---:|---:|---:|---:|
| Upstream, nodes 2 to 4 | 65 s, ambiguous | 85 s | 150 s | 210 s |
| Downstream, nodes 10 to 12 | 125 s, downstream | 2 s | 127 s | 187 s |
| Upstream, 14 to 16 | None, inventories missing | | | |
| Upstream, 23 to 26 | None, confirmation interrupted | | | |

Of 364 arrivals, one repeat and one correction are logged. The outlet measurement at minute 9 arrives 1 ms after the cutoff. The balance is then missing at minute 10, postponing confirmation until 12. The correction arrives after 95 s. Instantaneous flow is missing at 4, and the inlet pressure for minute 10 arrives only after 600 ms, too late for D04. Minute 24 is processed 96 s late and flagged as stale. Linepack readings return at minute 25. At 26, only one consecutive balance exceeds the guard threshold.

The simulation provides 27 pressure downstream estimates on 30, with a maximum error of 10.006 Pa rounded up. For 26 one-minute forecasts with available truth, the mean absolute error amounts to 43/26, i.e. 1.654 kg/s for the previous day and 6/26, i.e. 0.231 kg/s for persistence. The peak of the previous day does not recur. The JSON table `one_minute_errors_kg_s` contains the emission minute followed by the two absolute errors. The comparison uses the actual generator demand, including when its instrument is missing.

The hydraulic decision produces 18 nominal proposals, 9 reduced, and 3 unavailability cases. The requested reduction at minute 0 forecasts 13.5 kg/s at minute 5 instead of the 18 kg/s from the previous day. At minute 11, the nominal proposal forecasts 10 kg/s at 12 against a demand of 13 kg/s. On the first pass, the largest absolute balance deviation is 1.48 × 10⁻¹² kg and the slowest cycle D04 lasts 9.55 ms rounded up, in a development profile on a container limited to two CPUs.

After saturation, restart, and loss of the minute 11 acknowledgment, **30 unique received messages out of 30** are present in order. The collector marks proposals 1 to 3 as expired. Detection and publication thus exceed their targets on at least one loss despite journal continuity.

## Operation and limits

The [Rust module](../../back/crates/gazflow-study/src/surveillance.rs) reads a D01 archive containing ten synthetic pathways. The register now accepts inventory measurements in kilograms. Two distinct clocks are recorded per event, measurement, and arrival in UTC. Averages are precisely computed over the previous 60 seconds. Pressure and inventory samples are point-in-time. The standard deviations from D01 are used by the estimator; the absolute bounds of benchmark R14 are specified separately.

- **R12.** Every minute, the instantaneous flow rate and inlet pressure received at the nominal time feed into D02. The downstream control pressure remains hidden from this estimator. The two downstream probes are then used by R14. Forecast D04 uses the measurements received from the previous day. A late correction is logged without modifying any issued result.
- **R13.** Each new cycle compares two five-minute transients derived from the current reconstruction. The nominal variant remains prioritized when both trajectories are complete and satisfy the floor at the calculated instants. Otherwise, the service may propose a reduction or determine that neither variant is acceptable. Any incomplete or out-of-balance-tolerance trajectory suspends the proposal. Both trials and their inputs remain accessible after restart. A expired proposal arrives without a setpoint. The proposed flow rates do not control any equipment. A reduction degrades the delivered service. This reference case does not establish the feasibility of plan J/J+1, nor does it confirm step freezing on the active network, nor does it trigger human validation.
- **R14.** Five seconds after the measurement, the detector uses the data received at this time step and the nominal forecast from the previous minute. A missing flow rate, outside the window, or of poor quality invalidates its section. Both outlet measurements must be present and compatible to within 0.05 kg/s. In case of conflict, the downstream section is unavailable. A confirmed and localized pressure drop designates a candidate section. The physical origin of the residual remains unknown. A confirmation involving multiple candidate sections is ambiguous. Incomplete information or an unconfirmed overshoot leads to abstention. An unexplained mass gain also leads to abstention. This is a balance whose upper bound, residual plus half-width, remains below −0.30 kg/s, and which reveals a counting or inventory inconsistency. This rule, added after the review of studies (E-01), does not modify any verdicts of benchmarks 40, 42, 45, 46, and 47. The only gains of this type appear in tests `middle-meters`, at minutes already in alarm or abstention. Pressure drift and unavailability remain separate alarms.
- **R15.** The first three unacknowledged messages saturate the queue. A further attempt consumes no measurement. Restart reads cursor D01 and the preserved frames to reconstruct confirmations without re-calculating past hydraulic computations. A delay exceeding 60 seconds remains visible as unavailable. The test collector verifies the fingerprint of repeated transmissions and retains the first reception timestamp. The JSON snapshot and its fingerprint detect accidental tampering. The collector remains in memory and only the producing instance restarts. Storing the entire prefix and re-reading it incurs increasing cost. The protocol does not cover persistent disk writing, recovery of a lost collector, service security, or redundancy in operation.

The [observations](../../back/crates/gazflow-study/examples/surveillance40/scenario.rs) are constructed by discrete balance on two volumes, with independent inventories from D04. The control pressure follows the same analytical law as D02. Mass variation, losses, and biases are injected into interval accounts. This setup does not simulate the physical propagation of a leak. The figures characterize the software on a single synthetic scenario. Clocks and failures are simulated; only the hydraulic cycle duration is measured on machine.

## Reproduce

From the root of the depot, on a Docker-prepared environment, launch the six integration tests followed by [the example](../../back/crates/gazflow-study/examples/surveillance40.rs).

```bash
docker compose run --rm --no-deps back cargo test --locked --offline -p gazflow-study --test surveillance40
docker compose run --rm -T --no-deps back cargo run --locked --offline -p gazflow-study --example surveillance40 > surveillance40.json
```

The JSON preserves the log of arrivals, all cycles, verdicts, received messages, and separate scoring. The computation time D04 varies across runs, as does the message fingerprint included in it.

## Second strategy: criteria fixed after the first trial

Keep the initial result and its thresholds. Test on the same thirty-minute period two independent additions. First, a mirror collector receives the same messages 2 s after computation, even when the main collector is inaccessible. It does not release any space from the main queue. Then, a third delivery counter, available after 3 s, must confirm at least one of the two local paths. A disagreement between existing paths triggers abstention on this section. Do not treat the disappearance of a local path as a disagreement if the other path and delivery are in agreement.

Before executing the second strategy, simulate a new counter-test at an average flow rate of 11 kg/s, constant inventories, with three-minute episodes separated by neutral minutes. Evaluate a downstream loss of 0.9 kg/s with a valid third-party meter followed by a missing one, biases in both local outputs, and a common bias across the three paths. The latter must demonstrate the identification limit if the transmitted observations match those of a loss. Keep all false alarms visible. A loss without observations must not receive localization.

## Result with delivery control and mirror collector

**Two alerts received within 67 s out of four losses, one of which is ambiguous.** The other two remain without alarm. The table distinguishes the role of supplementary information from that of the second recipient. The delay starts from the end of the first disturbed interval. When traced back to the beginning of this interval, 67 s become **127 s**.

| Strategy and recipient | Loss at 2 | Loss at 10 | Losses received under 120 s | False alarm minutes | Abstention minutes |
|---|---:|---:|---:|---:|---:|
| Initial, main | 150 s | 127 s | 0/4 | 2/17 | 18/30 |
| Third-party meter, main | 150 s | 67 s | 1/4 | 0/17 | 20/30 |
| Third-party meter, mirror | 67 s | 67 s | 2/4 | 0/17 | 20/30 |

At minute 3, the mirror receives the ambiguous diagnosis after 2 s of publication, compared to 85 s for the main system. At 9, the delivery counter confirms the only locally available path. The balance at 10 and the confirmation at 11 become possible. At 19, 20, and 21, the discrepancy between the counter and the two local measurements prevents any downstream conclusion. The downstream balance remains unavailable at the first restart point. Additional abstentions are the cost of this check. The calculation failure at 24 deprives both recipients of a confirmation. A prolonged stop of the main system would still block the queue at the fourth message.

The variant adds thirty measurements and a second transmission per time slot. Each recipient receives thirty messages with the same fingerprints per minute. The producer's restart preserves the confirmation and the date of the first received message at 11. The mirror receives no expired proposals. This comparison assumes a second available path and independent measurement errors for the delivery reading. Both readers share the same test environment.

### Counter-check over twenty distinct minutes

Inventories remain constant. The average inlet flow rate is 11 kg/s. The point-in-time flow at the end of the interval does not provide information about its average.

| Minutes | Truth and measurements | Result per minute |
|---|---|---|
| 1 to 3 | Downstream pressure drop of 0.9 kg/s, three outlet flows at 10.1 kg/s | Abstention, followed by two downstream alarms |
| 6 to 8 | Same pressure drop, no counter measurement available | Three abstentions |
| 11 to 13 | No pressure drop, local outlet flows at 10.1 kg/s, delivery at 11 kg/s | Three abstentions due to conflict |
| 16 to 18 | No pressure drop, all three paths underestimate the flow by 0.9 kg/s | Abstention, followed by two false downstream alarms |

The test compares the balance frames and residuals at minutes 2 and 17. They are identical. A balance alarm justifies here the verification of a section and its instruments. It does not allow confirming a leak. The second trajectory retains a missed loss and a false alarm episode despite the third-party counter. The initialization, confirmation waiting, and measurement return time slots remain visible in the detailed results.

The JSON example keeps the reference case in `summary`, the comparison in `checked.primary` and `checked.mirror`, and the additional twenty frames in `counter`. The [built-in tests](../../back/crates/gazflow-study/tests/surveillance40.rs) verify the three paths and reject cases involving changed archive, corrupted snapshot, invalid interval, contradictory retransmission, and saturated queue.
