# Validation corpus - operational phases (P6–P13)

Stable datasets to validate the `docs/archive/v1/plans/operational-roadmap.md` (archived) plan without relying on operator data or ad hoc downloads.

## Structure

```
corpus/
├── README.md                 ← ce fichier
├── manifest.yaml             ← inventaire + mapping phase → fichier
├── synthetic/                ← versionné (petit, déterministe)
│   ├── minimal-line/         ← P6 : import GeoJSON 3 nœuds / 2 pipes
│   ├── gravity-pipe/         ← P7 : altitudes non nulles (CSV)
│   ├── topo-errors/          ← P6 : graphes invalides
│   ├── demand/               ← P9 : profils thermosensibles
│   └── scada/                ← P13 : mesures synthétiques
├── mapping/                  ← schémas YAML d'exemple
└── external/                 ← téléchargé (gitignored) via fetch_test_corpus.sh
    ├── gaslib-39/
    ├── transient/gaslib-11/
    └── scigrid/fr-snippet/
```

The [ODRÉ benchmark](synthetic/odre/README.md) combines three public load profiles and a fictitious pipe. Rapid control is integrated into `scripts/verify_test_corpus.sh`. The long-term campaign server is disposable.

## Installation

From the repository root:

```bash
./scripts/fetch_test_corpus.sh
```

Download:

- **GasLib-39** (control valves, 10 scenarios) - P8, P10
- **TRR154** GasLib-11 transient (`.bcd` + `.state`) - P11
- **SciGRID IGGIELGN** extracted France (~80 segments) - P6

The synthetic fixtures in `synthetic/` are already versioned; no action is required.

Classic GasLib (11, 582, …) remains in `back/dat/` via `./scripts/fetch_gaslib.sh`.

## Targeted checks

From the repository root, after installing the data and building the server image.

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test cartography
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test elements_l4
```

The [v2 matrix](../../science/validation/README.md) lists scientific cases using external references.

### GasLib-39: boundary zero diagnosis

The [ZIB](https://gaslib.zib.de/) has transferred this instance to [GasLibE-39 on Zenodo](https://zenodo.org/records/22141135). Download scripts verify the SHA-256 of the 2026 archive. To preserve 2023 network studies and related import decisions, the [compatibility reader](../../../scripts/gaslib39.py) restores the network's name, title, and date, scenario identifiers, implicit unit notations for flow rates, and the final line break of the first scenario. Numerical values, six zero minima, and equipment remain unchanged. Each file must recover its [2023 fingerprint](../references/gaslib39.sha256) prior to installation. The folder contains the thirteen reconstructed historical files. For the native version and explicit units, use the Felix Hennings archive under CC BY 3.0 and cite his thesis.

After downloading GasLib-39, run unit tests and explicit external checks. External checks must fail if the corpus is missing. [GasLib-39 game](https://gaslib.zib.de/testData.html)

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test gaslib39_pressure
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test gaslib39_pressure -- --ignored --nocapture
docker compose run --rm --no-deps back cargo test --locked -p gazflow-server --test api_v2 inlet_pressure_review_keeps_the_bound_and_import_revision_provenance
```

In version 20231119, the ten nominations share a network of 39 nodes and 41 components. The stations `CS_NW` and `CS_SE`, along with the regulators `CV_E`, `CV_W`, `CV_NE_1`, and `CV_NE_2`, all carry the explicit value `pressureInMin=0.0 bar` and a downstream maximum of 100 bar. The strict import stops at `CV_E.pressureInMin`. The topology fingerprint is `f13a0fcb0454d7a8fdaa94918a2337cc006dba315ed2d23b8423eabf53251e9d`. [Deposit and description](https://zenodo.org/records/22141135) · [Felix Hennings' thesis](https://doi.org/10.14279/depositonce-18303)

The GasLib schema requires a minimum inlet of at least 0 barg and uses barg as the default unit. In these six lines, the unit `bar` is explicitly stated. An interpretation in `0 barg` represents a possible correction under this convention, to be confirmed for the dossier. A zero absolute value, an omitted field, and a relative zero have different effects. The physical state remains strictly positive. [GasLib schema, minimum inlet requirements](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=92)

**Minimum inlet values to verify** provides the components, their endpoints, the data source, and the topology fingerprint. Each component must have a decision source and a positive bound. **Confirm 0 barg** applies the entered atmospheric pressure. **Enter a confirmed absolute minimum** applies the sourced value in Pa absolute, at least equal to atmospheric pressure. Keep the decision open if no interpretation is confirmed. The server import check ensures exact coverage of the review, its original topology, and the same atmospheric pressure. The review retains the six bounds and the published file remains unaltered.

With the `zero_gauge` and 101 325 Pa atmospheric pressure modes, each imported minimum corresponds to 101 325 Pa absolute. The acceptance test adopts a common nominal density of 0.8 kg/m³ for points without local values. This value is published at both entries of this benchmark and is used here as the study assumption. The server stores the review and applied decisions within the receipt and the revision metadata. Scenarios share a topology derived from the same review. This import and conversion control does not validate the feasibility of the ten nominations.

The exported review format carries `schema_version: gazflow-gaslib-inlet-pressure-review/v1`, `net_sha256`, `atmosphere_pa_abs`, and `decisions`. Each decision specifies component `object`, parameter `source`, and value `interpretation`. This document can be returned in the JSON `inlet_pressure_review` section of the multipart import. The original files `.net`, `.cs`, `.scn` are attached, and the same density assumptions are applied to reproduce the receipt. The decisions appear under `applied` in the receipt and under `import_metadata` in the revision.

On reception tests with a disposable base, the navigator interface submits a review for the six assets, exports it, detects a rejection due to a faulty fingerprint, and re-submits for the following nine nominations.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_GASLIB39_DIR=docs/testing/corpus/external/gaslib-39 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-gaslib39-browser.cjs
```

## Phase coverage

| Phase | Main suite | Role |
|-------|---------------|------|
| P6 | `synthetic/minimal-line/`, `topo-errors/`, `external/scigrid/` | Import, mapping, topological validation |
| P7 | `synthetic/gravity-pipe/`, GasLib-11 (regression) | Gravity, physical regression |
| P8 | `external/gaslib-39/`, GasLib-24/582 | Control valves |
| P9 | `synthetic/demand/`, nominations from GasLib | Profiles / snapshots |
| P10 | GasLib-11, GasLib-39 | N-1 green / red |
| P11 | `external/transient/gaslib-11/` | Smoke PDE TRR154 (stability ρ_* / CI; **step** oracle trajectory) |
| P12 | Entire network loaded | Editing (no specific data) |
| P13 | `synthetic/scada/` | Calibration against synthetic measurements |

## License / citation

- **GasLib**: CC BY 3.0 - cite Schmidt et al. (2017) Data 2(4):40.
- **SciGRID_gas IGGIELGN**: see `external/scigrid/fr-snippet/LICENSE` after fetch.
- **TRR154 transient**: academic data TRR154 / GasLib; cite if published.
