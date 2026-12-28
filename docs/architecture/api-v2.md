# API de calcul v2

Le [contrat OpenAPI](../contracts/openapi-v2.yaml) décrit les études et les formats échangés avec le serveur. L'appel désigne le réseau par son identifiant et fournit une condition de pression absolue dans chaque composante hydraulique. Les soutirages sont négatifs en kg/s. Le préréglage nommé développe ses options dans la réponse. Un appel avec options explicites fournit le modèle de gaz et les paramètres du solveur. Les [exemples JSON](../contracts/v2/steady-examples.json) montrent une étude stationnaire sur une frontière à pression imposée. Les empreintes et l'identifiant d'exécution de cet exemple sont illustratifs.

Une réponse de calcul contient le statut, l'identifiant d'exécution, les unités et l'estampille du modèle. La pression est absolue en Pa. Le débit volumique normal, en m³/s, se rapporte à la température et à la pression de `model_stamp.model_options.reference_conditions`. Quand le calcul converge, les débits massiques et volumiques sont publiés ensemble. Un calcul avec qualité fournit aussi la puissance transportée en W. Un échec numérique restitue ses résidus, et un problème de structure restitue ses identifiants. Le schéma distingue ces diagnostics des valeurs publiables.

Les profils de pression, la géométrie des organes et les compositions restent validés par le noyau. Le schéma peut vérifier qu'au moins une pression est imposée. La vérification d'une pression par composante exige la topologie du réseau. Les options de la requête définissent le calcul pour son exécution entière.

Le contrôle Docker vérifie la structure OpenAPI et les exemples des deux côtés de la frontière de validité. Depuis la racine du dépôt :

```sh
docker run --rm -v "$PWD:/repo:ro" python:3.12-slim sh -ec \
  'pip -q install openapi-spec-validator==0.7.2 PyYAML==6.0.2 && python /repo/scripts/check-openapi-v2.py'
```

## Origines, limites et erreurs

L'interface appelle l'API depuis sa propre origine : même processus en déploiement et sur le bureau, proxy de développement sur le port 9000. Le serveur n'accorde par défaut aucune permission CORS. `GAZFLOW_CORS_ORIGINS` liste des origines exactes (`https://outil.exemple.fr`, sans chemin, `*` refusé) qu'un autre site peut utiliser, avec l'en-tête `Authorization` en mode protégé.

Sans fichier d'accès, le serveur vérifie aussi deux en-têtes, car un port local reste joignable depuis une page ouverte dans le navigateur de l'ingénieur :

- `Host` doit désigner `localhost`, `127.0.0.1`, `[::1]` ou un nom de `GAZFLOW_ALLOWED_HOSTS` (noms séparés par des virgules, sans schéma ni port). Un autre nom reçoit 403 avec `field: "host"`, ce qui bloque le rebinding DNS ;
- `Origin`, s'il est présent, doit avoir l'un de ces noms d'hôte ou figurer dans `GAZFLOW_CORS_ORIGINS`. Une autre origine, `null` comprise, reçoit 403 avec `field: "origin"`, y compris pour l'import multipart et l'ouverture d'un WebSocket, qui échappent à la pré-vérification CORS.

Un client sans navigateur (curl, scripts, campagnes) n'envoie pas `Origin` et reste admis. En mode protégé, le jeton porteur suffit : ni `Host` ni `Origin` ne sont contrôlés.

Avant toute allocation, une étude stationnaire, transitoire, de calibration, NoVa ou d'indisponibilité est refusée en 400 au-delà des limites suivantes, réglables par variable d'environnement :

| Grandeur | Défaut | Variable | Champ de l'erreur |
|---|---|---|---|
| Mailles de conduite, Σ max(1, ⌈L/Δx⌉), maillage par défaut compris | 2 000 000 | `GAZFLOW_MAX_CELLS` | `closure.max_cell_length_m` |
| Durée simulée | 31 jours (2 678 400 s) | `GAZFLOW_MAX_DURATION_S` | `duration_s` |
| Pas minimum, ⌈`duration_s` / `step_control.max_seconds`⌉ | 2 000 000 | `GAZFLOW_MAX_STEPS` | `solver_options.step_control.max_seconds` |

Ces défauts admettent tous les cas du dépôt avec une large marge : GasLib-4197 compte environ 44 000 mailles à 100 m et au plus 364 000 avec le maillage par défaut, et une journée à 37,5 s fait 2 304 pas. Une valeur invalide empêche le démarrage.

