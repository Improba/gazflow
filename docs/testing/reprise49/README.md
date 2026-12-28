# R15 · Restart after loss of local log

In [the restart reference](../surveillance42/README.md), the producer and collector restart on the same storage medium. Here, the copy is built while the GFS2 log is open and is restored into a new directory after the source medium of the benchmark is deleted. The external marker fixes the last validated backup. The date of first reception and the acknowledgment remain two distinct pieces of information.

## Backup and restart

The tool [journal.py](../../../scripts/reprise49/journal.py) uses Python and its standard SQLite library. It requires the `gazflow-back` binary corresponding to the GFS2 format. Prepare a directory for copy deposition and another for the reference. To cover the risk of a storage failure, keep each copy and reference outside the producer's storage. The reference must be stored in an independent, trusted storage separate from the copy deposition directory. Reserve write operations in both the deposition and reference directories to this tool. Both directories and the target's parent directory must exist prior to use. Choose a new target whose name is reserved for this restart.

```bash
python3 -B scripts/reprise49/journal.py sauvegarder requete.json source.sqlite \
  --binaire /chemin/gazflow-back --depot /copies/gfs2 \
  --repere /controle/gfs2/repere.json --initialiser

python3 -B scripts/reprise49/journal.py sauvegarder requete.json source.sqlite \
  --binaire /chemin/gazflow-back --depot /copies/gfs2 \
  --repere /controle/gfs2/repere.json

python3 -B scripts/reprise49/journal.py reprendre /secours/shift \
  --binaire /chemin/gazflow-back --depot /copies/gfs2 \
  --repere /controle/gfs2/repere.json

/chemin/gazflow-back replay-shift /secours/shift/requete.json /secours/shift/journal.sqlite
```

Use `--initialiser` during the creation of a new reference. Each reference is linked to a request by its exact bytes. If the reference is lost or inaccessible, retrieve its latest version from its trusted storage. Resetting onto an older copy would remove backward recovery protection.

The backup employs the online backup API of SQLite. The autonomous copy includes a validated transaction prefix, including those in the WAL. It excludes unvalidated writes. It contains the journal and the request bytes. The engine reads exactly the number of actions saved, along with previously recorded hydraulic reports. The backup verifies continuity with the previous reference by the number of actions and the fingerprint of the reports in the prefix. If the number is identical, the header must also be identical.

The tool synchronizes files and the deposition directory before publishing and atomically synchronizing the external reference. If the process stops before publication, a new copy may remain in the deposition directory while the old reference continues to point to the only accepted copy. Upon restoration, this reference points to the copy by its fingerprint and also links the request, the sequence of events, and the GFS2 header. A missing, corrupted, or older copy triggers a rejection. The target directory is published after full validation, without executing the suffix. Then execute `replay-shift` explicitly to request the sequence. Keep the deposition directory read-only for other processes. The tool terminates the SQLite copy after 30 seconds if it remains incomplete and limits the validation engine's re-read to 60 seconds.

The JSON backup response indicates what has been copied. It does not modify any receipt or acknowledgment from the source journal. The restart preserves exactly the receipts up to the reference point. A prior backup cannot guarantee subsequent receipts or acknowledgments. The benchmark enables recalculation of the sequence because all simulated events and their timestamps are already included in the copied request.

The test uses a single host, a simulated engine, and a shared collector that processes the producer's transactions. Separate paths simulate loss of the source storage. Multi-site replication, role transfer between two producers, power outage, loss of external storage, and delivery to a real recipient each require their own tests. The reference must remain reliable and monotonic. Someone who can simultaneously restore an old reference and its deposit can restore the previous state. Fingerprints detect modifications compared to the trusted reference.

## Loss of support on the thirty-cycle scenario

The first reference covers 22 actions. The copy excludes the incomplete update of an open SQLite session. During the next backup, the engine validates two actions while in WAL mode. The reference then covers 24 actions and designates 178,023 bytes of data, including the query. The twelfth receipt is recorded, with an acknowledgment still pending. Its initial timestamp, 87,067,000 ms UTC, precedes the next scheduled receipt attempt by 17 seconds as specified in the request.

The source journal then reaches 62 actions before being deleted. Restoration to 24 actions reproduces identically the first twelve receipts and the pending acknowledgment. Thus, it restores **38 actions, 18 receipts, and 19 acknowledgments fewer** than the journal just before the loss. The 19 acknowledgments include the one pending at the reference point. Replay of the simulated suffix restores 30 unique, ordered receipts. It preserves exactly the twelve receipts from the reference. The decisions, measurements, dates, and proposals in the suffix match the reference case. The computation duration appears in the fingerprints of the new reports.

The benchmark also checks the rejection of an old source, a distinct and longer trajectory, an altered action after the prefix, and a deposit whose expected copy is missing, outdated, or modified. An injected interruption before the publication of the marker leaves the previous backup restorable. The new copy remains pending until a new backup publishes its marker.

## Recovery duration

On local storage, within a container limited to one CPU, the `gazflow-back` profile engine (revision `1c341f2`) produced these medians over five runs after the first pass. Restoration includes the copy, its checks, and synchronization. Reading and replay are measured from engine launch to JSON output.

| Work | Median duration |
|---|---:|
| Restore and validate the marker at 24 actions | 29.4 ms |
| Re-read the 24 saved actions | 22.5 ms |
| Re-read the prefix and execute the following 38 actions | 289.9 ms |

A variant adds two hours of simulated time after the first reception of cycle 11. The replay restores the 30 received items, and none of the 18 received items arriving after this pause contains a flow rate proposal. On a single pass, restoration and validation take 65.5 ms from the Python command, and the continuation of the replay takes 162.1 ms from the engine command. This measurement covers the same thirty cycles, with delayed processing. It does not model accumulated two hours of cycles.

[Measurements and counters](resultats.json)

## Repeat the test

From the root of the repository, after the [Docker preparation](../../quickstart.md), select a new output folder. The generator and engine can be compiled within the container.

```bash
sortie=$(mktemp -d)
docker compose run --rm --no-deps -T -v "$sortie:/out" back sh -ec '
  cargo build --locked -p gazflow-server --bin gazflow-back
  cargo build --locked -p gazflow-study --example surveillance42
  target/debug/examples/surveillance42 backup > /out/backup.json
  python3 -B ../scripts/reprise49/verifier.py \
    target/debug/gazflow-back /out/backup.json /out/essai > /out/resultats.json
'
```
