# D07 · Operational connectors on isolated bench

The acceptance test F3 connects three local sources to contract [D01](replay-d01.md), then publishes a decision result to a simulated collector. The benchmark uses open or synthetic time series. The delivered reference case is synthetic. The Rust bridge directly calls `gazflow_study::measurement_replay` to check the archive, convert values and uncertainties, apply revisions, and compute gaps.

## Run the reference case

From the root of the depot, have access to the local project image and its Cargo caches. The acceptance test requires Python 3.11 or higher with SQLite 3.37 or higher. Keep compilation within the shared CPU budget of the machine. The server and client use the container's local loop.

```bash
docker run --rm --network none --pull never --cpus 2 \
  --mount "type=bind,src=$PWD,dst=/app,readonly" \
  --mount type=volume,src=gazsim_cargo-registry,dst=/usr/local/cargo/registry \
  --mount type=volume,src=gazsim_cargo-git,dst=/usr/local/cargo/git \
  --mount type=volume,src=gazsim_d07-target,dst=/build \
  -e CARGO_TARGET_DIR=/build -e CARGO_BUILD_JOBS=2 \
  -e RAYON_NUM_THREADS=2 -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 \
  -w /app/back --entrypoint bash gazsim-back:latest -ec '
    cargo build --offline --locked -p gazflow-study --example replay_d01 --example replay_d07
    cargo build --offline --locked -p gazflow-server --bin gazflow-back
    python3 -B /app/scripts/d07/recette_d07.py \
      --server-bin /build/debug/gazflow-back \
      --replay-bin /build/debug/examples/replay_d07 \
      --replay-d01-bin /build/debug/examples/replay_d01
  '
```

The acceptance test creates identities and disposable databases, launches a protected server, and runs integration tests. It also checks for rejection after server shutdown and on a locally started instance without protection. Temporary directories are deleted after the acceptance test. `python3 -B -m unittest discover -s scripts/d07 -v` executes unit tests for sources and the authorization client in the absence of integration variables.

## Acceptance test startup time

The benchmark waits at most ten seconds for port announcement, then queries `/api/health`. Before opening the port, the server computes the executable's fingerprint to identify persistent studies and tasks. The [development configuration](../../back/Cargo.toml) optimizes compilation of library `sha2`. The acceptance test preserves its deadlines, the same algorithm, and full file reading. The production profile remains unchanged.

On the test machine, two development executables with `nlp-ipopt` and their symbols weighed respectively 330,385,744 and 330,772,904 bytes. Versions A and B were alternated in the order A, B, B, A, A, B, B, A, under a two-CPU quota, with a test database and identity created on each launch. The elapsed time spans from launch to HTTP 200 response, with journal reading every 10 ms.

| Compilation of the library | Elapsed time (s) | Median (s) | Including fingerprint calculation, median (s) |
|---|---|---:|---:|
| A, development version of `63bf6b7` | 5.473 · 5.369 · 5.372 · 9.597 | 5.422 | 5.396 |
| B, same code with `sha2` optimization | 0.226 · 0.246 · 0.257 · 0.267 | 0.252 | 0.226 |

