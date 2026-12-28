# Service continuity on isolated bench D09

## Criteria set prior to testing

The [encrypted protocol](../../scripts/d09/criteres.json) relates to the Linux development binary on a fictitious pipe and simulated inflows. The acceptance test creates a protected base and temporary identities. It does not address any installation. The measured durations are laboratory objectives, excluding compilation.

| Measurement | Expected verdict |
| --- | --- |
| Consumer load B11 | One ODRÉ day in calculation with at least two durable blocks and eight studies simultaneously pending. Each submission is accepted within five seconds at most. |
| Restart after forced shutdown | At most twenty seconds until the first protected consultation on the restored copy. Return to a full day within 180 seconds at most, including a 60-second waiting period. No modification of the lease. |
| Coverage | Two attempts for the interrupted day. Same block fingerprints, same steps, same 24 hourly outputs, and same balance as the continuous day. The eight pending studies remain identifiable. |
| Data loss | No job, block, or audit event from an absent or modified snapshot during restoration. A voluntary submission after capture must be missing. Count separately the traces and blocks generated between capture and failure. Make the missing period visible before resubmitting. |
| Access | Starting without a registry is rejected on the protected copy. Anonymous reading and writing by a reader are rejected, including after restoration. |
| Synthetic decision | Require four rejections without effect followed by a single approval authorized. Recover the revision and the five audit events from the capture, the offline copy, and the restored service. |
| Revisions | Modify the network during computation, reject a submission on the old fingerprint, then restore the topology. Fixed demands retain their inputs. Modify the freshness limit of pressure point D07, verify its effect, then return to the initial setting. Reject an inconsistent unit change. |
| Collection | After process interruption at package 40, reconstruct the full replay on a copy of the same source within ten seconds at most. Wait for 105 packages, 100 identifiers, and an archive identical to the continuous run. Reject a source or configuration modified during the stop. |

The load targets the single consumer of the server. No admission or disk occupancy ceiling is derived from the queue. A day represents simulated time. Restoring a copy after the first process stop qualifies cold start on this benchmark. Continuous replication, automatic switchover, multi-day uptime, and industrial availability remain open.

## Replay

The benchmark uses [the durable queue B11](campaigns-b11.md), [the permissions and backups D06](access-and-restore-d06.md), [the reference case D07](connecteurs-d07.md) and the pipeline from the corpus A02. The incomplete horizon and the missing time slot follow the principle of visibility of missing elements from the [cyclic benchmark D04](anticipation-d04.md). The D09 time slots are independent transient calculations B11. They do not trigger state reconstruction D02 or forecasts D04.

In a disposable Linux backend container without external network, mount the sources, scripts, contracts, and fixtures from the same repository state. Apply the [shared CPU budget](../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization). Use Python 3.11 or later and a new log path. From `/app/back`, execute the following commands.

```bash
python3 -B -m unittest discover -s /app/scripts/d09 -v
cargo build --offline --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
cargo build --offline --locked -p gazflow-study --example replay_d07
python3 -B /app/scripts/d09/continuite.py \
  target/debug/gazflow-back target/debug/examples/replay_d07 /tmp/d09.json
python3 -B /app/scripts/d09/admission.py /tmp/d09.json
python3 -B /app/scripts/d09/decision.py /tmp/d09.json
python3 -B /app/scripts/d09/rapprochement.py /tmp/d09.json
python3 -B /app/scripts/d09/test_rapprochement.py /tmp/d09.json
```

The script launches only its child processes into a temporary directory, using system-assigned ports and disposable identities. An immediate reader interruption is injected right after writing the D07 cursor. A second process performs data, prefix, and matching fingerprint checks, then re-reads the source from the beginning. This full replay requires preserved historical data. The delay `connector.restart_s` spans from cursor control to result reading, once the service has recovered. The matching changes between two collections while the server is running. Report D09 v2 also verifies that an authenticated ingestion prior to saving can be published to the simulated collector after restoration.

The reference and interrupted calculation use the ODRÉ ramp profile, with a maximum step of 60 seconds and cells of 1,000 meters. After observing the second block or a subsequent block, the benchmark submits eight five-minute studies, then increases the elevation of a node in the synthetic network by one meter. It requires HTTP 409 for the previous fingerprint and restores the network to its initial version before saving. A ninth time slot is submitted afterward. The script abruptly terminates its private server during daily computation. It uses maintenance commands D06 to restore a distinct database and allows the B11 lease to expire without modification.

## Synthetic decision and audit

Before load, a temporary editor directly produces a five-minute archive with the inputs of `slot-0`. This separate execution does not go through the queue B11. The reader and editor cannot approve (403). The validator cannot assign the author to the request (400) nor approve another fingerprint (409). The benchmark re-reads the still-empty decision after each rejection. It then requires validator approval of the correct revision (200).

In `approved_decision`, the five HTTP identifiers are compared against the log read by the administrator. The author, role, route, status, timestamp, and approval reference must match. The logged route is a model without a study identifier. The link to the archive is established via the approval line and its unique audit identifier. The benchmark recalculates revision D06 from the binary fingerprints of the exact JSON and ZIP files. It also compares the fingerprints of the decision, events, and decoded result before saving in both SQLite copies, and after restart, without reapproving.

