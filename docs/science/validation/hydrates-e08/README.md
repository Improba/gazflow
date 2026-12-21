# R23 · Confrontation des frontières d’hydrates

[Comparaison à la série de Semenov](semenov/README.md), avec contrôle des mesures communes entre publications.

[Modèle E08](../../model/hydrates-e08.md) · [Mesures agrégées](comparison.json) · [États synthétiques](cases.json) · [Tests](../../../../scripts/hydrates-e08/test_equilibrium.py)

**Verdict borné.** La comparaison à deux séries indépendantes du jeu d’interpolation couvre 18 points sur 23. Deux points de Yang et al. contredisent l’encadrement monotone même en tenant compte des incertitudes archivées. Les intervalles concernés donnent désormais une réponse indéterminée. Le point de rosée est fourni en entrée. La prédiction d’une frontière de condensation à partir d’une teneur massique en eau reste non validée.

La [confrontation aux équilibres eau et méthane](rosee/README.md) examine
séparément la conversion de teneur en eau en point de rosée. Les deux séries
ThermoML donnent des erreurs absolues moyennes de 3,746 K et 8,693 K.
L’essai ne modifie pas les décisions d’hydrates.

## Provenance

Les données proviennent de la [NIST Clathrate Hydrate Physical Property Database, SRD 156](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database), K. Kroenlein, C. D. Muzny, A. Kazakov, V. V. Diky, R. D. Chirico, E. D. Sloan et M. Frenkel, National Institute of Standards and Technology, Gaithersburg, MD, États-Unis. Version identifiée par les deux SHA-256 du [rapport](comparison.json), consultation du [portail](https://gashydrates.nist.gov/hydrate-browser/) le 17 décembre 2026. Le dépôt ne redistribue ni le [corpus](https://gashydrates.nist.gov/hydrate-browser/dataset_jsons.json), ni les [notices](https://gashydrates.nist.gov/hydrate-browser/references_jsons.json). L’acquisition conserve les originaux dans un cache local ignoré. Une nouvelle empreinte exige de réexaminer l’extraction.

Les trois jeux exigent les phases `A`, `G` et `GH`, les seuls composants eau et méthane, et des points de température et pression avec leurs incertitudes, sans autre propriété ni composition variable. Les températures sont en K, les pressions et leurs incertitudes sont converties de kPa en Pa. Les colonnes `temp_uncert` et `press_uncert` ne fixent pas ici de niveau de confiance. Les numéros de ligne commencent à 1 dans `GHTP`.

| Rôle | Identifiants NIST du jeu et de la notice | Mesures et incertitudes archivées |
|---|---|---|
| Interpolation | 569, 167 · [Nixdorf et Oellrich, 1997](https://doi.org/10.1016/S0378-3812(97)00141-6) | 30 points, 0,02 K et 6 kPa. Conserver les lignes 1 à 15, avant la première paire dont les intervalles en pression ou température cessent d’être strictement ordonnés. |
| Comparaison | 446, 145 · [Yang et al., 2001](https://www.sciencedirect.com/science/article/abs/pii/S0378381201004563) | 10 points, 0,005 K et 60 kPa. La série 477 présente les mêmes couples avec une incertitude de température différente. Elle ne constitue pas une seconde expérience indépendante. |
| Comparaison | 1006, 279 · [Deaton et Frost, notice du rapport](https://catalog.library.tamu.edu/Record/in00000115517/Description) | 13 points, 0,02 K et 14 kPa. La date de référence est celle de SRD 156, 1946. |

La [notice ThermoML de Böttger et al.](https://trc.nist.gov/ThermoML/10.1016/j.fluid.2015.03.041.html) est exclue. Les molalités du méthane dissous ne sont pas des coordonnées d’équilibre triphasé. Les séries sans incertitude, en saumure, ou associées à des mélanges gazeux ne complètent pas la branche retenue.

## Écarts sur les témoins indépendants

Le résidu est la température interpolée à la pression nominale de l’expérience moins la température observée. La comparaison est établie **avant** l’exclusion des zones de conflit. La compatibilité signifie que l’intervalle de la mesure de température recoupe la plage monotone décrite dans le modèle. Ce critère est plus large qu’une comparaison à la seule incertitude de température instrumentale.

| Série | Dans la branche | Biais (K) | Erreur absolue moyenne (K) | Maximum absolu (K) | Hors encadrement |
|---|---:|---:|---:|---:|---|
| Yang | 7 sur 10 | −0,08329 | 0,18607 | 0,61854 | lignes 2 et 4 |
| Deaton et Frost | 11 sur 13 | −0,06961 | 0,07153 | 0,15475 | aucun |

Les lignes 8 à 10 de Yang et 12 à 13 de Deaton et Frost sont hors pression couverte. Pour chaque conflit, l’exclusion s’étend entre les deux points d’encadrement en incluant leurs incertitudes de pression vers l’extérieur. Les conflits et tous les écarts restent publiés. Cette exclusion dépend des témoins observés et ne vaut pas validation indépendante du domaine restant.

## Reproduction

Depuis la racine du dépôt, après vérification du [budget CPU partagé](../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation), exécuter avec Python 3.10 ou plus récent. La première commande est la seule à demander un accès réseau. Un cache déjà présent est vérifié sans être remplacé.

```sh
D=scripts/hydrates-e08
A=docs/science/validation/hydrates-e08
python3 -B "$D/equilibrium.py" --fetch
python3 -B "$D/equilibrium.py" | cmp "$A/comparison.json" -
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/equilibrium.py" --cases "$A/cases.json"
```

Le contrôle des mesures NIST apparaît comme ignoré si le corpus est absent. Les témoins analytiques n’éprouvent alors que les règles du programme. Avec les deux fichiers présents, les neuf tests doivent réussir. Une archive absente ou altérée produit un code de sortie non nul et, si des cas sont fournis, des résultats indéterminés. Un diagnostic indéterminé sur un état correctement lu est un résultat du modèle, avec son motif.

Les cinq états synthétiques vérifient successivement la possibilité de condensation et d’hydrate, une proximité de la frontière d’hydrate, une température supérieure aux deux frontières, un désaccord expérimental et l’absence d’humidité. Le rapport contient l’empreinte des entrées, les lignes de référence employées et les unités dans le nom des champs. Aucune valeur de ces cinq cas n’est une mesure de terrain.

Un [contrôle décimal indépendant](inversions/README.md) mesure les écarts entre les intervalles sources, avant interpolation, et vérifie les limites du diagnostic.

## Recette de la commande hors ligne

Le [lecteur](receipt.py) exécute la commande E08 sur les cinq états avec une copie temporaire des deux archives scellées. La copie du jeu de données est d’abord retirée, puis restaurée. Un saut de ligne est ensuite ajouté à la copie des notices. La restauration des notices permet une dernière ouverture. Les deux originaux sont lus pour établir leurs empreintes avant et après le rejeu.

| Cache utilisé | Code de la commande | Résultat attendu |
| --- | ---: | --- |
| Deux archives scellées | 0 | Cinq diagnostics et comparaison scellée |
| Jeu de données absent | 1 | Cinq états indéterminés, motif `model_unavailable` |
| Copie des notices altérée | 1 | Cinq états indéterminés, motif `model_unavailable` et empreinte refusée |
| Deux archives restaurées | 0 | Sortie identique à la première ouverture |

Depuis la racine du dépôt, définir `E08_CACHE` comme le chemin des deux archives locales et conserver les deux rapports JSON. Le mode `check` relit ensuite les sorties et les codes sans exécuter la commande E08 ni ouvrir les archives NIST. Il rapproche les empreintes des entrées et les résultats des cinq états, dont les motifs distincts en cas de conflit et d’humidité manquante.

```sh
A=docs/science/validation/hydrates-e08
nice -n 18 python3 -B "$A/receipt.py" replay "$E08_CACHE" > r23-replay.json
nice -n 18 python3 -B "$A/receipt.py" check r23-replay.json > r23-check.json
nice -n 18 python3 -B -m unittest discover -s "$A" -p 'test_receipt.py'
```

La recette vérifie le comportement de la commande avec ces entrées scellées. Le domaine de preuve physique reste celui de la confrontation décrite ci-dessus.

## Localiser les états sur le réseau

Le [témoin d’entrée](profil-entree.json) réemploie les cinq états précédents
et une zone sans aucune mesure. Seule la géométrie provient du
[réseau de démonstration](../../../contracts/study-v1/nominal/network.json).
Le scénario thermique est synthétique. Les pressions et températures ne
proviennent pas du calcul nominal du dossier. Après acquisition des deux
archives NIST, depuis la racine du dépôt, exécuter ces commandes.

```sh
D=docs/science/validation/hydrates-e08
N=docs/contracts/study-v1/nominal/network.json
python3 -B scripts/hydrates-e08/pipe_profile.py "$N" "$D/profil-entree.json" > /tmp/profil-gazflow.json
cmp "$D/profil.json" /tmp/profil-gazflow.json
python3 -B -m unittest discover -s scripts/hydrates-e08
```

Le document `gazflow-hydrates-input/v1` identifie le fichier réseau
par l’empreinte SHA-256 de ses octets. Il nomme l’étude et précise sa date
UTC à la seconde. La carte `pipes` associe à chaque identifiant la liste
ordonnée de ses tronçons, dans le sens géométrique de la conduite.
Le premier commence à zéro. Chaque valeur `to_m` est une abscisse
cumulative en mètres, strictement croissante jusqu’à la longueur exacte.
Le champ `state` est un [état E08](../../model/hydrates-e08.md) ou
`null` lorsqu’il manque. L’incertitude doit tenir compte de la
représentativité de la mesure dans le tronçon. Une couverture incomplète
d’une conduite renseignée, une autre empreinte réseau, des clés dupliquées,
un corpus de référence altéré ou plus de 1 000 tronçons font échouer la
commande avec le code 2 et sans rapport. Le lecteur ne valide pas
l’hydraulique ou la topologie métier du fichier réseau.

Ouvrir le [rapport](profil.json) dans les [archives d’étude](../../../testing/hydrates-e08-profile.md).
Sur les 20 km, 4 km ont une possibilité d’hydrates, 12 km restent
indéterminés et 4 km sont au-dessus de la frontière. Il s’agit des
longueurs des zones déclarées, sans prédiction d’étendue d’un dépôt.
L’empreinte d’entrée renvoie au document d’états, qui contient celle du
réseau. Elle ne garantit ni la signature du rapport ni son origine.
