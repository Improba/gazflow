# Was an alert received in time?

The [first attempt](../surveillance40.md) previously lost the collector during a full restart. Currently, the solver can exit after reception and then resume before acquittal. Two issues remain distinct. Reception may be delayed even with a complete log. And even if received on time, an alert may originate from instruments.

[Pre-test criteria](protocole.md) · [Scenario notation](resultats.json) · [Calculation method](../../science/model/12-offline-estimation.md#verify-a-delivery-with-a-buffer-volume)

## Retry the tests

From the root of the repository, after [Docker preparation](../../quickstart.md), select a **new empty folder** for each campaign. The script creates the subfolder `essai` and compares the results against the reference.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh ../docs/testing/surveillance42/rejouer.sh /out/essai
echo "$sortie/essai"
```

In **Transient**, use **Read Results** to open `backup-prefix.json` first, then `backup-out.json`. The first shows the first twelve receptions and an acquittal in progress. The second allows checking delays and designated zones. **Only examine** the points including outages and service reductions. Alert minutes are not a loss count. Only the JSON result produced by the command is intended for this view. Keep the on-disk SQLite database.

![Alert details, delays, and proposals](../../assets/surveillance.png)

## What the solver preserves

```text
gazflow-back replay-shift requete.json journal.sqlite 24 > partiel.json
gazflow-back replay-shift requete.json journal.sqlite > complet.json
```

The [generator](../../../back/crates/gazflow-study/examples/surveillance42.rs) produces a request `gazflow-shift/v1` with a synthetic archive D01, a first closure UTC in milliseconds, and three types of action. `tick` processes for one minute, `receive` records the first reception without acquittal, and `publish` delivers and acquires the first message from the queue. The last argument specifies the total number of actions to reach since the beginning. Omitting this value completes the operation. The engine accepts up to 16 Mio and 6 000 actions. It rejects the protected mode and foreign files not in the log. The command operates offline with a local trusted configuration file.

A single SQLite [transaction](../../../back/crates/gazflow-server/src/shift.rs) per valid action validates the potential report and updates the journal head. On restart, the engine re-reads events from the beginning, verifies the request's byte identity, sequence, and result fingerprints. Valid hydraulic cycles are re-read. Observations, the detector, and receipts are reconstructed without re-computing past hydraulic calculations. Reading and memory usage grow with the history. Computation costs in reports may vary between two new journals. Fingerprints do not constitute a signature nor provide protection against full restoration of an old copy.

[Tests](../../../back/crates/gazflow-server/tests/replay_shift.rs) cover successive processes, an abandoned transaction, a different archive, and a truncated or modified journal. Both roles share a disk. A power outage, disk loss, and switching between independent sites remain untested.

## Results

Seven restarts restore exactly the first twelve receipts. Repeating minute 11 preserves the initial 7 s delay. The plans for minutes 1 and 2 have expired and contain no proposed drawdown. The [audit](audit.py) also compares the receipts from the third opening to those from the second and verifies the number of already read actions.

| Scenario | Detected losses | Receipts by event (s) | False alarm minutes | Indeterminate minutes |
|---|---:|---|---:|---:|
| `base`, third-party counter | 2/4 | 67, 67, absent, absent | 0/17 | 20/30 |
| `backup`, redundant inventories | 3/4 | 67, 67, 67, absent | 0/17 | 16/30 |
| `counter`, three counters | 1/2 | 127, absent | 2/14 | 11/20 |
| `buffer`, reception balance | 2/2 | 127, 67 | 0/14 | 11/20 |
| `late`, delayed consumption | 1/2 | 127, absent | 0/14 | 13/20 |
| `missing`, absent inventory | 1/2 | 127, absent | 0/14 | 13/20 |
| `common`, shared bias | 2/2 | 127, 67 | 2/14 | 8/20 |

The delay starts from the **end of the first touched minute**. Since the beginning of this minute, 67 and 127 s become 127 and 187 s. The first twenty-minute episode is detected at the second touched closure. Receipts wait for the recipient's response after the third closure. The 120 s target is thus exceeded on this episode despite detection. The simulation does not measure the delay of a real telecommunications network.

Over a thirty-minute period, losses occur during minutes 2 to 4, 10 to 12, 14 to 16, and 23 to 26 inclusive. The linepack resolves the ambiguity of the first episode and makes the third episode observable. The calculation failure in the last episode always interrupts confirmation. The gain comes from additional information, without any threshold modification.

Over a twenty-minute period, losses cover minutes 1 to 3 and 6 to 8. Receiver volume control compensates for the absence of the third meter at times 6, 7, and 8. A single delay of 1 ms beyond the end of consumption measurement at time 7, or the absence of inventory at time 6, is sufficient to lose the second episode. The common bias of −0.9 kg/s between minutes 16 and 18 also affects consumption in `common` and causes two minutes of false alarms. These scenarios, constructed from the same observations, do not estimate a detection probability on a real network.

## Restart cost

With `backup.json`, in a validation container limited to two CPU cores, under development profile, five runs after a heating phase yield the following medians. The benchmark measures the duration of the process, from launch to JSON output, on local temporary storage. The JSON generation and analysis are outside the timer.

| Process workload | Median duration |
|---|---:|
| Compute 30 cycles and write a new log | 503 ms |
| Re-read 12 cycles and then compute 18 additional cycles | 330 ms |
| Return the 30 previously validated cycles | 66 ms |

The final log occupies 233,472 bytes. The [timer](chrono.py) compares decisions from a new execution and a restart. Fingerprints including machine times are compared only within the same log. Since `back` in the container, after the reproduction script, execute `python3 -B ../docs/testing/surveillance42/chrono.py target/debug/gazflow-back /out/essai/backup.json`. A long log and remote storage require another measurement.
