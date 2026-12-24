# Exports de résultats GazFlow

## Contrat v2

Pour préparer le rejeu d’une étude, voir le [contrat des entrées et calendriers gazflow-study/v1](../contracts/study-v1/README.md). Un export v2 seul reste un document de résultats.

La représentation JSON de `GET /api/v2/runs/{run_id}/export` identifie le format `gazflow-export/v2`, le réseau, la famille d’étude et son résultat typé. Le résultat conserve le statut, le `run_id`, l’estampille, les unités et les conditions du volume normal. Une simulation stationnaire en échec conserve son diagnostic. Le contrat définit ces variantes dans [OpenAPI v2](../contracts/openapi-v2.yaml).

En transitoire, le JSON et le CSV contiennent les mêmes instants publiés. Le JSON indique le [mode de sortie](api-v2.md#transitoire-http-et-websocket) et distingue le nombre total de pas acceptés (`accepted_step_count`) du nombre de résultats (`accepted_steps.length`). Les archives antérieures sans `output_mode` contiennent tous les pas publiés en mode complet.

Un export tabulaire stationnaire ou transitoire peut être demandé avec `Accept: text/csv`. Chaque ligne de mesure porte `run_id`, `network_id`, `network_sha256`, `boundaries_sha256`, `model_version`, `model_options_json`, `solver_options_json`, `eos_evaluation`, `status`, `object_id`, `time_s`, `quantity`, `value`, `unit`, `pressure_basis`, `reference_pressure_pa_abs` et `reference_temperature_k`. Les champs temporels sont vides en stationnaire. Les lignes sont ordonnées par instant, identifiant et grandeur. Les unités, le séparateur virgule, les guillemets CSV pour les champs JSON et le point décimal restent identiques quelle que soit la langue du client. Une représentation tabulaire indisponible reçoit le statut HTTP 406. Le JSON et le ZIP conservent les diagnostics hiérarchisés.

Une archive ZIP contient `result.json` et, pour une étude avec des mesures tabulaires, `result.csv`. Le lecteur `POST /api/v2/exports/read` conserve le JSON v1 dans le champ `original` et affiche l’étiquette « modèle 0.x, non comparable ». Le client reconnaît la version à partir de `schema_version`. Les champs et unités historiques sont reproduits ci-dessous pour la lecture des archives.

Le corps JSON transmis au lecteur est limité à 64 Mio (67 108 864 octets), comme l’import de réseau. Le lecteur répond par un HTTP 413 au-delà de cette limite.

Le catalogue `GET /api/v2/runs` expose les cent dernières exécutions publiées. Il restitue leur identifiant, le réseau, la famille d’étude, le statut et la version du modèle. La lecture par identifiant reste disponible pour les exécutions plus anciennes.

Le serveur enregistre les exécutions v2 dans le dépôt SQLite configuré par `GAZFLOW_DB_PATH`. Un redémarrage conserve les identifiants et les représentations exportables tant que ce dépôt reste disponible. Les imports et les révisions de réseau restent en mémoire. Le lecteur d’archives fonctionne indépendamment du catalogue des réseaux.

## Contrat historique v1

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
- `units.flow` : clé historique `m3/s` = débit **normal** (Nm³/s aux conditions normales 15 °C / 1,01325 bar), aligné sur le solveur et GasLib.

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

## Plan de tests de conformité

Les quatre fonctions `test_export_*` prévues à l'origine pour le contrat v1 n'existent pas dans le dépôt ; le contrat d'export vérifié aujourd'hui est celui de la v2, par les tests d'intégration de `back/crates/gazflow-server/tests/` :

- `import_revision_solve_and_archive_retain_the_typed_inputs` (`api_v2.rs`) : relecture d'une archive par `POST /api/v2/exports/read`, export CSV par `Accept: text/csv` (colonnes `network_sha256` et `reference_temperature_k`, ligne de mesure attendue), archive ZIP (`result.json` et `result.csv`), HTTP 406 pour `image/png` et, sur un calcul mal posé, pour `text/csv` ;
- `input_and_archive_errors_are_structured` (`api_v2.rs`) : lecture d'un export v1 (« modèle 0.x, non comparable ») et refus structuré d'un export v2 incomplet ;
- `historical_export_retains_its_report_units_and_numeric_encoding` et `hourly_exports_preserve_the_full_day_at_common_breakpoints` (`api_v2/extended.rs`) : unités et encodage numérique d'un export historique, journée complète exportée aux instants communs ;
- le renvoi d'un HTTP 404 pour un identifiant d'exécution inconnu n'a pas de test dédié dans ces fichiers ;
- parcours de bout en bout du front (clic sur l'export JSON ou CSV d'une simulation convergée, interface restée utilisable) : aucun test ne le vérifie sous cette forme ; `scripts/test-calculation-browser.cjs` n'attend que la réponse de `/api/v2/exports/read` à la réouverture d'un export.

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
