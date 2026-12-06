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

The app opens on **Études** (`/`). Use **Carte** or **Espace d’étude** to inspect and edit a network, or **Outils** for transient simulation, N-1, calibration, import and archives. In the **Stationnaire** tab, choose a gas preset or enter the typed composition supported by the request. The API uses absolute pressure and signed mass flow. [Input units and fields](architecture/api-v2.md)

## 4) Validate a nomination

1. Open **Études** and select **GasLib-11**.
2. Select **Nomination du jour** or **Nomination de pointe** and choose **Calculer**. Jour uses moderate flows (300 thousand m³/h in total) and wide pressure bounds. Pointe uses higher flows (about 590 thousand m³/h) and requires at least 46 barg at `exit01`, so the compressors must work. The search starts at 60 bar absolute on `entry01` with the published station commands. For the GasLib-11 demos the web form offers each station its published command and the forced bypass (four configurations): the day demo is verified with both stations bypassed, since the machines run into surge at the day flow. The pointe demo is verified with both stations in service, with either anchor (`entry01` or `entry02`). The `nominated_study` example also tries stop for each station. The report lists every examined configuration (`search.attempts`) with the reason it was set aside.
3. Read the verdict and **Configurations examinées**. The table shows the selections, the first diagnostic of each discarded configuration and whether a point was verified. **Gaz combustible des stations** controls whether the reference entry may also deliver the fuel confirmed by the replay. A feasible result includes a separate hydraulic replay, and the proof fields explain a certified infeasibility.
4. Save the JSON or ZIP, or choose **Voir sur la carte** to inspect the network and the archived study.

The link `/?run=<run_id>` loads a v2 NoVa or stationary execution directly. In the **Stationnaire** tab, choose a reference node and enter its absolute pressure before calculating. [OpenAPI v2](contracts/openapi-v2.yaml)

## 5) Follow a transient run

1. Open **Transitoire** and choose the network and the initial absolute pressure reference.
2. Enter the duration in seconds. Use **Conditions initiales et profils** to supply initial commands and boundary profiles when needed.
3. Start the study. Browse accepted steps with the slider. The final status identifies a completed or interrupted integration. The JSON archive keeps the accepted states even if a later step fails.

## 6) Import, edit and archive

**Outils → Importer un réseau** accepts GasLib files or cartographic layers and their typed mapping. After import, open **Carte → Éditer** to save a revised typed topology. The revision is checked against the fingerprint you opened.

**Outils → Archives** lists recent v2 executions. Enter a run identifier to open another saved result, or open a JSON archive from your computer. An archived v1 result carries its historical model label.

## Stop

```bash
./scripts/stop.sh
```