Un corps de requête au-delà de la limite de sa route reçoit 413 au format d'erreur commun, par exemple « requête de 33 Mio au-delà de la limite de 32 Mio de cette route ». Les limites sont de 32 Mio pour `PUT /networks/{network_id}`, `/simulate/*`, `/jobs`, `/calibrate`, `/nova/*` et `/studies/n-1`, de 64 Mio pour les imports, les dossiers et `/exports/read`, de 16 à 256 Kio pour les bancs isolés (tube, cuve, conduite caractéristique) et de 2 Mio pour les autres routes. Une révision de GasLib-4197 envoyée par l'éditeur pèse 2,2 Mio. Un JSON refusé reçoit 400 avec « JSON invalide : » ou « JSON mal formé : » suivi du chemin et de la cause. Les autres rejets d'en-têtes ou de paramètres suivent le même format. Un échec du lecteur cartographique renvoie un motif court, sans trace Python ni chemin du serveur, et consigne le détail dans le journal.

La réponse d'un calcul publié est le texte JSON enregistré pour `GET /runs/{run_id}/export`, octet pour octet.

## Calcul local

Le [moteur en ligne de commande](../quickstart.md#calculer-en-ligne-de-commande) lit une enveloppe JSON `gazflow-calculation/v1`. Les quatre champs obligatoires sont `schema_version`, `network_sha256`, `kind` et `request`. Le dernier reprend le corps HTTP de `POST /api/v2/simulate/steady` pour `steady`, de `POST /api/v2/simulate/transient` en mode `batch` pour `transient` ou de `POST /api/v2/nova/validate` pour `nova`. L’exécution appelle les mêmes traitements dans un catalogue isolé, sans écoute HTTP. Le réseau doit avoir la même empreinte que celle de l’enveloppe.

Dans le catalogue des réseaux, `local_catalog` indique si le réseau installé peut servir au calcul local. `local_nomination_sha256` associe les nominations locales disponibles à l’empreinte de leurs données interprétées, densités comprises. Pour une nomination référencée par identifiant, recopier la valeur correspondante dans `request.nomination_sha256`. Le champ est facultatif sur HTTP et obligatoire pour cette référence en CLI. Le moteur le vérifie avant la recherche. Pour une nomination directement incluse dans la requête, omettre ce champ.

Une exécution admise retourne `gazflow-calculation-result/v1` avec `kind`, `network_id`, `network_sha256`, `result` et `replay`. Le corps `result` suit le contrat HTTP. Le rejeu hydraulique est présent pour une nomination vérifiée et vaut `null` sinon. Les identifiants locaux sont propres à cette exécution. Aucun dossier n’est enregistré sur le serveur.

## Transitoire HTTP et WebSocket

Le champ facultatif `gerg_isothermal_table` est commun aux requêtes HTTP, au flux et au calcul local. À `true`, il sélectionne la grille de pression du banc D14 pour GERG-2008 à température et composition fixes. La préparation refuse un autre modèle, le transport de composition ou le couplage thermique. Le résultat porte `model_stamp.eos_evaluation = pressure_table`. La grille intervient dans l’empreinte des conditions. L’absence de l’option et la valeur `false` conservent le calcul direct et les empreintes antérieures. Le format des journées actives B14 reste inchangé.

Le moteur sélectionne [Newton Auto](../science/model/newton60.md) pour les étages TR-BDF2 admissibles avec cette table. Une loi active conservée ou un pas de reprise Euler entraîne le retour à la référence. Ce choix d’assemblage est interne au moteur. Les requêtes, les réponses et l’estampille du modèle gardent le même format.

Le [transport de composition](../science/model/transport63.md) conserve le parcours historique par défaut. L'application Rust peut choisir le parcours indexé en série ou fournir un groupe de deux fils. Les réglages de [résolution temporelle et spatiale](../science/model/raffinement61.md) sont des options du noyau Rust. La reprise du pilote à 23 h reste réservée au banc de validation. Ces travaux ne modifient pas le contrat HTTP.

Pour [le transitoire local](../testing/calcul-transient.json), choisir `kind: "transient"` dans l’enveloppe de calcul. Le champ `request` reprend `POST /api/v2/simulate/transient` avec `delivery: "batch"` obligatoire. Le résultat conserve le calendrier, le statut et les pas publiés. Le code 0 indique la convergence, y compris si une borne a été franchie. Le code 3 conserve le diagnostic en cas d’arrêt.

`POST /api/v2/exports/read` accepte aussi le résultat local transitoire dans la limite de 64 Mio. Les six champs de l’enveloppe sont obligatoires, `replay` vaut `null` et l’empreinte doit correspondre à `result.model_stamp.network_sha256`. La réponse reprend l’enveloppe `gazflow-export/v2` et conserve le résultat brut. La lecture ne crée aucune archive. Une concordance d’empreintes ne certifie ni la provenance ni l’exactitude du fichier.

Le champ optionnel `summary.node_pressure_limits` conserve le nombre de nœuds bornés, la couverture, les pas avec dépassement, la pire marge et le premier dépassement observé. Les anciennes archives peuvent en être dépourvues. [Convention des marges et limites de l’échantillonnage](../science/model/07-numerics.md#pression-et-stock-en-fin-de-pas).

Une étude transitoire déclare la durée, les profils temporels aux frontières et l'origine de l'état initial. Pour un état fourni, le profil spatial d'une conduite contient la position, la pression absolue et le débit massique aux points du maillage. Une consigne de régulation est un événement daté. Les profils temporels déclarent leur interpolation et leurs instants en secondes. Le noyau vérifie les bornes, l'ordre des instants et leur compatibilité avec le réseau.

En mode HTTP différé (`delivery: stream`), la réponse 202 fournit le chemin du WebSocket à ouvrir. Le serveur envoie une trame par résultat publié puis un message terminal. Après l’archivage, une nouvelle connexion rejoue les résultats depuis SQLite. Les entrées et sorties de conduite ont chacune leur débit massique et volumique normal.

Le champ facultatif `output_mode` choisit les pas publiés dans `accepted_steps`, le flux WebSocket et l’archive.

- `all_steps` (par défaut) publie chaque pas accepté, même si `output_times_s` est renseigné.
- `requested` publie les instants positifs de `output_times_s` et la fin de l’étude, une fois chacun. Sans liste ou avec une liste vide, seul l’état final est demandé. Pour une étude de 600 s avec `"output_times_s": [200, 400]`, ce mode publie les résultats à 200, 400 et 600 s.

La réponse batch et le message terminal indiquent le nombre total de pas acceptés (`accepted_step_count`) et le dernier instant atteint (`last_accepted_time_s`, ou `null` si aucun pas n’a été accepté). En cas d’échec, les sorties déjà publiées restent disponibles avec le motif. Si l’étude précédente s’arrête à 350 s, seule la sortie de 200 s est disponible et le dernier instant accepté vaut 350 s.

Le champ `summary` du résultat et des trames terminales contient les [bilans et extrema](../science/validation/transient/README.md) accumulés avant la sélection des sorties. Les nouvelles études disposent d’un [dossier ZIP](../contracts/study-v1/README.md) via `GET /api/v2/runs/{run_id}/study`. Le serveur destinataire accepte ce ZIP par `POST /api/v2/studies/replay` et recalcule les états à commandes fixées.

Les profils sont maintenus ou interpolés linéairement entre points, avec le premier point à 0 s. Un saut et une rampe peuvent coïncider au même instant. Les événements ouvrent, ferment ou reconfigurent un organe ; pour isoler une conduite en conservant son stock, utiliser un organe de coupure distinct. `output_times_s` fixe les fins de pas supplémentaires demandées au solveur. La liste accepte des instants distincts de 0 à `duration_s` inclus, dans un ordre quelconque. L’état initial à 0 s ne compte pas comme un pas et une fin d’étude demandée explicitement apparaît une seule fois. Un instant trop proche d’un événement ou d’un autre pas peut être incompatible avec le minimum de pas admissible. Pour comparer les deux modes sans modifier le calendrier d’intégration, conserver la même liste. L’estampille identifie la révision du réseau, l’état initial, le calendrier des frontières et la durée.

Le champ `conditional_events` déclare des événements conditionnels : une grandeur lue (pression d’un nœud ou débit d’entrée d’un élément), un seuil, un sens, un réarmement optionnel, un délai et une action. Le déclenchement est publié avec `trigger_time_s`, `bracket_start_s` et `tolerance_met`. `step_control` choisit entre le contrôle adaptatif et le pas imposé (`adaptive: false`), et `error_estimator` entre le doublement de pas et l’estimateur embarqué. Sans `max_cell_length_m`, le serveur déduit la longueur de maille et la publie dans `mesh`. Les commandes de régulateur acceptent `inlet_pressure_setpoint_pa_abs`, `min_inlet_pressure_pa_abs` et `max_outlet_pressure_pa_abs`, et celles de station `ramp_fraction`. Le contrat décrit aussi `injection_gas` et `quality.global_gas` pour le gaz par grandeurs globales de sources ; le résultat transitoire du serveur ne publie pas encore les mélanges par nœud. Le schéma complet est dans le [contrat OpenAPI](../contracts/openapi-v2.yaml).


`model_options.pipe_storage` choisit la loi de stockage des conduites en transitoire : `thermal_relaxation` par défaut, où l’écart de température du gaz relaxe vers la paroi avec un temps d’échange calculé (célérité adiabatique pour une manœuvre rapide, isotherme pour une variation lente) ; `isothermal` ; ou `isentropic`, limite sans échange à origine fixe. Le plancher de Courant et la maille par défaut suivent la célérité adiabatique hors `isothermal`. Avec `thermal`, la relaxation suit l’échange du modèle thermique de l’étude (coefficient global vers le sol ou film radial vers la paroi) à partir de la température des lots, et `isentropic` est refusé en 400 ; `isothermal` demandé avec `thermal` garde le stockage isotherme décalé d’un pas. `model_stamp` nomme toujours la loi ; son absence, propre aux estampilles antérieures, vaut `isothermal`. Le `scenario.json` d’un dossier d’étude la nomme aussi, et le rejeu lit comme `isothermal` un dossier antérieur qui l’omet. [Stockage à relaxation thermique](../science/model/02-pipe.md#stockage-à-relaxation-thermique)

`solver_options.composition_coupling` vaut `predicted` par défaut dans une nouvelle requête. Dans une estampille ou un [dossier antérieur](../contracts/study-v1/README.md#lecture-des-versions-antérieures), son absence indique `lagged`. Le serveur applique cette règle avant de comparer ou de rejouer le scénario. La comparaison ignore le zéro initial facultatif du calendrier.

Les études thermiques et de qualité activent leurs drapeaux dans `model_options` et déclarent leurs données dans `closure.thermal` et `closure.quality`. Le serveur publie les températures calculées et la puissance calorifique supérieure signée en W. En qualité transitoire, les deux puissances par conduite utilisent la composition suivie au port et dans le sens effectif d’écoulement. Le comptage volumique des propriétés ISO 6976 utilise la référence de qualité déclarée.

Une initialisation stationnaire traçable est requise pour suivre la composition ou l’enthalpie. `injection_composition_knots` et `injection_temperature_knots` introduisent des changements de prescription aux instants déclarés. En thermique, une injection positive requiert une température déclarée par calendrier, dans la configuration ou dans le réseau importé. Le suivi transitoire utilise des conditions d’injection et de soutirage massiques.

## Campagnes transitoires

[La file durable](../testing/campaigns-b11.md) accepte un identifiant de campagne et une requête transitoire `batch` via `POST /api/v2/jobs`. La remise de la même étude sous la même clé est idempotente. Lire le bilan dans `GET /api/v2/jobs/{id}`, puis parcourir `GET /api/v2/jobs/{id}/blocks`. Le statut de la file et le verdict numérique sont distincts. `POST /api/v2/jobs/{id}/cancel` clôt une tâche en attente ou en cours. Les calculs stationnaires et NoVa utilisent le service commun Rust et conservent leurs routes synchrones.

## Stockage indépendant

La route `POST /api/v2/studies/reservoir` calcule le [temps de tenue et le bilan de masse](../science/validation/transient/b07-reservoir.md) d’un réservoir isotherme idéal. Elle accepte une enveloppe de capacités en fonction de l’inventaire et des phases de débit. L’état initial et les résultats des phases sont rendus directement, sans archivage.

## Détente d’azote en tube isolé

`POST /api/v2/studies/tube` prend le même JSON que `gazflow-back tube fichier.json` et `gazflow-back tube -` sur l’entrée standard. Ce calcul analytique de banc suppose un tube droit isolé, des extrémités fermées et deux lèvres en régime sonique. Les positions des capteurs sont mesurées depuis l’extrémité gauche et les pressions absolues sont exprimées en Pa.

Le rapport contient 121 instants jusqu’au premier retour d’onde à une lèvre. À chaque instant, les pressions suivent l’ordre des capteurs saisis et la masse évacuée cumule le débit des deux lèvres. Une date théorique de réflexion à un capteur peut dépasser `horizon_s`. Les chroniques s’arrêtent à cet horizon.

Le calcul est synchrone et sans archivage. Le serveur protégé exige un rôle éditeur ou administrateur et journalise l’appel. La requête est limitée à 16 Kio. Les données réseau et les scénarios d’accident sont hors du contrat.

## Nominations, indisponibilités et calibration

Une nomination exprime les injections massiques signées sous forme de valeurs imposées ou de bornes. Le verdict de faisabilité renvoie l’exécution qui a rejoué les commandes, la frontière de pression, les débits obtenus et les marges. La recherche qui épuise ses essais conserve ses diagnostics. Un verdict d’impossibilité exige une preuve de bilan ou d’isolement. Les réponses de capacité identifient les essais effectivement exécutés.

Une indisponibilité de machine désigne la machine et sa station. En mode commandes figées, chaque cas renvoie le résultat stationnaire et les îles. En mode commandes réajustables, il renvoie le verdict de la recherche. La calibration précise les paramètres partagés par groupe de conduites et les bornes positives de leur transformation logarithmique. Chaque mesure indique l’unité et son incertitude. Une pression relative porte sa référence atmosphérique et un débit normal ses conditions de référence.

Le rapport de `POST /api/v2/calibrate` contient les paramètres estimés et les statistiques de pression et de débit en unités SI, avec les écarts-types déclarés pour calculer les résidus pondérés. Les intervalles et la covariance sont absents au sens statistique quand ils valent `null`, par exemple lorsque le rang est déficient ou qu’un paramètre atteint une borne. `rejected_rows[].index` repère la mesure dans la liste soumise à partir de zéro. Les routes de recherche NoVa et d’indisponibilité sont disponibles avec la fonctionnalité serveur `nlp-ipopt`.

## Réseau et import

`GET /api/v2/networks/{network_id}` renvoie les nœuds, les arêtes orientées, les équipements de station, les propriétés des sources et l’empreinte de cette révision. Une édition par `PUT` présente l’empreinte lue et la nouvelle topologie complète. Le serveur vérifie les identifiants, les références et les paramètres physiques avant de publier la révision. Une édition concurrente sur une ancienne empreinte reçoit le statut HTTP 409.

Le [format par tables CSV](import-tables.md) utilise `POST /api/v2/networks/import` avec `format=tables` et une partie par table. `POST /api/v2/networks/{network_id}/tables` vérifie la révision demandée et exporte les tables en ZIP.

Pour un import GasLib, le formulaire joint le fichier réseau et, lorsqu’ils sont disponibles, le catalogue de machines et la nomination. Le champ `atmosphere_pa_abs` définit le passage des pressions relatives aux pressions absolues. Pour la cartographie, les deux parties désignent les couches nœuds et arêtes. Un shapefile est livré avec ses fichiers associés dans une archive ZIP par couche. Le mapping JSON indique les colonnes, leurs unités, les valeurs par défaut et les systèmes de coordonnées. Le reçu identifie les valeurs effectivement appliquées et les nominations importées. La restitution des résultats d’étude est décrite dans le [contrat des exports](export-contract.md).


## Migration depuis v1

| Usage | API historique | API v2 |
| --- | --- | --- |
| Réseau | Réseau actif global | `network_id` dans chaque étude, et empreinte de révision en lecture et édition |
| Pression | `pressure_bar` selon le point d’entrée historique | `conditions.pressure_pa_abs` en Pa absolus ; multiplier les bar absolus par 100 000 |
| Débits de réseau | Débit de volume normal | Injections signées en kg/s ; les sorties ajoutent les m³/s aux références de l’estampille |
| Conditions de calcul | Réglages de session, dont mode global des cartes compresseur | Préréglage ou options explicites et commandes propres à la requête ; les options sont restituées dans `model_stamp` |
| Transitoire | `/api/simulate/transient` et réponses historiques | `/api/v2/simulate/transient`, instant en secondes, débits par port, stock en kg ; option `stream` |
| Verdict de nomination | Résultat et codes historiques | `/api/v2/nova/validate`, `outcome.verdict` et `run_id` ; `replay_run_id` désigne la solution vérifiée si elle existe |
| Calibration | Mesures et statistiques historiques | `/api/v2/calibrate`, horodatages RFC 3339, incertitude et métrologie par mesure, statistiques séparées |
| Export | `/api/export/{simulation_id}?format=…` | `/api/v2/runs/{run_id}/export` avec négociation de représentation ; `/api/v2/exports/read` lit les archives existantes |

Le binaire expose les routes de calcul v2. Le contrôle de disponibilité `GET /api/health` reste accessible pour les sondes de déploiement. Les archives v1 au format JSON restent lisibles avec leur étiquette de modèle.
