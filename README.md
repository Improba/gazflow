# GazFlow

> **Engine rebuild in progress. GazFlow 0.2.x results are indicative.** See the [December 2026 scientific audit](docs/science/audit-2026-12.md) and the [v2 engine plan](docs/plans/plan-noyau-v2.md).

Natural gas network flow simulator, inspired by SIMONE.

## Visual overview

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/assets/map-3d-results.png" alt="GazFlow Tenue pression: 3D map coloured by contract margin" />
    </td>
    <td align="center" width="50%">
      <img src="docs/assets/workspace-schematic.png" alt="GazFlow analysis workspace: 2D nodal schematic with load colours" />
    </td>
  </tr>
  <tr>
    <td align="center"><em>Tenue pression (map)</em></td>
    <td align="center"><em>Workspace: 2D schematic</em></td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/assets/workspace-pressure-profile.png" alt="GazFlow analysis workspace: pressure profile along a path" />
    </td>
  </tr>
  <tr>
    <td align="center"><em>Workspace: pressure profile</em></td>
  </tr>
</table>

## Interface

- **Études** (`/`) opens the GasLib-11 demo when it is installed. Select **Nomination du jour** or **Nomination de pointe** and choose **Calculer**. The two fixtures share the same flows. Pointe raises the pressure bounds at `exit01` to 68–72 barg. The search starts at 60 bar absolute on `entry01` and may move within the declared bounds. During the local browser replay, neither search returned a verified point. A verified result links to its hydraulic replay.
- **Stationnaire** requires an explicit absolute pressure reference. Use **Injections et commandes des organes** for signed mass injections and equipment commands. Converged results include pressures and the active station equations and margins.
- **Carte** displays the network in Cesium, with a schematic, typed results and an edit panel. A revision is saved with the fingerprint read from the server. **Espace d’étude** opens the same tools with the schematic selected.
- **Transitoire** streams the accepted steps and final status. Adjust the boundary profiles and inspect absolute pressures and linepack at each accepted time.
- **Outils** opens import, N-1, calibration, comparison, capacity, batch studies and archives. Batch applies the chosen studies in sequence and each result is archived. Study configurations can be opened or saved as JSON. Archives open JSON v1 with the historical model label and list recent runs v2.

The calculation contract, physical unit conventions and field changes are in the [v2 API guide](docs/architecture/api-v2.md).

## What GazFlow does (business vision)

GazFlow simulates gas flow in transport and distribution networks. Beyond the original GasLib steady-state workflow, it supports **real network import**, **multi-component gas**, **regulation equipment**, **hourly demand scenarios**, **N-1 contingency analysis**, **SCADA calibration**, **topological editing with scenario compare**, and a **transient** mode with quasi-steady or 1D parabolic pressure diffusion on supported topologies.

The tool computes hydraulic operating points (nodal pressures, pipe flows in Nm³/s), presents them on a **Cesium 3D map**, streams progress over **WebSocket**, and exports results (JSON/CSV/XLSX/ZIP). Optional **min/max flow bounds** per node support **check** and **optimize** capacity workflows.

### Use cases

- Study hydraulic behaviour under different withdrawal/injection levels and gas compositions (G20 pure methane, G25, and custom blends evaluated with GERG-2008)
- **Validate transport nominations (NoVa)**: Tenue pression (`/map`) and Workspace share one chain (verdict, deficit causes, per-sink capacity, reduce and re-validate, save reduced `.scn`, N-1 on the last validated nomination, study dossier). HTTP `POST /api/nova/validate` returns a compact verdict plus `run_id` (no nodal P/Q maps). Workproba and the map can share that run (`GET /api/nova/runs/{id}`, `?run=`). The built-in **Démo nomination** (GasLib-11, jour / pointe) is the short path for a first look.
- Import a network from **GeoJSON, CSV + YAML mapping, or Shapefile** and run operational scenarios
- Open **Outils → Études v2** to run a nomination search or steady hydraulic study with an explicit reference pressure. Each result includes its model stamp and can be downloaded as JSON or ZIP.
- Convert cartographic layers to a validated v2 network with explicit units and a per-object import report. [Strict v2 import guide](docs/architecture/cartographic-import.md)
- **24 h timeseries** with thermosensitive demand profiles, weather CSV, weekday/weekend curves
- **N-1 security analysis** with parallel contingency runs, map overlay, Excel/CSV export
- **Calibrate** roughness (and limited demand scale) against SCADA pressure/flow measurements
- Save **topological variants** as scenarios and **compare** ΔP/ΔQ between variants
- Explore **transient** response on simple topologies in **quasi-steady** or **parabolic PDE** mode (`POST /api/simulate/transient`), with **linepack** tracking, boundary flows via `flows_in` and `flows_out`, and the **TransientPlayer** UI (`/transient`). The PDE mode models pressure diffusion and omits acoustic propagation.
- Document results via export history (`/exports` page)

