# API de calcul v2

Le [contrat OpenAPI](../contracts/openapi-v2.yaml) décrit le calcul stationnaire avant l'implémentation du serveur. L'appel désigne le réseau par son identifiant et fournit une condition de pression absolue dans chaque composante hydraulique. Les soutirages sont négatifs en kg/s. Le préréglage nommé développe ses options dans la réponse. Un appel avec options explicites fournit le modèle de gaz et les paramètres du solveur. Les [exemples JSON](../contracts/v2/steady-examples.json) montrent une étude stationnaire sur une frontière à pression imposée. Les empreintes et l'identifiant d'exécution de cet exemple sont illustratifs.

Une réponse de calcul contient le statut, l'identifiant d'exécution, les unités et l'estampille du modèle. La pression est absolue en Pa. Le débit volumique normal, en m³/s, se rapporte à la température et à la pression de `model_stamp.model_options.reference_conditions`. Quand le calcul converge, les débits massiques et volumiques sont publiés ensemble. Un calcul avec qualité fournit aussi la puissance transportée en W. Un échec numérique restitue ses résidus, et un problème de structure restitue ses identifiants. Le schéma distingue ces diagnostics des valeurs publiables.

Les profils de pression, la géométrie des organes et les compositions restent validés par le noyau. Le schéma peut vérifier qu'au moins une pression est imposée. La vérification d'une pression par composante exige la topologie du réseau. Les options de la requête définissent le calcul pour son exécution entière.

Le contrôle Docker vérifie la structure OpenAPI et les exemples des deux côtés de la frontière de validité. Depuis la racine du dépôt :

```sh
docker run --rm -v "$PWD:/repo:ro" python:3.12-slim sh -ec \
  'pip -q install openapi-spec-validator==0.7.2 PyYAML==6.0.2 && python /repo/scripts/check-openapi-v2.py'
```

## Transitoire HTTP et WebSocket

Une étude transitoire déclare la durée, les profils temporels aux frontières et l'origine de l'état initial. Pour un état fourni, le profil spatial d'une conduite contient la position, la pression absolue et le débit massique aux points du maillage. Une consigne de régulation est un événement daté. Les profils temporels déclarent leur interpolation et leurs instants en secondes. Le noyau vérifie les bornes, l'ordre des instants et leur compatibilité avec le réseau.

En mode HTTP différé (`delivery: stream`), la réponse 202 fournit le chemin du WebSocket à ouvrir. Le serveur envoie chaque pas accepté puis un message terminal. Les entrées et sorties de conduite ont chacune leur débit massique et volumique normal. Quand une intégration échoue, la réponse batch conserve les pas acceptés et le motif d'échec. Quand elle échoue avant le premier pas, le message WebSocket terminal peut porter `last_accepted_time_s: null`.
