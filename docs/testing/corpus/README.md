# Corpus de validation — phases opérationnelles (P6–P13)

Jeux de données stables pour valider le plan `docs/archive/v1/plans/operational-roadmap.md` (archivé) sans dépendre de données opérateur ni de téléchargements ad hoc.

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

Le [ZIB](https://gaslib.zib.de/) a transféré cette instance vers
[GasLibE-39 sur Zenodo](https://zenodo.org/records/22141135). Les scripts
de téléchargement contrôlent le SHA-256 de l’archive de 2026. Pour conserver
les études et les décisions d’import liées au réseau de 2023, le
[lecteur de compatibilité](../../../scripts/gaslib39.py) rétablit les noms,
le titre et la date du réseau, les identifiants de scénario, la notation
implicite des unités de débit et le saut de ligne final du premier scénario.
Les valeurs numériques, les six minima nuls et les équipements sont
inchangés. Chaque fichier doit retrouver son [empreinte de 2023](../references/gaslib39.sha256)
avant installation. Le dossier contient les treize fichiers historiques
reconstitués. Pour la version native et ses unités explicites, utiliser
l’archive de Felix Hennings sous licence CC BY 3.0 et citer sa thèse.

Après téléchargement du jeu GasLib-39, exécuter les tests d’unités et les contrôles externes explicites. Les contrôles externes doivent échouer en cas de corpus absent. [Jeu GasLib-39](https://gaslib.zib.de/testData.html)

```sh
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test gaslib39_pressure
docker compose run --rm --no-deps back cargo test --locked -p gazflow-io --test gaslib39_pressure -- --ignored --nocapture
docker compose run --rm --no-deps back cargo test --locked -p gazflow-server --test api_v2 inlet_pressure_review_keeps_the_bound_and_import_revision_provenance
```

Dans la version 20231119, les dix nominations partagent un réseau de 39 nœuds et 41 ouvrages. Les stations `CS_NW` et `CS_SE` et les régulateurs `CV_E`, `CV_W`, `CV_NE_1` et `CV_NE_2` portent tous la valeur explicite `pressureInMin=0.0 bar` et un maximum aval de 100 bar. L’import strict s’arrête à `CV_E.pressureInMin`. L’empreinte de la topologie publiée est `f13a0fcb0454d7a8fdaa94918a2337cc006dba315ed2d23b8423eabf53251e9d`. [Dépôt du jeu et description](https://zenodo.org/records/22141135) · [Thèse de Felix Hennings](https://doi.org/10.14279/depositonce-18303)

Le schéma GasLib demande un minimum d’entrée d’au moins 0 barg et utilise barg comme unité par défaut. Dans ces six lignes, l’unité `bar` est explicite. Une interprétation en `0 barg` est une décision de correction possible sous cette convention, à confirmer pour le dossier. Un zéro absolu, un champ omis et un zéro relatif ont des effets différents. L’état physique demeure strictement positif. [Schéma GasLib, minima d’entrée](https://gaslib.zib.de/download/schemaDocumentation.pdf#page=92)

**Minima d’entrée à vérifier** donne les ouvrages, leurs extrémités, la donnée source et l’empreinte de la topologie. Chaque ouvrage doit avoir une source de décision et une borne positive. **Confirmer 0 barg** applique la pression atmosphérique saisie. **Renseigner un minimum absolu confirmé** applique la valeur sourcée en Pa absolus, au moins égale à la pression atmosphérique. Garder la décision ouverte si aucune interprétation n’est confirmée. L’import serveur contrôle la couverture exacte de la revue, sa topologie d’origine et la même pression atmosphérique. La revue conserve les six bornes et le fichier publié reste intact.

Avec le mode `zero_gauge` et 101 325 Pa atmosphériques, chaque minimum importé vaut 101 325 Pa absolus. La recette saisit une densité normale commune de 0,8 kg/m³ pour les points sans valeur locale. C’est la valeur publiée aux deux entrées de ce banc et utilisée ici comme hypothèse d’étude. Le serveur stocke la revue et les décisions appliquées dans le reçu et les métadonnées de la révision. Les scénarios partagent une topologie issue de la même revue. Ce contrôle d’import et de conversion ne valide pas la faisabilité des dix nominations.

Le format de revue exporté porte `schema_version: gazflow-gaslib-inlet-pressure-review/v1`, `net_sha256`, `atmosphere_pa_abs` et `decisions`. Chaque décision indique l’ouvrage `object`, la `source` et l’`interpretation`. Ce document peut être renvoyé dans la partie JSON `inlet_pressure_review` de l’import multipart. On joint les fichiers originaux `.net`, `.cs`, `.scn` et renseigne les mêmes hypothèses de densité pour reproduire le reçu. Les décisions figurent sous `applied` dans le reçu et dans `import_metadata` de la révision.

Sur des services de recette avec une base jetable, la recette navigateur saisit une revue pour les six ouvrages, l’exporte, vérifie le refus d’une mauvaise empreinte et la recharge pour les neuf nominations suivantes.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_GASLIB39_DIR=docs/testing/corpus/external/gaslib-39 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-gaslib39-browser.cjs
```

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
