# R14 · Maintain a balance during pressure prediction loss

**Decision on synthetic benchmark.** The variant recovers the three expected losses within 60 s to test the forecast failure alone. Across the twelve simulations, the delay still reaches **240 s** and an additional false alarm appears. Both global criteria-delay and false positives-fail. Retain the variant as a separate experiment without modifying the default mode.

## Results on two design benchmarks

- **Restart.** For the loss of the minute 2 to minute 8, D05 triggers at minute 7. The variant emits at minute 3, i.e. 60 s after annotation and 120 s after the start of the first perturbed interval. The unavailability alarm is also present at minute 3.
- **Pair.** The variant detects the two losses at minutes 4 and 11. The first assignment remains ambiguous. The flow-out-of-bounds bias still triggers a false alarm at minute 16. The recall increases from 1/2 to 2/2 and the precision improves from 1/2 to 2/3.

## Separate results on the twelve control trajectories

| Criterion | D05 on the new series | Variant |
|---|---:|---:|
| Loss recall | 3/9 | 6/9 |
| Precision of loss alarms | 3/3 | 6/7 |
| Median delay since annotation, losses detected | 360 s | 60 s |
| Maximum delay since annotation | 420 s | 240 s |
| Maximum delay since start of interval | 480 s | 300 s |
| Unique / ambiguous locations | 3 / 0 | 5 / 1 |
| Negative intervals with false alarms | 0/414 | 2/414 |
| Losses entirely without balance | 4 | 1 |

For cases `i38-01`, `02` and `03`, the reference alone is missing. D05 detects the first loss after 420 s, misses the second, and detects the third after 300 s. The variant's three detections occur at 60 s and pinpoint the exact section. Pressure measurements remain unexploitable on 83 intervals in both modes. D05 loses 106 balances per section, including initialisation. The variant loses 18 balances upstream, 20 at the center, and 15 downstream.

| Operating mode | Time slots | Losses detected by D05 | Losses detected by variant | Unique / ambiguous locations by variant | False positives per negative interval by variant |
|---|---:|---:|---:|---:|---:|
| Steady state | 162 | 1/3 | 2/3 | 1 / 1 | 2/137 |
| Transition | 153 | 0/3 | 1/3 | 1 / 0 | 0/135 |
| Peak | 176 | 2/3 | 3/3 | 3 / 0 | 0/142 |

**Observed limitations.** In `i38-04`, the missing upstream section remains a candidate alongside the downstream section where the loss was injected. In `05`, the middle section is missing throughout its loss. In `06`, downstream section observations are missing at minutes 12 and 13. The first inventory returns at 14 and the two balances at 15 and 16. Detection at 16 occurs 240 s after the annotation at minute 12. The low withdrawal of 0.13 kg/s in `07` and the inventory bound of 25 kg in `08` prevent confirmation. In `09`, spanning the outage during confirmation no longer interrupts a series of valid balances.

**False alarm.** In `i38-10`, the downstream outlet flow rate is underestimated by 1 kg/s between minutes 15 and 17. The declared bound remains at 0.025 kg/s. D05 then has no balance. The variant triggers at minutes 16 and 17, corresponding to a single episode. Such an isolated defect on the terminal outlet combined with an additional withdrawal could produce the same residual. The balance alone is insufficient to resolve this. The two last reference cases without loss-whether with or without forecast failure-do not trigger any loss alarm.

## Experimental rule

The [historical reference case](r14-horloge.md) remains reproducible with detector D05. Its 120 s ceiling and its unfavorable 300 s delay are preserved. A three-minute outage prevents this detector from issuing in time, as its admission requires a forecast at both ends of the interval. Even an immediate confirmation upon return of the forecast would be too late.

The [experimental detector](../../back/crates/gazflow-study/src/incidents_r14.rs) allows a balance without forecast in a specific case. The benchmark must provide the average flows over the interval and its two successive inventories, timestamped and bounded independently of the pressure cycle. The new [executable](../../back/crates/gazflow-study/examples/diagnose_r14.rs) requires a distinct input schema. This statement is an assumption of the synthetic generator. The code neither demonstrates the independence of an on-site inventory estimate nor the accuracy of an instrument's bounds. If the inventory reconstruction depends on the absent cycle, this variant is not valid.

