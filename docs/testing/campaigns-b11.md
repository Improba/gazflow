# Exécutions durables et campagnes B11

## Contrat et reprise

`POST /api/v2/jobs` prend `{"id":"mon-etude","request": ...}` où la requête est celle de `/simulate/transient` avec `delivery: batch`. Le serveur valide les entrées, fige le réseau, les options, l’origine déclarée et l’empreinte du binaire. La même clé et les mêmes entrées donnent la même exécution. Une différence retourne 409. Les identifiants de file sont distincts du catalogue des exécutions HTTP et ne créent pas un ZIP.

`GET /jobs/{id}` expose l’attente, les tentatives et l’état. `completed` signifie que le moteur a rendu un verdict. Lire aussi `result.status`, `last_accepted_time_s`, les événements et la couverture. Une intégration partielle peut se terminer par `not_converged`. Un échec de la file vaut `failed`. `POST /jobs/{id}/cancel` est idempotent. Il ferme l’écriture immédiatement et le calcul coopère à la prochaine observation de pas. Les blocs déjà écrits restent consultables.

`GET /jobs/{id}/blocks?after=0&limit=4` lit jusqu’à 16 blocs par page. Suivre `next_after`. Le dernier bloc visible durant une exécution est provisoirement le dernier. Chaque bloc persiste les temps d’au plus 16 pas acceptés, les trames demandées et une empreinte sur les états détaillés du moteur, le diagnostic et les bilans, même hors grille de sortie. Le dernier bloc peut être incomplet. Les trames ne seront pas répétées dans le résultat terminal. Les compteurs et les bilans se lisent sur ce résultat.

Chaque nouveau bloc contient `output_prefix_sha256`, un tableau de même longueur que `outputs`, vide si le bloc ne publie aucune trame. L’entrée d’indice i couvre tous les pas du bloc depuis le premier jusqu’à la trame `outputs[i]` incluse, y compris les pas non publiés. Si cette trame clôt le bloc, l’empreinte est égale à `checkpoint_sha256`. Le calcul repart de zéro à chaque bloc. Pour comparer le passé jusqu’à une sortie, vérifier aussi les empreintes des blocs précédents et la concordance des calendriers. Un ancien bloc reste lisible sans ce tableau. Si une coupure tombe à l’intérieur de ce bloc, sa seule empreinte finale ne permet pas d’isoler le passé.

La migration SQLite 3 ajoute une file et des blocs séparés des anciens résultats. Un consommateur par serveur partage la limite des calculs simultanés. Il prend un bail de 60 s renouvelé toutes les 15 s. Après expiration, un autre consommateur peut reprendre le calcul. Chaque écriture vérifie le propriétaire dans la même transaction. Une ancienne tentative ne peut plus publier. Pour revenir à un moteur antérieur, conserver une sauvegarde de la base avant migration, puis rouvrir cette sauvegarde avec cette version.

La reprise est une **reconstruction depuis l’origine**. Le serveur vérifie l’empreinte des entrées et le binaire, puis rejoue le préfixe pour reconstruire le contrôleur, les modes, les délais, les parcelles et les extrema. Le résultat de chaque bloc déjà durable doit être identique octet par octet. Toute divergence arrête la reprise. Un pas est compté une seule fois dans le résultat. Cette stratégie coûte un nouveau calcul du préfixe et ne fournit pas de démarrage instantané à la frontière. Les blocs bornent la taille d’une page en pas. La mémoire des maillages, événements, historiques de transport et calendriers reste à mesurer par étude.

## Pilotage par terminal

Avec le serveur local démarré, préparer un fichier de requête JSON identique à celui de `POST /simulate/transient` avec `delivery: batch`. Le [client de campagne](../../scripts/gazflow-campaign.py) utilise uniquement la bibliothèque standard de Python. La valeur par défaut de `--api` est `http://127.0.0.1:3001/api/v2`. Changer la clé pour étudier une variante.

```sh
python3 scripts/gazflow-campaign.py submit variante-1 demande.json
python3 scripts/gazflow-campaign.py status variante-1
python3 scripts/gazflow-campaign.py collect variante-1 > variante-1.jsonl
```

`collect` attend jusqu’à 600 s par défaut. Une ligne JSON par bloc est suivie d’une ligne `job` après vérification des temps, de l’ordre et des quantités. Une coupure peut laisser un fichier incomplet, sans ligne terminale. Le code de sortie vaut 0 pour une convergence, 1 pour une erreur de client ou une attente expirée, 2 pour un verdict numérique défavorable et 3 pour une annulation ou un échec de file. `cancel variante-1` demande l’annulation. Le [choix d’architecture B12](../architecture/adr/b12-campagnes.md) indique quand réexaminer un calcul en ligne de commande sans serveur.

## Recette reproductible

Dans un conteneur backend jetable, après installation des données GasLib-11, exécuter depuis `/app/back` les commandes suivantes. Le script crée sa propre base, lance le serveur sur le port 3018 et arrête uniquement ses processus enfants. La deuxième instance démarre sans réseau installé.

```sh
cargo build --locked -p gazflow-server --features nlp-ipopt --bin gazflow-back
python3 -B /app/scripts/validate-campaigns.py target/debug/gazflow-back /tmp/b11.json
```

Premier essai Linux, binaire de développement avec IPOPT et un seul calcul simultané. Les horodatages SQLite sont en secondes Unix entières. Les délais ne constituent ni une promesse de performance ni le banc D14. Les trois dossiers de la file ont des sorties et des indicateurs identiques au chemin HTTP synchrone après mise à part de l’identifiant.

| Cas | Attente (s) | Durée depuis prise en charge (s) | Blocs | Pas | Sorties |
|---|---:|---:|---:|---:|---:|
| GasLib-11 jour, 30 min | 1 | < 1 | 1 | 6 | 6 |
| GasLib-11 pointe, 30 min | 1 | 1 | 1 | 6 | 6 |
| ODRÉ, journée sur conduite fictive | 2 | 7 | 92 | 1 463 | 24 |

L’arrêt forcé après deux blocs observés sur ODRÉ a nécessité deux tentatives. Le redémarrage, attente d’expiration incluse, a pris 72,03 s. Les 92 empreintes des blocs concordent avec la journée continue, jusqu’à 86 400 s. Maximum RSS du processus source 43 272 Kio, seconde instance 40 376 Kio, base de 409 600 octets. L’essai [HTTP synthétique](../../back/crates/gazflow-server/tests/study_archive.rs) répète la reprise après une perte de processus simulée puis altère un bloc pour exiger le refus. [Tests du stockage](../../back/crates/gazflow-server/src/store/jobs.rs) pour les conflits, l’annulation répétée et la pagination.

La seconde passe avec le [client](../../scripts/gazflow-campaign.py) retrouve les mêmes trames et empreintes de blocs. Elle contrôle aussi deux annulations successives d’une tâche en attente. L’attente initiale vaut 1 s pour les trois études. La reprise de la journée a pris 88,46 s avec les tests du workspace en cours. Les maximums RSS sont de 43 632 puis 40 536 Kio. Les temps des deux passes ne sont pas directement comparables.

Le [service de calcul](../../back/crates/gazflow-server/tests/stationary_service.rs) couvre séparément le stationnaire et NoVa sur jour et pointe, avec ou sans IPOPT. Les commandes figées restent rejouables sans recherche native. La file durable v2 est limitée aux trajectoires transitoires.
