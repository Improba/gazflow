# R23 · Quand la rosée calculée change le diagnostic

**Conserver la rosée fournie à pression locale, le refus des mélanges et
les deux bandes exclues.** À 4,374 MPa, remplacer la rosée de référence
par le calcul HEOS inverse la réponse sur la condensation sur une plage
de **2,741 K**. À 6,89 MPa, la même substitution fait perdre la réponse
« hydrate possible » sur **8,36 K**. Ces largeurs décrivent un balayage
de températures locales synthétiques. Les expériences mesurent un
équilibre en cellule.

[Protocole](protocole.md) · [Calcul](propagation.py) · [Résultats détaillés](resultats.json) · [Règles E08](../../../model/hydrates-e08.md)

## Deux équilibres avec eau liquide hors des pressions exclues

Contrairement aux [deux mesures de Folas](../validation40/README.md),
les deux pressions permettent de tester le diagnostic complet. Les
intervalles des mesures, perturbations comprises, évitent les bandes
3,992 à 4,354 et 5,994 à 6,434 MPa. La température d’équilibre sert de
référence pour la rosée liquide à cette pression. Elle reste au-dessus de
l’encadrement des hydrates avec une marge de 3,81 K puis de 0,49 K.

| Pression absolue (MPa) | Eau du gaz (ppm molaires) | Référence (K) | HEOS (K) | Calcul moins référence (K) | Plage des 9 calculs (K) |
|---:|---:|---:|---:|---:|---:|
| 4,374 | 313,0 | 283,00 | 279,919 | −3,081 | 278,305 à 281,397 |
| 6,89 | 237,8 | 283,65 | 279,620 | −4,030 | 277,916 à 281,184 |

Même le maximum de chaque série de neuf calculs reste sous la borne
basse de sa référence. À pression nominale, le [prototype HEOS](../rosee/README.md)
retrouve les températures de référence pour 381,52 et 304,92 ppm
molaires, soit des augmentations de 21,89 % et 28,22 %. Ce calcul
inverse par 28 dichotomies entre 70 et 180 % de la teneur expérimentale
exprime le même écart dans une autre unité. Les mesures restent inchangées.

### Origine et sensibilité