The missing forecast remains flagged and always renders pressure control unavailable. No replacement forecast is generated. A delayed section is absent at the time of calculation. Its absence invalidates the ongoing confirmation and also makes the balance impossible at the first restart point. Other sections may confirm a loss, but the missing section remains a candidate. The history of confirmations is not reset upon only a change in the availability of the forecast.

## Conditions and cost of information

Every minute, for each volume, the benchmark provides two flow rates with bounds of 0.025 kg/s and an inventory with a bound of 0.5 kg. The control uses two consecutive inventories. The half-width of the balance thus amounts to 0.05 + 1/60, i.e. 0.0667 kg/s. For a given observation, the residual must strictly exceed 0.3667 kg/s over two consecutive steps. With two inventories bounded at 25 kg, the same rule requires a residual greater than 1.1833 kg/s. These examples refer to the measured residual. They do not provide a minimum detectable leak size in operational conditions.

The variant retains detector D05 and adds a prior inventory and a counter per section. The additional memory cost increases with the number of sections. The three-volume benchmark assumes nine consecutive observations of flow or inventory per minute, with known synchronization and bounds. It neither accounts for the acquisition cost, nor the real-time collection and transport time, nor provides a guaranteed CPU time in production.

## Protocol and measured time

The [criteria and scenarios](r14-inventaires.json) were defined prior to the first run of the new series. Its SHA-256 fingerprint is `d059328d10b6b37e992cfa866da67dda2a4f61583f50e38b137b0bda441d588f`. The twelve synthetic trajectories, comprising 491 time steps, use new seeds, phases, deliveries, and inventory variations. The trajectories remain intact. No time step from the D05 reserved series or historical reference cases contributes to this score.

The two executables read the same traces and thresholds, with different file envelopes. The [reader](../../scripts/incidents-d05/inventory_r14.py) checks every minute the balances, locations, availability alarms, and drift alarms, then compares a truncated replay against the first half of each trajectory. Annotations remain in a separate file kept open for annotation. The scorer D05 preserves one-to-one pairing, periods without measurement, missed losses, and locations at the first emission.

The D05 clock starts at the point closing the first perturbed flow interval. A second indicator begins at the start of this interval and thus adds 60 to the delay D05. Both include the unavailability intervals prior to emission. These are replay delays on archive. The simulation assumes that point observations are available at their respective dates and removes late observations, without a queue, real-time processing, or retroactive catch-up.

## Offline reproduction

In the backend container, from `/app/back`, set `PREUVE` to a new and writable directory. The paths below use the standard Cargo target of the depot.

```bash
cargo test --locked --offline -p gazflow-study --test incidents_d05 --test incidents_r14
cargo build --locked --offline -p gazflow-study --example diagnose_d05 --example diagnose_r14
S=../scripts/incidents-d05
B=target/debug/examples
python3 -B -m unittest discover -s "$S"
python3 -B "$S/verify_holdout.py" "$B/diagnose_d05"
python3 -B "$S/inventory_r14.py" "$B/diagnose_d05" "$B/diagnose_r14" "$PREUVE"
python3 -B "$S/inventory_r14.py" "$B/diagnose_d05" "$B/diagnose_r14" "$PREUVE-bis"
diff -r "$PREUVE" "$PREUVE-bis"
```

The `summary.json` file separates reference cases (`clock`) from full-trajectory control checks (`holdout`). Each directory retains observations, annotations, raw outputs, prefixes, and scores, including non-observable periods by section. The two boolean flags `delay_ok_detected` and `no_false_alarm` characterize the results independently of the technical success of the replay. The first covers only detected losses. An unpaired loss counts as a recall failure. The fingerprints of the files from the passage and the two executables are stored in `index.json`. The executable fingerprints depend on compilation.

The detailed results for the twelve trajectories must reproduce the following fingerprints. Each of these two files includes losses, false alarms, other diagnostic families, and periods without measurement.

| File in `holdout` | SHA-256 |
|---|---|
| `d05-score.json` | `85f644376cf5b28e1fc89e574ef7fd12f2e272feb5ecd33c3425ad939ae31576` |
| `r14-score.json` | `671b3fa0b04bb666cd155f84b51f4ee4990238bf3c099f02cb34208e091b6d88` |