### What the tool is not

GazFlow is a simulation and visualisation tool for **comparative studies**. It does not replace a certified network operation simulator or real-time SCADA.

### Capacity constraints (min / max flows)

The steady-state hydraulic core still solves for pressures and pipe flows from **nodal demands** (injections positive, withdrawals negative). On top of that, you can work with **flow bounds**:

- **From GasLib (`.net`)**: optional `flow_min` / `flow_max` on nodes and pipes are parsed into the graph. Node bounds appear on `GET /api/network` as `flow_min_m3s` / `flow_max_m3s`. Pipe bounds are kept on the backend and used whenever you run a capacity-aware solve.
- **From the client**: `POST /api/simulate` and the WebSocket `start_simulation` message accept optional `capacity_bounds` (`{ "nodeId": { "min", "max" } }`, m³/s) and optional `mode`:
  - **check** — Run the usual solve with your demands, then return `capacity_violations` where effective node net flows or pipe flows fall outside bounds.
  - **optimize** — Iterative **projection**: bounded free-node demands are clamped and the hydraulic solve is repeated; if a **slack** node (fixed pressure) would exceed its bounds, bounded free-node demands are adjusted proportionally until slack is feasible or an infeasibility / stagnation diagnostic is returned. The response includes **adjusted demands**, **active bounds**, and a simple squared-distance **objective** vs the target scenario.

This supports operational questions such as “does this nomination respect entry/exit-style envelopes?” and “what feasible demands are closest if the source is capped?”. It is **not** full market or contract optimisation (products, time slices, tariffs) unless you encode them yourself as static min/max.

For the algorithm and limitations in depth, see [Capacity constraints plan](docs/plans/capacity-constraints-plan.md).

## Architecture

