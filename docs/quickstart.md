# Quickstart

Fastest way to run a GazFlow simulation locally.

## Prerequisites

- Docker
- Docker Compose

## 1) Fetch a dataset

```bash
./scripts/fetch_gaslib.sh GasLib-11
```

## 2) Start the environment

```bash
./scripts/dev.sh
```

## 3) Open the application

- Frontend: `http://localhost:9000`
- Backend API: `http://localhost:3001`

The app opens on **Tableau de bord** (`/`), titled **Étude**. The other study entry is **Tenue pression** (`/map`). N-1, SCADA calibration, Transient, Workspace, Import, Exports, and Batch are under **Outils**.

In the simulation panel, use **G20 (CH₄ pur)** or **G25** as a reference gas, or
enter five mole fractions whose sum is 1, then click **Appliquer**.

## 4) Validate a nomination (NoVa)

1. On the dashboard or on an empty map, click **Démo nomination** (or load a network and pick a `.scn`).
2. The demo loads **GasLib-11**, imports **Nomination du jour** and **Nomination de pointe** (same flows; pointe has a tighter pressure bound on `exit01`), selects pointe, and runs **Valider la nomination**.
3. You land on the map: colour by contract margin, cause on the delivery point that misses its bound.
4. **StudyNextSteps** proposes validating the other nomination, running N-1 on this one, or exporting the study dossier. The 0.2.x demo can show a pressure deficit for both nominations because it uses an automatic pressure reference. With an explicit reference of 60 bar at `entry02` in the API, jour holds and pointe misses at `exit01`. [Demo pressure reference](science/limitations.md#22-nova-product-path-ui--api)
5. Advanced solver logs stay collapsed. JSON/CSV/ZIP export remains available after convergence.

Deep link: `?run=<run_id>` hydrates a previous NoVa run (Workproba / shared run).

The simulation panel and map show **Calcul non résolu** for a steady solve that fails to converge or reaches partial load. The map withholds pressure colouring. Individual N-1 cases meeting either condition show **Non résolu**.


### Typed v2 studies

Open **Outils → Études v2**. Select GasLib-11 and one of the two demo nominations, then select **Calculer**. The search starts at 60 bar absolute on entry01 with the published station commands. The pressure can move within the nomination limits. The study distinguishes a verified nomination, a physical proof of infeasibility and a search without a verified point. The two demo nominations currently finish without a verified point. Download the JSON or ZIP to keep the result and its model stamp. A verified result also includes a separate hydraulic replay.

For a prescribed network condition, select **Stationnaire**, choose a reference node and enter its absolute pressure. The solver publishes pressures only after convergence. The API accepts signed mass injections and explicit equipment commands for studies that require them. [OpenAPI v2](contracts/openapi-v2.yaml)

## 5) Transient simulation v2

1. Open **Outils → Transitoire v2** and choose the network and the initial absolute pressure reference.
2. Enter the duration in seconds. Use **Conditions initiales et profils** to supply initial commands and boundary profiles when needed.
3. Start the study. Browse accepted steps with the slider. The final status identifies a completed or interrupted integration. The JSON archive keeps the accepted states even if a later step fails.

**Transitoire historique** remains available from **Outils** for existing study sessions.


## Stop

```bash
./scripts/stop.sh
```
