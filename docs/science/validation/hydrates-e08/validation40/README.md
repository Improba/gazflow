# R23 · Deux séries de dissociation et un contrôle de rosée

**Les 22 mesures de dissociation encadrées hors des bandes exclues sont
compatibles avec E08.** Deux campagnes ajoutent 37 couples au total.
Six relèvent des bandes déjà exclues et neuf sont hors pression. Les
deux nouvelles mesures proches de 6,2 à 6,4 MPa sont compatibles avec
l’encadrement, ce qui ne résout pas le désaccord antérieur. Les deux
exclusions du [diagnostic E08](../../../model/hydrates-e08.md) restent
applicables. Le contrôle distinct de rosée retrouve des sous-estimations
de 4,11 et 4,43 K pour le prototype HEOS.

## Dissociation du méthane en eau pure

Dickens et Quinby-Hunt ont mesuré sept couples en eau déionisée et méthane
annoncé pur à plus de 99,99 %. Après formation, la température est
augmentée à pression constante jusqu’à la disparition visuelle de
l’hydrate. Les auteurs estiment les erreurs à 0,07 MPa et 0,2 K.
Les valeurs correspondent au jeu 39 de SRD 156. [Dickens et Quinby-Hunt,
1994, § Experimental Procedure et tableau 1](https://doi.org/10.1029/94GL01858)

Le bloc méthane pur du tableau 1 de Maekawa comporte 30 observations en
eau distillée et déionisée. La dissociation est repérée par le retour
de la lumière transmise pendant le chauffage. Les demi-largeurs publiées
sont de 0,1 K et 0,1 MPa. Le jeu 352 SRD 156 identifie les 30 lignes par
les fractions 1 en méthane, 0 en éthane et 0 en sel. Les couples de ces
lignes correspondent au tableau imprimé. Celui-ci réemploie une partie
de la publication de 1998 du même auteur. Ces campagnes partagent une
méthode et ne donnent lieu qu’à un seul décompte. Les deux lectures du
tableau à 3,8 MPa ont des températures distinctes. [Maekawa, 2001,
§ Apparatus, §§ Experimental Procedures et tableau
1](https://doi.org/10.2343/geochemj.35.59)
[Maekawa, 1998](https://www.gsj.jp/data/bull-gsj/49-10_03.pdf)

Les deux publications décrivent des acquisitions distinctes de
la [série d’interpolation Nixdorf et Oellrich et des séries qui ont
fixé les exclusions](../README.md). Leur usage comme nouveaux témoins
est indépendant de ces jeux. Les mesures d’une même série peuvent
partager un biais. La confrontation charge les archives scellées
avec le lecteur E08. Les pressions archivées sont prises comme
absolues, sans ajout barométrique. [NIST SRD 156](https://www.nist.gov/mml/acmd/trc/clathrate-hydrate-database)

| Série | Mesures | Encadrées hors exclusions | Encadrées mais exclues | Hors pression | Biais / erreur absolue moyenne en T hors exclusions (K) | Biais / erreur absolue moyenne en P hors exclusions (MPa) |
|---|---:|---:|---:|---:|---:|---:|
| Dickens et Quinby-Hunt | 7 | 3 | 2 | 2 | −0,201 / 0,201 | +0,112 / 0,112 |
| Maekawa | 30 | 19 | 4 | 7 | +0,006 / 0,133 | +0,009 / 0,065 |

Le [rapport complet](resultats.json) conserve les 37 lignes dans chaque
scénario, les appuis de l’encadrement et les écarts signés calcul moins
mesure. À pression nominale fixée, la différence maximale en température
hors exclusions est de 0,289 K chez Dickens et Quinby-Hunt et de 0,247 K
chez Maekawa. À température fixée, l’inverse de la même interpolation
atteint 0,156 et 0,137 MPa. Ce second calcul exprime l’écart dans une
autre unité. Il n’apporte pas de mesure indépendante. Les neuf points
hors plage sont au-dessus de la limite haute. Le code n’extrapole
ni en pression ni en température.

Les 28 points encadrés avant exclusions restent compatibles avec
l’encadrement monotone de référence et avec la sensibilité de la courbe
linéaire en T. Pour l’inverse en P, 27 points ont un intervalle complet
et tous sont compatibles. Le point 23 de Maekawa, à 283,9 ± 0,1 K,
n’a pas d’intervalle inverse complet, puisque le dernier appui est à
284,01 ± 0,02 K. La pression interpolée au nominal reste disponible.

La sensibilité de la courbe linéaire calcule les deux extrêmes à partir
des demi-largeurs des appuis et de l’observation sur ses deux axes.
Pour la borne basse, on déplace tous les appuis vers les grandes
abscisses et les petites ordonnées, puis on évalue à l’abscisse
minimale de la mesure. L’ordonnée observée maximale donne la borne basse
du résidu. La borne haute inverse les déplacements. La stricte
croissance et la couverture intégrale par les deux courbes sont
vérifiées. Le calcul peut traverser un changement de segment.
Il produit une plage de sensibilité, avec corrélations inconnues.
Il n’attribue aucun niveau de confiance.

Une demi-unité d’arrondi supplémentaire fait toucher la première
bande au point 12 de Maekawa. Parmi les points encore encadrés hors
bandes, 21 sur 21 restent compatibles en T. L’hypothèse exploratoire
d’un décalage global de +101 325 Pa laisse 20 points encadrés hors
bandes, dont quatre de Maekawa qui sortent de la sensibilité de la
courbe linéaire en T et en P. L’encadrement monotone, plus large,
les accepte toujours. Ces scénarios illustrent l’effet de la
métrologie et ne justifient aucune correction de pression.

| Bande exclue (MPa) | Observations dont l’intervalle intersecte la bande | Verdict |
|---|---|---|
| 3,992 à 4,354 | Dickens et Quinby-Hunt à 4,21 MPa, Maekawa à 4,00, 4,20 et 4,40 MPa | Compatibles avec les appuis. Les inversions déjà relevées avec Yang et Qureshi demeurent. |
| 5,994 à 6,434 | Dickens et Quinby-Hunt à 6,21 MPa, Maekawa à 6,40 MPa | Les deux observations à 281,9 K sont compatibles et n’ajoutent aucune inversion résolue face à Nixdorf. Les données antérieures restent contradictoires. |

Les contrôles de refus emploient des observations de dissociation avec
2,1 % d’éthane en volume ou 3 % massique de NaCl dans la publication de
Maekawa, ainsi qu’une observation en eau de mer chez Dickens et Quinby-Hunt. Forcer le méthane pur sur ce point
et forcer l’eau pure sur le témoin NaCl produisent respectivement
`above_boundary` et `possible` à la dissociation observée. La composition
réelle produit deux états indéterminés dans les deux cas, avec
`unsupported_composition`. L’eau de mer est également refusée. La rosée
de ces contrôles est synthétique. [Maekawa, 2001, tableaux 1 et
2](https://doi.org/10.2343/geochemj.35.59)
[Dickens et Quinby-Hunt, 1994, tableau 1](https://doi.org/10.1029/94GL01858)

## Rosée du méthane humide

Une mesure directe au miroir est disponible chez Avila et al. sur
quatre teneurs en eau. Le tableau s’arrête à 272,7 K, sous la borne
de température de 273,49 K du diagnostic. La phase condensée
peut être différente de l’eau liquide. Aucun de ces points ne
qualifie la rosée liquide d’E08. [Avila et al., 2002, tableau I et
figure 2](https://doi.org/10.1080/0031910021000043367)

Folas et al. donnent la teneur en eau du méthane à 283,15 K et 4 ou
6 MPa absolus. La température du bain du condenseur tient lieu de
température de rosée. Le miroir sous pression sert à contrôler la
stabilité, puis il est contourné pendant le dosage Karl Fischer.
Les deux températures sont au-dessus de la borne haute E08 calculée
avant exclusions, même en retirant 0,5 K. Le diagnostic effectif
refuse ces pressions. Le point de la même isotherme à 1,5 MPa reste
hors de la branche et les trois à 10 MPa ou plus, côté haute
pression, excèdent son domaine. Le calcul retient le méthane annoncé
à 99,964 % comme approximation du gaz pur. Cette série a un auteur
commun avec celle de Frost déjà comparée. Une indépendance
instrumentale et l’absence de recouvrement avec l’origine des
paramètres HEOS n’ont pas été établies. [Folas et al., 2007, §§ 2.1
et 2.2 et tableau 2](https://doi.org/10.1016/j.fluid.2006.12.018)

Le [rejeu](rosee-folas.json) applique le [prototype HEOS
existant](../rosee/README.md) aux deux teneurs de 313,9 et 240,2 ppm
molaires. Les températures reconstruites sont 279,04 et 278,72 K.
La sensibilité croise ±15 kPa, somme de l’incertitude du capteur et
de la variation annoncée dans l’essai, et ±5 % de teneur, critère
de dispersion des prélèvements utilisé comme perturbation. Les
températures observées sont examinées à ±0,5 K, l’écart admis entre
miroir et bain. Il s’agit de scénarios de sensibilité.
Les trois combinaisons à 3,985 MPa sortent de la fenêtre du
prototype. À 6 MPa, les neuf calculs vont de 277,90 à 279,51 K, sous la
plage observée de 282,65 à 283,65 K.
L’écart s’ajoute à ceux des [deux confrontations
ThermoML](../rosee/README.md). La rosée mesurée à pression locale
reste l’entrée du diagnostic. Un mélange hors méthane pur
conserve le refus.

## Rejeu

Avec Python 3.12 depuis la racine du dépôt, après
[acquisition de SRD 156](../README.md), définir `E08_CACHE` sur les
deux archives locales. La confrontation et ses tests n’ont besoin
d’aucune dépendance Python externe. Le contrôle de rosée utilise le
même environnement CoolProp 8.1.0 que le prototype.

```sh
D=docs/science/validation/hydrates-e08/validation40
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
(cd "$D" && sha256sum -c protocole.sha256)
python3 -B "$D/confrontation.py" "$E08_CACHE" | cmp - "$D/resultats.json"
python3 -B -m unittest discover -s "$D" -v
python3 -B "$D/rosee_folas.py" "$E08_CACHE" | cmp - "$D/rosee-folas.json"
```
