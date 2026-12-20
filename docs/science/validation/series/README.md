# Comparer une série à une référence publique ou construite

L’outil A05 traite une grandeur prédite par objet, sur une grille exacte. Il complète la [matrice de validation](../README.md) par un contrôle du calendrier et des décisions. Sa portée actuelle couvre la pression absolue, le débit massique orienté et le stock. Les contrôles portent sur les instants communs annoncés à l’avance. Le comparateur refuse une lacune au lieu d’interpoler.

## Avant la simulation

1. Rechercher la grandeur **non imposée** dans une publication ou un dépôt public, ouvrir les fichiers et contrôler unités, incertitudes, phase, hypothèses de fermeture, horloge, résolution et licence. Conserver les liens et les motifs de rejet. Les profils de consommation du [banc ODRÉ](../../../testing/corpus/synthetic/odre/README.md) décrivent des sollicitations et ne mesurent aucune pression locale.
2. En l’absence de données comparables, établir les résultats attendus par une loi analytique, une énumération ou un autre code. Faire relire l’indépendance du calcul, son domaine et ses limites. Une sortie antérieure de GazFlow sert à la non-régression, jamais à construire cette référence.
3. Figer les conditions, l’origine des temps, les transformations, les points de comparaison, les attendus et les critères justifiés. La référence et les entrées normalisées sont des pièces distinctes. Si la publication rassemble sollicitations et mesures dans un même tableau, extraire séparément les seules entrées du moteur en conservant la provenance du tableau complet. Enregistrer leurs empreintes avec la version du protocole avant le calcul. Ne pas assouplir un seuil après observation.
4. Capturer l’observation issue du calcul, vérifier le statut et la couverture. Conserver le rapport et les fichiers sources, ou leur recette de récupération si la redistribution est limitée. Refaire le contrôle après une erreur volontaire dans une copie.

## Réserver les mesures pour la validation

Revue du 16 décembre 2026. Aucune des sources examinées ne nous a fourni ensemble une géométrie exploitable et les chroniques synchronisées de pression, débit, température et commandes avec incertitudes et droits documentés. Cette conclusion se limite aux fichiers accessibles et vérifiés.

| Piste publique | Usage retenu et pièce manquante |
|---|---|
| [TRR154](https://www.trr154.fau.de/transient-data/) et [GasLib](https://gaslib.zib.de/) | États initiaux, géométries et conditions aux limites pour B05. Les points prescrits ne sont pas des mesures de validation |
| [Expérience sur conduites parallèles, section 3](https://www.mdpi.com/2311-5521/8/2/45) et [étude d’estimation d’état](https://arxiv.org/abs/1912.05644) | Les publications analysent des mesures SCADA. Nous n’avons pas retrouvé une archive complète synchronisée et redistribuable pour les reproduire |
| [National Gas](https://www.nationalgas.com/our-businesses/operational-data/gas-data-portal) et [cadences de publication](https://data.nationalgas.com/about) | Débits du système et évolution du stock agrégé toutes les douze minutes pour ce dernier. Il manque le rattachement aux commandes et aux capteurs locaux du même modèle |
| [H₂-SimNet V2, Senese et al.](https://zenodo.org/records/17871393) | Données Simscape de pression et de débit, bruit et étiquettes, CC BY 4.0. [Import contrôlé et rejeu R12](h2-simnet/README.md) de 210 000 valeurs sur `down`. Deux voies masquées. Températures désactivées, commandes incomplètes et gaz à confirmer. Les scénarios R14 restent distincts |

Le [contrôle de recevabilité](check_holdout.py) exige deux fenêtres fermées, ordonnées et disjointes. Définir les bornes, les critères et les éventuelles zones tampons avant le réglage. Conserver les entrées imposées et la référence cachée dans des fichiers distincts. Aucune interpolation, substitution d’un point manquant ou correction tardive n’est admise sur cette grille stricte. Un rejeu dégradé constitue une expérience distincte.

```sh
python3 -B -m unittest discover -s docs/science/validation/series
python3 docs/science/validation/series/check_holdout.py contrat.json geometrie.json signaux.json separation
```

Le [témoin construit](test_holdout.py) illustre le format `gazflow-network-holdout/1`. Indiquer une URL HTTPS, la version, les droits, `kind` (`constructed` ou `instrumented_network`), l’origine UTC à la seconde, le pas entier et les bornes en secondes, ainsi que les SHA-256 des fichiers. Les canaux sont identifiés par objet et grandeur, avec unité, rôle et incertitude positive documentée dans l’unité du canal. Le signal est une liste JSON de relevés `t_s`, `object_id`, `quantity`, `value`, `quality`. Déclarer au minimum une commande imposée et une pression absolue, un débit signé et une température absolue non imposés. Documenter aussi les bases de volume, les incertitudes d’horloge et l’emplacement des ports dans la fiche d’essai.

Le responsable de la recette conserve `withheld.json` et le tableau brut à part. Il ne distribue que `calibration.json` pour le réglage puis `validation_inputs.json` pour le rejeu, après gel des paramètres et de leur empreinte. Les empreintes de séparation permettent de contrôler la restitution. Réserver une nouvelle fenêtre si le réglage est modifié après consultation des écarts. Le contrôle automatique vérifie la séparation déclarée. La revue doit établir la provenance, la géométrie effective, le sens des ports, l’indépendance des fenêtres et la pertinence des incertitudes. Le statut physique reste en attente de cette revue.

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

## Mesures réservées et conditions de transfert

* Sur le [réseau d’air comprimé EnG2S](eng2s-d02/README.md), les trois
  autres prélèvements améliorent le débit masqué sur 867 lignes. Les
  pointes et la synchronisation physique restent à contrôler.
* Sur le [compresseur MetroPT2](metropt2-d02/README.md), les extraits
  publiés permettent de tester la pression. Le débitmètre affiche la
  même valeur dans les huit blocs. Une erreur de débit nulle n’évalue
  donc aucune dynamique.
* Sur l’[alimentation d’air PRONTO](pronto-d02/README.md), les trois
  capteurs masqués varient. La pression aval observée sort du domaine
  d’ajustement sur l’intégralité de l’essai. L’estimateur dynamique
  échoue aux trois contrôles. Ces deux appareils ne fournissent aucune
  qualification sur réseau de transport.
* Pour les [deux sorties GTS](entsog-d03/README.md), l’exercice
  porte sur la prévision journalière d’énergie. Les révisions publiées
  après l’instant de décision restent inaccessibles au prédicteur.
  L’erreur de la médiane calendaire dépasse celle du maintien.

## Reconstruction de mesures absentes sur une conduite

Le [banc Yamal D02](yamal-d02/README.md) masque trois pressions et trois
débits sur toute la journée. Les trois débits dépassent le seuil fixé.
La [comparaison avec état initial complet](yamal-d02/comparison.md)
isole l’effet des mesures de pression. La réussite du [calcul direct](../transient/yamal/README.md)
ne se transfère pas à la reconstruction de l’état.
