# Permissions, audit, and restoration D06

## Enable protected mode on a benchmark base

A new instance starts by default in local mode. Any user with access to the port can then modify studies. Reserve this mode for isolated environments. The service listens on all interfaces of the container. Restrict network exposure and origins at the proxy level, terminate TLS at the proxy, and pass the header `Authorization` through. The server accepts CORS requests and does not create any session cookies.

1. Backup the database before migration, stop any existing local instance, and reserve the SQLite file for a single service instance.
2. Prepare a JSON registry of maximum 128 KiB, readable by the service account and protected against unauthorized modifications. Mount it read-only and set `GAZFLOW_ACCESS_FILE` with its path within the container.
3. Start the service. A populated but missing, unreadable, or invalid registry blocks startup. As soon as the protected router is constructed, the database records this mode. It retains this mode after backup and restoration. A restart without a registry is then rejected, before relaunching the calculation queue.
4. Call `GET /api/v2/identity`. In local mode, the server returns `{"protected":false,"actor":null,"role":null}`. In protected mode, it responds with HTTP 401 due to an invalid token and returns, for example, `{"protected":true,"actor":"operateur-de-bac","role":"editor"}` with the corresponding token. To revoke or replace an identity, modify the registry and restart the service.

The registry contains between 1 and 256 identities. The unique identifier `id` accepts between 1 and 64 characters composed of ASCII letters, digits, `-`, `_`, `.`, and `@`. For each identity, generate at least 32 random bytes, encode them in base64url without padding, and retain only the SHA-256 fingerprint of the exact text, without line breaks. The field `token_sha256` is unique and contains 64 lowercase hexadecimal digits. Here is an example with a fictitious fingerprint to be replaced.

```json
{
  "principals": [
    {
      "id": "operateur-de-bac",
      "role": "editor",
      "token_sha256": "0000000000000000000000000000000000000000000000000000000000000000"
    }
  ]
}
```

The client sends a single header `Authorization: Bearer <jeton>`, with 43 to 128 characters in base64url without padding. Disable traces containing this header or the request bodies. The server ignores roles and identifiers sent by the client.

| Role | Permissions in protected mode |
| --- | --- |
| `reader` | Access networks, revisions, studies, exports, and progress, open a WebSocket stream, read a provided historical export, and export tables from a network. |
| `editor` | Read, import, and modify networks; launch, replay, and cancel studies. |
| `validator` | Read, launch NOVA validation, and approve the precise revision of an archived result. |
| `admin` | Perform all these operations, consult the audit, and supervise the service and storage versions. |

In the interface, the preparation pages remain accessible after login. The "Read" role can examine or compare results, resume a local draft, consult revisions, and export network tables. The commands for calculation, ZIP replay, import, and server saving indicate the required roles. The "Validation" role can launch NoVa, including in a batch composed solely of nomination validations, and approve a version in the Archives. The server verifies permissions on each request.

The public probe `GET /api/health` returns `ok`. All other operations follow the [v2 contract](../contracts/openapi-v2.yaml). Unversioned historical modification routes are not included. CORS preliminary requests `OPTIONS` provide no data access. Any new v2 route must receive explicit permission.

The WebSocket requires the same header at connection establishment. No URL parameter replaces the token. For browsers that cannot add this header to a WebSocket, use HTTP job tracking or batch result requests.

On the D07 benchmark, `POST /api/v2/connectors/ingest/authorization` grants all roles read access, while `POST /api/v2/connectors/publish/authorization` reserves simulated publication to `editor` and `admin`. Both empty calls redirect to `actor`, `role`, `audit_id`, and `grant_id` after durable authorization registration. Each `grant_id` opens a single certificate linked to the same actor, role, and operation.

`POST /api/v2/connectors/ingest/attestation` associates the ingestion manifest fingerprint with its original authorization. `POST /api/v2/connectors/publish/attestation` also requires a receipt and a matching fingerprint for an attested ingestion in the same database. The server records each attestation and its audit status in a transaction. It returns HTTP 409 if a link or fingerprint differs, or if this authorization has already been used. The connector then writes the output to the sole simulated collector. [Acceptance Test D07](connecteurs-d07.md)

## Examine a result and its log

1. In protected mode, read `GET /api/v2/runs/{run_id}/review`. The four roles jointly receive `archive`, the JSON export v2, and `review`, the decision on this version. Verify that `archive.result.run_id` and `review.run_id` match the requested identifier. Examine the result and retain `review.revision_sha256`. The fingerprint covers the archived JSON result and the study ZIP when it exists. The ZIP remains on the server.
2. After examination, a validator or administrator may send `POST /api/v2/runs/{run_id}/approval` with `{"revision_sha256":"<empreinte relevée>"}`. A discrepancy triggers HTTP 409. Identical requests, even concurrent ones, retrieve the first approval with its author, date, and audit identifier. This human decision applies to this specific version only. It does not constitute any scientific qualification.
3. As an administrator, consult `GET /api/v2/admin/versions` and `GET /api/v2/admin/audit`. The pages contain up to one hundred events in descending order. Pass `next_before_id` into parameter `before_id` to load the next page.

The protected archives page calls `/review` only once per opening. Operations `GET /runs/{run_id}/approval` and `GET /runs/{run_id}/export` remain available separately. The local mode page continues to read only the export. Grouped reading does not generate any approval.

To examine a standalone benchmark study, define `RUN_ID` and provide in `AUTH_HEADER` the path to a private file containing the full authorization line. Retain the raw response, without converting its numbers.

```sh
umask 077
curl --fail --silent --show-error --header "@$AUTH_HEADER" \
  "http://127.0.0.1:3001/api/v2/runs/$RUN_ID/review" > examen.json
jq -e --arg id "$RUN_ID" \
  'select(.archive.result.run_id == $id and .review.run_id == $id) | .review' examen.json
```

