# Recette C10 du plan J/J+1

Le plan utilise une seule intégration transitoire depuis un état complet daté pour chacune des variantes. Le début et la fin de chaque journée sont définis en heure civile dans le fuseau choisi. Les profils et les commandes sont calculés sur l’axe physique en secondes écoulées. L’état doit être daté exactement au début de J.

## Entrées et dossier

- **État complet daté** charge un fichier JSON `gazflow-plan-initial/v1`. Il contient `schema_version`, `network_sha256`, `time_utc`, `source`, `initial` et `model`. `initial` reprend la forme `supplied` de `TransientRequest`, avec les frontières, toutes les pressions nodales et le profil de chaque conduite depuis 0 m jusqu’à sa longueur. `model` contient un préréglage ou les options explicites `model_options`, `solver_options` et `closure`. L’initialisation fournie isotherme couvre le périmètre C10.
- **Nomination J, J+1 ou renomination** charge un fichier JSON `gazflow-plan-nomination/v1`. Il contient `schema_version`, `id`, `source`, `from_utc`, `until_utc` et `mass_profiles_kg_s`. Chaque clé de la dernière carte est un nœud. Ses valeurs sont des points `{time_s, value}` sur la fenêtre déclarée et commencent à zéro. Les débits sont signés en SI, positifs à l’injection. Le plan compare des nominations ou prévisions déjà converties en débit massique, avec leurs sources déclarées.
- **Dossier de plan** exporte au format `gazflow-transport-dossier/v1` les entrées, la coupure, la référence et les variantes. Le dossier calculé conserve en plus les requêtes effectivement mises en file, les identifiants et empreintes B11 et les rapports terminaux. L’empreinte attendue est contrôlée par le serveur pendant la mise en file. La réouverture requiert le réseau d’origine à la révision déclarée.

La renomination démarre à la coupure. Avant son début et après sa fin, le compilateur conserve les profils de référence. Les variantes conservent aussi les commandes du passé, l’état initial et la grille de sortie commune qui inclut la coupure. Une indisponibilité utilise un organe distinct de la conduite stockée. Une commande manuelle peut utiliser une configuration de station existante, l’arrêt ou la dérivation. Les capacités déclarées et la présence de références aux frontières sont contrôlées avant le calcul, puis le solveur vérifie les contraintes physiques.

## Comparaison

Le stock final est la valeur publiée à la fin de J+1 dans un calcul convergé. L’énergie d’entraînement est estimée par trapèzes sur les observations disponibles des entraînements, avec une durée de couverture visible. Le dossier conserve les rapports du moteur et la provenance des nominations et modifications. Le coût reste indisponible en l’absence de données de prix. Les provenances de l’état et des prévisions sont déclarées par les fichiers d’entrée. L’estimation d’un état courant relève de D08, les coûts complets de C09 et l’optimisation de C11.

## Vérification

Démarrer un front et une API v2 de recette avec la file B11 et une base jetable, puis utiliser la commande ci-dessous.

```bash
GAZFLOW_FRONT_URL=http://127.0.0.1:9000 \
  GAZFLOW_API_URL=http://127.0.0.1:3001/api/v2 \
  PLAYWRIGHT_MODULE=/chemin/vers/playwright \
  node scripts/test-c10-browser.cjs
```

Le témoin synthétique utilise un état uniforme sans débit, deux nominations et des journées de 25 h puis 24 h. Une première variante modifie la demande au début de J+1 et une seconde programme l’indisponibilité d’un organe auxiliaire. La recette vérifie les sorties en commun avant la coupure, le stock final des trois calculs et la réouverture du dossier. Les tests de calendrier couvrent aussi le cas de 23 h. Les tests du service vérifient le passage à une configuration choisie à l’instant prescrit et le rejet d’une cible ou d’une frontière incompatible.
