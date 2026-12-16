# Comparer une série à une référence publique ou construite

L’outil A05 traite une grandeur prédite par objet, sur une grille exacte. Il complète la [matrice de validation](../README.md) par un contrôle du calendrier et des décisions. Sa portée actuelle couvre la pression absolue, le débit massique orienté et le stock. Les contrôles portent sur les instants communs annoncés à l’avance. Le comparateur refuse une lacune au lieu d’interpoler.

## Avant la simulation

1. Rechercher la grandeur **non imposée** dans une publication ou un dépôt public, ouvrir les fichiers et contrôler unités, incertitudes, phase, hypothèses de fermeture, horloge, résolution et licence. Conserver les liens et les motifs de rejet. Les profils de consommation du [banc ODRÉ](../../../testing/corpus/synthetic/odre/README.md) décrivent des sollicitations et ne mesurent aucune pression locale.
2. En l’absence de données comparables, établir les résultats attendus par une loi analytique, une énumération ou un autre code. Faire relire l’indépendance du calcul, son domaine et ses limites. Une sortie antérieure de GazFlow sert à la non-régression, jamais à construire cette référence.
3. Figer les conditions, l’origine des temps, les transformations, les points de comparaison, les attendus et les critères justifiés. La référence et les entrées normalisées sont des pièces distinctes. Si la publication rassemble sollicitations et mesures dans un même tableau, extraire séparément les seules entrées du moteur en conservant la provenance du tableau complet. Enregistrer leurs empreintes avec la version du protocole avant le calcul. Ne pas assouplir un seuil après observation.
4. Capturer l’observation issue du calcul, vérifier le statut et la couverture. Conserver le rapport et les fichiers sources, ou leur recette de récupération si la redistribution est limitée. Refaire le contrôle après une erreur volontaire dans une copie.

## Interface

Depuis la racine du dépôt, avec Python 3.10+ et sa bibliothèque standard.

```sh
python3 docs/science/validation/series/test_series.py
python3 docs/science/validation/series/check_odre.py /tmp/odre-a02.json
python3 docs/science/validation/series/compare_series.py reference.json observation.json source.csv entrees.json
```

La deuxième commande exploite le rapport de la [campagne complète](../../../testing/corpus/synthetic/odre/README.md#campagne-complète) avec les quatre maintiens. On compare dix pressions en aval et dix débits à l’entrée par maintien. Les limites de décision de cet exercice sont la pression amont et le débit nul. Elles testent uniquement la comparaison, sans valeur de sécurité ni de réglage. La troisième commande accepte tout fichier source dont l’empreinte est celle déclarée. Les codes de sortie sont 0 pour le succès technique, 1 pour un écart ou une décision différente et 2 pour des données incompatibles ou incomplètes.

Le [jeu de tests](test_series.py) fournit des exemples de paires JSON. Les deux fichiers utilisent les champs suivants.

| Champ | Définition |
|---|---|
| case_id, object_id | Identifiants stables de la situation et du point observé, extrémité comprise |
| input_sha256 | SHA-256 des octets du dossier d’entrées ou de son manifeste, avec origine temporelle et conditions |
| role | predicted uniquement. Une entrée prescrite est refusée |
| quantity, unit | pressure_pa_abs et Pa_abs, mass_flow_kg_s et kg/s, ou linepack_kg et kg |
| times_s, values | Instants numériques croissants depuis la même origine, sans doublons, et valeurs finies de même longueur |

L’observation précise `engine_revision` (SHA Git complet). La référence ajoute les champs suivants.

- `kind` vaut `measurement`, `independent_solver` ou `constructed`. Dans `source`, renseigner `name`, `version`, `license`, `method`, `sha256` et une URL publique HTTPS dans `url`. Pour un cas construit, l’URL peut être nulle et la source est le fichier du calcul indépendant. Le contrôle vérifie les empreintes des fichiers fournis. Le relecteur examine l’origine réelle, les droits et la méthode.
- `criteria` contient `absolute` dans l’unité de la série, `relative` sans dimension, `limit` dans l’unité de la série et `justification`. Comme dans le noyau, la tolérance est le maximum du seuil absolu et du seuil relatif multiplié par la valeur absolue de la référence. À zéro, le seuil absolu s’applique sans division.

## Interpréter le rapport

Le biais est la moyenne des valeurs observées moins les valeurs prévues. Le p95 porte sur les écarts absolus, au rang supérieur. La décision vaut vrai si la valeur atteint ou dépasse `limit`. Un seul désaccord de décision fait échouer le contrôle même si tous les écarts sont dans les tolérances.

Un cas construit ou une simulation tierce conserve `physical_validation: not_assessed`. Une mesure conserve `review_required`, même si tous les tests numériques passent. La validation physique demande notamment de confronter les écarts aux incertitudes dans le domaine effectivement couvert. Le comparateur ne certifie ni la provenance déclarée ni l’équivalence avec un produit tiers.