The re-read D10 checks all announced approvals. It accepts previous reports without decisions. To require the new reference, launch `decision.py` as well. The report enables detection of internal contradictions. Without the temporary SQLite files, it neither allows re-extraction nor authenticates the producer. This automated decision on the benchmark does not bind anyone and is invalid as a business-level approval for plans D08.

## Read the proof

The JSON report is also written in case of controlled failure. First consult `passed`, `stage`, `failure` if available, and objectives `criteria`. The fingerprints of the executables and the criteria file, along with CPU affinity, identify the benchmark. Delays originate from the pilot's monotonic clock. The slot queue delay is based on Unix seconds from the server.

| Field | Interpretation |
| --- | --- |
| `inventory`, `loss_after_capture` | The inventory compares each row of the jobs, blocks, and audit tables in the snapshot, the stopped source, and the restored copy before it is opened to service. Missing identifiers belong to the source. A restoration may reassign an audit identifier later than the capture time. Preserve the origin of each log. |
| `coverage_at_restart` | The `running` status can survive until the end of the lease period. The last second of the last durable block is the only observed coverage upon re-opening. The residual is not considered a achieved result. |
| `gap_at_restart`, `slots` | The slot accepted after capture is missing during restart. The pilot retains the request and its fingerprint outside of SQLite, signals the gap, then resubmits it twice with the same key and requires a single execution on the new database. No autonomous recovery is derived. |
| `reference`, `resumed` | The fingerprints cover the complete blocks, including time and outputs, and the final result, excluding the execution identifier. The check requires the same inputs and the same balances. |
| `read_recovery_s`, `day_recovery_s` | From the stop signal to the first authorized access to the calculation or the convergence of the day's run. Restoration, inventory checks, and startup tests without logging are included. |

## Admission and restart, measurement date: December 17, 2026

**One instrumented execution per version.** On this synthetic debug profile with `nlp-ipopt`, the 13 admissions of the corrected version respect the five-second ceiling. The imprint computation is moved to startup and remains within the restart time limit. Measurements are insufficient to establish a latency percentile or a global gain. A prior uninstrumented execution had recorded a maximum of 6.535 s, but could not attribute it to a specific request.

| Measurement in seconds | Before | After | Ceiling |
| --- | ---: | ---: | ---: |
| From the first server startup to the HTTP announcement | 0.021 | 7.330 | 15 ms for the probe |
| From the restored server startup to the HTTP announcement | 0.020 | 6.825 | 15 ms for the probe |
| Binary imprint, first process | 6.262 | 7.306 | |
| Binary imprint, restored process | 6.690 | 6.800 | |
| Slowest admission | 6.301 | 0.01921 | 5 |
| Failure until authorized prefix reading | 0.056 | 6.866 | 20 |
| Failure until full day completion, including the lease | 64.972 | 64.048 | 180 |
| Restart of D07 collection | 0.097 | 0.101 | 10 |

Both versions use the same driver, the same criteria, the same connector, processor affinity on cores 0, 1, 3, and 6, a single consumer, and a completed compilation prior to each measurement. The startup probe times the process creation to HTTP detection, polling every 20 ms. The post-failure read delay starts before forced shutdown and includes the restored server startup.

### Cost per admission as seen by the client

| Process and request | Before, ms | After, ms |
| --- | ---: | ---: |
| Initial, `reference` | 6 279.525 | 14.697 |
| Initial, `cold` | 18.791 | 19.207 |
| Initial, `slot-0` | 12.833 | 14.287 |
| Initial, `slot-1` | 12.511 | 13.745 |
| Initial, `slot-2` | 12.016 | 12.909 |
| Initial, `slot-3` | 11.801 | 14.544 |
| Initial, `slot-4` | 12.042 | 15.851 |
| Initial, `slot-5` | 15.215 | 13.270 |
| Initial, `slot-6` | 12.489 | 13.078 |
| Initial, `slot-7` | 12.822 | 12.281 |
| Initial, `slot-after-snapshot` | 12.506 | 13.346 |
| Restored, new submission of `slot-after-snapshot` | 6 300.669 | 14.548 |
| Restored, voluntary duplicate of `slot-after-snapshot` | 18.694 | 10.427 |

With `RUST_LOG=info,gazflow_admission=debug`, the server logs accumulated durations without task identifier or submitted content. The [pilot](../../scripts/d09/continuite.py) correlates markers in arrival order on this single synchronous client-server benchmark. The two sections of `admission_observations` provide startup time, computation time for the fingerprint, and the chronology of each accepted submission. The fields of `server_us` detail the transition to blocking processing, access to the network and its revision, acquisition of the binary identity, serialization, and fingerprinting of inputs, study validation, durable writing, and then re-reading of the ticket. SQLite durations encompass waiting for the lock. The remainder of client time, `outside_handler_s`, includes among others the HTTP protocol and access controls.

Before correction, the first admissions waited respectively 6,263,570 and 6,283,346 µs for binary identity acquisition. Validation took 1,053 and 1,105 µs, while writing took 4,373 and 4,658 µs. The identity is shared between consumer and HTTP processing. A call may wait for the completion of a calculation started by another thread. Thus, the waiting duration and shared computation duration may overlap and should not be summed.

