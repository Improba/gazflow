# GazFlow result exports

## v2 contract

To prepare a study replay, see the [gazflow-study/v1 input and schedule contract](../contracts/study-v1/README.md). A v2 export alone contains results only.

The JSON representation from `GET /api/v2/runs/{run_id}/export` identifies the `gazflow-export/v2` format, network, study family and typed result. The result retains status, `run_id`, model stamp, units and normal volume reference conditions. A failed steady-state simulation retains its diagnostic. [OpenAPI v2](../contracts/openapi-v2.yaml) defines these variants.

For transient studies, JSON and CSV contain the same published times. JSON specifies the [output mode](api-v2.md#transient-calculations-over-http-and-websocket) and distinguishes the total number of accepted steps (`accepted_step_count`) from the number of results (`accepted_steps.length`). Earlier archives without `output_mode` contain all steps published in full mode.

Request a tabular steady-state or transient export with `Accept: text/csv`. Each measurement row contains `run_id`, `network_id`, `network_sha256`, `boundaries_sha256`, `model_version`, `model_options_json`, `solver_options_json`, `eos_evaluation`, `status`, `object_id`, `time_s`, `quantity`, `value`, `unit`, `pressure_basis`, `reference_pressure_pa_abs` and `reference_temperature_k`. Time fields are empty for steady-state studies. Rows are ordered by time, ID and quantity. Units, comma delimiters, CSV quoting for JSON fields and decimal points are independent of client language. An unavailable tabular representation returns HTTP 406. JSON and ZIP preserve hierarchical diagnostics.

A ZIP archive contains `result.json` and, for studies with tabular measurements, `result.csv`. The `POST /api/v2/exports/read` reader preserves v1 JSON in `original` and displays the label “modèle 0.x, non comparable” (legacy model, unsuitable for comparison). The client identifies the version from `schema_version`. The legacy fields and units appear below for archive readers.

The JSON body sent to the reader is limited to 64 MiB (67,108,864 bytes), as for network imports. The reader returns HTTP 413 above this limit.

The `GET /api/v2/runs` catalog exposes the last one hundred published runs. It returns their IDs, networks, study families, statuses and model versions. Older runs remain accessible by ID.

The server stores v2 runs in the SQLite repository configured by `GAZFLOW_DB_PATH`. IDs and export representations survive restarts as long as this repository remains available. Network imports and revisions remain in memory. The archive reader operates independently of the network catalog.

## Legacy v1 contract

## Objective

Define a **stable, versioned and testable** export contract for simulation results, to ensure:

- interoperability (data tools, scripts, Excel, BI),
- traceability (explicit metadata and units),
- smooth UX (export without blocking the map/live updates).

## Principles

- **Versioned:** each export includes `schema_version`.
- **Deterministic:** sorted order of nodes/pipes for reproducible diffs.
- **Self-describing:** units and simulation context included.
- **Backward-compatible:** adding fields allowed; removal/rename forbidden within the same major version.

---

## Export endpoints (MVP+ target)

### 1) Full JSON

`GET /api/export/{simulation_id}?format=json`

- Content-Type: `application/json`
- Response: full versioned payload (see schema below)
- Use: sharing, archiving, Python/R post-processing

### 2) Flat CSV

`GET /api/export/{simulation_id}?format=csv`

- Content-Type: `text/csv; charset=utf-8`
- Response: single table with `kind` column (`pressure` | `flow`)
- Use: direct spreadsheet opening / simple ETL

### 3) Full bundle (optional)

`GET /api/export/{simulation_id}?format=zip&include_logs=true`

- Content-Type: `application/zip`
- Recommended contents:
  - `result.json` (JSON v1 format),
  - `result.csv` (CSV v1 format),
  - `logs.ndjson` (if `include_logs=true`),
  - `context.json` (run/frontend info).

> If `simulation_id` is unknown: `404` with standard error payload.

---

## JSON schema v1

### Required fields

- `schema_version`: `"gazflow-export/v1"`
- `simulation`
- `units`
- `results`
- `stats`

### Example payload

```json
{
  "schema_version": "gazflow-export/v1",
  "simulation": {
    "id": "sim_2026-03-09T10-15-27Z_3f6a",
    "created_at": "2026-03-09T10:15:27Z",
    "status": "converged",
    "network_id": "GasLib-11",
    "scenario_id": "default",
    "demands": {
      "sink_1": -10.0
    },
    "solver": {
      "method": "newton_sparse_lu",
      "iterations": 42,
      "residual": 0.00023,
      "elapsed_ms": 45
    }
  },
  "units": {
    "pressure": "bar",
    "flow": "m3/s"
  },
  "results": {
    "pressures": [
      { "node_id": "A", "pressure": 65.12 },
      { "node_id": "B", "pressure": 66.30 }
    ],
    "flows": [
      { "pipe_id": "SJ", "from": "S", "to": "J", "flow": 10.0, "abs_flow": 10.0, "direction": "forward" },
      { "pipe_id": "JA", "from": "J", "to": "A", "flow": 5.2, "abs_flow": 5.2, "direction": "forward" }
    ]
  },
  "stats": {
    "node_count": 11,
    "pipe_count": 12,
    "min_pressure": 61.8,
    "max_pressure": 70.0,
    "max_abs_flow": 10.0
  }
}
```

### Serialisation rules

- `pressures` sorted by `node_id` (lexicographic order).
- `flows` sorted by `pipe_id` (lexicographic order).
- Numbers exported as `f64` (no locale format with comma).
- Dates in ISO-8601 UTC format.
- `units.flow` uses the legacy key `m3/s` for **normal** flow (Nm³/s at normal conditions of 15 °C / 1.01325 bar), consistent with the solver and GasLib.

---

## CSV contract v1

Required columns:

- `kind`
- `id`
- `from`
- `to`
- `value`
- `abs_value`
- `unit`
- `direction`

Semantics:

- `kind=pressure`: `id=node_id`, `from`/`to`/`direction` empty, `value=pressure`.
- `kind=flow`: `id=pipe_id`, `from`/`to` set, `value=signed flow`.

Example:

```csv
kind,id,from,to,value,abs_value,unit,direction
pressure,A,,,65.12,65.12,bar,
pressure,B,,,66.30,66.30,bar,
flow,SJ,S,J,10.0,10.0,m3/s,forward
flow,JA,J,A,5.2,5.2,m3/s,forward
```

---

## Error contract

Recommended error format (JSON):

```json
{
  "error": {
    "code": "EXPORT_NOT_FOUND",
    "message": "unknown simulation_id",
    "details": {
      "simulation_id": "sim_xxx"
    }
  }
}
```

Minimum codes:

- `EXPORT_NOT_FOUND` (`404`)
- `EXPORT_FORMAT_UNSUPPORTED` (`400`)
- `EXPORT_NOT_READY` (`409`)
- `EXPORT_INTERNAL_ERROR` (`500`)

---

## Fluidity requirements (UI + API)

- Export from an already converged result: **no solver recomputation**.
- Export must not block the UI thread: trigger asynchronously on the front.
- Under normal load, download start target `< 300 ms` after click.
- During export, Cesium navigation stays smooth (no perceptible freeze > 100 ms).

Implementation recommendations:

- backend: streaming serialisation when size is large;
- frontend: local `exporting` state (button spinner), without blocking other interactions;
- keep live state (`running`/`converged`/`error`) visible during export.

---

## Conformance test plan

The four `test_export_*` functions originally planned for the v1 contract are absent from the repository. The integration tests in `back/crates/gazflow-server/tests/` currently check the v2 export contract.

- `import_revision_solve_and_archive_retain_the_typed_inputs` (`api_v2.rs`) checks archive reading via `POST /api/v2/exports/read`, CSV export via `Accept: text/csv` (`network_sha256` and `reference_temperature_k` columns and expected measurement row), ZIP archives (`result.json` and `result.csv`), HTTP 406 for `image/png` and, for an ill-posed calculation, for `text/csv`.
- `input_and_archive_errors_are_structured` (`api_v2.rs`) checks reading a v1 export (“modèle 0.x, non comparable”) and structured rejection of an incomplete v2 export.
- `historical_export_retains_its_report_units_and_numeric_encoding` and `hourly_exports_preserve_the_full_day_at_common_breakpoints` (`api_v2/extended.rs`) check units and numeric encoding in a historical export and a full day exported at common time points.
- These files contain no dedicated test for HTTP 404 on an unknown run ID.
- No end-to-end frontend test checks that the UI remains usable after clicking JSON or CSV export for a converged simulation. `scripts/test-calculation-browser.cjs` only waits for the response from `/api/v2/exports/read` when reopening an export.

---

## Versioning

- Current version: `gazflow-export/v1`.
- **Breaking** change (field rename/removal) => `v2`.
- **Non-breaking** change (optional field addition) => same major version.

On evolution, document migration in this file with before/after examples.

---

## Transient results (out of scope v1)

The ZIP bundle (`format=zip`) and JSON/CSV export v1 cover **steady-state** simulations only.

Transient runs (`POST /api/simulate/transient`) expose per-step `flows`, `flows_in`, and `flows_out` in the API response. These fields are **not** included in `gazflow-export/v1`. Use the transient API response or a future export schema for archival.