* [Chapoy et al., 2005, méthode et tableau 5](https://doi.org/10.1021/je049615s).
  Dans les 22 lignes du bloc méthane et eau, seule la ligne 11 atteint
  4 MPa, seuil bas du prototype. Le gaz est annoncé à plus de 99,995 %
  de méthane en volume. L’eau est déionisée et dégazée. La fraction
  molaire de vapeur mesurée par chromatographie vaut 3,13 × 10⁻⁴.
  Les perturbations de ±1,5 kPa et ±0,07 K ajoutent une demi-unité
  du dernier chiffre affiché à 1 kPa et 0,02 K pour les instruments.
  Les auteurs estiment à ±4 % la précision de l’étalonnage du détecteur
  pour l’eau. Ce chiffre ne couvre pas toute la chaîne de mesure.
* [Haghighi, 2009, tableaux 5.2 et 5.3](https://www.ros.hw.ac.uk/server/api/core/bitstreams/03880303-4c12-444c-9ca0-a25e82e8a24b/content#page=157).
  Le tableau 5.2 à 3,44 MPa est hors fenêtre HEOS. À 6,89 MPa, les dix
  premières mesures du tableau 5.3 concernent l’hydrate. Parmi les deux
  équilibres sur eau liquide, 288,15 K dépasse le maximum de R23.
  La ligne 11 à 283,65 K donne 237,8 ppm mesurés et 248,6 ppm prédits
  par les auteurs. Le classement en équilibre liquide-vapeur est
  également recensé par [Alassi et al., 2022, tableau 1](https://doi.org/10.1016/j.jngse.2022.104732)
  sous [Chapoy et al., 2010](https://doi.org/10.1016/j.fluid.2009.11.026).
  Ces références décrivent un seul témoin. En l’absence de demi-largeurs
  dans le tableau, ±30 kPa et ±0,10 K sont des hypothèses d’étude.

Les trois pressions et trois teneurs incluent les nominaux et les extrêmes
des perturbations. Le choix de ±10 % de teneur en eau est commun aux deux
essais. Les plages calculées décrivent les neuf combinaisons par point,
sans garantie sur les valeurs intermédiaires ni niveau de confiance.
Les deux témoins sont nouveaux dans cette comparaison GazFlow. Les
publications ont des auteurs communs et le recouvrement éventuel avec
les données ayant servi à régler HEOS reste inconnu.

## Que donnerait le diagnostic à 281 K ?

Le [diagnostic existant](../../../../../scripts/hydrates-e08/equilibrium.py)
reçoit d’abord la référence, puis la rosée calculée, à demi-largeur
identique. La température locale synthétique a une demi-largeur de
0,10 K. Les autres entrées restent fixes. La pression de la rosée
est toujours la pression locale.

| Pression | Encadrement hydrate (K) | Avec la référence à 281 K | Avec HEOS à 281 K |
|---|---:|---|---|
| 4,374 MPa | 278,23 à 279,12 | Condensation possible, au-dessus de la frontière d’hydrate | Au-dessus de la rosée et de la frontière d’hydrate |
| 6,89 MPa | 282,05 à 283,06 | Condensation et hydrate possibles | Deux réponses indéterminées, rosée trop basse pour établir l’ordre des phases |

Pour chaque pression, on balaie les températures centrales admissibles
de 273,59 à 283,91 K. Le programme coupe cette plage à chaque contact
des intervalles de température locale avec les deux rosées et avec
l’encadrement des hydrates. Il appelle E08 au milieu de chaque intervalle
ouvert. Les points de contact ne contribuent pas aux largeurs. Les
[tests](test_propagation.py) vérifient les contacts et les décisions
près des deux extrémités de chaque intervalle.

* À 4,374 MPa, une température centrale supérieure à 280,088886 K et
  inférieure à 282,83 K sépare les deux réponses sur l’eau. La plage
  entre ces bornes arrondies mesure 2,741 K. Les hydrates restent du
  côté chaud de la frontière sur toute cette plage.
* À 6,89 MPa, la rosée calculée ne satisfait jamais le préalable
  d’une condensation liquide avant la région d’hydrate. La référence
  permettait de signaler « possible » de 273,59 K à moins de 281,95 K.
  L’indétermination n’écarte aucun risque.
* En ajoutant à chaque demi-largeur de rosée le déplacement maximal
  autour du nominal parmi les neuf calculs, on atteint respectivement
  ±1,684 et ±1,804 K. Dans les deux cas, E08 s’abstient partout avec
  la substitution. La perte de la mention « possible » porte alors sur
  4,54 et 8,36 K. Cette sensibilité ne corrige pas le biais.

## Gaz naturel en présence d’hydrates

[Burgass et al., 2021, tableaux 3 et 6](https://pure.hw.ac.uk/ws/portalfiles/portal/43152056/DEW_FROST_POINT_PAPER_FPE_07_2020_REVISED.pdf)
indiquent les phases de la cellule à 283,1 ± 0,1 K et ±0,03 MPa pour
un gaz à 84,13 % molaire de méthane. Les teneurs proviennent d’une mesure
du point de givre à pression atmosphérique. Elles ne fournissent aucune
rosée liquide locale. Sur les sept points, E08 répond sept fois
`unsupported_composition`. Les trois équilibres sur liquide sont sous la
plage de pression et le dernier équilibre avec hydrate est au-dessus.
Les trois autres mesures permettent la comparaison suivante.

| Pression (MPa) | Eau (ppmV) | Phase en cellule avec le gaz | Plage méthane pur (K) | Écart entre 283,0 K et le plafond |
|---:|---:|---|---:|---:|
| 3,56 | 404 | Hydrate | 275,09 à 277,48 | +5,52 K |
| 5,00 | 287 | Hydrate | 279,08 à 280,18 | +2,82 K |
| 6,93 | 217 | Hydrate | 282,05 à 283,06 | −0,06 K |

Aux deux premières pressions, toute la plage de température est au-dessus
du plafond méthane pur. À la troisième pression, le recouvrement atteint
0,06 K. Cette comparaison des intervalles ne dépend d’aucune rosée.
Pour vérifier séparément l’effet de la saisie dans E08, on fournit une
**rosée fictive** de 283,70 ± 0,10 K aux deux compositions. Forcer le
méthane pur produit deux réponses `above_boundary` et une réponse
`indeterminate` sur les hydrates.

Après la série prévue au protocole, un [test supplémentaire](test_propagation.py)
reprend les deux mélanges à 86 et 94 % de méthane de
[Haghighi, tableaux 5.4 à 5.6](https://www.ros.hw.ac.uk/server/api/core/bitstreams/03880303-4c12-444c-9ca0-a25e82e8a24b/content#page=159).
Seuls les deux points à 5 MPa et 283,15 K entrent dans la fenêtre R23.
Les deux expériences signalent un hydrate. Avec ±0,10 K et des
perturbations de ±30 ou ±100 kPa, la température minimale reste 2,87 K
au-dessus du plafond méthane pur. Les deux mélanges sont refusés.
Les mesures de teneur en eau en présence d’hydrates ne localisent
pas la frontière de dissociation du mélange. Elles ne quantifient ni
le dépôt ni le délai de formation.

## Rejeu

Avec Python 3.12 et CoolProp 8.1.0, depuis la racine du dépôt, après
[acquisition de SRD 156](../README.md). Les valeurs des tableaux sont
transcrites dans le script. Les calculs utilisent les valeurs non
arrondies, puis le JSON arrondit les flottants à six décimales.

```sh
set -eu
D=docs/science/validation/hydrates-e08/rosee42
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
(cd "$D" && sha256sum -c protocole.sha256)
nice -n 18 python3 -B "$D/propagation.py" "$E08_CACHE" | cmp - "$D/resultats.json"
nice -n 18 python3 -B -m unittest discover -s "$D" -v
```

Sans `E08_CACHE`, cinq tests synthétiques s’exécutent avec la seule
bibliothèque standard et les six contrôles sur archives sont ignorés.