The server reads the result, the optional ZIP, and the decisions for this identifier within a single read transaction. It releases the connection lock before computing fingerprints, selecting the decision, and serializing JSON. A copy of the result and ZIP temporarily occupies memory proportional to their sizes. A consultation returns the corresponding result and decision.

At the time of approval, the server re-reads the content and computes its fingerprint outside the lock. It then opens an immediate write transaction, compares the bytes of the result and optional ZIP against the verified copy, and re-reads the decision before saving the approval and audit status. A concurrent content modification prevents writing, even if the size is identical. A deleted result triggers HTTP 404. After a conflict, reopen the result and restart the examination.

The SQLite 4 migration creates the journal, approvals, and protection indicators. The migration 5 adds connector permissions and attestations while preserving prior data. A backup v5 manifest includes these two categories. An incomplete or unknown migration history results in a rejection. The service logs HTTP 401 and 403 rejections on recognized routes and records a persistent entry before each authorized mutation or D07 request. The response returns `X-Gazflow-Audit-Id` when a line has been created.

The journal preserves dates, recognized identity and role, the method, the static route model, the server version, and the HTTP status. A failed authentication leaves identity and role empty. Tokens, token fingerprints, path parameters, query strings, and request bodies are excluded. The journal therefore does not allow each network modification to be linked to its specific object. An accepted job remains to be tracked via its identifier.

If the log is unavailable before processing, the associated request fails with HTTP 503. The final status of an approval and the decision are recorded in a single transaction. An authorization D07 succeeds only after journal finalization. For other mutations, an interruption or error after the action may leave a row without a final status. Check the database state before replaying such an action. Ordinary read operations remain possible without journal writing.

Monitor errors 503, finalization failures, and SQLite volume. The retention duration of events is that of the database. Define separately the retention duration of backups. Backup purging, immutable export, hot rotation, study-level permissions, and coexistence of multiple instances remain to be qualified.

## Backup and restore

The variable `GAZFLOW_DB_PATH` designates the active database, defaulting to `dat/scenarios.db`. Both commands take explicit paths. The backup directory and restore file must be new. Use existing parent directories, private ones, and those reserved for the operation.

```sh
gazflow-back backup dat/scenarios.db /sauvegardes/gazflow-2026-12-17
gazflow-back restore /sauvegardes/gazflow-2026-12-17 /bac-d06/scenarios.db
```

The backup control uses the SQLite consistent copy API, including if the source uses WAL. It publishes `studies.sqlite` then `manifest.json` together with the capture time, the SHA-256 fingerprint, the volume, the schema version, the protection flag, and the result, archive, revision, job, audit event, and approval counts. Store both files together with restricted permissions. An incomplete backup must be rejected. The manifest must originate from a trusted storage location.

Restoration verifies size, fingerprint, SQLite integrity, foreign keys, and inventory before installing the new file. It rejects any existing target or target accompanied by additional SQLite files. Restore offline. Maintenance commands rely on local file permissions and do not go through HTTP.

Restart the benchmark service with its registry on the isolated database. Verify the latest journal identifiers, rejections, and an approval. A captured attestation is validated after restoration. Any writes occurring after capture require a separate source if they are to be replayed. Save separately the registry, installed networks outside SQLite, and the computation environment. An older backup already anonymized requires explicit activation of protection. To return to a binary prior to migration 5, preserve the backup created before migration.

## Isolated acceptance test

The [browser workflow and campaign](../../scripts/test-d06-browser.cjs) uses Chromium, the Python client, and a protected server on an empty database. Provide `GAZFLOW_FRONT_URL` on `http://127.0.0.1` with an explicit port, `PLAYWRIGHT_MODULE`, and a private, disposable `D06_TEST_DIRECTORY`. Prepare within that last three distinct test tokens, `reader.token`, `editor.token`, and `validator.token`, associated with matching roles in the benchmark registry. The script writes `demande.json` into that directory. It checks for anonymous rejection, a faulty token, batch simulation and collection, simulated human confirmation and its re-reading. It also verifies revisions and disabled actions in Read mode, JSON reading, lot restrictions in Validation mode, and the login screen via history. Execute only on the disposable benchmark, then close that instance and remove its temporary data.

In a backend container of the project under the [shared ceiling](../plans/plan-implementation-simone.md#multi-core-computing-and-vectorization), with sources, contracts, and fixtures mounted, launch the following commands separately from `/app/back`.

```bash
cargo test --locked -p gazflow-server --test study_access -- --nocapture
cargo test --locked -p gazflow-server --features nlp-ipopt --test study_access -- --nocapture
```

The tests use fake tokens, temporary databases, and a local network loop. They compare the OpenAPI contract against the router's decisions for each role, validate the rejection of ambiguous headers, and establish an authenticated WebSocket stream. They trigger rejected or ignored journal writes and two concurrent approvals. The recovery exercise measures copy, restoration, and the delay until the first verified consultation via the isolated router. It waits for six restored events and a post-capture rejection absent from the copy. This laboratory delay excludes the startup of a real infrastructure and sets no availability objective under load.

### Shared browser and campaign client

In protected mode, revision copies, identifiers of recent networks, and demand profiles remain in memory. A session change or document exit deletes these copies. A navigation history return from the browser cache reloads the document and requests a new identification. Only an explicit response from the local service authorizes persistent browser storage. Previously downloaded files and prior navigation data remain under the responsibility of the workstation.

The campaign client ignores the mandates provided by the environment for local URLs. The control uses a fake mandate configuration, with no external call.