The server binary now initializes the identity only once before opening HTTP listening. It reuses the same SHA-256 from the currently running image, read under Linux via `/proc/self/exe`. Backup and restore commands do not perform this calculation. An unavailable fingerprint continues to block durable admission. Among the 13 admissions after correction, reading this identity took at most 3 µs. The [regression check](../../scripts/d09/admission.py) rejects late initialization for each of the two processes, verifies the observed fingerprint against the provided binary at the benchmark, and retains verdict D09. It fails on the pre-corrected reference case and succeeds after correction.

### Result identity and limits

In both tests, four blocks were durable during the failure, covering 3 780 s. The copy restored exactly its ten tasks, 96 blocks, and 18 audit entries. The same time window is missing in both tests. A link with a journal entry is not established by these previous reports. Both daily attempts resulted in 92 blocks, 1 463 steps, and 24 outputs over 86 400 s. The fingerprints of the blocks and the final result are identical between reference and replay and between the two versions. The D07 replay produces the same fingerprint for 105 packages and 100 unique events. Fixed inputs include the server identity and thus differ between the two binaries. The inventory fingerprints must match between capture and restoration within each test.

| Object | SHA-256 |
| --- | --- |
| Unchanged criteria | `a352dd76056d6dc167071e14443e66981ce4786320422a13d19b9fcbe77ef1c3` |
| Instrumented server before | `ec4d98ed1647b9a910d056d9df7027ff8322507d2524530a1330b98db1f51137` |
| Instrumented server after | `4ce825989d0cdd1f7b820911dcfa2ef0581e584a1873775640a803c9bf6ec8c6` |
| Daily blocks | `9e75bef0916e00912952f380cbdd5047d0b78e0e956719feb53bd9b91963c5fe` |
| Hydraulic result | `eaec882150de1839c492dd6babd85c037a6d3aef7dbf6f979bc42745f5d5ab62` |
| D07 replay | `e2fd69fc7c1c02732c15f5d2864f33fc005540c6ab9294424d0bb4fa1b451827` |

## Align journal entries after capture

The simultaneous loss of a task and an audit is insufficient to associate them. In the D09 report of 17 December 2026, SHA-256 `635fe80fd092e743e5bb7e7ea7355a9284e6b290897b9eb18bdd2249c94b7023`, the capture contains 10 tasks and 25 audits. The stopped source contains 11 and 26. Task `slot-after-snapshot` is missing at replay and then submitted twice. Entry 26 is also missing. This report does not retain the HTTP submission identifier. Its association with entry 26 remains undemonstrable.

The [complementary reader](../../scripts/d09/rapprochement.py) returns code 1 for this historical proof, code 2 in case of contradiction, and code 0 for a complete match. The [counter-test](../../scripts/d09/test_rapprochement.py) modifies only in-memory copies. The complementary check is added to the D09 and D10 acceptance tests.

* The benchmark retains the pilot still in memory and the two stopped private databases. It keeps the task identifier, the request fingerprint, the SHA-256 of the fixed server inputs, and receipt `X-Gazflow-Audit-Id`. The audited path does not contain the task key. The receipt allows comparing the response to the correct journal line. The same number can be reused after restoration, for example for the first anonymous access refusal. `job_reconciliation` distinguishes the two origins.
* Before re-emission, the benchmark requires the absence of an HTTP 404 on the copy, a source with zero pending attempts, unchanged decision and its log, a receipt and request that are consistent. Two identical POST requests must then yield two distinct receipts but only one calculation attempt. After measuring the delays, the same key with a different schedule must trigger an HTTP 409 conflict on the field `id`. The result must remain unchanged. No approval is re-emitted.
* An operator may retain its own requests and receipts outside the database. An administrator may read the log of the active instance. If the source is lost, its content after capture remains unknown. In the absence of a receipt, an exploitable source, or certainty regarding an execution or a decision, suspend all new emissions and related publications, and then instruct the deviation. Keep the two logs separately. Never recreate an audit line or reissue an approval based solely on a number.

This reference case concerns a local computation task with no external effect. Fingerprints enable detection of internal inconsistencies. They do not authenticate a report and provide no guarantee of unique delivery to a third-party system.

## Rollback

Preserve the halted source, the capture, and the external list of requests as long as the write reconciliation is incomplete. Block publications if the protection, an inventory, or a fingerprint differs. To return to the previous topology, submit its content indicating the current network's fingerprint. After a conflict, re-read the active revision. For matches, retrieve the previously verified file from the collection and initiate a new replay. If another binary is required, restore its compatible backup and requalify the prefix. B11 verifies the binary before reconstructing interrupted calculations. Do not delete leases or rewrite tables to accelerate recovery.

During the supplementary test on December 18, 2026, receipt 26 from the source corresponds to the task subsequent to capture. Receipt 26 from the restored instance belongs to an anonymous control. The new submission, its repetition, and the conflict are identified by receipts 37 to 39. The seven individual contradictions introduced into separate report copies are rejected.
