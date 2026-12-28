# Does a second measurement protect against a false alarm?

**Index control is optional.** In eight tests where flow is biased and the index is independent, false alarms drop from 16 minutes to zero. Conversely, when the index is unavailable or reset at critical instants, the control misses the 12 losses in the six affected tests. This is why archives without index retain the previous behavior.

[Physical assumptions](../../science/model/12-offline-estimation.md#mass-index) · [Pre-calculation criteria](protocole.md) · [Detail of decisions](resultats.json)

## Read a reading

In **Transient**, open with **Read results** the `essais` files ending with `.result.json`. The other JSON files are CLI inputs. Keep the local SQLite database.

- In `0-multiple-registers.result.json`, go to 00:15 UTC. The three indices contradict flow rates for three minutes. Compare to `0-multiple-meters.result.json`, which reports two minutes of loss without the indices. The simulation contains no loss at this instant.
- In `0-late-registers.result.json`, the intermediate index arrives one millisecond too late at 00:04. Two time intervals are affected. The absence of an alert no longer allows dismissing a loss.
- In `0-shared-registers.result.json`, the bias also affects the outlet index. The three controls are consistent with flow rates, yet the two false alerts at minutes 16 and 17 occur.

**Items to examine only** preserves contradictions, unexploited indices, and missing local measurements. The view transmits no command. The start time is fictitious: 2 January 1970 at 00 h UTC.

![Three contradictory measurements in the reading](../../assets/index-compteurs.png)

## Paired results

Each line compares the same scenario before and after adding indices at the three points. The same two physical trajectories serve multiple defects. Repetitions are not independent events.

| Default | Localized losses | False alarm minutes | Indeterminate minutes |
| --- | ---: | ---: | ---: |
| Biased flows, independent indices | 16 → 16 on 16 | 16 → 0 on 112 without loss | 32 → 56 on 160 |
| Bias extended to the outlet index | 4 → 4 on 4 | 4 → 4 on 28 without loss | 8 → 8 on 40 |
| Late index, reset to zero or absent | 12 → 0 on 12 | 0 → 0 on 84 without loss | 18 → 48 on 120 |

The losses last for three minutes at 0.55 or 0.65 kg/s, first upstream and then downstream. Local flows are computed based on conservation, taking into account variations in both inventory levels. This constitutes a metering benchmark. The reference pressure remains unchanged, and these signals do not represent a coupled hydraulic simulation of the loss. The two required closures lead to the first reception at 127 s from the start of each detected loss, i.e., 67 s after the first closure. None of the received locations are ambiguous. The reset and measurement loss deliberately target confirmation periods.

Three complementary tests re-run the [twenty-minute counterexamples](../surveillance42/README.md). Using an independent index, `late`, `missing` and `common` each recover the two downstream episodes without false alarms, with eleven minutes of indeterminate duration. The first reception occurs 187 s and then 127 s after the physical start. The first episode suffers the delay of the publication queue. The seven scenarios without index remain consistent with historical results.

## Reproduction

Starting from the root of the depot, after the [Docker preparation](../../quickstart.md), use a new folder. Computations and journal restarts are local.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh ../docs/testing/surveillance45/rejouer.sh /out/campagne
echo "$sortie/campagne/essais"
```

The [generator](index.py) launches two processes per request. The first terminates after 24 actions and the second resumes the journal. The first twelve receptions must remain identical. The [control](controle.py) verifies the identity of out-of-index inputs, minute-by-minute reasons across sixteen pairs, false alarms, delays, and denominators. The [script](rejouer.sh) includes the seven historical scenarios followed by 35 new journals. The loss windows are provided only to the results reader.
