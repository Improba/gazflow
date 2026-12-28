# E07 · Installation, migration, and rollback on Linux

The acceptance test targets only the Linux container backend. It uses the public GasLib-11 network and fixed demonstration commands. Original files are read from a read-only mount. Working directories, identities, SQLite copies, archives, and server logs are ephemeral. The report contains only checks and fingerprints, without tokens or topology.

## Criteria

| Step | Mandatory check |
| --- | --- |
| Previous binary | Create a SQLite 3 database with a daily study 1 800s and a network modification. Capture a ZIP and two revisions, including the initial state. |
| Local D06 binary | Start without a registry on an empty database, verify the local mode, and generate the 1 800s point study in schema 4. |
| Protected clean installation | Start without installed network or prior results. Read a synthetic export v1 and exports v2. Replay the two ZIP files. Require identical values, steps, balances, and calendars, excluding local identity. Verify the fingerprints of source and destination executables. |
| Rejection | Reject replay by a reader with HTTP 403. Reject with HTTP 400 a corrupted piece and a fictitious version manifest unknown to the system. Verify the rejection field and the absence of publication. |
| Proof 3 to 4 | Restore backup 3 to a new copy. Verify transition to 4 upon protected opening. Compare ZIP bytes, export values, and network revision with the source. |
| Two editors | Trigger two simultaneous requests from the same fingerprint, over two connections and with two identities. Require a success 200 and a conflict 409, one new revision, the correct parent, and two consistent audit entries. Verify the retained revision after restart. |
| Rollback 4 to 3 | Verify explicit rejection of a copy 4 by binary 3. Restore the prior capture to another target and reopen with binary 3. Verify the archive, export, revision, and number of excluded writes. |
| Migration 3 to 5 | Start from backup 3, open directly with binary 5 in protected mode, and verify the ZIPs, results, revision, and original table rows. |
| Migration from 4 to 5 | Prepare a protected copy 4 with D06 approval. Capture its audit, then verify the approval and historical records after migration to 5 and after restoration. |
| Reject and restore for 5 | Reject a copy 5 by each binary 3 and 4 with schema diagnosis. Verify the fingerprint of the rejected copy. Restore the capture 5 and verify its attestation. Restore separately the captures 3 and 4 and re-read them with their own binaries. |

The contract of the two ZIP files is `gazflow-study/v1`. The executables are identified by their SHA-256. The historical export v1 remains labeled non-comparable. Branches to 5 reuse existing archives. They perform writing and re-reading of an attestation on the same benchmark, using a test manifest derived from ZIP E07. The [maintenance procedure](../architecture/deploiement-e07.md) specifies rights and reversibility.

The historical proof from 3 to 4 has reached `passed=true` and `stage=complete`. Its return capture 3 excludes an additional archive, a revision, and five audit events, while preserving the ZIP and the initial result. The preserved report `gazflow-deployment/v1` for this campaign carries the SHA-256 `a91b7411fc6dbc7fb3b9a7541984d1f6a62d1e948447ac13ed0f3106803dd4d7`. Both new migrations require their own measures.

## Offline reproduction

Prepare three executables in distinct compilation targets. Schema 3 comes from Git `4d975b4`. Schema 4 comes from integration D06, `work/integration` for this campaign. Schema 5 comes from attestation lot D07, `work/attestation` for this campaign. Compile each copy in the project's development container with its own `Cargo.lock`, the file `LICENSE`, the frontend fixtures, and Cargo caches. From the directory `back` of each copy, set `GAZFLOW_BUILD_REVISION` to the full SHA of the copy itself, or leave this variable absent if the revision is not identifiable.

```bash
cargo build --offline --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
```

The control uses three absolute or volume Docker paths: `CIBLE_SQLITE3`, `CIBLE_SQLITE4`, and `CIBLE_SQLITE5`. The local image must contain Python 3.11 or later and the dependencies of the three executables. From the root of copy E07, verify that the [shared budget](cpu-budget.md) allows a CPU quota of two cores for this control, without reserving any cores. Adjust the quota and workers to match the allocated capacity. The report must be nine. To reproduce only the historical report `gazflow-deployment/v1`, omit option `--sqlite-five` and the corresponding mount. The full recipe uses format `gazflow-deployment/v2` and preserves the fields from proof 3 to 4.

```bash
: "${CIBLE_SQLITE3:?}" "${CIBLE_SQLITE4:?}" "${CIBLE_SQLITE5:?}"
RAPPORT_E07=$(mktemp -d)
docker run --rm --network none --pull never --cpus=2 \
  -e RAYON_NUM_THREADS=2 -e TOKIO_WORKER_THREADS=2 \
  -e OMP_NUM_THREADS=1 -e OPENBLAS_NUM_THREADS=1 -e MKL_NUM_THREADS=1 \
  -v "$PWD:/app:ro" -v "$CIBLE_SQLITE3:/v3:ro" -v "$CIBLE_SQLITE4:/v4:ro" -v "$CIBLE_SQLITE5:/v5:ro" \
  -v "$RAPPORT_E07:/results:rw" -w /app/back --entrypoint bash gazsim-back:latest -ec '
    python3 -B -m unittest discover -s /app/scripts/e07 -v
    python3 -B /app/scripts/e07/deploiement.py \
      /v3/debug/gazflow-back /v4/debug/gazflow-back /results/e07.json \
      --sqlite-five /v5/debug/gazflow-back
  '
cat "$RAPPORT_E07/e07.json"
```

