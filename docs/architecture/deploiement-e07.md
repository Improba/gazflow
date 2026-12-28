# E07 Linux test bench deployment and maintenance

The [E07 acceptance test](../testing/deploiement-e07.md) checks first startup and data compatibility in an isolated Linux container. The `gazflow-back` development binary supports both modes. The image, executables and demo data stay local. This test validates neither an installable desktop distribution nor service availability in production.

## Choosing the access scope

| Mode | Configuration | Limit |
| --- | --- | --- |
| Local | New database specified by `GAZFLOW_DB_PATH`, without a registry. Check `GET /api/v2/identity` and verify that `protected` is `false`. | Anyone who can reach the port can write through the local API. The test bench publishes no ports. |
| Protected server | Explicitly specified database and separate read-only registry via `GAZFLOW_ACCESS_FILE`. Check HTTP 401 without a token, then the recognized identity and role. | Permissions apply to the entire database. There is no isolation by package or organization. |

The [D06 registry](../testing/access-and-restore-d06.md) and [API v2 extensions](../contracts/openapi-v2.yaml) describe permissions by operation. Each of the two E07 editors has a separate identity. Readers can view exports and archives. Replay creates a study and requires write permission. Access to versions and the log requires the administrator role. Local backup and restore commands rely on file system permissions.

Keep the binary, its fingerprint, calculation dependency versions, [license terms](../../LICENSING.md) and network provenance. Preserve the identity registry and networks installed outside the database separately. Exclude secrets from support reports.

## Distinguishing versions

| Object | Compatibility decision |
| --- | --- |
| SQLite database | Binary `4d975b4` writes schema 3. D06 migrates copies to 4 and D07 attestation migrates them to 5. Protected mode persists after activation and restoration. Version 5 adds the registry of connector authorizations and attestations. |
| Study package | The benchmark executables retain the [gazflow-study/v1 format](../contracts/study-v1/README.md). Replay verifies the manifest and five files before running the receiving engine. An unknown version or incorrect fingerprint blocks publication. |
| Result export | The reader accepts `gazflow-export/v1` and `gazflow-export/v2`. Legacy exports remain labeled unsuitable for comparison. An export alone lacks the complete replay inputs. |
| Queued calculation | [B11](../testing/campaigns-b11.md) checks the binary fingerprint. Complete affected calculations or preserve their inputs, coverage and engine before switching executables. |

## Preparing a reversible upgrade

1. Suspend submissions, review work in progress and stop the test instance. Record IDs, statuses and latest revisions. Keep the inputs required for unfinished calculations.
2. Take a database snapshot before the new server opens it. The `backup` command in binary 5 accepts schemas 3 and 4. Keep the snapshot and manifest together and restore to a fresh target reserved for testing. Restoration preserves the snapshot schema. Opening the database with the service then triggers migration.
3. Start the new service on the copy with the registry. Check the version and permissions and verify that results, ZIP files and the current revision are preserved. When upgrading from 4, also check D06 decisions and the protected log. Keep the original database offline.
4. If two editors start with the same network fingerprint and submit different content, the second save must fail with HTTP 409 on `base_sha256`. Read the stored state again and compare changes before submitting a new version. The fingerprint covers content. Two revisions with identical content can share a fingerprint.
5. To roll back, stop the new service and capture its writes. Restore the initial backup to a fresh target at schema 3 or 4 and use the matching binary. Use the D06 registry for a protected schema 4 snapshot. Isolate the schema 3 copy on the test bench without external access. Writes and attestations after the first snapshot remain in the recent backup for reconciliation.
6. After restoring a version 5 snapshot, use binary 5 and verify that the D07 registry recognizes an attestation from the snapshot. The service checks the fingerprint against its audit trail before attesting publication to the simulated collector.

## Support package

Keep the JSON report, executable fingerprints, manifests, schema version, failed step, rejection fields and expected network revision. Redact tokens, request bodies and confidential study data. Distinguish migration incidents, permission denials, edit conflicts, package incompatibilities and calculation discrepancies. The [project terms](../../LICENSING.md) govern contractual support coverage.
