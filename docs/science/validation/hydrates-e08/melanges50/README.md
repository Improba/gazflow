# R23 · Dissociation des hydrates de méthane et de CO₂

**Garder le refus des mélanges dans [E08](../../../model/hydrates-e08.md).**
Sur 48 équilibres de mélange, le diagnostic s’abstient 48 fois. Déclarer
du méthane pur ferait classer 27 de ces équilibres au-dessus de la
frontière d’hydrate, avec une rosée fictive. Une règle de mélange
publiée donne des erreurs moyennes inférieures à 0,4 K en valeur absolue.
Une compensation des erreurs sur les gaz purs masque cependant une
partie de l’écart sur les mélanges.

[Protocole avant calcul](protocole.md) · [Calcul](melanges.py) ·
[Résultats par ligne](resultats.json) · [Tests](test_melanges.py)

## Deux expériences distinctes des références E08

Les [archives NIST SRD 156](../README.md#provenance) fournissent les
températures en K, les pressions en kPa considérées absolues et les
fractions molaires de CO₂ dans le gaz (`XF`, phase `G`). Les deux
empreintes sont contrôlées avant extraction. Chaque jeu réunit seulement
eau, méthane et CO₂ avec les phases aqueuse, gazeuse et hydrate
(`A`, `G`, `GH`). Les numéros commencent à 1 dans `GHTP`.

* [Ohgaki et al., 1996](https://www.jstage.jst.go.jp/article/jcej/29/3/29_3_478/_article),
  jeu 10, notice 8. Sur l’isotherme à 280,3 K, les lignes 1 et 31
  donnent les pressions des hydrates de CO₂ pur et de méthane pur.
  Les 29 lignes intermédiaires sont des mélanges. Demi-largeurs
  archivées de 0,01 K et 5 kPa.
* [Seo et Lee, 2001](https://pubs.acs.org/doi/10.1021/jp011095%2B),
  jeu 337, notice 112. Les cinq isobares comprennent 19 mélanges et
  7 points purs. Demi-largeurs de 0,1 K et 10 kPa. Les 16 lignes du
  jeu 970, notice 269, [Seo, Lee et Yoon, 2001](https://doi.org/10.1021/je000237a),
  retrouvent chacune un unique triplet identique en température, pression
  et fraction de CO₂ du jeu 337. La correspondance figure dans
  `rows_970_in_337`. Ces 16 lignes n’ajoutent aucun témoin.

La comparaison est indépendante de la série 569 et des témoins 446 et
1006 qui ont servi à construire les exclusions du méthane pur. Ces
publications sur les mélanges sont déjà citées par Kastanidis et al.
(références 132, 135 et 144). Les observations d’une même cellule
peuvent partager des biais. Ni la sélection ni la lecture des résultats
ne constituent un essai à l’aveugle.

## Frontière d’équilibre à composition gazeuse fixée

La [règle de Lipenkov et Istomin telle qu’évaluée par Kastanidis et al.,
2024, tableau 1 et équations 1 à 3](https://doi.org/10.3390/en17020440)
suppose une solution solide idéalement diluée et un rapport d’occupation
des petites et grandes cages constant et commun aux deux espèces.
Il s’agit d’hypothèses à éprouver, sans mesure d’occupation dans ce banc.
Pour la branche hydrate, eau liquide et vapeur, avec T en K et les
pressions en kPa, les coefficients de Holder repris au tableau donnent

```text
p_CH4(T) = exp(38.9803 -  8533.800 / T)
p_CO2(T) = exp(44.5776 - 10245.010 / T)
p(T, y)  = 1 / ((1 - y) / p_CH4(T) + y / p_CO2(T))
```

La fraction y est celle du CO₂ gazeux à l’équilibre. Le complément
est assimilé au méthane, en négligeant la vapeur d’eau dans cette
normalisation. Aucune composition d’alimentation, liquide ou solide
ne lui est substituée. La règle ne résout ni le partage entre phases,
ni leur stabilité, ni les fugacités.

Le banc exige que tout l’intervalle de température soit dans
[273,49 K, 283 K[. La borne basse reprend E08. La borne haute écarte
le chevauchement dès 283 K des branches vapeur et liquide du CO₂ pur
dans le tableau 1. Elle évite d’étendre la corrélation à travers le
[point quadruple supérieur](https://doi.org/10.1021/acs.jced.4c00288).
Ce choix ne localise pas un point quadruple du mélange. Chez Seo et Lee,
les mélanges 1, 2 et 5 sortent en bas, les 25 et 26 en haut, et le
témoin pur 10 sort en bas. La comparaison de la règle utilise toutes
les pressions mesurées aux températures retenues. Les bandes exclues
d’E08 concernent uniquement le diagnostic séparé.

## Écarts sur les mélanges

Résidu signé égal au calcul moins la mesure. L’erreur relative absolue
est rapportée à la pression mesurée avant de faire la moyenne. Les
pressions pures augmentent strictement avec T, donc aussi la pression
du mélange à y fixé. La dichotomie à pression mesurée donne 43 racines
encadrées sur 43, sans extrapolation. Il s’agit des mêmes écarts exprimés
sur deux axes.

| Série | Mélanges calculés | Biais en p (kPa) | Erreur absolue moyenne en p (kPa et %) | Maximum absolu en p (kPa) | Biais en T (K) | Erreur absolue moyenne en T (K) | Maximum absolu en T (K) |
|---|---:|---:|---:|---:|---:|---:|---:|
| Ohgaki | 29 sur 29 | +162,56 | 173,28 et 4,40 % | 290,21 | −0,341 | 0,361 | 0,663 |
| Seo et Lee | 14 sur 19 | +49,70 | 71,97 et 2,38 % | 245,04 | −0,109 | 0,189 | 0,457 |

À y fixé, les intervalles de pression calculée et mesurée se recoupent
pour 0 mélange sur 29, puis 5 sur 14. La base ne donne pas
d’incertitude de fraction molaire dans ces lignes. Une perturbation de
±0,01 sur y, soit un point de pourcentage molaire, porte ces nombres à
2 et 7. Le calcul évalue les coins du rectangle en T et y, puis soustrait
les extrêmes opposés de la pression mesurée. La monotonie en T et le
caractère affine de 1/p en y justifient ces extrêmes. Une distance à
zéro inférieure ou égale à 10⁻⁸ kPa compte comme contact numérique.
Ces plages n’incluent aucune incertitude sur les coefficients et
n’ont pas de niveau de confiance associé.

### Ce que cachent les erreurs sur les gaz purs

À 280,3 K les corrélations donnent des résidus de +23,89 kPa pour le CO₂
et de −369,85 kPa pour le méthane. Remplacer les deux pressions calculées
par celles des deux points purs de cette même isotherme porte le biais
du mélange à **+343,23 kPa**. Les 29 résidus sont alors positifs,
même en perturbant y de ±0,01 et chacune des trois pressions de ±5 kPa.
Cette comparaison suppose une température commune exacte entre essais.
Elle isole la combinaison des pressions sur cette isotherme, sans
corriger les autres séries.

À la ligne 30, avec 6,5 % de CO₂ dans le gaz et 4 990 kPa mesurés,
la règle donne −109,64 kPa avec les corrélations et +201,38 kPa avec
les pressions pures mesurées. Le signe change même pour le mélange
le plus riche en méthane de l’isotherme. Les plages perturbées restent
disjointes, respectivement de −150,78 à −68,07 kPa et de +152,19 à
+251,12 kPa. Il serait imprudent de déduire une marge de conduite
des erreurs moyennes.

## Refus du diagnostic et reproduction

Le [diagnostic existant](../../../../../scripts/hydrates-e08/equilibrium.py)
reçoit les 48 compositions réelles et une rosée **synthétique** de
283,8 ± 0,1 K à pression locale. Le motif est toujours
`unsupported_composition`, eau et hydrates indéterminés. Substituer
du méthane pur donne 19 puis 8 réponses `above_boundary`, dix conflits
avec les références, huit sorties en pression et trois en température.
Ces réponses testent la saisie. Elles ne démontrent ni présence de
liquide condensé en conduite, ni dépôt, ni délai de formation. Le banc
ne prédit aucune rosée et ne fournit aucune entrée au moteur.

Avec Python 3.10 ou plus récent et la seule bibliothèque standard, depuis
la racine du dépôt, après [acquisition des deux archives](../README.md#reproduction)
et dans le [budget CPU partagé](../../../../plans/plan-implementation-simone.md#calcul-multicœur-et-vectorisation).

```sh
set -eu
D=docs/science/validation/hydrates-e08/melanges50
export E08_CACHE="$PWD/scripts/hydrates-e08/.cache"
(cd "$D" && sha256sum -c protocole.sha256)
python3 -B "$D/melanges.py" "$E08_CACHE" | cmp - "$D/resultats.json"
python3 -B -m unittest discover -s "$D" -v
```

Sans `E08_CACHE`, les tests numériques et de cohérence du rapport
restent disponibles. Seul le rejeu complet des archives est ignoré.
La commande de calcul échoue sur archive absente ou empreinte modifiée.
Le JSON arrondit les flottants à six décimales après calcul des bilans.