- **back/**. Rust backend with an Axum API, an isothermal P² steady model with Darcy friction at fixed Reynolds, and a parabolic transient model advanced by implicit Euler.
- **front/** — Vue 3 / QuasarJS / CesiumJS frontend: study-first UI (tenue pression on the map), analysis workspace, and 3D geospatial visualisation
- **docker/** — Dockerfiles for back and front services
- **docs/** — Documentation (architecture, science, plans)

## Prerequisites

- Docker & Docker Compose

That’s it. Rust and Node toolchains live inside the containers.

## Quickstart

```bash
# 1. Download GasLib data
./scripts/fetch_gaslib.sh GasLib-11

# 2. Start the development environment
./scripts/dev.sh
```

- Backend (Rust API): `http://localhost:3001`
- Frontend (Quasar/CesiumJS): `http://localhost:9000`

## Scripts


| Script                      | Description                                        |
| --------------------------- | -------------------------------------------------- |
| `./scripts/dev.sh`          | Starts back + front via Docker Compose             |
| `./scripts/stop.sh`         | Stops all containers                               |
| `./scripts/back-shell.sh`   | Shell in the back container (`cargo add`, etc.)    |
| `./scripts/front-shell.sh`  | Shell in the front container (`npm install`, etc.) |
| `./scripts/back-test.sh`    | Runs the Rust workspace tests in Docker                 |
| `./scripts/front-test.sh`   | Runs `npm test` in the container                   |
| `./scripts/ci.sh`           | Full CI (build + back & front tests, including `--features nlp-ipopt`) |
| `./scripts/fetch_gaslib.sh` | Downloads GasLib data                              |
| `./scripts/validation-pack.sh` | Backend scientific protocol T1→T16 (see `docs/science/validation.md`) |


## Adding a dependency

Always use the container:

```bash
# Rust
./scripts/back-shell.sh
cargo add my-crate

# Node
./scripts/front-shell.sh
npm install my-package
```

The `Cargo.toml` and `package.json` files are on the shared volume: changes are visible on the host and versioned by git.

## Tests

```bash
./scripts/back-test.sh     # Rust tests (~420+ lib tests; recount via cargo)
./scripts/front-test.sh    # Frontend tests (see vitest)
./scripts/ci.sh            # Full CI (+ corpus verification step)
./scripts/validation-pack.sh  # Scientific protocol T1→T16
```

The backend suite covers the Cargo workspace. Scientific thresholds and pack mapping are in the [validation protocol](docs/science/validation.md). See [Testing](docs/testing/README.md) for individual suites and fixture requirements.

Large transport networks (GasLib-582, GasLib-4197): optional smoke tests and env knobs are documented in [Testing](docs/testing/README.md). Model limits (compressor MVP, `.cdf` routing, convergence) are in [Limitations](docs/science/limitations.md). The Docker back image compiles with `--features nlp-ipopt` so IPOPT is the NoVa researcher when Newton does not establish a point (`GAZFLOW_NOVA_IPOPT_ESCALATION=off` to disable).

**GasLib-582 transport (Phase I, juin–juillet 2026)** : bench `nomination_mild_618.scn` via `compressor_diag`. Résidu **2,045 m³/s** avec nomination intacte (partial accept, cible 3×10⁻³). v18 (abandon Q sur boundaries) abaisse le résidu effectif à ~2,0 m³/s mais **viole la nomination** — voir `nomination_mass_balance` et `boundary_nomination_slips` dans le JSON diag. Détails : [bench 582](docs/testing/gaslib-582-compressor-bench.md), [diagnosis 582](docs/testing/gaslib-582-compressor-diagnosis.md).

The historical Pyomo/IPOPT benchmark for `mild_618` used the pipe law from before 0.2.0. Feasibility under the corrected law remains unestablished. [GasLib-582 model limitations](docs/science/limitations.md#31-gaslib-582-nomination_mild_618-phase-viii-july-2026)

## Licensing

GazFlow source code is published under the [GazFlow Public License v1.0](LICENSE):

- **Free** for individuals and academic non-commercial use
- **Commercial license required** for any enterprise or organization (companies, utilities, public bodies, contractors acting on their behalf)

See [LICENSING.md](LICENSING.md) and [COMMERCIAL-LICENSE.md](COMMERCIAL-LICENSE.md). Contact: `licensing@improba.fr`.

## Documentation

- [Quickstart](docs/quickstart.md)
- [Architecture](docs/architecture/overview.md)
- [Results export contract](docs/architecture/export-contract.md)
- [Typed API v2 (OpenAPI)](docs/contracts/openapi-v2.yaml)
- [API stub (OpenAPI)](docs/contracts/openapi-stub.yaml)
- [Science (index)](docs/science/README.md)
- [Physical equations](docs/science/equations.md)
- [Model limitations](docs/science/limitations.md)
- [Testing & validation](docs/testing/README.md)
- [Scientific validation protocol](docs/science/validation.md)
- [GasLib-582 compressor bench (Phase I)](docs/testing/gaslib-582-compressor-bench.md)
- [v2 engine plan](docs/plans/plan-noyau-v2.md)
- [Operational roadmap P6–P13](docs/plans/operational-roadmap.md)
- [Completion plan](docs/plans/completion-plan.md)
- [Production sprint plan](docs/plans/production-sprint-plan.md)
- [Capacity constraints plan](docs/plans/capacity-constraints-plan.md)
- [Test corpus](docs/testing/corpus/README.md)
- [Implementation plan (shared)](docs/plans/implementation-plan.md)
- [MVP features](docs/features/mvp.md)
- [NoVa persona (Camille)](docs/personas/ingenieur-natran.md)
- [NoVa interface plan](docs/temp/plan-interface-natran-nova.md) (§19 = study-first / démo sept. 2026)

