# Architecture de GazFlow

## Parcours d’une simulation

L’interface Vue/Quasar envoie une requête typée sous `/api/v2`. Le serveur Axum contrôle les entrées, réserve une place de calcul et exécute le noyau dans `spawn_blocking`. HTTP expose le résultat final et les archives. Le flux WebSocket du transitoire publie les pas acceptés et l’état terminal. Les données archivées conservent leur estampille de version et leurs unités. [Contrat de l’API v2](api-v2.md)

## Espace de travail Rust

| Caisse | Responsabilité | Dépendances internes |
|---|---|---|
| `gazflow-core` | Grandeurs SI, modèles physiques, options, estampilles, solveurs et contrôle des bilans | Aucune autre caisse GazFlow |
| `gazflow-io` | Import GasLib, cartographique et par tables CSV ([format](import-tables.md)), conversions explicites, documents de réseau. Binaires : `cartography-import`, `tables-import` (compte rendu d’import), `gaslib-to-tables` (export GasLib vers tables). Les trois formats s’importent aussi par l’API | `gazflow-core` |
| `gazflow-study` | Préparation et exécution des études : transitoire, nominations, planification, coût, estimation d’état, études isolées. Binaire : `gazflow-pipe` | `gazflow-core`, `gazflow-io` |
| `gazflow-server` | Binaire `gazflow-back`, API v2, flux WebSocket et persistance SQLite des études | `gazflow-core`, `gazflow-io`, `gazflow-study` |

Le noyau reçoit tous ses paramètres et données d’étude par son API Rust. L’accès aux fichiers, le réseau HTTP et les réglages de processus relèvent des adaptateurs. Chaque résultat contient les empreintes distinctes du réseau et des conditions aux limites, ainsi que l’EOS, les options et les références du modèle. [Conventions](../science/model/00-conventions.md)

## Vérifications

Le manifeste du workspace se trouve dans `back/Cargo.toml`. Docker monte le workspace dans `/app/back`, les données non versionnées dans `/app/back/dat` et la documentation dans `/app/docs`. Les jeux de test externes sont vérifiés par `scripts/verify_test_corpus.sh`. Le frontend garde son montage distinct et ses tests Vitest.

La CI exécute les tests de toutes les caisses avec et sans IPOPT, Clippy, les tests et la compilation du frontend. La cible de validation porte les cas scientifiques disponibles. La cible de performance mesure la base et la proposition en quatre tours alternés sur le même runner. Elle bloque une pull request si la médiane des rapports d’un banc dépasse 1,25 avec au moins trois tours sur quatre au-delà de 1,10, ou si la moyenne géométrique des rapports dépasse 1,10 ; sur `main`, elle rapporte sans bloquer. Un banc mesuré d’un seul côté donne un avertissement. [Règle et reproduction](../testing/README.md#validation-scientifique-et-performances)

Les [décisions d’architecture](adr/) relient les exigences scientifiques aux frontières du code. Le [tableau des lots](../plans/plan-noyau-v2-lots.md) indique leur avancement.

## Application de bureau

Le dossier `desktop/` contient la fenêtre Tauri, avec son propre workspace Cargo. Elle lance le binaire `gazflow-back` sur la boucle locale et affiche la même interface. Le code Tauri n’entre pas dans `back/`. [Construction et données locales](../../deployment/README.md#application-de-bureau)
