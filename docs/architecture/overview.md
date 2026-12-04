# Architecture de GazFlow

## Parcours d’une simulation

L’interface Vue/Quasar envoie les entrées par HTTP ou ouvre une connexion WebSocket pour suivre les itérations. Le serveur Axum prépare la requête, réserve une place de calcul et exécute le solveur historique via `spawn_blocking`. Le résultat contient le statut de convergence et la fraction de charge atteinte. Pour les noms de messages et les routes, voir le [contrat v1](../contracts/openapi-stub.yaml).

Le serveur utilise toujours le moteur 0.2.x pour les calculs applicatifs pendant L1. La bascule vers le nouveau noyau et son contrat HTTP est prévue au lot L11.

## Espace de travail Rust

| Caisse | Responsabilité en L1 | Principales dépendances internes |
|---|---|---|
| `gazflow-core` | Grandeurs SI, options, estampille, résultat, calcul différentiel et algèbre creuse du noyau v2 | Aucune autre caisse GazFlow |
| `gazflow-io` | Graphe et formats historiques, lecture GasLib et catalogue de stations, import géographique | Aucune caisse de solveur |
| `gazflow-legacy` | Résolution 0.2.x, réglages des compresseurs, sélection des routes selon le calcul, études et calibration | `gazflow-io` |
| `gazflow-server` | Binaire `gazflow-back`, API, flux WebSocket et persistance SQLite | `gazflow-legacy`, `gazflow-io` |

La lecture du fichier de décisions GasLib distingue les groupes et leurs choix. Le choix d’une route à l’aide du résultat hydraulique appartient au solveur historique. Cette frontière évite un cycle entre les caisses d’import et de calcul. Les types et les réexportations de compatibilité permettent au serveur de conserver le contrat v1.

Le noyau v2 reçoit ses données et options en paramètres. Les tests d’architecture vérifient les accès au système de fichiers, aux variables d’environnement et les dépendances web. La sortie conserve les entrées sous forme d’empreintes distinctes du réseau et des conditions aux limites. Les [conventions](../science/model/00-conventions.md) précisent les unités et les options.

## Vérifications

Le manifeste du workspace se trouve dans `back/Cargo.toml`. Docker monte le workspace dans `/app/back`, les données non versionnées dans `/app/back/dat` et la documentation dans `/app/docs`. Les jeux de test externes sont vérifiés par `scripts/verify_test_corpus.sh`. Le frontend garde son montage distinct et ses tests Vitest.

La CI exécute les tests de toutes les caisses avec et sans IPOPT, Clippy, les tests et la compilation du frontend. La cible de validation porte les cas scientifiques disponibles. La cible de performance compare les médianes Criterion de la base et de la proposition sur le même runner. Un rapport supérieur à 1,20 pour un banc déjà suivi fait échouer le contrôle. Le premier ajout d’un banc établit sa référence.

Les [décisions d’architecture](adr/) relient les exigences scientifiques aux frontières du code. Le [tableau des lots](../plans/plan-noyau-v2-lots.md) indique leur avancement.
