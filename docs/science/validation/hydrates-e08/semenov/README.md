# R23 · Dissociation en eau pure dans les essais de Semenov

**Six points sur douze sont encadrés en pression par la branche 569.
Aucun des six ne touche une bande exclue et tous sont compatibles avec
l’encadrement monotone.** Sur ces six points, l’interpolation sous-estime
la température de dissociation de 0,047 à 0,139 K. L’erreur absolue
moyenne vaut 0,084 K. La référence et les exclusions du [modèle
E08](../../../model/hydrates-e08.md) sont restées fixes. Cette comparaison
externe ne tranche donc aucun des [deux désaccords](../inversions/README.md).

## Une seule campagne retenue

Le [tableau 1 de Semenov et al., Data in Brief 53, 110138 (2024)](https://doi.org/10.1016/j.dib.2024.110138)
donne les conditions triphasées à la dissociation. Le [lecteur](semenov.py)
retient tout le système 1, eau déionisée et méthane annoncé à au moins
99,99 % en volume, sans méthanol ni chlorure de magnésium. Le chauffage
est de 0,1 K/h. L’assimilation au système binaire idéalement pur reste
une approximation. L’essai exclut les mesures de nucléation et de gel.

La [méthode de réduction des données brutes, Mendeley Data, version 1](https://data.mendeley.com/datasets/ngr2pntbmy/1)
prescrit l’ajout de 1 bar aux lectures manométriques avant de déterminer
l’intersection des droites et de convertir en MPa. Le lecteur prend donc
les pressions du tableau comme absolues et les multiplie par un million
pour obtenir des Pa. Il n’ajoute aucune pression atmosphérique. Il ne
réestime pas l’intersection à partir des enregistrements bruts.

Les cinq couples du groupe DW du [tableau 1 de Semenov et al.,
Data in Brief 46, 108892 (2023)](https://doi.org/10.1016/j.dib.2023.108892)
coïncident avec les points 3 à 7 de 2024 à température identique et à
0,005 MPa près, demi-unité du dernier chiffre de pression de 2023.
Ils n’ajoutent aucun témoin. Les auteurs décrivent des essais distincts
de la [référence SRD 156 et des séries ayant fixé les exclusions](../README.md).
Les points d’un même dispositif peuvent partager des erreurs systématiques.

## Écarts et refus

Le [rapport](comparaison.json) conserve le décompte avant exclusions, les
lignes de référence et les résidus, définis par la température interpolée
moins la température mesurée. Les points 7 à 12 dépassent la plage de
pression. Aucune extrapolation. Les six résidus nominaux sont négatifs.
Au point 1, l’écart absolu de 0,139 K dépasse à lui seul l’incertitude
élargie de température de l’essai, 0,1 K.

Pour éprouver la sensibilité de l’interpolation, chaque pression et chaque
température varie dans sa propre plage. Pour Semenov, les notes a et b
du tableau donnent 0,1 K et 0,02 MPa, facteur d’élargissement 2. Pour les
deux appuis NIST, on garde 0,02 K et 6 kPa. Aucun facteur supplémentaire
n’est appliqué.

Sur les six points, tout l’intervalle de pression de l’essai reste entre
deux appuis consécutifs, incertitudes comprises. Pour maximiser le résidu
sur ce segment croissant, on augmente la pression de l’essai et les
températures des appuis, puis on diminue les pressions des appuis et la
température de l’essai. Les choix inverses donnent le minimum.
Les [tests](test_semenov.py) vérifient ces extrêmes par énumération des
64 combinaisons sur un segment synthétique. **Les six plages de résidu
contiennent zéro.** Cette sensibilité ignore les corrélations et l’erreur
de forme de l’interpolation. Elle ne constitue ni un intervalle de
confiance ni une justification pour corriger le biais.

Aucun essai ne fournit de point de rosée du gaz avant refroidissement.
Au point 6, même avec une telle mesure, la borne haute de l’encadrement
atteint 284,03 K et dépasse la rosée maximale admissible de 284,01 K.
Le diagnostic y resterait indéterminé. Ces essais ne qualifient ni
la condensation, ni la présence effective d’hydrates dans un tronçon.

## Reproduction

Depuis la racine du dépôt, avec Python 3.10 ou plus récent et les
[deux archives NIST vérifiées](../README.md#reproduction), respecter le
[budget CPU partagé](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation).
Les deux XML de PMC Open Data restent hors dépôt. Les articles indiquent
la licence [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/).
Le lecteur refuse une empreinte différente avant l’analyse du XML.
L’essai externe nécessite les deux variables d’environnement.

```sh
set -eu
D=docs/science/validation/hydrates-e08/semenov
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
E08_XML=$(mktemp -d)
export E08_XML
for id in PMC10877679.1 PMC9876827.1; do
  curl -fsSL "https://pmc-oa-opendata.s3.amazonaws.com/$id/$id.xml" -o "$E08_XML/$id.xml"
done
nice -n 18 python3 -B "$D/semenov.py" "$E08_CACHE" "$E08_XML" > "$E08_XML/rejeu.json"
cmp "$D/comparaison.json" "$E08_XML/rejeu.json"
nice -n 18 python3 -B -m unittest discover -s "$D" -v
```