To isolate this step, activate `RUST_LOG=info,gazflow_admission=debug` at startup in a fresh directory using dynamic porting. The [identity log](../../back/crates/gazflow-server/src/api/v2/study_archive.rs) records the duration in microseconds at line `engine-identity-us`. For each of the eight passes, the reported value matches `sha256sum` on the corresponding executable. The 16 D07 tests and the two rejections after replay pass for A and B. This local check does not identify the cause of the observed delay overrun on the [integration server](https://github.com/Improba/gazflow/actions/runs/50893134980/job/157094234668). It neither measures simulation time nor startup time in production.

## Inputs and mappings

- `historian` reads a JSON package table. `scada-sim` reads a UTF-8 JSON package per line. `sqlite` reads an ordinary table `measurements(sequence INTEGER PRIMARY KEY, payload TEXT NOT NULL)`. The SQLite sequence is contiguous from 1. Each `payload` contains the same JSON object. Provide a consistent and closed copy, then keep it fixed throughout the reading process. The connector opens it in mode `ro` and immutable. A WAL, SHM, or adjacent journal file, or an observed file change during reading, triggers a rejection.
- A package inherits the fields of event D01, replaces `sensor` with `point`, and adds the source unit `unit`. The measurement and reception timestamps remain those of the package. The point, its unit, and expected fields are verified before replay. The units D01 and their authorized aliases are listed in `connecteurs.py`. For example, `bar(a)` designates `bar_abs` and D01 converts this measurement to Pa absolute. A manometric base pressure triggers a rejection.
- The correspondence file `gazflow-d07-mapping/v1` contains the metadata `archive` for D01, as well as the object `points` indexed by source name. Each point specifies `input_unit`, an object `sensor` for D01 with a unique identifier, location, and origin, and `max_age_ms`. The generator produces a complete example.
- The [protected service D06](access-and-restore-d06.md) identifies the caller by its token and authorizes each operation. `reader`, `editor`, `validator`, and `admin` can read. `editor` and `admin` can publish a marked result `unapproved`. A rejection, an unprotected mode, or a lost connection blocks the operation before access to data. Indicate the local loopback address and the token file at the client. The address must designate the trusted service of the benchmark. Restrict system-level permissions for access to tokens and local files. Each replay output and each collector uses a new directory. Input files are opened for reading. Publication writes only `results.json` into the local collector's directory.

## Examine the results

`observations.json` is directly readable by D01. `replay.json` contains the normalized measurements available at decision and at closure, the gaps, the arrival log, and the recovery point D01. The same prefix and final result are verified during continuous replay and after restoration.

`journal.json` indicates the replay outcome, the fingerprints of both outputs, the units, the quality of each package, and its reception delay. For each point, the decision age is calculated from the timestamp of the last received revision. The log separates a point with no data, unavailable quality, fresh data, and expired data. A quality `suspect` remains observable with its indicator D01. With a 60-second limit, a 60-second-old measurement is considered fresh, and a 61-second-old measurement is considered expired. The published result contains only the latest available readings at decision and their freshness states.

The log D07 v3 links `observations.json`, `replay.json`, and `ingest-context.json` by their fingerprints. The context contains the ingestion authorization recognized by D06 and the fingerprint of `mapping.json`. The latter preserves the bytes of the used correspondence, including age limits. After replay, the connector computes the SHA-256 of the canonical JSON log before adding the field `attestation`. D06 records this fingerprint under the initial authorization within the same transaction as the attestation request status. The connector appends the receipt to the complete log.

Publishing to the simulated collector requires a complete v3 dossier. It performs fingerprint, identity, and consistency checks, then recalculates freshness from the replay decision. It submits to D06 the fingerprint of the proposed file before adding the `attestation` field, together with the ingestion receipt and its fingerprint. D06 retrieves the ingestion attestation and original audit decisions before issuing the publication attestation. A discrepancy leaves the collector without output, even after coordinated rewriting of local files. The v3 `results.json` file reuses the recalculated freshness, the journal fingerprint, authorizations, and both D06 attestations. Readers D08 and D09 also use the local dossier controls. To publish an older replay in v1 or v2 format, re-ingest from its preserved inputs using the protected service.

The cut closes the simulated SCADA file after packet 40. The transport recovery point preserves the byte offset, the next packet number, and the fingerprints of the prefix and source. Reopening checks the prefix and resumes at packet 41. The journal records the simulated cut delay and measures the local recovery delay until the first subsequent frame. The cut does not wait five seconds on the system clock. The benchmark preserves source timestamps to compare transport events exactly.

The reference case R15 provides 105 arrivals, 100 unique identifiers, five retransmissions, and a late correction. The acceptance test verifies byte-by-byte identity of the archives and results across the three transports, the stability of the input files, and rejections on unknown point, invalid unit, contradiction D01, unauthorized role, non-compliant SQLite source, and modified flow at restart. The original acceptance test D01 also covers repeated local time and provides 148 log entries. In D07, its metadata and events are identical after adaptation, and the final log is equal to that of the original replay.

## Proof limits

The verification covers a local historical export, an SQLite snapshot, and a fictitious flow, with a connection cut occurring during execution. Process restart, long-term load, and redundancy fall under D09. The scope is limited to the local benchmark and the simulated collector. The result preserves the `unapproved` status.

The D06 registry and its audit database constitute the trust reference. Each authorization may be used for only one attestation. A restoration containing the ingestion receipt may verify it. An independent base or an earlier snapshot prior to the attestation rejects it. The receipt binds the manifest submitted by the authorized client. The reliability of input observations and the persistence of the local file depend on the source and the bench station.
