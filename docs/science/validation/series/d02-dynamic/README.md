# R12 et D02 · Pression et débit cachés sur une ou deux boucles dynamiques

Cette expérience mesure l’erreur d’un estimateur stationnaire quand une
partie du gaz entreposé dans les conduites varie réellement dans le temps.
Le [protocole du premier tirage](https://github.com/Improba/gazflow/blob/2561f0a009eef719dece1eccf5f79a5ad3d50fae/docs/science/validation/series/d02-dynamic/protocol.json) porte l’empreinte SHA-256
`74437153b6f4ba95337585fe439e2e97b8a2ffd666e46b6dfd9138305de771e1`.
Les sources de l’inversion et les critères ont été figés avant le calcul
de référence. L’essai utilise de nouvelles sollicitations synthétiques.

## Rejeu après extension aux boucles couplées

Le [protocole de rejeu](protocol.json) porte l’empreinte SHA-256
`c368a7fc8b8e23332e09ad74bf3098877bb6bab8689322aace9577a7d43a7563`.
Seules les empreintes des deux sources Rust de l’estimateur ont changé.
Le lecteur Python et l’exemple Rust vérifient cette nouvelle empreinte.
Les critères, le cas, la référence et les refus attendus restent inchangés.
Pour reproduire la première version à l’identique, utiliser la révision
`2561f0a` du dépôt avec son protocole.

Le rejeu du 20 décembre sur l’archive visible d’empreinte
`e5d6305f9e360c96e9a2580d1718945b55c94a48de4c379263f3d164e38b0393`
compare les tableaux `snapshot` et `window` au calcul du 17 décembre.
Les 289 rapports de chacune des deux méthodes, refus compris, concordent
intégralement. La durée et l’empreinte du protocole sont hors comparaison.
Ce contrôle de non-régression porte sur une seule boucle. Le [nouvel essai
analytique](../../../../testing/estimation-d02-multiloop.md) examine les
boucles partageant des conduites.

## Révision du 24 décembre 2026 : correction de l’estimateur

La relecture des études du 24 décembre 2026 a conduit à trois corrections
de l’estimateur, décidées par l’auteur du protocole. La largeur de la
fenêtre causale corrige désormais le carré moyen des résidus de la droite
par `n/(n − 2)`, car la droite consomme deux degrés de liberté. Une
injection mesurée sans écart-type déclaré est exclue, comme une pression.
Le calage d’un offset de sonde exige dix coïncidences au lieu de trois.
Seule la première correction agit sur cette série : les injections y
déclarent 0,08 kg/s et aucun calage n’est utilisé.

Le [protocole à une boucle](protocol.json) porte désormais l’empreinte
`b6c7923138ab51f04af0c8a139cabda2131ae864e9dd817524767b45d28dd83b`, et le
[protocole à deux boucles](coupled.json)
`c52c21031bfb09dda4e28fffeced4977f292894ba089e6ccc84f09c40223f3aa`.
Seules les empreintes `mesh_sha256` et `d02_sha256` des deux sources
Rust de l’estimateur ont changé. Le [contrôle des sources](frozen.py) et
l’exemple Rust vérifient ces nouvelles empreintes. Les critères, les cas,
la référence et les refus attendus restent inchangés. Pour reproduire la
version précédente à l’identique, utiliser la révision `0560cddf` du dépôt.

Les deux tirages ont été régénérés à partir de leur `nonce` public. Les
observations retrouvent leurs empreintes publiées, `e5d6305f…` pour une
boucle et `ca948162…` pour deux boucles. L’estimateur de `0560cddf`,
recompilé séparément, redonne exactement les empreintes de dossiers
`661d63a3…` et `67f0512b…` du tableau ci-dessous. L’estimateur révisé
change seulement la méthode fenêtre :

| Grandeur, méthode fenêtre | Une boucle, avant | Une boucle, après | Deux boucles, avant | Deux boucles, après |
|---|---:|---:|---:|---:|
| Demi-largeur moyenne en pression, Pa | 4 635,88 | 4 675,90 (+0,86 %) | 4 606,60 | 4 642,32 (+0,78 %) |
| Demi-largeur maximale en pression, Pa | 9 248,32 | 9 303,71 (+0,60 %) | 9 498,76 | 9 554,69 (+0,59 %) |
| Variation par trame, médiane / maximum | | +0,86 % / +5,09 % | | +0,81 % / +8,42 % |
| Trames avec `wide_interval` | 277 | 278 | 274 | 280 |

Le facteur `n/(n − 2)` est d’autant plus grand que la fenêtre compte peu
d’ancrages, d’où une hausse jusqu’à 8,4 % sur une trame. Sur 285 trames
publiées par la fenêtre, 281 voient leurs demi-largeurs de pression
augmenter. Sept trames franchissent le seuil de 1 000 Pa du diagnostic
`wide_interval` : l’indice 89 pour une boucle, les indices 49, 102, 104,
140, 142 et 143 pour deux boucles. Les demi-largeurs de débit, les
erreurs, les refus, les couvertures et la méthode instantanée sont
identiques. Les quatre comparaisons passent toujours tous les critères.
Les verdicts sont inchangés.

| Tirage | SHA-256 commun des dossiers `[snapshot, window]` après révision |
|---|---|
| Une boucle | `7cfb4e270ee2c47bc02f63bb49b7917c92201ad0d8d4802b5cbc60557fe49306` |
| Deux boucles couplées | `b1012d04eb5ed02fb47a398f2c200448e0ee3d93964dbcb10aec49653951de7c` |

Le [rapport à deux boucles](coupled-result.json) est celui de ce rejeu.
Ce rejeu est une non-régression sur graines publiques, pas un nouveau
tirage à l’aveugle. La référence a été générée sur l’hôte, avec un
environnement Python local de mêmes versions (Python 3.12.3, NumPy 2.4.3,
SciPy 1.17.1) et un fil de calcul. Elle n’a pas été générée dans le
conteneur isolé prescrit par la procédure. Ses contrôles physiques et
l’empreinte des cibles concordent avec le rapport du 20 décembre. Les
estimations ont été calculées dans le conteneur backend, à partir des
seules observations.

## Deux boucles couplées, tirage du 20 décembre 2026

**Que gagne-t-on à conserver les dernières mesures de pression ?**
La fenêtre fournit deux estimations de plus, aux indices 76 et 77,
avec une pression datant au plus de dix minutes. Aux dates communes,
l’instantané est légèrement plus précis en pression. Les deux méthodes
réduisent l’erreur par rapport au maintien de la dernière estimation
instantanée disponible avant chaque date.

<!-- chiffres:coupled -->
| Grandeur | Méthode | Erreur moyenne absolue (282 dates communes) | Maintien | Maximum | Couverture |
|---|---|---:|---:|---:|---:|
| Pression (Pa) | Instantané | 246,13 | 1645,13 | 938,00 | 283/283 |
| Pression (Pa) | Fenêtre | 252,94 | 1645,13 | 1041,34 | 285/285 |
| Débit (kg/s) | Instantané | 0,03137 | 0,23551 | 0,06912 | 283/283 |
| Débit (kg/s) | Fenêtre | 0,03137 | 0,23551 | 0,06912 | 285/285 |
<!-- fin:coupled -->

Le [protocole à deux boucles](coupled.json), figé avant le tirage,
ajoute une conduite de B vers C de 6 km et de diamètre 0,4 m. Les périodes
des variations de demande sont divisées par deux, avec interpolation
linéaire tous les quarts d’heure. La pression en D et le débit à l’entrée
de la conduite DC restent masqués. Un seul tirage a été effectué. Les
prédictions ont été scellées avant notation, dans des conteneurs séparés
sans réseau, avec un fil de calcul. Le [rapport complet](coupled-result.json),
rejoué le 24 décembre avec l’estimateur révisé, conserve le tirage, les versions, les empreintes, les refus et les erreurs
avant et après le biais de 2 500 Pa sur la pression de C.

La référence dynamique passe de 18 à 36 cellules. Les écarts maximaux
entre les deux résolutions sont de 3,55 Pa et 0,000025 kg/s en arrondissant
par excès. Le stock varie de 580 kg. Les quatre comparaisons passent
les critères initiaux. La couverture de 100 % s’accompagne de demi-largeurs
moyennes de 3 481 et 4 642 Pa en pression (4 607 Pa pour la fenêtre avant
la révision du 24 décembre). Elle ne démontre donc pas une
bonne calibration des intervalles à 95 %. Ce réseau passif synthétique
ne résout pas le [dépassement observé sur H₂-SimNet](../h2-simnet-transfert/README.md).

Pour reproduire cet essai, définir `D02_CASE=coupled` dans **chaque**
conteneur de la [procédure](#reproduire-sans-donner-les-cibles-à-lestimateur).
Utiliser `--replay-seed` avec un fichier JSON contenant le champ `nonce`
égal à `4462f3ce6775e5c481338f13e4d0e35f`. Sans cette variable d’environnement,
la procédure utilise la boucle initiale décrite ci-dessous. La durée du
calcul fait partie des prédictions sérialisées et peut changer leur empreinte.

## Choix de la référence

Les [deux échecs H₂-SimNet](../h2-simnet-d02/results.md) restent acquis.
Ils ne fournissent aucune donnée de calage ou de validation à ce test.
Au moment de la première étude, l’[inventaire D01](../h2-simnet/README.md) ne permettait pas de localiser
les canaux des modèles `center` et `up` avec certitude. Le nombre de
capteurs ne correspond pas à celui des colonnes. L’[audit ultérieur des exports bruts](../h2-simnet-transfert/README.md) a identifié PS1 et MFS3. Les [séries TRR154](../../transient/b05/README.md)
documentent les frontières et l’état initial. Les [points numérisés du
triangle](../../transient/osiadacz_triangle/README.md) donnent des pressions.
Les pièces examinées ne réunissent donc pas une nouvelle trajectoire
datée avec les deux cibles localisées sur une boucle passive.

La [méthode indépendante B05](../../transient/b05/reseaux-passifs.md)
calcule un état initial en pression au carré et en débit, puis la
trajectoire par volumes finis décalés et intégration Radau IIA. Elle
conserve le stock et l’inertie locale. La [reconstruction D02](../../../model/estimation-d02-mesh.md)
emploie la continuité stationnaire et la fermeture d’une maille par
dichotomie, puis un ancrage robuste. Les deux codes partagent les
paramètres physiques. Le calcul temporel, sa discrétisation et le
calcul de la circulation sont distincts. Aucune trajectoire GazFlow
ne fournit les cibles.

## Cas et mesures

Sur la boucle initiale, les chemins A-B-D et A-C-D totalisent respectivement 12 et 18 km.
Le sens déclaré de la conduite `dc` est D vers C. A est fixé à 5 MPa
absolus. B et D soutirent suivant trois harmoniques déphasées, interpolées
linéairement entre nœuds espacés de 30 min. Trois phases sont déterminées
par un seul tirage scellé avant la première résolution. Aucune phase
n’est choisie après examen du résultat. Le gaz idéal isotherme a une
célérité de 400 m/s. Le facteur de Darcy vaut 0,012 sur chacune des quatre
conduites horizontales de diamètre 0,4 m. D02 utilise le coefficient
`K = λ c² L / (D S²)` avec S la section. La rugosité du fichier géométrique
n’intervient pas dans cette fermeture imposée.

La référence restitue 289 dates espacées de 300 s, bornes de la journée
incluses. Les deux grilles, mailles de 2 km puis 1 km et pas maximaux de
60 s puis 30 s, doivent toutes deux couvrir la journée. L’écart maximal
entre grilles doit rester au plus égal à 100 Pa pour la pression cachée
et à 0,02 kg/s pour le débit caché. Le plafond de Mach est 0,20, le défaut
de stock maximal vaut 0,01 kg. L’amplitude de stock doit atteindre 1 kg et
la différence entre débits de port de `dc` doit atteindre 0,001 kg/s.
Ces contrôles écartent un témoin sans accumulation résolue.

Les cibles sont la **pression absolue au nœud D** et le **débit signé
à l’entrée de dc**, côté D, sur la grille fine. Une conduite pouvant
se remplir ou se vider, le choix du port compte. Le débit stationnaire
de D02 est comparé à ce port. L’archive D01 contient seulement les
pressions A, B et C et les injections externes de B et D, de signe
négatif en soutirage. Le débit externe en D est distinct du débit interne
de `dc`. Aucun débit de conduite n’est disponible pour l’inversion.
L’horloge UTC démarre à l’origine Unix fictive. Réception à la mesure.

Le [générateur](prepare.py) utilise les 64 premiers bits de SHA-256,
en ordre grand-boutiste, divisés par 2⁶⁴. Les clés des phases sont le
tirage et les lettres a, b et c, séparés par une barre oblique. Pour le
bruit, la clé est `0/nom-indice`. Le bruit uniforme centré a pour écart-type
nominal 100 Pa ou 0,08 kg/s. Il s’agit d’une perturbation de banc.
C prend un biais de +2 500 Pa à compter de l’indice 144. Des mesures
isolées sont absentes ou suspectes. Les trois pressions manquent aux
indices 76 à 79. Une injection manque à 155, une autre est invalide à 156.

## Décision avant ouverture des cibles

L’[exemple Rust](../../../../../back/crates/gazflow-study/examples/estimate_d02_dynamic.rs)
fait avancer D01 chronologiquement et compare l’instantané robuste à la
fenêtre causale de 20 min. Les choix de fraîcheur et de dispersion viennent
du [banc analytique](../../../../testing/estimation-d02-mesh.md). Aucune
calibration sur cette journée. L’instantané doit refuser les six instants
sans mesure indispensable. La fenêtre doit récupérer 76 et 77 avec les
âges de 5 et 10 min, puis refuser 78 et 79 pour ancienneté et 155 et 156
pour absence d’injection exploitable. Les résidus internes doivent rester
au plus à 10⁻¹⁰ kg/s et à 0,1 Pa².

Le [lecteur](score.py) compare les quatre couples méthode-cible aux
mêmes exigences. Aux 282 dates communes, l’erreur absolue moyenne doit
être strictement inférieure à celle du maintien du dernier résultat
instantané disponible **avant** la date courante. Sur toutes les dates
publiées par chaque méthode, y compris les ancrages historiques,
les intervalles nominaux doivent couvrir au moins 90 % des valeurs.
Le maximum de l’erreur absolue doit rester au plus à 5 000 Pa ou
0,5 kg/s, plafonds repris du banc B05. Les scores avant et après
apparition du biais restent descriptifs. Une incertitude trop large,
une discordance, les pertes de couverture et les refus restent visibles.
Les intervalles de D02 ne modélisent pas l’erreur due à l’inertie ni au
stock. Leur taux observé ne suffit pas à démontrer leur calibration.

## Relecture après ajout de l’unité de masse

La [surveillance intégrée](../../../../testing/surveillance40.md) ajoute
`Kg` à l’énumération des unités de D01. Pour un nouveau passage, le
[contrôle des sources](frozen.py) vérifie l’empreinte exacte du fichier
actuel puis reconstitue en mémoire la source précédente en supprimant
cette seule entrée. L’empreinte de cette reconstruction doit correspondre
à celle du protocole initial. Le nouveau manifeste identifie les fichiers
effectivement utilisés. Le [rapport historique](coupled-result.json) conserve
son propre manifeste, y compris les versions de D01 et du vérificateur.
Les [tests](test_dynamic.py) vérifient les deux versions et refusent les
modifications supplémentaires.

Le rejeu du 21 décembre utilise uniquement les observations du tirage à
deux boucles. L’empreinte du fichier de prédictions original concorde
avec le rapport publié. Les 289 dossiers instantanés et les 289 dossiers
sur fenêtre, y compris les refus, restent identiques après décodage JSON.
Seul `elapsed_ns` change. C’est une vérification de non-régression sur
le même tirage.

## Relecture après la reconstruction des injections manquantes

La [reconstruction des injections manquantes](../../estimation54/README.md)
généralise l’arbre de `mesh.rs` à plusieurs pressions fixées. Le calcul
ordinaire garde une seule racine et des boucles fermées. L’empreinte du
protocole continue de désigner l’estimateur d’origine, et le
[contrôle des sources](frozen.py) nomme séparément la version courante.

Le rejeu du 22 décembre régénère les deux tirages à partir de leur `nonce`.
Les empreintes des observations concordent avec celles déjà publiées. Les
révisions `9686cb1` et `f7700d6` du moteur, compilées séparément, donnent
les mêmes 289 dossiers instantanés et 289 dossiers sur fenêtre pour chaque
tirage, refus compris, après décodage JSON. Seul `elapsed_ns` change.
Ce contrôle de non-régression n’apporte aucune validation supplémentaire
et ne porte pas sur la nouvelle reconstruction.

| Tirage | SHA-256 commun des dossiers `[snapshot, window]`, clés triées et sans espaces |
|---|---|
| Une boucle | `661d63a3952198ad2a830a984248f5ff0a995896b17885c8059bb4125cd52c15` |
| Deux boucles couplées | `67f0512bec53398c7c307a62e64105fe1030b1b957bac14fb6ba7ca052dafc2e` |

## Reproduire sans donner les cibles à l’estimateur

Employer des conteneurs temporaires bornés, un fil de calcul, sans
service réseau pendant l’essai. Monter le dépôt en lecture seule à
`/app` et un dossier neuf de l’évaluateur à `/evidence`. Le premier
conteneur nécessite Python 3.12, NumPy 2.4.3 et SciPy 1.17.1.
Fixer OpenBLAS, MKL, OpenMP et Rayon à un fil. Garder les empreintes
hors des dossiers de travail. Le protocole contrôle ses sources
dans [frozen.py](frozen.py).

```bash
D=/app/docs/science/validation/series/d02-dynamic
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/prepare.py" /evidence
```

Le générateur écrit `reserved/seed.json` avant tout calcul. Conserver ce
fichier, y compris après un arrêt. Pour un rejeu du tirage existant,
ajouter `--replay-seed /chemin/seed.json` en utilisant un répertoire
neuf. La valeur de `nonce` suffit. Relever `manifest_sha256`.

Pour la prédiction, utiliser le conteneur backend, sans accès au
répertoire de l’évaluateur. Monter seulement le sous-dossier
`measurements` en lecture seule à `/measurements` et un répertoire
vide `predictions` à `/predictions`, en plus du projet et de ses
volumes de compilation. Depuis `/app/back`, exécuter

```bash
cargo build --locked -p gazflow-study --example estimate_d02_dynamic
target/debug/examples/estimate_d02_dynamic < /measurements/observations.json > /predictions/estimate.json
```

De retour chez l’évaluateur, fournir l’empreinte relevée comme
`MANIFEST`. La première commande n’ouvre aucune valeur cachée. Reporter
son `commit_sha256` dans `COMMIT` avant la seconde.

```bash
D=/app/docs/science/validation/series/d02-dynamic
python3 -B "$D/score.py" commit /evidence "$MANIFEST"
python3 -B "$D/score.py" score /evidence "$COMMIT"
```

Le verdict écrit dans `verdict.json` inclut les contrôles physiques,
les empreintes, les scores et le tirage pour reproduction. Un statut
1 avec verdict négatif conserve l’échec. Sans verdict, un contrôle
préalable ou une étape technique a échoué. Les empreintes détectent
des modifications entre les phases si leurs valeurs ont été conservées
séparément. Elles ne prouvent pas à elles seules l’isolement des volumes.
Cet essai ne qualifie ni des mesures de terrain, ni un réseau actif,
ni le mélange, ni une installation en exploitation.

## Premier tirage du 17 décembre 2026

La génération de la référence et le calcul des prédictions ont eu lieu
dans des conteneurs distincts sans réseau. Le calcul Rust n’a eu accès
qu’aux observations, hors résultats de référence. Les quatre comparaisons
passent les conditions numériques fixées avant ouverture des cibles.
Cette première exécution avait une affinité de quatre CPU et Rayon réglé
à quatre, avec les bibliothèques de calcul matriciel limitées à un fil.
Le protocole de reproduction prévoit un seul fil pour l’ensemble du calcul.

| Grandeur | Méthode | Erreur absolue moyenne aux 282 instants communs | Maintien du dernier instantané | Maximum sur toutes les prédictions | Valeurs couvertes |
|---|---|---:|---:|---:|---:|
| Pression (Pa) | Instantané | 250,27 | 863,50 | 875,47 | 283/283 |
| Pression (Pa) | Fenêtre | 258,99 | 863,50 | 811,23 | 285/285 |
| Débit (kg/s) | Instantané | 0,03354 | 0,11895 | 0,08604 | 283/283 |
| Débit (kg/s) | Fenêtre | 0,03354 | 0,11895 | 0,08604 | 285/285 |

La fenêtre récupère les indices 76 et 77 puis refuse 78, 79, 155 et
156. Son intervalle de pression a une demi-largeur moyenne de 4 636 Pa,
contre 3 495 Pa pour l’instantané. La couverture de 100 % est compatible
avec des intervalles trop larges. Les résultats négatifs de la
[reconstruction statistique sur H₂-SimNet](../h2-simnet-d02/results.md)
restent inchangés.

| Objet | Valeur |
|---|---|
| Tirage divulgué après notation, champ `nonce` | `eba60c9e0e03271184df1d7dedece61e` |
| SHA-256 du manifeste | `715bbed7dde01937c0aeb4aaa5911b6ffac2030ddf0f583b55eaf42de6b18865` |
| SHA-256 du scellement | `256fffb10b6448152d40e7f3b6bc498707bee4826fa5b2ffa3475a29f5f2b618` |
| SHA-256 du rapport | `c35c22f545b784d93806efb9ac1632367962c0dd50670170f8134eeadfb9beae` |