The order of the executables is significant. Catalogue `back/dat` must contain the necessary GasLib-11 files. The first instances use this catalogue via a private directory symlink. Replay and migration instances start without an installed catalogue. The pilot selects ephemeral ports, uses only the local loop, and terminates its own child processes.

The report indicates `passed` and `stage`. A controlled failure adds `failure`. For proof 3 to 4, compare `before_upgrade` and `after_upgrade`, then read `rollback.excluded_since_snapshot`. For each path to 5, read `sqlite5_migrations`, the diagnostics `downgrade_refusals`, the attestation verification, and the return schema. The delays `rollback_s` cover each restoration and a verified read, excluding compilation and backup. The benchmark covers these Linux executables and their disposable data copies.

## R22 on a protected clean installation in schema 5

This extension requires the three Linux development executables `nlp-ipopt` below. Version 5 of this recipe is that of `ce23221`. Before any startup, the pilot verifies the fingerprints of the executables in the specified order.

| Role and base schema | SHA-256 of the debug binary |
| --- | --- |
| Day, source 3 | `b20f565bdcfd566d7e26d3c43cab75a743a9da5914128cf1bcdb489f9866d4ee` |
| Pointer, source 4 | `0367c5ece9d414bf5dd3c9d8ac9bc632a7c6f3c661518997c2dbb96d8d6e8e0c` |
| Clean target 5 | `ade24ee646a670364a441ad7dae13268cb02445c528bc9536777f9b33d4d03bb` |

Within the same isolated container, replace the pilot command with the following, using a new report and mounting the three executables in read-only mode. No replay of a previous report replaces the ZIP production.

```bash
python3 -B /app/scripts/e07/deploiement.py \
  /v3/debug/gazflow-back /v4/debug/gazflow-back /results/e07-r22.json \
  --sqlite-five /v5/debug/gazflow-back --r22
```

The `gazflow-deployment/v3` report preserves the historical path v2 and adds `sqlite5_fresh` after migrations and rollbacks. The target starts once, with a dedicated registry, no restoration or catalog. The two exact ZIPs of control `clean` are presented. For each, the reader must be rejected with 403. With editor role, a modification of `scenario.json` without updating the manifest and a version of unknown format must each trigger 400 for the correct reason. The database and catalog must remain empty of results and networks. Only the two intact rejections submitted by the editor must succeed. The administrator log must confirm the eight attempts. After shutdown, the SQLite verification requires schema 5, integrity of tables and foreign keys, two results and two ZIPs, no approvals.

Both sources share the format **gazflow-study/v1**. The SQLite schema and binary version change. The acceptance test demonstrates no conversion between ZIP formats. The four network, scenario, calendar, and publication pieces must retain the same bytes. The engine identity must match the new binary. Component fingerprints are verified on incoming and outgoing ZIPs.

Original values are compared field by field in canonical JSON without additional tolerance, excluding the local identifier. The `result_sha256_without_id` fingerprint covers this common scope. The `destination_result_sha256_without_id` fingerprint includes the two expected additional fields from the target. The origin UTC and its source must reproduce the scenario according to [A10](../../scripts/validate-demo-studies.py). The `initial_equilibrium` diagnosis must be positive. Relative pressure, volumetric density, and scaled residuals must remain between zero and the original model's relative tolerance. The relative mass imbalance must respect the continuity tolerance. Any other additional, missing, or modified field triggers a rejection.

Require `passed=true`, `stage=complete`, and two verified and published folders (`verified`, `published`). In case of discrepancy, retain the reason `failure`. The wall-clock duration `elapsed_s` covers the creation of the empty branch, startup, controls, shutdown, and SQLite re-read. Each `post_s` measures the HTTP replay with the response reading. These times exclude compilation and prior migrations. They are specific to the benchmark.

The empty branch remains executable. Sources and captures remain distinct. Their verified restorations within migration branches remain the only evidence of rollback. They include neither the studies nor the audit logs of the new target. Reports v1 and v2 remain reproducible without the `--r22` option.

During the Linux test on December 18, 2026, using the ce23221 binary, the clean installation verified and published both folders. Their origins use SQLite 3 and 4. The format of both archives remains `gazflow-study/v1`. Each origin returns a 403 error to the reader, a 400 error for the incorrect fingerprint, and a 400 error for the unknown version. The two authorized rejections return 200. The duration of the empty segment is 7.39 s. The two authorized requests take 0.076 s and 0.367 s respectively. These durations are laboratory observations.
