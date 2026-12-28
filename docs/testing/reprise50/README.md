# R14 and R15 · Switching of a GFS2 journal

Test [recovery 49](../reprise49/README.md) restored the 24 actions present in the copy and then recalculated the following 38 actions from the simulated program. Here, the recovery retrieves the 62 validated actions and re-reads the reports recorded by the producer. The journal header, the 30 received items in order, their original dates, and the acknowledgments are compared against the reference before loss.

## Benchmark and criteria

The `backup` scenario from [surveillance42](../surveillance42/README.md) includes 30 simulated cycles. The producer retrieves its request from a separate input source. For recovery, four file sets are required.

| Set | Content |
|---|---|
| Inputs | Request `gazflow-shift/v1` originating from the trajectory generator, including archive and actions |
| Deposit | Autonomous SQLite copy with 24 actions, awaiting acknowledgment |
| Transfer | Fragmented SQLite of the 38 validated events after the checkpoint, including pre-loss reports |
| Check | Checkpoint save and end marker linking the checkpoint, fragment, number of actions, and head at 62 actions |

The deposit contains only the SQLite database. After removing the producer's directory, recovery starts in a new container without network. It mounts the four file sets in read-only mode and writes to an empty target. A third container restarts with only the published target. The producer's reference outputs are reserved for the last container, responsible for comparison.

Recovery must reject publication if an input, fragment, or marker is missing or diverges. The benchmark also removes a line from the middle of the fragment, truncates the end, and swaps two reports. In these tests, it recalculates the fragment's fingerprint to verify sequence controls, action count, and motor re-read. An outdated end marker, an inconsistent head, and a previously published target are also rejected.

## Save, transfer, switch

Use the [script bascule.py](../../../scripts/reprise50/bascule.py) and a `gazflow-back` binary compatible with GFS2. The backup, transfer, control directories, and the target's parent directory already exist. On an installation, the input, backup, transfer, and control files must survive loss of the primary support. Trusted storage must verify the freshness of the reference and the signature.

```bash
outil=scripts/reprise50/bascule.py
python3 -B "$outil" sauvegarder /source/requete.json /source/journal.sqlite \
  --binaire /outil/gazflow-back --depot /depot --controle /controle
python3 -B "$outil" exporter /source/requete.json /source/journal.sqlite \
  --binaire /outil/gazflow-back --suite /suite --controle /controle
python3 -B "$outil" basculer /entrees/requete.json /secours/releve \
  --binaire /outil/gazflow-back --depot /depot --suite /suite --controle /controle
/outil/gazflow-back replay-shift /secours/releve/requete.json /secours/releve/journal.sqlite
```

The transfer involves a complete request. It refuses to publish the mark until actions remain to be validated on the primary side. The tool publishes the reference and the mark after synchronizing the corresponding data. The backup verifies the integrity of the request's bytes, performs a copy and fragment operation. It integrates the lines into a temporary transaction, then the engine reconstructs and validates the entire set until the announced head. The target is published by renaming after this validation. An interruption before renaming leaves the target absent and allows the command to be retried after recovering the necessary files.

The [sequence with four pauses during export](interruption.md) distinguishes the moment when the fragment becomes visible and the moment when retrieval becomes possible.

## Results

| Measurement | Result |
|---|---:|
| Actions at reference / transferred actions | 24 / 38 |
| Identical receipts received in the same order after restart | 30 / 30 |
| Lost actions on the transferred series | 0 / 62 |
| Acquittals pending after restart | 0 |
| First alert receptions across the four episodes | 67 s, 67 s, 67 s, absent |
| Minutes of false alerts outside episodes | 0 / 17 |
| Indeterminate minutes | 16 / 30 |

The simulated clock measures alert delays from the end of the first touched minute. The date of the first receipt of the twelfth message is preserved despite the acquittal still pending at the reference. A re-read retrieves its exact date and the full 30 receipts from the journal, including fingerprints.

On local storage, with the profile engine including `nlp-ipopt` and a Docker quota of two CPUs without affinity, the switch duration is **98.9 ms** in median over five runs after the first run. The command includes file copying, integration, engine validation, and target synchronization. The engine restart in the third container re-reads 62 actions in **54.5 ms**. These timers cover the processes from their launch within the container to their JSON output.

[Measured values and rejections observed](resultats.json)

## Scope

The input source is independent of the log and the depot. However, the GFS2 format links the log to the complete request bytes. Thus, the simulated program is available from the first cycle. The fragment contains the producer reports and must be exported before its disappearance. A validated event without transfer remains outside the recoverable scope. A partial export results in a rejection, even if the simulated program could recalculate approximate results. R14 receptions are timestamped by the simulated clock and do not measure the switching latency.

The benchmark uses a host and separate setups. A multi-site qualification would require independent sites and failure domains, an acquittal rule tied to distant persistence, proof of a truly independent measurement source, and a mechanism preventing two producers from being active simultaneously. It should measure the effects of partitions, delays, control storage losses, and primary returns using a third-party collector and distinct clocks.

## Repeat the test

From the root of the depot, after [Docker preparation](../../quickstart.md), generate the scenario and compile the engine in development profile within the container. The [acceptance test](../../../scripts/reprise50/recette.sh) destroys only the primary subdirectory it just created. It displays the output path and writes `audit/resultats.json`.

```bash
binaires=$(mktemp -d)
docker compose -p gazsim build back
docker compose -p gazsim run --rm --no-deps -T -v "$binaires:/out" back sh -ec '
  cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
  cargo build --locked -p gazflow-study --example surveillance42
  cp target/debug/gazflow-back /out/gazflow-back
  target/debug/examples/surveillance42 backup > /out/backup.json
'
bash scripts/reprise50/recette.sh "$binaires/gazflow-back" "$binaires/backup.json"
```
