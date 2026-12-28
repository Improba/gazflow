# Sustainable executions and campaign B11

## Contract and restart

`POST /api/v2/jobs` takes `{"id":"mon-etude","request": ...}` where the request is from `/simulate/transient` with `delivery: batch`. The server validates inputs, freezes the network, options, declared origin, and the binary fingerprint. The same key and inputs produce the same execution. A difference returns 409. The file identifiers are distinct from the HTTP execution catalog and do not generate a ZIP.

`GET /jobs/{id}` exposes the expectation, attempts, and state. `completed` means the engine has rendered a verdict. See also `result.status`, `last_accepted_time_s`, events, and coverage. A partial integration may end with `not_converged`. A failure of the queue is represented by `failed`. `POST /jobs/{id}/cancel` is idempotent. It immediately closes writing and the computation cooperates with the next time step observation. Previously written blocks remain readable.

`GET /jobs/{id}/blocks?after=0&limit=4` reads up to 16 blocks per page. Follow `next_after`. The last visible block during a run is provisionally the last. Each block persists up to 16 time steps accepted, requested frames, and a fingerprint of the engine's detailed states, diagnostics, and balances, even outside the output grid. The last block may be incomplete. Frames will not be repeated in the final result. Counters and balances are read from this result.

Each new block contains `output_prefix_sha256`, a table of the same length as `outputs`, empty if the block publishes no frames. The entry at index i covers all time steps of the block from the first up to and including frame `outputs[i]`, including unpublishe steps. If this frame closes the block, the fingerprint equals `checkpoint_sha256`. Computation restarts from zero at each block. To compare the past up to an output, also verify the fingerprints of previous blocks and the alignment of schedules. An old block remains readable without this table. If a gap occurs within this block, its final fingerprint alone is insufficient to isolate the past.

The SQLite 3 migration adds a queue and separate blocks from previous results. A consumer per server shares the limit of concurrent computations. It holds a 60-second lease renewed every 15 seconds. Upon expiration, another consumer may resume the computation. Each write verifies ownership within the same transaction. An old attempt can no longer publish. To return to an earlier engine version, preserve a backup of the database before migration, then reopen this backup with the new version.

Restart is a **reconstruction from origin**. The server verifies the fingerprint of inputs and the binary, then replays the prefix to reconstruct the controller, modes, delays, parcels, and extrema. The output of each previously durable block must be identical byte by byte. Any divergence stops the restart. A step is counted only once in the result. This strategy incurs a new computation of the prefix and does not provide instant startup at the boundary. Blocks bound the size of a page in steps. Memory usage for meshes, events, transport histories, and calendars remains to be measured by study.

## Terminal control

With the local server running, prepare a JSON request file identical to that of `POST /simulate/transient` with `delivery: batch`. The [campaign client](../../scripts/gazflow-campaign.py) uses only the standard Python library. The default value of `--api` is `http://127.0.0.1:3001/api/v2`. Change the key to study a variant.

```sh
python3 scripts/gazflow-campaign.py submit variante-1 demande.json
python3 scripts/gazflow-campaign.py status variante-1
python3 scripts/gazflow-campaign.py collect variante-1 > variante-1.jsonl
```

`collect` waits up to 600 s by default. A JSON line per block is followed by a `job` line after verification of times, order, and quantities. A cut may leave an incomplete file, without a terminal line. The exit code is 0 for convergence, 1 for a client error or expired wait, 2 for a numerically unfavorable verdict, and 3 for cancellation or queue failure. `cancel variante-1` requests cancellation. The [architecture choice B12](../architecture/adr/b12-campagnes.md) indicates when to re-examine a command-line calculation without a server.

## Reproducible acceptance test

In a disposable backend container, after installing the GasLib-11 data, run from `/app/back` the following commands. The script creates its own database, starts the server on port 3018, and only terminates its child processes. The second instance starts without installed network data.

```sh
cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
python3 -B /app/scripts/validate-campaigns.py target/debug/gazflow-back /tmp/b11.json
```

First Linux test, development binary with IPOPT and a single simultaneous calculation. SQLite timestamps are in whole Unix seconds. Delays neither constitute a performance guarantee nor represent benchmark D14. The three queue folders have identical outputs and indicators as the synchronous HTTP path after removing the identifier.

| Case | Wait (s) | Duration since acceptance (s) | Blocks | Step | Outputs |
|---|---:|---:|---:|---:|---:|
| GasLib-11 daily, 30 min | 1 | < 1 | 1 | 6 | 6 |
| GasLib-11 peak, 30 min | 1 | 1 | 1 | 6 | 6 |
| ODRÉ, daily on fictitious pipe | 2 | 7 | 92 | 1 463 | 24 |

A forced shutdown after two blocks observed on ODRÉ required two attempts. The restart, including wait time expiration, took 72.03 s. The 92 fingerprints of the blocks match the continuous day, up to 86 400 s. Maximum RSS of the source process 43 272 Kio, second instance 40 376 Kio, database 409 600 octets. The [HTTP synthetic](../../back/crates/gazflow-server/tests/study_archive.rs) test replays recovery after a simulated process loss and then modifies a block to trigger a rejection. [Storage tests](../../back/crates/gazflow-server/src/store/jobs.rs) for conflicts, repeated cancellation, and pagination.

The second pass with the [client](../../scripts/gazflow-campaign.py) recovers the same frames and block fingerprints. It also controls two successive cancellations of a waiting task. The initial wait is set to 1 s for all three studies. The day restart took 88.46 s with workspace tests in progress. The maximum RSS values are 43 632 Kio and then 40 536 Kio. The two pass times are not directly comparable.

The [computation service](../../back/crates/gazflow-server/tests/stationary_service.rs) separately covers steady state and NoVa on daily and point-in-time basis, with or without IPOPT. Frozen commands remain replayable without native search. The persistent queue v2 is limited to transient trajectories.
