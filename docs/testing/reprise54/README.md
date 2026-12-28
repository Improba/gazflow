# R15 · Recovering a lost primary during transfer

Each lot confirmed by the [GFS2 Continuity Tool](../../../scripts/reprise54/continuite.py) is readable from the remote volume. Recovery starts from the last published checkpoint, even if the series is still running. In the [replay 50](../reprise50/README.md), the unique mark was published at the end of the series.

## Preserve a prefix and change producer

The remote volume must survive the loss of one site. Both sites use the same state and the same lock. The volume provides the necessary POSIX guarantees for `flock`, atomic renaming, consistent file visibility, and persistence of `fsync` on files and directories. The directory is reserved for this tool and trusted operators. Only one GFS2 series and two named sites correspond to it. Maintain its control state in case of volume restoration.

Prepare the remote volume as empty, two private working directories, and the parent directory of the takeover destination. The primary receives the GFS2 request via a distinct path from the volume. The arguments of `avancer` are cumulative action counts for this request.

```bash
outil=scripts/reprise54/continuite.py
binaire=/outil/gazflow-back
distant=/montage-distant/service

python3 -B "$outil" initialiser /entrees/requete.json \
  --distant "$distant" --travail /primaire/travail --binaire "$binaire"
python3 -B "$outil" avancer --site primaire 24 \
  --distant "$distant" --travail /primaire/travail --binaire "$binaire"

python3 -B "$outil" promouvoir \
  --distant "$distant" --travail /secours/travail --binaire "$binaire"
python3 -B "$outil" restaurer /secours/releve24 \
  --distant "$distant" --binaire "$binaire"
python3 -B "$outil" avancer --site secours 26 \
  --distant "$distant" --travail /secours/travail --binaire "$binaire"
```

The engine starts from a private working copy of the last checkpoint, checks the reports, and adds the requested actions. After validating the sequence and the head again, the tool writes and synchronizes the complete copy to the remote volume. It then renames the checkpoint and synchronizes its directory. The JSON response and its persistent counters are emitted after this final call. If the response is lost, retry the same cut as long as it designates the last prefix. If another lot has overtaken it, `restaurer` to a new target allows reading the last confirmation. An incomplete or uncheckpointed object remains outside of the recovery process.

The active site is stored in the same state as the checkpoint. Manual promotion checks the remote log and uses the same lock as the advance. Primary commands return as rejected after promotion. Repeating the promotion preserves the same active site and the same head. The transition to backup is one-way for this volume. The restored target contains only the confirmed cut. To read it locally, set its action count to `replay-shift`. To continue with remote confirmations, use `avancer` on the active site.

## Exercise on isolated storage

The `backup` scenario from [Surveillance 42](../surveillance42/README.md) provides 30 cycles and 62 actions. The primary confirms several prefixes before the cut. The twelfth reception occurs at action 24. Its retransmission and acknowledgment arrive at actions 25 and 26, respectively.

| Injected failure | Expected result at backup |
|---|---|
| Stop after synchronizing mark 24, before sending the response | The same call retrieves the same head, 12 received and 11 acknowledged |
| Stop during the transfer of copy 26 | The confirmed prefix remains at 24 |
| Stop after synchronizing copy 26, before the mark | Copy 26 exists, the confirmed prefix remains at 24 |
| Remote volume mounted in read-only mode | The advance fails and emits no acknowledgment |
| Permanent loss of the primary repository from the benchmark | The backup resumes at 24, completes at 62, and retains the first date of the twelfth reception |
| Return of a primary and request for backup before promotion | The lock and shared state allow only the active site |
| Two concurrent requests for action 25 | One published copy, two identical responses |

After the primary stops, the benchmark removes its working directory. The recovery container increases the remote volume and its own destination, without access to the source or expected results. It also checks the rejection of a missing fingerprint, a missing or corrupted copy, a prior interruption, and a previously published target. A third container then re-reads the destination at 62 actions using the engine alone. The audit container compares the results against separately preserved references. It verifies the fingerprints of the 12 already confirmed receipts and the 30 receipts upon recovery restart. For new calculations, it also compares dates, decisions, and measures against the primary reference. The computation time is included in the fingerprint of the recalculated reports.

## Results

Recovery finds **24 confirmed actions out of 24**, 12 exact receipts, and 11 acknowledgments at the last reference. The twelfth receipt retains its initial date, 87,067,000 ms UTC. Recovery repeats actions 25 and 26, finds the registered primary head at 26, and acknowledges this receipt only once. It concludes at 62 actions with **30 unique receipts in order and 30 acknowledgments**. The 30 recovery receipts are identical after independent engine restart.

| Local storage measurement | Result |
|---|---:|
| Promotion after primary loss | 71.15 ms |
| Restoration of confirmed prefix | 83.37 ms median over five runs |
| Progress from 26 to 62 actions | 454.59 ms |
| Restart outside remote volume at 62 actions | 50.33 ms |
| Copy at 24 actions, request included | 178,023 bytes |
| Eight published copies, requests included | 1,407,800 bytes |

The benchmark uses the development profile binary with `nlp-ipopt` and a two-CPU Docker quota without affinity. Durations include command execution and synchronization when it publishes a copy or a marker. [Observed measurements and rejections](resultats.json).

## Repeat the test

From the repository root, after the [Docker preparation](../../quickstart.md), build the binary and the containerized scenario. The acceptance test creates its own temporary space and deletes only the primary directory it just created. The output path is displayed before the test.

```bash
sortie=$(mktemp -d)
docker compose -p gazsim build back
docker compose -p gazsim run --rm --no-deps -T -v "$sortie:/out" back sh -ec '
  cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
  cargo build --locked -p gazflow-study --example surveillance42
  cp target/debug/gazflow-back /out/gazflow-back
  target/debug/examples/surveillance42 backup > /out/backup.json
'
bash docs/testing/reprise54/recette.sh "$sortie/gazflow-back" "$sortie/backup.json"
```

## Scope

The benchmark uses isolated processes and configurations on the same host. Commands remain off the network. Sudden shutdowns stress the process publication boundaries. Network latencies, partitions, power outages, recovery of restored volumes, and correlated site losses remain to be measured on a separate platform. The choice of active site is a barrier for cooperative commands accessing the same volume version. Access rights and resistance to divergent two-copy volume states are deployment-dependent.

Storage contains the full byte content of the GFS2 request. The synthetic source is separated from the log, and the series measurements are known in advance. Real-time collection of new measurements, mapping changes, and a third-party collector remain to be implemented. The engine's receptions and acknowledgments are simulated. The publication delay of the marker measures log durability, and synthetic receipt timestamps measure series events.

The selected option retransmits and revalidates a complete copy in batches. Version and interrupted temporary files occupy space on the volume. These should be stored on a dedicated volume, and batch frequency, retention, and pre-load space should be sized prior to load operation. A missing marker on an already-used volume requires recovery of the trust state. Multi-site qualification and SIMONE parity remain open.
