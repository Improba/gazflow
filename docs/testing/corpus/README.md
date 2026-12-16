# Corpus de validation — phases opérationnelles (P6–P13)

Jeux de données stables pour valider le plan `docs/plans/operational-roadmap.md` sans dépendre de données opérateur ni de téléchargements ad hoc.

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

Le [banc ODRÉ](synthetic/odre/README.md) combine trois profils de consommation publics et une conduite fictive. Le contrôle rapide est intégré à `scripts/verify_test_corpus.sh`. Le serveur de la campagne longue est jetable.

## Installation

Depuis la racine du dépôt :

```bash
./scripts/fetch_test_corpus.sh
```

Télécharge :

- **GasLib-39** (control valves, 10 scénarios) — P8, P10
- **TRR154** GasLib-11 transitoire (`.bcd` + `.state`) — P11
- **SciGRID IGGIELGN** extrait France (~80 tronçons) — P6

Les fixtures synthétiques dans `synthetic/` sont déjà versionnées ; aucune action requise.

GasLib classique (11, 582, …) reste dans `back/dat/` via `./scripts/fetch_gaslib.sh`.

## Vérifications ciblées

Depuis la racine du dépôt, après installation des données et construction de l’image serveur.

```bash
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test cartography
docker compose run --rm --no-deps back cargo test --locked -p gazflow-core --test elements_l4
```

La [matrice v2](../../science/validation/README.md) indique les cas scientifiques qui utilisent des références externes.

### GasLib-39, diagnostic des bornes à zéro

Après téléchargement du [jeu GasLib-39](https://gaslib.zib.de/data.html), exécuter les deux tests d’unités et le contrôle externe explicite. Le dernier doit échouer en cas de corpus absent.

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test gaslib39_pressure
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test gaslib39_pressure -- --ignored --nocapture
```

Dans la version 20231119, les dix nominations partagent un même réseau. Six entrées portent explicitement une borne `pressureInMin` à zéro avec l’unité `bar`. La lecture s’arrête à `CV_E.pressureInMin` avant la résolution des nominations. Le test vérifie ce diagnostic et les identifiants des dix fichiers. Il ne valide pas leur faisabilité hydraulique.

Une borne minimale nulle en pression absolue pourrait représenter un plancher non contraignant. Une borne omise et une pression relative de 0 barg sont d’autres conventions possibles. À 101 325 Pa de pression atmosphérique, 0 barg donne 101 325 Pa absolus. Ces interprétations ne sont pas interchangeables. Tant que la convention du fichier reste incertaine, conserver l’erreur et les données originales. Ne jamais admettre un état à pression absolue nulle pour contourner cette ambiguïté.

## Couverture par phase

| Phase | Jeu principal | Rôle |
|-------|---------------|------|
| P6 | `synthetic/minimal-line/`, `topo-errors/`, `external/scigrid/` | Import, mapping, validation topo |
| P7 | `synthetic/gravity-pipe/`, GasLib-11 (régression) | Gravité, régression physique |
| P8 | `external/gaslib-39/`, GasLib-24/582 | Control valves |
| P9 | `synthetic/demand/`, nominations GasLib | Profils / snapshots |
| P10 | GasLib-11, GasLib-39 | N-1 vert / rouge |
| P11 | `external/transient/gaslib-11/` | Smoke PDE TRR154 (stabilité ρ_* / CI ; **pas** oracle trajectoire) |
| P12 | tout réseau chargé | Édition (pas de données spécifiques) |
| P13 | `synthetic/scada/` | Calage sur mesures synthétiques |

## Licence / citation

- **GasLib** : CC BY 3.0 — citer Schmidt et al. (2017) Data 2(4):40.
- **SciGRID_gas IGGIELGN** : voir `external/scigrid/fr-snippet/LICENSE` après fetch.
- **TRR154 transient** : données académiques TRR154 / GasLib ; citer si publication.
